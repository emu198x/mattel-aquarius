//! The cassette recorder: its slot, its keys, and what a reset and a snapshot
//! keep. The ignored tests have the real ROM save a program and an array, and
//! load them again:
//!
//! ```text
//! cargo test --release -p emu198x-runtime-mattel-aquarius --test cassette -- --ignored
//! ```
//!
//! They need `aquarius.rom` and `aquarius-char.rom` in
//! `~/.emu198x/roms/mattel-aquarius`.

use emu198x_runtime_mattel_aquarius::{
    AquariusRuntime, AquariusSessionQueryProvider, Model, TAPE_SLOT,
};
use emu198x_shell::{
    ControlCommand, FamilyRuntime, HeadlessSession, InputEvent, MachineCore, MachineError,
    MediaImage, MediaKind, MediaSet, MediaTransportAction, MediaTransportCommand, ResetKind,
    SessionQueryProvider,
};
use format198x_mattel_aquarius_caq::{Recording, read_caq, write_caq};
use serde_json::Value;

type Session = HeadlessSession<AquariusRuntime>;

/// Reads port `$FC` for ever, leaving the last value in `$3800`.
const READ_PORT: [u8; 7] = [0xDB, 0xFC, 0x32, 0x00, 0x38, 0x18, 0xF9];

fn session(runtime: AquariusRuntime) -> Session {
    let ticks = runtime.native_frame_ticks();
    HeadlessSession::new(runtime, ticks)
}

fn with_program(model: Model, program: &[u8]) -> AquariusRuntime {
    let mut bios = program.to_vec();
    bios.resize(8192, 0);
    AquariusRuntime::new(model, bios).expect("runtime")
}

fn insert(runtime: &mut AquariusRuntime, slot: &str, bytes: &[u8]) -> Result<(), MachineError> {
    let mut media = MediaSet::new();
    media.push(MediaImage::new(slot.to_owned(), MediaKind::Tape, bytes));
    runtime.load_media(&media)
}

fn insert_blank(runtime: &mut AquariusRuntime) {
    let mut media = MediaSet::new();
    media.push(MediaImage::new(TAPE_SLOT, MediaKind::Tape, &[]).writable(true));
    runtime.load_media(&media).expect("blank tape");
}

fn press(runtime: &mut AquariusRuntime, action: MediaTransportAction) {
    let command = MediaTransportCommand::new(TAPE_SLOT, action);
    runtime
        .command(&ControlCommand::MediaTransport(command))
        .expect("the recorder has this key");
}

fn query(session: &Session, path: &str) -> Value {
    AquariusSessionQueryProvider
        .query(session.machine(), path)
        .expect("query")
        .expect("known path")
        .value
}

fn progress(session: &Session) -> f64 {
    query(session, "tape.progress").as_f64().expect("a number")
}

fn array_tape() -> Vec<u8> {
    write_caq(&[Recording::Array(vec![0x55; 200])]).expect("image")
}

fn last_read(session: &Session) -> u8 {
    session.machine().machine().expect("machine").peek(0x3800)
}

#[test]
fn both_boards_play_a_tape_only_while_play_is_down() {
    for model in Model::ALL {
        let mut runtime = AquariusRuntime::blank(model);
        // The tape can go in before the firmware.
        insert(&mut runtime, TAPE_SLOT, &array_tape()).expect("tape");
        let mut bios = READ_PORT.to_vec();
        bios.resize(8192, 0);
        runtime.set_bios(bios).expect("BIOS");
        let mut session = session(runtime);
        session.run_frames(5).expect("run");
        assert_eq!(progress(&session), 0.0, "{model:?} before PLAY");
        assert_eq!(last_read(&session), 0xFF);

        press(session.machine_mut(), MediaTransportAction::Start);
        let mut levels = [false; 2];
        for _ in 0..40 {
            session.run_frames(1).expect("run");
            let read = last_read(&session);
            assert_eq!(read | 1, 0xFF, "only bit 0 moves");
            levels[usize::from(read & 1)] = true;
        }
        assert_eq!(levels, [true; 2], "{model:?} reads both levels");
        press(session.machine_mut(), MediaTransportAction::Stop);
        let stopped = progress(&session);
        assert!(stopped > 0.1 && stopped < 1.0, "{model:?}: {stopped}");
        session.run_frames(5).expect("run");
        assert_eq!(progress(&session), stopped, "{model:?} after STOP");
        assert_eq!(last_read(&session), 0xFF);

        press(session.machine_mut(), MediaTransportAction::Start);
        session.run_frames(300).expect("run");
        assert_eq!(query(&session, "tape.playing"), false, "the tape ended");
        assert_eq!(progress(&session), 1.0);
        assert_eq!(last_read(&session), 0xFF);
        press(session.machine_mut(), MediaTransportAction::Start);
        session.run_frames(1).expect("run");
        assert!(progress(&session) < 0.1, "PLAY at the end starts again");
    }
}

#[test]
fn an_empty_or_silent_recorder_leaves_the_port_as_it_was() {
    let mut machines = [(); 3].map(|()| with_program(Model::Aquarius, &READ_PORT));
    insert(&mut machines[1], TAPE_SLOT, &array_tape()).expect("tape");
    insert_blank(&mut machines[2]);
    for runtime in machines {
        let mut session = session(runtime);
        for _ in 0..10 {
            session.run_frames(1).expect("run");
            assert_eq!(last_read(&session), 0xFF);
        }
    }
}

#[test]
fn the_slot_refuses_what_is_not_a_tape() {
    let mut runtime = with_program(Model::Aquarius, &READ_PORT);
    assert!(matches!(
        insert(&mut runtime, TAPE_SLOT, b"not a tape"),
        Err(MachineError::InvalidMedia { .. })
    ));
    assert!(matches!(
        insert(&mut runtime, "tape-2", &array_tape()),
        Err(MachineError::UnknownMediaSlot { .. })
    ));
    let session = session(runtime);
    assert_eq!(query(&session, "tape.loaded"), false);
}

#[test]
fn a_reset_rewinds_the_tape_and_an_eject_removes_it() {
    let mut runtime = with_program(Model::Aquarius, &READ_PORT);
    insert(&mut runtime, TAPE_SLOT, &array_tape()).expect("tape");
    press(&mut runtime, MediaTransportAction::Start);
    let mut session = session(runtime);
    session.run_frames(20).expect("run");
    assert!(progress(&session) > 0.0);
    session.machine_mut().reset(ResetKind::Hard);
    session.run_frames(20).expect("run");
    assert_eq!(query(&session, "tape.loaded"), true);
    assert_eq!(progress(&session), 0.0);
    session.machine_mut().eject_media(TAPE_SLOT).expect("eject");
    assert_eq!(query(&session, "tape.loaded"), false);
}

#[test]
fn a_snapshot_keeps_the_tape_where_it_was() {
    let mut session = session(with_program(Model::Aquarius, &READ_PORT));
    session.run_frames(7).expect("run");
    let without = session.machine().snapshot().expect("snapshot");

    insert(session.machine_mut(), TAPE_SLOT, &array_tape()).expect("tape");
    press(session.machine_mut(), MediaTransportAction::Start);
    let started = session.machine().snapshot().expect("snapshot");
    assert!(
        started.starts_with(&without),
        "the tape only adds to the end"
    );
    session.run_frames(30).expect("run");
    let saved = session.machine().snapshot().expect("snapshot");

    let mut restored = AquariusRuntime::blank(Model::Aquarius);
    restored.restore(&saved).expect("restore");
    assert_eq!(restored.snapshot().expect("snapshot"), saved);
    let mut restored = self::session(restored);
    for _ in 0..20 {
        session.run_frames(1).expect("run");
        restored.run_frames(1).expect("run");
        assert_eq!(
            restored.machine().snapshot().expect("snapshot"),
            session.machine().snapshot().expect("snapshot")
        );
    }

    // One with no tape empties the recorder.
    restored.machine_mut().restore(&without).expect("restore");
    assert_eq!(query(&restored, "tape.loaded"), false);
    assert!(
        restored
            .machine_mut()
            .restore(&saved[..saved.len() - 1])
            .is_err()
    );
}

#[test]
fn sounds_are_not_a_recording() {
    // INC A : OUT ($FC),A : DJNZ $ : JR back. A steady tone of long cycles.
    let mut runtime = with_program(Model::Aquarius, &[0x3C, 0xD3, 0xFC, 0x10, 0xFE, 0x18, 0xF9]);
    insert_blank(&mut runtime);
    let mut session = session(runtime);
    session.run_frames(60).expect("run");
    assert_eq!(query(&session, "tape.recording"), true);
    assert!(session.machine().export_media(TAPE_SLOT, "caq").is_err());
    press(session.machine_mut(), MediaTransportAction::Stop);
    assert_eq!(query(&session, "tape.recording"), false);
}

// The rest use the real ROM.

fn rom(name: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME"))
        .join(".emu198x/roms/mattel-aquarius")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn screen(session: &Session) -> String {
    let machine = session.machine().machine().expect("machine");
    (0x3000..0x33E8)
        .map(|address| char::from(machine.peek(address) & 0x7F))
        .collect()
}

fn wait_for(session: &mut Session, text: &str, frames: u32) {
    for _ in 0..frames {
        if screen(session).contains(text) {
            return;
        }
        session.run_frames(1).expect("run");
    }
    panic!("no {text:?} after {frames} frames: {:?}", screen(session));
}

/// Types text, holding each key for long enough to be seen.
fn type_text(session: &mut Session, text: &str) {
    for ch in text.chars() {
        let (shift, key) = match ch {
            '"' => (true, "2".to_owned()),
            '(' => (true, "8".to_owned()),
            ')' => (true, "9".to_owned()),
            '*' => (true, ":".to_owned()),
            '+' => (true, "=".to_owned()),
            '?' => (true, "0".to_owned()),
            '$' => (true, "4".to_owned()),
            ' ' => (false, "space".to_owned()),
            '\n' => (false, "return".to_owned()),
            letter if letter.is_ascii_uppercase() => {
                (true, letter.to_ascii_lowercase().to_string())
            }
            other => (false, other.to_string()),
        };
        let keys = if shift {
            vec!["shift".to_owned(), key]
        } else {
            vec![key]
        };
        for pressed in [true, false] {
            for name in &keys {
                session.queue_input(InputEvent::Key {
                    name: name.clone().into(),
                    pressed,
                });
            }
            session.run_frames(5).expect("types");
        }
    }
}

/// At BASIC's first prompt.
fn basic(model: Model) -> Session {
    let mut runtime = AquariusRuntime::new(model, rom("aquarius.rom")).expect("runtime");
    runtime
        .set_char_rom(rom("aquarius-char.rom"))
        .expect("characters");
    runtime.set_expansion_kb(16);
    let mut session = session(runtime);
    wait_for(&mut session, "RETURN key to start", 600);
    session.run_frames(30).expect("run");
    type_text(&mut session, "\n");
    wait_for(&mut session, "Ok", 300);
    session
}

/// Clears the screen, so an old `Ok` isn't taken for a new one.
fn clear(session: &mut Session) {
    let machine = session.machine_mut().machine_mut().expect("machine");
    for address in 0x3028..0x33E8 {
        machine.poke(address, b' ');
    }
}

/// Answers the ROM's prompt to start the recorder.
fn answer_prompt(session: &mut Session) {
    wait_for(session, "RETURN key to start", 600);
    session.run_frames(10).expect("run");
    type_text(session, "\n");
}

/// Types a tape command, answers its prompt, and waits for it to finish.
fn tape_command(session: &mut Session, command: &str, play: bool) {
    clear(session);
    type_text(session, command);
    type_text(session, "\n");
    answer_prompt(session);
    if play {
        press(session.machine_mut(), MediaTransportAction::Start);
    }
    clear(session);
    wait_for(session, "Ok", 60_000);
    session.run_frames(10).expect("run");
    if play {
        press(session.machine_mut(), MediaTransportAction::Stop);
    }
}

const PROGRAM: [&str; 3] = [
    "10 DIM A(9):FOR I=0 TO 9:A(I)=I*I:NEXT",
    "20 T=0:FOR I=0 TO 9:T=T+A(I):NEXT",
    "30 PRINT \"SUM\"T",
];

#[test]
#[ignore = "FIXTURE: needs the Aquarius ROMs in ~/.emu198x/roms/mattel-aquarius"]
fn the_rom_loads_and_runs_a_program_it_saved() {
    for model in Model::ALL {
        let mut saver = basic(model);
        for line in PROGRAM {
            type_text(&mut saver, line);
            type_text(&mut saver, "\n");
        }
        insert_blank(saver.machine_mut());
        tape_command(&mut saver, "CSAVE\"SQUARE\"", false);
        let image = saver
            .machine()
            .export_media(TAPE_SLOT, "caq")
            .expect("a recording");
        let recordings = read_caq(&image).expect("reads");
        let [Recording::Program { name, data }] = &recordings[..] else {
            panic!("{recordings:?}");
        };
        assert_eq!(name, b"SQUARE");
        assert!(data.windows(3).any(|bytes| bytes == b"SUM"));
        assert_eq!(write_caq(&recordings).as_deref(), Ok(&image[..]));

        // A new machine has nothing but the tape.
        let mut loader = basic(model);
        insert(loader.machine_mut(), TAPE_SLOT, &image).expect("tape");
        tape_command(&mut loader, "CLOAD\"SQUARE\"", true);
        assert!(!screen(&loader).contains("Bad"));
        clear(&mut loader);
        type_text(&mut loader, "RUN\n");
        wait_for(&mut loader, "SUM 285", 300);

        // And its copy matches the tape, put back in from the start.
        insert(loader.machine_mut(), TAPE_SLOT, &image).expect("tape");
        tape_command(&mut loader, "CLOAD?\"SQUARE\"", true);
        assert!(!screen(&loader).contains("Bad"));
    }
}

#[test]
#[ignore = "FIXTURE: needs the Aquarius ROMs in ~/.emu198x/roms/mattel-aquarius"]
fn the_rom_skips_a_program_to_reach_the_one_it_wants() {
    let program = |name: &[u8], digit: u8| Recording::Program {
        name: name.to_vec(),
        // 10 PRINT n
        data: [&[0x09, 0x39, 10, 0, 0x95, b' ', digit], &[0; 3][..]].concat(),
    };
    let image = write_caq(&[program(b"ONE", b'1'), program(b"TWO", b'2')]).expect("image");
    let mut session = basic(Model::Aquarius);
    insert(session.machine_mut(), TAPE_SLOT, &image).expect("tape");
    clear(&mut session);
    type_text(&mut session, "CLOAD\"TWO\"\n");
    answer_prompt(&mut session);
    press(session.machine_mut(), MediaTransportAction::Start);
    clear(&mut session);
    wait_for(&mut session, "Skip: ONE", 600);
    answer_prompt(&mut session);
    wait_for(&mut session, "Found: TWO", 600);
    wait_for(&mut session, "Ok", 600);
    clear(&mut session);
    type_text(&mut session, "RUN\n");
    wait_for(&mut session, " 2 ", 300);
}

#[test]
#[ignore = "FIXTURE: needs the Aquarius ROMs in ~/.emu198x/roms/mattel-aquarius"]
fn the_rom_loads_an_array_it_saved() {
    let mut session = basic(Model::Aquarius);
    for line in PROGRAM {
        type_text(&mut session, line);
        type_text(&mut session, "\n");
    }
    clear(&mut session);
    type_text(&mut session, "RUN\n");
    wait_for(&mut session, "SUM 285", 300);
    insert_blank(session.machine_mut());
    tape_command(&mut session, "CSAVE*A", false);
    let image = session
        .machine()
        .export_media(TAPE_SLOT, "caq")
        .expect("a recording");
    // Ten numbers of four bytes.
    assert_eq!(image.len(), 13 + 6 + 40 + 15);
    assert!(matches!(
        &read_caq(&image).expect("reads")[..],
        [Recording::Array(data)] if data.len() == 40
    ));

    let mut session = basic(Model::Aquarius);
    insert(session.machine_mut(), TAPE_SLOT, &image).expect("tape");
    type_text(&mut session, "DIM B(9)\n");
    tape_command(&mut session, "CLOAD*B", true);
    clear(&mut session);
    type_text(&mut session, "PRINT B(3)+B(9)\n");
    wait_for(&mut session, " 90 ", 300);
}
