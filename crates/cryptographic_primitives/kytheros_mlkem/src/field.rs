//! Bounded integer representatives in the field of order 3329.
//!
//! Canonical representatives C are in [0, 3328] and centered
//! representatives S are in [-1664, 1664]. A lazy representative has a
//! separately proved bound. These intervals are independent of scale:
//! an integer may encode an ordinary residue or the residue times R^k.
//! Addition and subtraction require equal scales. Callers establish all
//! intervals in advance. There are no value-dependent contract checks.

const MODULUS: i32 = 3329;
const CENTER: i32 = MODULUS / 2;
const MONTGOMERY_RADIX: i32 = 1 << 16;
const MODULUS_INVERSE: i16 = (2 - MODULUS) as i16;
const RADIX_SQUARED_RESIDUE: i32 = ((MONTGOMERY_RADIX as i64
    * MONTGOMERY_RADIX as i64)
    % MODULUS as i64) as i32;

/// Normalize x in [-4993, 6657] to C at the same scale.
/// The bias puts the quotient input in [-6657, 4993]. It cancels
/// with the rebias in the result, leaving x minus the quotient times q.
/// The exact result in [0, 3328] fits u16.
pub(super) fn normalize_canonical(value: i16) -> u16 {
    let value = i32::from(value);
    let quotient = centered_quotient(value - CENTER);
    (value - quotient * MODULUS) as u16
}

/// C to S at the same scale. The canonical input fits i16.
pub(super) fn to_centered(value: u16) -> i16 {
    center_i16(value as i16)
}

/// S to C at the same scale. The corrected result fits u16.
pub(super) fn to_canonical(value: i16) -> u16 {
    normalize_canonical(value)
}

/// Equal-scale C + C gives C. The widened sum is in [0, 6656].
pub(super) fn add(left: u16, right: u16) -> u16 {
    let sum = i32::from(left) + i32::from(right);
    normalize_canonical(sum as i16)
}

/// Equal-scale C - C gives C. The widened difference is in [-3328, 3328].
pub(super) fn subtract(left: u16, right: u16) -> u16 {
    normalize_canonical((i32::from(left) - i32::from(right)) as i16)
}

/// Negate C at the same scale. The widened negative is in [-3328, 0].
pub(super) fn negate(value: u16) -> u16 {
    normalize_canonical((-i32::from(value)) as i16)
}

/// Equal-scale S + S gives S. The widened sum is in [-3328, 3328].
pub(super) fn add_centered(left: i16, right: i16) -> i16 {
    center_i16((i32::from(left) + i32::from(right)) as i16)
}

/// Equal-scale S - S gives S. The widened difference is in [-3328, 3328].
pub(super) fn subtract_centered(left: i16, right: i16) -> i16 {
    center_i16((i32::from(left) - i32::from(right)) as i16)
}

/// Negate S at the same scale. The widened negative still belongs to S.
pub(super) fn negate_centered(value: i16) -> i16 {
    (-i32::from(value)) as i16
}

/// Any i16 to S, congruent to the input at its original scale.
/// 20159 is the nearest integer to 2^26/q. The i32 numerator has
/// magnitude at most 694124544. Arithmetic shifting gives floor division.
/// The quotient has magnitude at most 10 and the result fits i16.
pub(super) fn center_i16(value: i16) -> i16 {
    let value = i32::from(value);
    let quotient = centered_quotient(value);
    (value - quotient * MODULUS) as i16
}

/// Nearest integer to value/q for an i32 in the i16 interval.
fn centered_quotient(value: i32) -> i32 {
    (20_159 * value + (1 << 25)) >> 26
}

/// Any u32 to C, congruent to the input at its original scale.
/// The u64 product fits (less than 2^53). A logical shift extracts the
/// estimate, at most 1290167. The estimated multiple is at most value.
/// The difference uses i64 and lies in [0, 6657], so the i16 cast fits.
/// The correction yields C, so the final narrowing fits.
pub(super) fn reduce_u32(value: u32) -> u16 {
    const RECIPROCAL: u64 = (1_u64 << 32) / MODULUS as u64;
    let quotient = ((u64::from(value) * RECIPROCAL) >> 32) as u32;
    let remainder = i64::from(value) - i64::from(quotient) * i64::from(MODULUS);
    normalize_canonical(remainder as i16)
}

/// C times C gives C. The widened product is at most 11075584.
/// Ordinary inputs give an ordinary product. Scale exponents add.
pub(super) fn multiply_barrett(left: u16, right: u16) -> u16 {
    reduce_u32(u32::from(left) * u32::from(right))
}

/// T in [-109084672, 109084672) gives T/R modulo q in [-3328, 3328].
/// T's low halfword and its wrapping product compute m modulo R.
/// The signed m is in [-32768, 32767]. Thus m*q and the corrected
/// numerator fit i32. Widen the subtraction before narrowing the
/// numerator to i32. The arithmetic right shift divides the exact
/// multiple of R, and the bounded quotient fits i16. Scale drops by one.
pub(super) fn montgomery_reduce(value: i32) -> i16 {
    let correction = (value as i16).wrapping_mul(MODULUS_INVERSE);
    let numerator =
        i64::from(value) - i64::from(correction) * i64::from(MODULUS);
    ((numerator as i32) >> 16) as i16
}

/// Multiply two S (ordinary or scaled), or one lazy representative
/// in [-24960, 24960] and one S. The respective product bounds are
/// 2768896 and 41533440. Both fit i32 and the reduction contract.
/// The result lies in [-3328, 3328], with scale exponent k + j - 1.
/// In particular R*R gives R, ordinary*R gives ordinary, and
/// ordinary*ordinary gives inverse-R scaling.
pub(super) fn montgomery_multiply(left: i16, right: i16) -> i16 {
    montgomery_reduce(i32::from(left) * i32::from(right))
}

/// Ordinary S to Montgomery S. The i32 product is bounded by 2251392.
/// Reduction drops one of the two radix factors before centering.
pub(super) fn to_montgomery(value: i16) -> i16 {
    center_i16(montgomery_reduce(i32::from(value) * RADIX_SQUARED_RESIDUE))
}

/// Montgomery S to ordinary S. The widened input already fits REDC.
pub(super) fn from_montgomery(value: i16) -> i16 {
    center_i16(montgomery_reduce(i32::from(value)))
}
