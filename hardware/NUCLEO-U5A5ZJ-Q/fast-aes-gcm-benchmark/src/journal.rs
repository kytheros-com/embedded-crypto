//! Two-slot SRAM journal protocol, independent of platform I/O.

pub const WORDS: usize = 8;
pub const SCHEME: u32 = 1;
const MAGIC: u32 = u32::from_le_bytes(*b"FEXE");
const VERSION: u32 = 1;

type Slot = [u32; WORDS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum State {
    New = 1,
    Continued = 2,
    Recovered = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Error {
    Conflict = 1,
    Overflow = 2,
    UnqualifiedReset = 3,
    UnsupportedOptions = 4,
    MissingResetCause = 5,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Update {
    target: usize,
    pub sequence: u64,
    pub state: State,
}

pub trait Storage {
    fn read_slot(&self, index: usize) -> Slot;
    fn write(&mut self, slot: usize, word: usize, value: u32);
    fn barrier(&mut self);
}

pub fn warm_reset(reset: u32) -> bool {
    const WARM: u32 = (1 << 26) | (1 << 28);
    const EXCLUDED: u32 = (1 << 25) | (1 << 27) | (7 << 29);
    reset & WARM != 0 && reset & EXCLUDED == 0
}

fn checksum(words: &[u32]) -> u32 {
    // CRC-32/ISO-HDLC over little-endian words, including final magic.
    let mut crc = u32::MAX;
    for word in words {
        for byte in word.to_le_bytes() {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = 0u32.wrapping_sub(crc & 1);
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
    }
    !crc
}

pub fn evidence_checksum(reset: u32, state: u32, sequence: u64) -> u32 {
    checksum(&[
        SCHEME,
        state,
        reset,
        sequence as u32,
        (sequence >> 32) as u32,
    ])
}

fn encode(sequence: u64) -> Slot {
    let lo = sequence as u32;
    let hi = (sequence >> 32) as u32;
    let mut slot = [MAGIC, VERSION, lo, hi, !lo, !hi, 0, 0];
    slot[7] = checksum(&slot[..7]);
    slot
}

fn decode(slot: Slot) -> Option<u64> {
    let [magic, version, lo, hi, inv_lo, inv_hi, reserved, crc] = slot;
    let sequence = u64::from(lo) | (u64::from(hi) << 32);
    (magic == MAGIC
        && version == VERSION
        && sequence != 0
        && (inv_lo, inv_hi) == (!lo, !hi)
        && reserved == 0
        && crc == checksum(&slot[..7]))
    .then_some(sequence)
}

fn plan(storage: &impl Storage, warm: bool) -> Result<Update, Error> {
    let a = decode(storage.read_slot(0));
    let b = decode(storage.read_slot(1));
    let (target, sequence, state) = match (a, b) {
        (None, None) => (0, 0, State::New),
        (Some(a), None) => (1, a, State::Recovered),
        (None, Some(b)) => (0, b, State::Recovered),
        (Some(a), Some(b)) if a.checked_add(1) == Some(b) => {
            (0, b, State::Continued)
        }
        (Some(a), Some(b)) if b.checked_add(1) == Some(a) => {
            (1, a, State::Continued)
        }
        (Some(_), Some(_)) => return Err(Error::Conflict),
    };
    if state != State::New && !warm {
        return Err(Error::UnqualifiedReset);
    }
    Ok(Update {
        target,
        sequence: sequence.checked_add(1).ok_or(Error::Overflow)?,
        state,
    })
}

pub fn advance(
    storage: &mut impl Storage,
    warm: bool,
) -> Result<Update, Error> {
    let update = plan(storage, warm)?;
    let words = encode(update.sequence);
    storage.write(update.target, 0, 0);
    storage.barrier();
    for (index, &word) in words.iter().enumerate().skip(1) {
        storage.write(update.target, index, word);
    }
    storage.barrier();
    storage.write(update.target, 0, MAGIC);
    storage.barrier();
    Ok(update)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Memory {
        slots: [Slot; 2],
        writes: usize,
        cutoff: usize,
        barriers: [usize; 3],
        fences: usize,
    }

    impl Memory {
        fn new(slots: [Slot; 2]) -> Self {
            Self {
                slots,
                writes: 0,
                cutoff: usize::MAX,
                barriers: [0; 3],
                fences: 0,
            }
        }
    }

    impl Storage for Memory {
        fn read_slot(&self, index: usize) -> Slot {
            self.slots[index]
        }

        fn write(&mut self, slot: usize, word: usize, value: u32) {
            if self.writes < self.cutoff {
                self.slots[slot][word] = value;
            }
            self.writes += 1;
        }

        fn barrier(&mut self) {
            self.barriers[self.fences] = self.writes;
            self.fences += 1;
        }
    }

    #[test]
    fn completed_resets_progress_from_new_to_recovered_to_continued() {
        let mut slots = [[0; WORDS]; 2];
        for sequence in 1..=12 {
            let mut memory = Memory::new(slots);
            let update = advance(&mut memory, sequence > 1).unwrap();
            assert_eq!(update.sequence, sequence);
            assert_eq!(
                update.state,
                match sequence {
                    1 => State::New,
                    2 => State::Recovered,
                    _ => State::Continued,
                }
            );
            assert_eq!(memory.barriers, [1, 8, 9]);
            slots = memory.slots;
        }
    }

    #[test]
    fn every_write_prefix_preserves_the_last_committed_slot() {
        for previous in [
            [[0; WORDS]; 2],
            [encode(8), [0; WORDS]],
            [encode(8), encode(7)],
        ] {
            let original = decode(previous[0]).unwrap_or(0);
            for cutoff in 0..=9 {
                let mut trial = Memory::new(previous);
                trial.cutoff = cutoff;
                let update = advance(&mut trial, true).unwrap();
                let slots = trial.slots;
                if original != 0 {
                    assert_eq!(slots[0], previous[0]);
                }
                if (1..9).contains(&cutoff) {
                    assert_eq!(decode(slots[update.target]), None);
                }
                let mut restarted = Memory::new(slots);
                let new = advance(&mut restarted, true).unwrap();
                assert_eq!(new.sequence, original + 1 + u64::from(cutoff == 9));
            }
        }
    }

    #[test]
    fn rejects_each_corrupted_field_and_reinitializes_two_invalid_slots() {
        for field in 0..WORDS {
            let mut corrupt = encode(12);
            corrupt[field] ^= 1;
            assert_eq!(decode(corrupt), None);
            let mut recover = Memory::new([corrupt, encode(11)]);
            assert_eq!(advance(&mut recover, true).unwrap().sequence, 12);
            assert_eq!(recover.slots[1], encode(11));
            let mut both = Memory::new([corrupt, corrupt]);
            let update = advance(&mut both, true).unwrap();
            assert_eq!((update.sequence, update.state), (1, State::New));
        }
    }

    #[test]
    fn refuses_conflicts_overflow_and_unqualified_continuation() {
        for (slots, warm, error) in [
            ([encode(4), encode(4)], true, Error::Conflict),
            ([encode(6), encode(4)], true, Error::Conflict),
            ([encode(1), encode(u64::MAX)], true, Error::Conflict),
            (
                [encode(u64::MAX), encode(u64::MAX - 1)],
                true,
                Error::Overflow,
            ),
            ([encode(u64::MAX), [0; WORDS]], true, Error::Overflow),
            ([encode(4), [0; WORDS]], false, Error::UnqualifiedReset),
        ] {
            let mut memory = Memory::new(slots);
            assert_eq!(advance(&mut memory, warm), Err(error));
            assert_eq!(memory.slots, slots);
            assert_eq!(memory.writes, 0);
        }
    }

    #[test]
    fn accepts_only_qualified_reset_sources_for_continuation() {
        assert!(warm_reset(1 << 26));
        assert!(warm_reset(1 << 28));
        assert!(!warm_reset(0));
        for other in [25, 27, 29, 30, 31] {
            assert!(!warm_reset((1 << 26) | (1 << other)));
        }
        assert_eq!(evidence_checksum(1 << 26, 1, 1), 0x559c60c8);
    }
}
