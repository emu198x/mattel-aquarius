# mattel-aquarius

The Mattel Aquarius, a Z80 home computer with a character-only display, as
Rust crates you can use on their own: the shared wiring, a fixed NTSC board,
a fixed PAL board, and a headless runtime.

| Crate | Registry |
|---|---|
| [`emu198x-common-mattel-aquarius`](https://github.com/emu198x/mattel-aquarius/tree/main/crates/emu198x-common-mattel-aquarius) | [crates.io](https://crates.io/crates/emu198x-common-mattel-aquarius) |
| [`emu198x-machine-mattel-aquarius`](https://github.com/emu198x/mattel-aquarius/tree/main/crates/emu198x-machine-mattel-aquarius) | [crates.io](https://crates.io/crates/emu198x-machine-mattel-aquarius) |
| [`emu198x-machine-mattel-aquarius-pal`](https://github.com/emu198x/mattel-aquarius/tree/main/crates/emu198x-machine-mattel-aquarius-pal) | [crates.io](https://crates.io/crates/emu198x-machine-mattel-aquarius-pal) |
| [`emu198x-runtime-mattel-aquarius`](https://github.com/emu198x/mattel-aquarius/tree/main/crates/emu198x-runtime-mattel-aquarius) | [crates.io](https://crates.io/crates/emu198x-runtime-mattel-aquarius) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Emu198x Aquarius binary and the browser fleet
use these crates.

## What it models

This is a whole machine, not a chip. The crates split it like this:

- **`emu198x-common-mattel-aquarius`** holds the wiring both boards share: a
  Z80A at 3.579545 MHz, the memory map, the character display, the keyboard,
  the 1-bit speaker, the cassette recorder, the software-lock latch on port
  `$FF`, and the Mini Expander's AY-3-8910, which carries the hand controllers.
- **`emu198x-machine-mattel-aquarius`** and
  **`emu198x-machine-mattel-aquarius-pal`** each fix one board over that
  wiring: the NTSC board and the PAL board.
- **`emu198x-runtime-mattel-aquarius`** wraps either board for a host. It
  holds the machine profiles, keyboard and controller input, `.caq` tapes,
  audio, and snapshots.

The machine has an 8 KB BASIC ROM, a separate 2 KB character ROM, 1 KB of
character RAM, 1 KB of colour RAM and 2 KB of spare RAM. Expansion RAM goes up
to 32 KiB, and a cartridge of up to 16 KB sits at the top of the address
space. The display is 352 by 232 pixels: 40 by 25 cells of 8 by 8, with a
two-cell border.

The crates ship no firmware. The BASIC ROM and the character ROM come from the
caller.

The runtime recognises the ROMs in MAME's `aquarius` set by checksum, so it
finds them in the ROM directory as zips or loose files under any name.

The NTSC board is the US Mattel machine and the PAL board is the European
Radofin one. They differ in frame timing and video region, and the source goes
no further than that. It does not distinguish later revisions of either board,
and I have not checked whether any revision behaves differently.

## Cassettes

The runtime takes `.caq` images in the `tape-1` slot. The ROM loads and saves
them itself, through port `$FC` and at a real recorder's speed. Nothing is
skipped, so a 26 KB game takes about eight minutes.

The Aquarius cannot start or stop the recorder, so a tape goes in stopped and
moves only after a `Start` command. Type `CLOAD`, press RETURN at the prompt,
then start the tape. If you start it first, the recording runs past unread.
`Stop` holds the tape where it is, and `Start` at the end plays it again from
the beginning. A reset rewinds it.

For `CSAVE`, put in a writable tape with nothing on it. RECORD is then already
pressed. `export_media("tape-1", "caq")` returns everything saved since.

A file can hold several recordings. They play five seconds apart, which is a
length I chose so that there is time to press STOP.

## Using it

```rust
use emu198x_machine_mattel_aquarius::Aquarius;

let bios = vec![0u8; 8 * 1024];
let mut aquarius = Aquarius::new(bios, 16);
let (_tstates, _frame_done) = aquarius.run_native_frame();
let _pixels = aquarius.framebuffer();
```

The [API documentation](https://docs.rs/emu198x-machine-mattel-aquarius) is on
docs.rs. The other crates are on docs.rs too:
[common](https://docs.rs/emu198x-common-mattel-aquarius),
[PAL](https://docs.rs/emu198x-machine-mattel-aquarius-pal) and
[runtime](https://docs.rs/emu198x-runtime-mattel-aquarius).

## How it is checked

Each row is a group of tests in the `tests/` folders of the
[common](https://github.com/emu198x/mattel-aquarius/tree/main/crates/emu198x-common-mattel-aquarius/tests)
and
[runtime](https://github.com/emu198x/mattel-aquarius/tree/main/crates/emu198x-runtime-mattel-aquarius/tests)
crates. The two board crates have unit tests of their own.

The real BASIC ROM cannot be copied to a public runner, so most tests here use
firmware this project wrote. The tests that need the real ROM are marked
`#[ignore]` and run only when it is present locally.

| Area | Checked against |
|---|---|
| The machine starts and runs code from the ROM socket, and a frame reaches the framebuffer | Firmware written for this project. The test says it does not prove the real firmware boots |
| Real BASIC boot, boot beep, cartridge auto-start and software-lock descrambling | The real ROMs, locally and ignored by default. The tests compare nothing with a hardware recording. The cartridge test follows MAME's `aquarius.cpp` for the interrupt wiring, and the beep test quotes period Aquarius documentation on the shared sound and cassette pin |
| Z80 speed | A `NOP` costing four T-states. The test names no source for the figure |
| 1-bit speaker audio | Synthetic ROM that toggles the speaker latch; no outside source named |
| Memory map and 32 KiB expansion | Snapshot round trip. The repository's plan for it cites the Aquarius memory map and a [32 KiB add-on wiring page](https://www.vdsteenoven.com/aquarius/16kplus.html) |
| A write part-way down the picture | Synthetic ROMs, with whole cells left between the beam and the write. No outside source: the exact timing is an assumption |
| Board state and output, and PAL and NTSC continuation | Fixtures captured from this project's own earlier engine, before the crates were extracted. They catch regressions, not errors against hardware |
| Cassette signal | The BASIC ROM's own routines, whose timing the tests copy. With the real ROM, run locally and ignored by default, a program it saved loads and runs again on both boards, and an array on the NTSC one. MAME 0.289's `.caq` reader starts each bit high, as this does. No recording of a real cassette |
| Snapshots, held controller input, runtime profiles | The crates' own formats and behaviour; no outside source named |

Where tests follow MAME, MAME is an implementation, not a measurement of
hardware. No test here compares the crates with a recording from a real
Aquarius.

I have also loaded four homebrew games from 2023 by hand, and each
reached its title or first screen:
*Infernal City*, *La Ville infernale*, *Bombyx* and *S&Bert*. The first two are a
BASIC loader and an array of machine code.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Amattel-aquarius),
where this machine's issues carry the `chip:mattel-aquarius` label. This list
was last checked against it on 31 December 2026.

- **The PAL frame may be a line too long.** It has 313 lines, where MAME has
  312, and which is right is unsettled.
  ([emu198x#2666](https://github.com/emu198x/emu198x/issues/2666))

## Uncertainties

These are places where I don't know that the crates are right.

- **The palette.** The 16-colour table is written by hand and is not
  calibrated against real hardware. The source calls the encoder a TEA1002,
  but the issue says that is not confirmed: the board, video path and encoder
  revision are still to be identified from primary evidence. It also notes the
  need to tell the signal's colours from the look of the phosphor.
  ([emu198x#312](https://github.com/emu198x/emu198x/issues/312))

- **When the video hardware reads each cell.** Each cell is drawn as the beam
  reaches it, so a write to character or colour RAM shows from that point down
  the picture. I have found no published source for the exact moment inside a
  cell when the hardware reads its bytes, or for where the picture sits in the
  frame. The crate reads a cell in the first T-state the beam spends there, and
  starts the frame at the top left of the picture. Both are assumptions.
  ([emu198x#3121](https://github.com/emu198x/emu198x/issues/3121))

- **Port `$FC` with no signal.** Bit 0 reads 1 when no tape is playing, and the
  other bits always read 1. I have found no source for either.

## Not modelled

- **Vertical sync.** Port `$FD` always reads `$FF`, so a program cannot wait
  for the start of a frame.
  ([emu198x#3121](https://github.com/emu198x/emu198x/issues/3121))
- **The printer port.** Port `$FE` is a stub.
- **The expansion port.** IRQ and NMI come only from the expansion port on the
  base machine, and nothing on it is modelled, so nothing raises an interrupt.
- **Sound from the Mini Expander's AY-3-8910.** The controllers use only its
  I/O ports, and the tone generators are not consumed.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use these crates on their own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which crate is at fault before filing.

The most useful reports name the Aquarius model and board region, include the
program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a photograph.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

Each crate is versioned on its own and bumps only when it changes; see the
changelog in each crate's folder, such as the
[common crate's](https://github.com/emu198x/mattel-aquarius/blob/main/crates/emu198x-common-mattel-aquarius/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crates that changed and publishes them.

Licensed GPL-2.0-or-later.
