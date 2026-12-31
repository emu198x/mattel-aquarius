use emu198x_common_mattel_aquarius::{AquariusRegion, AquariusState as Aquarius};
use emu198x_runtime_mattel_aquarius::{AquariusRuntime, Model};
use emu198x_shell::{HostIo, MachineCore, NullAudioSink, NullFrameSink, NullTraceSink};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u16,
    time: u64,
    model_id: String,
    machine: Option<Aquarius>,
    controller_cache: [[bool; 5]; 2],
}
// The retained v4 fixture ends with the machine. Append the v5 host
// controller cache to exercise the v5 reader with that hardware state.
fn fixture_hardware_in_v5(original: &[u8]) -> Vec<u8> {
    let mut legacy = original.to_vec();
    assert_eq!(legacy[0], 4);
    legacy[0] = 5;
    legacy.extend([0; 10]);
    legacy
}

fn original_metadata_of_current(bytes: &[u8]) -> Vec<u8> {
    let mut original = bytes.to_vec();
    assert_eq!(original[0], 6);
    original[0] = 4;
    let legacy_len = original.len() - 11;
    assert_eq!(
        original[legacy_len..],
        [0; 11],
        "the power-on mapper and logical host buttons are clear"
    );
    original.truncate(legacy_len);
    original
}

/// `saved` with the picture the original engine painted at the end of the
/// frame. The firmware is still filling colour RAM when this first frame ends.
/// A picture drawn as the beam moves keeps the power-on colour wherever the
/// beam passed first. Check that is the only difference, then take it out.
fn with_the_original_picture(
    runtime: &AquariusRuntime,
    mut saved: Vec<u8>,
    original: &[u8],
) -> Vec<u8> {
    const POWER_ON: u32 = 0xFF80_80FF;
    const FILLED: u32 = 0xFF00_00FF;
    let drawn = runtime.machine().expect("machine").framebuffer();
    let encoded = postcard::to_allocvec(drawn).expect("picture");
    let at = saved
        .windows(encoded.len())
        .position(|bytes| bytes == encoded)
        .expect("the snapshot holds the picture");
    let picture = at..at + encoded.len();
    let painted: Vec<u32> = postcard::from_bytes(&original[picture.clone()]).expect("painted");
    assert_eq!(drawn.len(), painted.len());
    for (&drawn, &painted) in drawn.iter().zip(&painted) {
        assert!(drawn == painted || (drawn, painted) == (POWER_ON, FILLED));
    }
    saved[picture.clone()].copy_from_slice(&original[picture]);
    saved
}

#[test]
fn foreign_hardware_under_matching_header_is_rejected_atomically() {
    for (model, foreign) in [
        (Model::Aquarius, AquariusRegion::Pal),
        (Model::AquariusPal, AquariusRegion::Ntsc),
    ] {
        let mut runtime = AquariusRuntime::new(model, vec![0; 8192]).expect("runtime");
        let before = runtime.snapshot().expect("before");
        let bytes = postcard::to_allocvec(&Envelope {
            version: 6,
            time: 123,
            model_id: model.model_id().to_owned(),
            machine: Some(Aquarius::new(vec![0; 8192], 0, foreign)),
            controller_cache: [[false; 5]; 2],
        })
        .expect("foreign state");
        let expected_region = match model {
            Model::Aquarius => AquariusRegion::Ntsc,
            Model::AquariusPal => AquariusRegion::Pal,
        };
        let control = postcard::to_allocvec(&Envelope {
            version: 6,
            time: 123,
            model_id: model.model_id().to_owned(),
            machine: Some(Aquarius::new(vec![0; 8192], 0, expected_region)),
            controller_cache: [[false; 5]; 2],
        })
        .expect("matching hardware control");
        AquariusRuntime::blank(model)
            .restore(&control)
            .expect("the current test envelope is accepted for its matching board");
        assert!(
            runtime.restore(&bytes).is_err(),
            "foreign hardware must not run under a matching header"
        );
        assert_eq!(runtime.snapshot().expect("after"), before);
    }
}
#[test]
fn original_ntsc_hardware_bytes_are_unchanged_in_the_v6_envelope() {
    let rom = include_bytes!("../../../test-data/synthetic-firmware/mattel-aquarius.rom").to_vec();
    let mut runtime = AquariusRuntime::new(Model::Aquarius, rom).expect("runtime");
    runtime.set_char_rom(vec![0xff; 2048]).expect("characters");
    runtime.set_expansion_kb(16);
    runtime.insert_cartridge(vec![0xa5; 8192]);
    let m = runtime.machine_mut().expect("machine");
    m.set_key(0, 2, true);
    m.set_joystick(1, true, false, false, false, true);
    m.poke(0x4000, 0x5a);
    runtime
        .run_frame(&mut HostIo {
            input_events: &[],
            frame_sink: &mut NullFrameSink,
            audio_sink: &mut NullAudioSink,
            trace_sink: &mut NullTraceSink,
        })
        .expect("frame");
    let saved = runtime.snapshot().expect("snapshot");
    let original =
        include_bytes!("../../../test-data/mattel-aquarius/board-split-v4/ntsc-runtime.state");
    assert_eq!(
        with_the_original_picture(&runtime, original_metadata_of_current(&saved), original),
        original
    );
    let mut restored = AquariusRuntime::blank(Model::Aquarius);
    restored.restore(&saved).expect("current v6 snapshot");
    assert_eq!(restored.snapshot().expect("roundtrip"), saved);
}

#[test]
fn restored_firmware_cartridge_and_expansion_survive_reset() {
    use emu198x_shell::ResetKind;
    let original =
        include_bytes!("../../../test-data/mattel-aquarius/board-split-v4/ntsc-runtime.state");
    let mut restored = AquariusRuntime::blank(Model::Aquarius);
    restored
        .restore(&fixture_hardware_in_v5(original))
        .expect("current envelope around retained hardware");
    assert_eq!(
        restored.expansion_kb(),
        16,
        "reports must describe the restored expansion"
    );
    assert!(
        restored.cartridge_loaded(),
        "reports must describe the restored cartridge"
    );
    restored.reset(ResetKind::Hard);
    let m = restored.machine().expect("restored BIOS survives reset");
    assert_eq!(m.character_rom(), vec![0xff; 2048]);
    assert_eq!(m.peek(0xe000), 0xa5);
    assert_eq!(m.expansion_kb(), 16);
}

#[test]
fn both_runtime_profiles_continue_original_partial_fields_exactly() {
    use emu198x_shell::AudioCapture;
    type Frames = Vec<(u64, u64, u64, Vec<u32>, Vec<u32>)>;
    for (name, model) in [("ntsc", Model::Aquarius), ("pal", Model::AquariusPal)] {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/mattel-aquarius/board-split-v4");
        let mut saved = std::fs::read(root.join(format!("{name}.state"))).expect("fixture");
        saved.push(0);
        let raw: Aquarius = postcard::from_bytes(&saved).expect("raw state");
        let time = raw.cpu_tstates();
        let bytes = postcard::to_allocvec(&Envelope {
            version: 6,
            time,
            model_id: model.model_id().to_owned(),
            machine: Some(raw),
            controller_cache: [[false; 5]; 2],
        })
        .expect("v6 test envelope");
        let expected = std::fs::read(root.join(format!("{name}.output"))).expect("output");
        let (frames, mut final_state): (Frames, Vec<u8>) =
            postcard::from_bytes(&expected).expect("expected output");
        final_state.push(0);
        let mut runtime = AquariusRuntime::blank(model);
        runtime.restore(&bytes).expect("checked restore");
        assert_eq!(runtime.snapshot().expect("unchanged envelope"), bytes);
        assert_eq!(
            runtime.profile().machine_id.as_str(),
            runtime.machine().expect("board").board_id()
        );
        for (ticks, time, count, pixels, audio_bits) in frames {
            let before = runtime.time().get();
            let mut audio = AudioCapture::default();
            runtime
                .run_frame(&mut HostIo {
                    input_events: &[],
                    frame_sink: &mut NullFrameSink,
                    audio_sink: &mut audio,
                    trace_sink: &mut NullTraceSink,
                })
                .expect("native frame");
            assert_eq!(runtime.time().get() - before, ticks);
            assert_eq!(runtime.time().get(), time);
            let m = runtime.machine().expect("board");
            assert_eq!(m.frame_count(), count);
            assert!(m.framebuffer() == pixels, "{name}: complete native pixels");
            assert_eq!(
                audio
                    .audio()
                    .expect("audio")
                    .samples
                    .iter()
                    .map(|s| s.to_bits())
                    .collect::<Vec<_>>(),
                audio_bits
            );
        }
        assert_eq!(
            postcard::to_allocvec(runtime.machine().expect("board")).expect("state"),
            final_state
        );
    }
}

#[test]
fn a_32k_expansion_keeps_both_ram_halves_across_a_snapshot() {
    let bios = include_bytes!("../../../test-data/synthetic-firmware/mattel-aquarius.rom");
    for model in Model::ALL {
        let mut runtime = AquariusRuntime::new(model, bios.to_vec()).expect("runtime");
        runtime.set_expansion_kb(16);
        let machine = runtime.machine_mut().expect("16 KiB board");
        machine.poke(0x8000, 0x33);
        assert_eq!(machine.peek(0x8000), 0xff);

        runtime.set_expansion_kb(32);
        runtime.insert_cartridge(vec![0x6c; 16 * 1024]);
        let machine = runtime.machine_mut().expect("32 KiB board");
        let sentinels = [
            (0x4000, 0x42),
            (0x7fff, 0x77),
            (0x8000, 0x88),
            (0xbfff, 0xbb),
        ];
        for (address, value) in sentinels {
            machine.poke(address, value);
        }
        machine.poke(0xc000, 0xee);
        assert_eq!(machine.peek(0x8000), 0x88, "upper RAM on {model:?}");
        assert_eq!(runtime.expansion_kb(), 32);

        let saved = runtime.snapshot().expect("save");
        let mut restored = AquariusRuntime::blank(model);
        restored.restore(&saved).expect("restore");
        let machine = restored.machine().expect("restored machine");
        assert_eq!(restored.expansion_kb(), 32);
        for (address, value) in sentinels {
            assert_eq!(machine.peek(address), value, "RAM at {address:#06x}");
        }
        assert_eq!(machine.peek(0xc000), 0x6c);
        assert_eq!(restored.snapshot().expect("encode restored state"), saved);
    }
}
