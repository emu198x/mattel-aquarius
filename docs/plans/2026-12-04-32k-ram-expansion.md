# Decode the Aquarius 32 KiB RAM expansion

Emu198x #2542 reports that a 32 KiB expansion only reaches `$7FFF`.
The controller clamps the requested RAM size to 16 KiB in the runtime and
in the board constructor. The decoder then sends `$8000–$BFFF` to the
cartridge/open-bus path. The Aquarius reference lists the 32 KiB module,
with its upper address below the start of cartridge space at `$C000`.

1. In the runtime's `tests/board_identity.rs`, fail a snapshot round trip
   that exercises both halves of expansion RAM on NTSC and PAL. Check that
   the first cartridge byte at `$C000` is still ROM and that a 16 KiB
   expansion still leaves the upper window unmapped.
2. Extend the existing backing vector and address decode in the common
   board and lift the runtime cap. Keep the v5 save envelope and the
   length-prefixed RAM field.
3. Run formatting, workspace Clippy and workspace tests. Recheck the
   existing 16 KiB snapshot against its retained fixture.

The new test initially read `$FF` at `$8000` after writing `$88`. With
the decoder fixed, both boards preserve all four test addresses across
a save and restore, and cartridge ROM still starts at `$C000`.
The workspace passed 58 tests, with five existing ignored tests.
Workspace formatting and Clippy passed.

[198x Aquarius memory reference](https://github.com/stevehill1981/198x/blob/main/reference/by-system/mattel-aquarius/mattel-aquarius-reference.md#1-memory-map)
[32 KiB add-on wiring](https://www.vdsteenoven.com/aquarius/16kplus.html)
