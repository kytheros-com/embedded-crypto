//! Development candidates shared by the tests and assembly probes.

/// Canonical ordinary operands and result. The product fits u32
/// (at most 11075584), and the remainder fits u16.
pub(super) fn multiply_remainder(left: u16, right: u16) -> u16 {
    ((u32::from(left) * u32::from(right)) % 3329) as u16
}

/// Split value into a signed high part and unsigned low byte. The
/// arithmetic shift floors division by 256, even for negative inputs.
/// The low byte correction (at most 3315) leaves an exact quotient
/// congruent to value / 256 in the field. This is safe for any i32.
fn radix256_step(value: i32) -> i32 {
    (value >> 8) - 13 * (value & 255)
}

/// Same input and scaling contract as signed Montgomery reduction.
/// Step one gives [-429427, 426111]. Step two gives [-4993, 1664].
/// The latter range fits i16 and needs centering for a centered result.
pub(super) fn radix256_reduce(value: i32) -> i16 {
    radix256_step(radix256_step(value)) as i16
}

/// Two consecutive blocks of 39 centered products, each ordinary times
/// Montgomery or Montgomery times ordinary. Reduce each block even
/// for zero inputs. Their ordinary bounded results sum in [-6656, 6656].
/// The returned count describes actual reductions for test verification.
pub(super) fn scheduled_products(
    left: &[[i16; 39]; 2],
    right: &[[i16; 39]; 2],
) -> (i16, usize) {
    let mut total = 0;
    let mut reductions = 0;
    for (left_block, right_block) in left.iter().zip(right) {
        let mut block_sum = 0;
        for (&left, &right) in left_block.iter().zip(right_block) {
            let product = i32::from(left) * i32::from(right);
            // Every prefix is bounded by 39 * 1664^2.
            block_sum = (i64::from(block_sum) + i64::from(product)) as i32;
        }
        let reduced = super::field::montgomery_reduce(block_sum);
        total = (i32::from(total) + i32::from(reduced)) as i16;
        reductions += 1;
    }
    (super::field::center_i16(total), reductions)
}

/// Original masking comparison for x in [-3329, 3328]. Returns C.
/// The arithmetic shift yields all ones or zero and selects q or zero.
pub(super) fn mask_correct(value: i32) -> u16 {
    (value + (3329 & (value >> 31))) as u16
}
