//! Standalone Cortex-M33 probes. Inputs are supplied by a hypothetical
//! caller under the same representative contracts as the field routines.
#![no_std]
#![forbid(unsafe_code)]

#[path = "../src/comparison.rs"]
mod comparison;
#[path = "../src/field.rs"]
mod field;

// External Rust symbols retain the implementations in the object file.
macro_rules! scalar_probe {
    ($name:ident, $function:path, ($($arg:ident: $ty:ty),+), $out:ty) => {
        #[inline(never)]
        pub fn $name($($arg: $ty),+) -> $out {
            $function($($arg),+)
        }
    };
}

scalar_probe!(to_centered, field::to_centered, (value: u16), i16);
scalar_probe!(to_canonical, field::to_canonical, (value: i16), u16);
scalar_probe!(add, field::add, (left: u16, right: u16), u16);
scalar_probe!(subtract, field::subtract, (left: u16, right: u16), u16);
scalar_probe!(negate, field::negate, (value: u16), u16);
scalar_probe!(add_centered, field::add_centered, (left: i16, right: i16), i16);
scalar_probe!(
    subtract_centered, field::subtract_centered, (left: i16, right: i16), i16
);
scalar_probe!(negate_centered, field::negate_centered, (value: i16), i16);
scalar_probe!(center_i16, field::center_i16, (value: i16), i16);
scalar_probe!(reduce_u32, field::reduce_u32, (value: u32), u16);
scalar_probe!(
    multiply_barrett, field::multiply_barrett, (left: u16, right: u16), u16
);
scalar_probe!(
    multiply_remainder, comparison::multiply_remainder,
    (left: u16, right: u16), u16
);
scalar_probe!(montgomery_reduce, field::montgomery_reduce, (value: i32), i16);
scalar_probe!(radix256_reduce, comparison::radix256_reduce, (value: i32), i16);
scalar_probe!(
    montgomery_multiply, field::montgomery_multiply,
    (left: i16, right: i16), i16
);
scalar_probe!(to_montgomery, field::to_montgomery, (value: i16), i16);
scalar_probe!(from_montgomery, field::from_montgomery, (value: i16), i16);

#[inline(never)]
pub fn multiply_radix256(left: i16, right: i16) -> i16 {
    comparison::radix256_reduce(i32::from(left) * i32::from(right))
}

fn mixed_canonical(left: i16, right_encoded: i16) -> u16 {
    field::normalize_canonical(field::montgomery_multiply(left, right_encoded))
}

fn radix256_mixed_canonical(left: i16, right_encoded: i16) -> u16 {
    let product = i32::from(left) * i32::from(right_encoded);
    field::normalize_canonical(comparison::radix256_reduce(product))
}

scalar_probe!(
    multiply_mixed_canonical, mixed_canonical, (left: i16, right: i16), u16
);
scalar_probe!(
    multiply_radix256_mixed_canonical, radix256_mixed_canonical,
    (left: i16, right: i16), u16
);

#[inline(never)]
pub fn multiply_ordinary_via_montgomery(left: u16, right: u16) -> u16 {
    let left = field::to_centered(left);
    let right_encoded = field::to_montgomery(field::to_centered(right));
    mixed_canonical(left, right_encoded)
}

macro_rules! array_probe {
    ($name:ident, $function:path, $input:ty, $output:ty) => {
        #[inline(never)]
        pub fn $name(
            left: &[$input; 256],
            right: &[$input; 256],
            output: &mut [$output; 256],
        ) {
            for ((&left, &right), output) in left.iter().zip(right).zip(output)
            {
                *output = $function(left, right);
            }
        }
    };
}
array_probe!(barrett_array, field::multiply_barrett, u16, u16);
array_probe!(remainder_array, comparison::multiply_remainder, u16, u16);
array_probe!(montgomery_array, field::montgomery_multiply, i16, i16);
array_probe!(add_array, field::add, u16, u16);
array_probe!(mixed_canonical_array, mixed_canonical, i16, u16);
array_probe!(radix256_mixed_array, radix256_mixed_canonical, i16, u16);
array_probe!(subtract_array, field::subtract, u16, u16);

#[inline(never)]
pub fn public_constant_array(input: &[i16; 256], output: &mut [i16; 256]) {
    // 17 encoded in centered Montgomery form.
    for (&input, output) in input.iter().zip(output) {
        *output = field::montgomery_multiply(input, -1103);
    }
}

#[inline(never)]
pub fn normalize_array(input: &[i16; 256], output: &mut [i16; 256]) {
    for (&input, output) in input.iter().zip(output) {
        *output = field::center_i16(input);
    }
}

#[inline(never)]
pub fn scheduled_products(
    left: &[[i16; 39]; 2],
    right: &[[i16; 39]; 2],
) -> i16 {
    comparison::scheduled_products(left, right).0
}

/// Word alignment permits the compiler to load two halfwords together.
#[repr(align(4))]
pub struct AlignedPair(pub [i16; 2]);

/// Two centered products have sum magnitude at most 5537792.
#[inline(never)]
pub fn sum_two_products(left: &AlignedPair, right: &AlignedPair) -> i32 {
    let first = i32::from(left.0[0]) * i32::from(right.0[0]);
    let second = i32::from(left.0[1]) * i32::from(right.0[1]);
    (i64::from(first) + i64::from(second)) as i32
}

scalar_probe!(mask_correct, comparison::mask_correct, (value: i32), u16);

scalar_probe!(
    normalize_canonical, field::normalize_canonical, (value: i16), u16
);

#[inline(never)]
pub fn normalize_canonical_array(input: &[i16; 256], output: &mut [u16; 256]) {
    for (&input, output) in input.iter().zip(output) {
        *output = field::normalize_canonical(input);
    }
}

#[inline(never)]
pub fn negate_array(input: &[u16; 256], output: &mut [u16; 256]) {
    for (&input, output) in input.iter().zip(output) {
        *output = field::negate(input);
    }
}
