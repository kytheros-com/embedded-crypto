//! Pure timing-window validation shared with the host tests.

pub const LIMIT: u32 = 1 << 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Rejection {
    SysTick = 1,
    DwtDisabled = 2,
    DwtReversed = 3,
    NoProgress = 4,
    CycleLimit = 5,
}

#[inline]
pub fn validate(
    before: u32,
    after: u32,
    countflag: bool,
    dwt_enabled: bool,
) -> Result<u32, Rejection> {
    if countflag {
        return Err(Rejection::SysTick);
    }
    if !dwt_enabled {
        return Err(Rejection::DwtDisabled);
    }
    match after.checked_sub(before) {
        None => Err(Rejection::DwtReversed),
        Some(0) => Err(Rejection::NoProgress),
        Some(cycles) if cycles >= LIMIT => Err(Rejection::CycleLimit),
        Some(cycles) => Ok(cycles),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_accepted_cycles_and_limits() {
        assert_eq!(validate(7, 8, false, true), Ok(1));
        assert_eq!(validate(7, LIMIT + 6, false, true), Ok(LIMIT - 1));
        assert_eq!(
            validate(7, LIMIT + 7, false, true),
            Err(Rejection::CycleLimit),
        );
        assert_eq!(validate(7, 7, false, true), Err(Rejection::NoProgress));
    }

    #[test]
    fn classifies_reverse_timestamps_without_accepting_modular_delta() {
        let before = u32::MAX - 7;
        let after = 8_u32;
        assert_eq!(after.wrapping_sub(before), 16);
        assert_eq!(
            validate(before, after, false, true),
            Err(Rejection::DwtReversed)
        );
    }

    #[test]
    fn guard_precedence_matches_the_original() {
        assert_eq!(validate(9, 4, true, false), Err(Rejection::SysTick));
        assert_eq!(validate(9, 4, false, false), Err(Rejection::DwtDisabled));
    }
}
