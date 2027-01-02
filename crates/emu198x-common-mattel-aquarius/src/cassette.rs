//! The cassette recorder on port `$FC`.
//!
//! The signal is the one the machine's own ROM makes and reads (Mattel and
//! Microsoft, 1982, revision S2). Times are in CPU T-states.
//!
//! - **Writing, `$1B8A`.** A byte is a zero, its eight bits from the highest
//!   down, then two ones. A bit is four writes to bit 0 of the port: low, high,
//!   low, high. Each level lasts 1,051 T-states for a one and 2,075 for a zero.
//!   The technical data published for the machine agrees: two cycles of 0.6 ms
//!   for a mark and two of 1.2 ms for a space.
//! - **Reading, `$1B62`.** The ROM waits for the line to go low and then high,
//!   and times one whole cycle from there, counting 36 T-states at a time. Under
//!   73 counts is a one. Waiting for the next bit then skips a cycle.
//!
//! A tape plays upside down compared with the writes: each bit is high, low,
//! high, low. The ROM can only have been written for that. It joins a leader at
//! any moment, and may time either cycle of each bit from then on. Cycles that
//! run from one rise to the next must then not span two bits. Played the same way
//! up as it was written, a program with a six-letter name can't be found after
//! its header. MAME 0.289's `.caq` reader also starts each bit high.
//!
//! The machine can't start or stop the recorder. The *Guide to Home Computing*
//! (Mattel, 1982) has the user press PLAY and STOP, and says that "the cassette
//! recorder does not stop" when a program is skipped. So a tape moves only
//! between [`Cassette::play`] and [`Cassette::stop`], or until it ends.
//!
//! Nothing here runs with the machine. A playing tape's level is worked out from
//! the time of a read, and a recording from the times of the writes.

use serde::{Deserialize, Serialize};

use crate::CPU_CLOCK_HZ;

/// How long each level of a one lasts.
const ONE: u64 = 1_051;
/// How long each level of a zero lasts.
const ZERO: u64 = 2_075;
/// Levels in a bit: two cycles.
const LEVELS: u64 = 4;
/// The start bit, eight data bits and two stop bits.
const FRAME_BITS: u32 = 11;

/// Silence between two recordings on a tape: five seconds. A real tape has
/// whatever its owner left. This is long enough to press STOP.
const GAP: u64 = 5 * CPU_CLOCK_HZ;

/// A cycle shorter than this is a one: 73 of the ROM's counts.
const ONE_BELOW: u64 = 73 * 36;
/// A cycle longer than this isn't part of a recording.
const LONGEST_CYCLE: u64 = 6_000;
/// `$FF` bytes the ROM needs in a row to find a recording (`$1BCE`).
const LEADER: [u8; 6] = [0xff; 6];

/// The recorder, and the tape in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cassette {
    tape: Tape,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Tape {
    #[default]
    None,
    Recorded(Player),
    Blank(Recorder),
}

impl Cassette {
    /// Puts a tape in, rewound and stopped. Each recording is the bytes of one
    /// save, leaders included.
    pub fn insert(&mut self, recordings: Vec<Vec<u8>>) {
        self.tape = Tape::Recorded(Player::from(SavedPlayer {
            recordings,
            position: 0,
            since: None,
        }));
    }

    /// Puts a blank tape in, with RECORD pressed.
    pub fn insert_blank(&mut self) {
        self.tape = Tape::Blank(Recorder {
            recording: true,
            ..Recorder::default()
        });
    }

    /// Takes the tape out.
    pub fn eject(&mut self) {
        self.tape = Tape::None;
    }

    /// Whether there is a tape in the recorder, blank or not.
    #[must_use]
    pub const fn has_tape(&self) -> bool {
        !matches!(self.tape, Tape::None)
    }

    /// Presses PLAY at `now`, or RECORD and PLAY with a blank tape. A tape that
    /// has reached its end starts again.
    pub fn play(&mut self, now: u64) {
        match &mut self.tape {
            Tape::None => {}
            Tape::Recorded(player) => player.play(now),
            Tape::Blank(recorder) => recorder.recording = true,
        }
    }

    /// Presses STOP at `now`.
    pub fn stop(&mut self, now: u64) {
        match &mut self.tape {
            Tape::None => {}
            Tape::Recorded(player) => player.stop(now),
            Tape::Blank(recorder) => {
                recorder.recording = false;
                recorder.finish();
            }
        }
    }

    /// Carries the tape over to a machine whose clock starts again at zero. A
    /// recorded tape is rewound and stopped. A blank one keeps every save that
    /// was finished.
    pub fn restart(&mut self) {
        match &mut self.tape {
            Tape::None => {}
            Tape::Recorded(player) => {
                player.position = 0;
                player.since = None;
            }
            Tape::Blank(recorder) => recorder.finish(),
        }
    }

    /// Whether a tape is playing at `now`.
    #[must_use]
    pub fn is_playing(&self, now: u64) -> bool {
        matches!(&self.tape, Tape::Recorded(player) if player.is_playing(now))
    }

    /// Whether there is a blank tape with RECORD down.
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        matches!(&self.tape, Tape::Blank(recorder) if recorder.recording)
    }

    /// How far through the tape has played at `now`, from 0 to 1.
    #[must_use]
    pub fn progress(&self, now: u64) -> f64 {
        match &self.tape {
            Tape::Recorded(player) if player.end > 0 => {
                player.position_at(now) as f64 / player.end as f64
            }
            _ => 0.0,
        }
    }

    /// The bytes of each save on a blank tape, or `None` if the tape isn't
    /// blank. Anything else the machine did with the port is left out.
    #[must_use]
    pub fn saved(&self) -> Option<Vec<&[u8]>> {
        let Tape::Blank(recorder) = &self.tape else {
            return None;
        };
        let current = core::iter::once(&recorder.bytes);
        let saves = recorder.saves.iter().chain(current);
        Some(
            saves
                .map(Vec::as_slice)
                .filter(|bytes| bytes.starts_with(&LEADER))
                .collect(),
        )
    }

    /// Whether the machine is still writing a save at `now`.
    #[must_use]
    pub fn is_saving(&self, now: u64) -> bool {
        matches!(&self.tape, Tape::Blank(recorder)
            if recorder.bytes.starts_with(&LEADER)
                && now.saturating_sub(recorder.last_write) <= LONGEST_CYCLE)
    }

    /// The level on bit 0 at `now`. With no signal it is high, which is where
    /// the ROM leaves the line after a save. What a real machine reads from a
    /// silent tape isn't established.
    pub(crate) fn level(&self, now: u64) -> bool {
        match &self.tape {
            Tape::Recorded(player) => player.level(now),
            Tape::None | Tape::Blank(_) => true,
        }
    }

    /// Takes a write to the port at `now`.
    pub(crate) fn write(&mut self, now: u64, level: bool) {
        if let Tape::Blank(recorder) = &mut self.tape
            && recorder.recording
        {
            recorder.write(now, level);
        }
    }
}

/// A byte's eleven bits, the first to be sent highest.
const fn frame(byte: u8) -> u32 {
    (byte as u32) << 2 | 0b11
}

/// How long a byte lasts.
const fn frame_length(byte: u8) -> u64 {
    let ones = frame(byte).count_ones() as u64;
    LEVELS * (ones * ONE + (FRAME_BITS as u64 - ones) * ZERO)
}

/// What a saved state keeps of a [`Player`].
#[derive(Clone, Serialize, Deserialize)]
struct SavedPlayer {
    recordings: Vec<Vec<u8>>,
    position: u64,
    since: Option<u64>,
}

/// A recorded tape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedPlayer", into = "SavedPlayer")]
struct Player {
    recordings: Vec<Vec<u8>>,
    /// Every byte on the tape, and when it starts.
    bytes: Vec<(u64, u8)>,
    /// When the last byte ends.
    end: u64,
    /// Where the tape was when it last started or stopped.
    position: u64,
    /// The time it started, if it has not been stopped since.
    since: Option<u64>,
}

impl From<SavedPlayer> for Player {
    fn from(saved: SavedPlayer) -> Self {
        let mut bytes = Vec::new();
        let mut end = 0;
        for recording in &saved.recordings {
            if end > 0 {
                end += GAP;
            }
            for &byte in recording {
                bytes.push((end, byte));
                end += frame_length(byte);
            }
        }
        Self {
            recordings: saved.recordings,
            bytes,
            end,
            position: saved.position,
            since: saved.since,
        }
    }
}

impl From<Player> for SavedPlayer {
    fn from(player: Player) -> Self {
        Self {
            recordings: player.recordings,
            position: player.position,
            since: player.since,
        }
    }
}

impl Player {
    fn position_at(&self, now: u64) -> u64 {
        let moved = self.since.map_or(0, |since| now.saturating_sub(since));
        self.position.saturating_add(moved).min(self.end)
    }

    fn is_playing(&self, now: u64) -> bool {
        self.since.is_some() && self.position_at(now) < self.end
    }

    fn play(&mut self, now: u64) {
        if self.is_playing(now) {
            return;
        }
        self.stop(now);
        if self.position == self.end {
            self.position = 0;
        }
        self.since = Some(now);
    }

    fn stop(&mut self, now: u64) {
        self.position = self.position_at(now);
        self.since = None;
    }

    fn level(&self, now: u64) -> bool {
        if !self.is_playing(now) {
            return true;
        }
        let position = self.position_at(now);
        let next = self.bytes.partition_point(|&(start, _)| start <= position);
        let Some(&(start, byte)) = next.checked_sub(1).and_then(|at| self.bytes.get(at)) else {
            return true;
        };
        let mut left = position - start;
        for bit in (0..FRAME_BITS).rev() {
            let length = if frame(byte) >> bit & 1 == 0 {
                ZERO
            } else {
                ONE
            };
            if left < LEVELS * length {
                return left / length % 2 == 0;
            }
            left -= LEVELS * length;
        }
        true
    }
}

/// A blank tape, and what the machine has written to it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Recorder {
    recording: bool,
    saves: Vec<Vec<u8>>,
    /// The bytes written since the line was last quiet.
    bytes: Vec<u8>,
    level: bool,
    last_write: u64,
    /// When the line last went low.
    last_fall: Option<u64>,
    /// The first of a bit's two cycles.
    half_bit: Option<bool>,
    /// The bits of a byte so far, below a marker for the start bit.
    bits: Option<u16>,
}

impl Recorder {
    fn write(&mut self, now: u64, level: bool) {
        let quiet = now.saturating_sub(self.last_write) > LONGEST_CYCLE;
        if quiet {
            self.finish();
        }
        // After a quiet spell the line may be low already. The ROM's first write
        // is low, so it starts a cycle either way.
        if !level && (self.level || quiet || self.last_fall.is_none()) {
            if let Some(last) = self.last_fall {
                self.cycle(now - last < ONE_BELOW);
            }
            self.last_fall = Some(now);
        }
        self.level = level;
        self.last_write = now;
    }

    /// Takes one cycle. A bit is two of the same.
    fn cycle(&mut self, one: bool) {
        match self.half_bit.replace(one) {
            Some(first) if first == one => {
                self.half_bit = None;
                self.bit(one);
            }
            Some(_) if self.bits.is_some() => self.finish(),
            // Between bytes, a zero starts the next one in step.
            _ => {}
        }
    }

    fn bit(&mut self, one: bool) {
        self.bits = match self.bits {
            None => (!one).then_some(1),
            Some(bits) if bits < 0x100 => Some(bits << 1 | u16::from(one)),
            // The first stop bit. The second looks the same as an idle line.
            Some(bits) => {
                if one {
                    self.bytes.push(bits as u8);
                } else {
                    self.finish();
                }
                None
            }
        };
    }

    /// Ends the save in progress, and keeps it if it starts with a leader.
    fn finish(&mut self) {
        let bytes = core::mem::take(&mut self.bytes);
        if bytes.starts_with(&LEADER) {
            self.saves.push(bytes);
        }
        self.last_fall = None;
        self.half_bit = None;
        self.bits = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A leader, and some bytes after it.
    fn recording() -> Vec<u8> {
        let mut bytes = vec![0xff; 12];
        bytes.push(0);
        bytes.extend([0, 1, 0x55, 0x80, 0xaa, 0xfe, 0xff, 0xff, 7, 0xe0, 0, 0]);
        bytes
    }

    /// Waits while the line is at `level`, and returns how many times it looked.
    fn wait(tape: &Cassette, now: &mut u64, level: bool, step: u64) -> u64 {
        let mut count = 0;
        while tape.level(*now) == level {
            assert!(tape.is_playing(*now), "the tape ended");
            *now += step;
            count += 1;
        }
        count
    }

    /// The ROM's routine at `$1B62`: one bit, by its own counting.
    fn read_bit(tape: &Cassette, now: &mut u64) -> bool {
        wait(tape, now, true, 29);
        wait(tape, now, false, 29);
        1 + wait(tape, now, true, 36) + wait(tape, now, false, 36) < 0x49
    }

    /// The ROM's routine at `$1B4D`: one byte.
    fn read_byte(tape: &Cassette, now: &mut u64) -> u8 {
        while read_bit(tape, now) {}
        (0..8).fold(0, |byte, _| byte << 1 | u8::from(read_bit(tape, now)))
    }

    #[test]
    fn the_rom_can_join_a_leader_at_any_moment() {
        let recording = recording();
        let mut tape = Cassette::default();
        // The last byte is only there to end the one before it.
        tape.insert(vec![recording.clone(), vec![0xff]]);
        tape.play(1_000);
        // Up to the middle of the fifth byte, every way a wave can be met.
        for start in (1_000..1_000 + 4 * frame_length(0xff)).step_by(997) {
            let mut now = start;
            let mut leader = 0;
            loop {
                match read_byte(&tape, &mut now) {
                    0xff => leader += 1,
                    0 if leader >= 6 => break,
                    _ => leader = 0,
                }
            }
            for &byte in &recording[13..] {
                assert_eq!(read_byte(&tape, &mut now), byte, "joined at {start}");
            }
        }
    }

    /// The ROM's routine at `$1B8A`.
    fn write_byte(tape: &mut Cassette, now: &mut u64, byte: u8) {
        for bit in (0..FRAME_BITS).rev() {
            let one = frame(byte) >> bit & 1 != 0;
            for level in [false, true, false, true] {
                tape.write(*now, level);
                *now += if one { ONE } else { ZERO };
            }
        }
        // It has more to do between bytes.
        *now += 90;
    }

    #[test]
    fn a_blank_tape_keeps_each_save_and_nothing_else() {
        let recording = recording();
        let mut tape = Cassette::default();
        tape.insert_blank();
        let mut now = 50_000;
        let tone = |tape: &mut Cassette, now: &mut u64| {
            for half in 0..200 {
                tape.write(*now, half % 2 == 0);
                *now += 1_500;
            }
        };
        tone(&mut tape, &mut now);
        for _ in 0..2 {
            now += 300_000;
            for &byte in &recording {
                write_byte(&mut tape, &mut now, byte);
            }
            assert!(tape.is_saving(now));
            now += 300_000;
            assert!(!tape.is_saving(now));
            tone(&mut tape, &mut now);
        }
        assert_eq!(tape.saved(), Some(vec![&recording[..]; 2]));

        // With RECORD up, nothing more is kept.
        tape.stop(now);
        for &byte in &recording {
            write_byte(&mut tape, &mut now, byte);
        }
        assert_eq!(tape.saved().map(|saves| saves.len()), Some(2));
    }

    #[test]
    fn recordings_are_five_seconds_apart() {
        let mut tape = Cassette::default();
        tape.insert(vec![vec![0xff], vec![0xff]]);
        tape.play(0);
        let first = frame_length(0xff);
        assert!(!tape.level(first - 1));
        for now in (first..first + GAP).step_by(100) {
            assert!(tape.level(now), "silence");
        }
        assert!(!tape.level(first + GAP + ZERO));
        assert!(tape.is_playing(2 * first + GAP - 1));
        assert!(!tape.is_playing(2 * first + GAP));
    }
}
