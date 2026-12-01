# mattel-aquarius

The Mattel Aquarius family: its shared wiring, the NTSC and PAL boards, and the headless runtime.

| Crate | Registry |
|---|---|
| [`emu198x-common-mattel-aquarius`](crates/emu198x-common-mattel-aquarius) | [crates.io](https://crates.io/crates/emu198x-common-mattel-aquarius) |
| [`emu198x-machine-mattel-aquarius`](crates/emu198x-machine-mattel-aquarius) | [crates.io](https://crates.io/crates/emu198x-machine-mattel-aquarius) |
| [`emu198x-machine-mattel-aquarius-pal`](crates/emu198x-machine-mattel-aquarius-pal) | [crates.io](https://crates.io/crates/emu198x-machine-mattel-aquarius-pal) |
| [`emu198x-runtime-mattel-aquarius`](crates/emu198x-runtime-mattel-aquarius) | [crates.io](https://crates.io/crates/emu198x-runtime-mattel-aquarius) |

Part of [Emu198x](https://github.com/emu198x/emu198x), a family of
cycle-accurate retro-computing emulators. Used by the Emu198x Aquarius binary and the browser fleet.

Each crate is versioned on its own and bumps only when it changes. Releases go
through release-plz: merging its release pull request tags the crate and
publishes it.

Licensed GPL-2.0-or-later.
