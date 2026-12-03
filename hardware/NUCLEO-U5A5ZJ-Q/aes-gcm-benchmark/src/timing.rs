//! Pure timing-window validation shared with the host tests.

pub const LIMIT: u32 = 1 << 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Rejection {
    SysTick = 1,
    DwtDisabled = 2,
    // Diagnostic ABI v3 reserves code 3 for the earlier checked subtraction.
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
    // With the SysTick guard clear, a continuous core-clock interval
    // cannot span a full DWT period.
    match after.wrapping_sub(before) {
        0 => Err(Rejection::NoProgress),
        cycles if cycles >= LIMIT => Err(Rejection::CycleLimit),
        cycles => Ok(cycles),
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
    fn accepts_rollover_and_enforces_the_modular_cycle_limit() {
        let before = u32::MAX - 7;
        assert_eq!(validate(before, 8, false, true), Ok(16));
        assert_eq!(validate(u32::MAX, 0, false, true), Ok(1));
        assert_eq!(validate(before, LIMIT - 9, false, true), Ok(LIMIT - 1));
        assert_eq!(
            validate(before, LIMIT - 8, false, true),
            Err(Rejection::CycleLimit),
        );
        assert_eq!(validate(9, 4, false, true), Err(Rejection::CycleLimit));
    }

    #[test]
    fn guard_precedence_matches_the_original() {
        assert_eq!(validate(u32::MAX, 0, true, false), Err(Rejection::SysTick));
        assert_eq!(
            validate(u32::MAX, 0, false, false),
            Err(Rejection::DwtDisabled)
        );
    }
}
