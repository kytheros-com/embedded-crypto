//! Standalone probe for the phase 1 canonical normalization codegen.
//! Each argument's low halfword is a signed representative in
//! [-4993, 6657]. Upper bits are arbitrary. The result is canonical.
#![no_std]
#![forbid(unsafe_code)]

/// Keep the wide input and the two original arithmetic call boundaries.
#[inline(never)]
pub fn normalize_wide(value: u32) -> u16 {
    normalize(value as i16)
}

fn normalize(value: i16) -> u16 {
    let shifted = (i32::from(value) - 1664) as i16;
    (i32::from(center(shifted)) + 1664) as u16
}

fn center(value: i16) -> i16 {
    let value = i32::from(value);
    let quotient = (20_159 * value + (1 << 25)) >> 26;
    (value - quotient * 3329) as i16
}

/// Use modular operations only inside the centered normalizer.
/// Its i32 operations fit even over the full i16 input domain.
#[inline(never)]
pub fn normalize_wrapping_center(value: u32) -> u16 {
    normalize_with_wrapping_center(value as i16)
}

fn normalize_with_wrapping_center(value: i16) -> u16 {
    let shifted = (i32::from(value) - 1664) as i16;
    (i32::from(center_wrapping(shifted)) + 1664) as u16
}

fn center_wrapping(value: i16) -> i16 {
    let value = i32::from(value);
    let quotient = value.wrapping_mul(20_159).wrapping_add(1 << 25) >> 26;
    value.wrapping_sub(quotient.wrapping_mul(3329)) as i16
}

/// Cancel the opposite biases in the output expression at source level.
/// The wrapping subtraction is the low halfword of the widened bias.
#[inline(never)]
pub fn normalize_folded(value: u32) -> u16 {
    let value = value as i16;
    let shifted = i32::from(value.wrapping_sub(1664));
    let quotient = (20_159 * shifted + (1 << 25)) >> 26;
    (i32::from(value) - quotient * 3329) as u16
}
