//! Snapshot/restore round-trip coverage for the Mattel Aquarius runtime.
//!
//! Part of the best-in-class W1 floor: a generic run -> snapshot -> restore ->
//! run-forward-in-lockstep guard, giving CI a fleet-wide "snapshot regression
//! anywhere" tripwire. It leans only on the ROM-free `blank()` constructor and
//! the shared `MachineCore` surface, so it needs no firmware and runs on every
//! push.

use emu198x_runtime_mattel_aquarius::{AquariusRuntime, Model};
use emu198x_shell::{
    HostIo, MachineCore, MachineTime, NullAudioSink, NullFrameSink, NullTraceSink,
};

const MODEL: Model = Model::Aquarius;
const WARMUP: u64 = 50_000;
const LOCKSTEP: u64 = 100_000;

fn run_to(runtime: &mut AquariusRuntime, target: u64) {
    runtime
        .run_until(
            MachineTime::new(target),
            &mut HostIo {
                input_events: &[],
                frame_sink: &mut NullFrameSink,
                audio_sink: &mut NullAudioSink,
                trace_sink: &mut NullTraceSink,
            },
        )
        .expect("a blank runtime should run without a host-sink error");
}

#[test]
fn snapshot_round_trip_preserves_live_state() {
    let mut runtime = AquariusRuntime::blank(MODEL);
    run_to(&mut runtime, WARMUP);

    let snap = runtime.snapshot().expect("blank runtime should snapshot");

    let mut restored = AquariusRuntime::blank(MODEL);
    restored.restore(&snap).expect("snapshot should restore");

    assert_eq!(
        restored.time(),
        runtime.time(),
        "restore must preserve time"
    );
    assert_eq!(
        restored
            .snapshot()
            .expect("restored runtime should re-snapshot"),
        snap,
        "restore then re-snapshot must reproduce the bytes exactly",
    );

    // The strong check: run the original and the restored machine forward the
    // same amount. If restore captured the full *live* state (not just a
    // re-serialisable subset), the two stay bit-identical.
    run_to(&mut runtime, LOCKSTEP);
    run_to(&mut restored, LOCKSTEP);
    assert_eq!(
        restored
            .snapshot()
            .expect("restored runtime should re-snapshot"),
        runtime.snapshot().expect("runtime should re-snapshot"),
        "a restored machine must evolve identically to the original",
    );
}

#[test]
fn v6_restores_a_swapped_mapper_and_power_reset_clears_it() {
    use emu198x_shell::ResetKind;
    for model in Model::ALL {
        let mut bios = vec![0; 8192];
        bios[..3].copy_from_slice(&[0xc3, 0x00, 0x40]); // JP $4000
        let mut runtime = AquariusRuntime::new(model, bios).expect("firmware");
        runtime.set_expansion_kb(32);
        runtime.insert_cartridge(vec![0x56; 16 * 1024]);
        let machine = runtime.machine_mut().expect("machine");
        machine.poke(0x3456, 0x34);
        // LD A,1; OUT ($FD),A; HALT. Code runs from the unswapped middle banks.
        for (address, byte) in (0x4000..).zip([0x3e, 1, 0xd3, 0xfd, 0x76]) {
            machine.poke(address, byte);
        }
        run_to(&mut runtime, WARMUP);
        assert_eq!(runtime.machine().expect("live board").peek(0), 0x56);
        let bytes = runtime.snapshot().expect("v6 state");
        let mut restored = AquariusRuntime::blank(model);
        restored.restore(&bytes).expect("restore v6 state");
        let machine = restored.machine().expect("restored board");
        assert_eq!(machine.peek(0), 0x56);
        assert_eq!(machine.peek(0xc000), 0xc3);
        assert_eq!(machine.peek(0xf456), 0x34);
        assert!(restored.snapshot().expect("re-encode") == bytes);

        restored.reset(ResetKind::Hard);
        let machine = restored.machine().expect("power-on board");
        assert_eq!(machine.peek(0), 0xc3);
        assert_eq!(machine.peek(0xc000), 0x56);
    }
}
