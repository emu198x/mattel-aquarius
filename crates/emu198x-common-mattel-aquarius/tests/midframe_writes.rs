//! A write to display RAM changes only the cells the beam reaches after it.
//!
//! No source I have found says when the hardware reads a cell's bytes, so these
//! tests leave whole cells between the beam and the write.

use emu198x_common_mattel_aquarius::{AquariusRegion, AquariusState, FB_HEIGHT, FB_WIDTH};
use emu198x_z80_cadence::Z80Machine;

/// 458 dots at two a T-state.
const LINE: u64 = 229;
const RED: u32 = 0xFFFF_0000;
const YELLOW: u32 = 0xFFFF_FF00;

/// A machine whose every cell is solid foreground, running `code`.
fn solid(code: &[u8], region: AquariusRegion) -> AquariusState {
    let mut rom = vec![0; 8192];
    rom[..code.len()].copy_from_slice(code);
    let mut machine = AquariusState::new(rom, 0, region);
    machine.set_char_rom(vec![0xFF; 2048]);
    for cell in 0..1024 {
        machine.poke(0x3400 + cell, 0x10);
    }
    machine
}

fn dot(machine: &AquariusState, x: u32, y: u32) -> u32 {
    machine.framebuffer()[(y * FB_WIDTH + x) as usize]
}

#[test]
fn a_colour_write_part_way_down_shows_in_the_same_frame() {
    for region in [AquariusRegion::Ntsc, AquariusRegion::Pal] {
        // HALT. The first cell's colour is also the border's.
        let mut machine = solid(&[0x76], region);
        machine.run_native_frame();
        machine.advance_tstates(100 * LINE);
        machine.poke(0x3400, 0x90);
        machine.run_native_frame();

        assert_eq!(machine.frame_count(), 2);
        for y in 0..FB_HEIGHT {
            let expected = if y < 100 { RED } else { YELLOW };
            assert_eq!(dot(&machine, 0, y), expected, "{region:?} left, line {y}");
            let right = dot(&machine, FB_WIDTH - 1, y);
            assert_eq!(right, expected, "{region:?} right, line {y}");
        }
        machine.run_native_frame();
        assert_eq!(dot(&machine, 0, 0), YELLOW, "the next frame has it all");
    }
}

#[test]
fn a_character_write_changes_the_lines_of_its_cell_still_to_come() {
    // Character 1 is blank; every other one is solid.
    let mut font = vec![0xFF; 2048];
    font[8..16].fill(0);
    let mut machine = solid(&[0x76], AquariusRegion::Ntsc);
    machine.set_char_rom(font);
    machine.run_native_frame();
    // Four lines into row 3 of the screen, which is row 5 with the border.
    machine.advance_tstates((5 * 8 + 4) * LINE);
    machine.poke(0x3000 + 3 * 40, 1);
    machine.run_native_frame();

    assert_eq!(dot(&machine, 16, 43), RED);
    assert_eq!(dot(&machine, 16, 44), 0xFF00_0000);
    assert_eq!(dot(&machine, 24, 44), RED, "the next cell is untouched");
}

#[test]
fn a_program_splits_the_border_wherever_the_mapper_puts_colour_ram() {
    for (bank, colour) in [(0x00, 0x3400_u16), (0x01, 0xF400)] {
        // Set the bank, count down for about 116 lines, turn the border yellow.
        let [low, high] = colour.to_le_bytes();
        let code = [
            0x3E, bank, // LD A,bank
            0xD3, 0xFD, // OUT ($FD),A
            0x01, 0x00, 0x04, // LD BC,$0400
            0x0B, // loop: DEC BC
            0x78, // LD A,B
            0xB1, // OR C
            0x20, 0xFB, // JR NZ,loop
            0x3E, 0x90, // LD A,$90
            0x32, low, high, // LD ($xx00),A
            0x76, // HALT
        ];
        let mut machine = solid(&code, AquariusRegion::Ntsc);
        // With the banks swapped the program is read from the top 16 KB.
        machine.insert_cart({
            let mut cart = vec![0; 16 * 1024];
            cart[..code.len()].copy_from_slice(&code);
            cart
        });
        machine.run_native_frame();

        // 1,024 turns of 26 T-states: the write lands around line 116.
        assert_eq!(dot(&machine, 0, 110), RED, "bank {bank}");
        assert_eq!(dot(&machine, 0, 122), YELLOW, "bank {bank}");
    }
}
