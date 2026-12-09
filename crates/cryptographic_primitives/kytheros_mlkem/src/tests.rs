//! Independent residue comparisons, boundary coverage and algebraic checks.

use super::{comparison, field, oracle};
use oracle::Q;

const RADIX: i64 = 65536;
const LIMIT: i64 = Q * RADIX / 2;
const PRODUCT: i64 = 1664 * 1664;
const BARRETT_BASE: u64 = 1 << 32;
const BARRETT_RECIPROCAL: u64 = BARRETT_BASE / Q as u64;

#[test]
fn modulus_and_constants() {
    const { assert!(57 * 57 < Q && 58 * 58 > Q) };
    for divisor in 2..=57 {
        assert_ne!(Q % divisor, 0, "divisor {divisor}");
    }
    assert_eq!(Q, 13 * 256 + 1);
    assert_eq!(oracle::canonical(RADIX), 2285);
    assert_eq!(oracle::centered(RADIX), -1044);
    assert_eq!(oracle::inverse(RADIX, Q), Some(169));
    assert_eq!(oracle::canonical(RADIX * RADIX), 1353);
    assert_eq!(oracle::inverse(Q, RADIX), Some(62209));
    assert_eq!(62209 - RADIX, -3327);
    assert_eq!(RADIX - 62209, 3327);
    assert_eq!(BARRETT_RECIPROCAL, 1290167);
    assert_eq!(BARRETT_BASE % Q as u64, 1353);
    assert_eq!(((1 << 26) + Q / 2) / Q, 20159);
    assert_eq!(20159 * Q - (1 << 26), 447);
}

#[test]
fn exhaustive_unary() {
    for value in 0..Q {
        let centered = oracle::centered(value) as i16;
        assert_eq!(
            i64::from(field::to_centered(value as u16)),
            centered.into()
        );
        assert_eq!(i64::from(field::to_canonical(centered)), value);
        assert_eq!(
            i64::from(field::negate(value as u16)),
            oracle::negate(value)
        );
        assert_eq!(field::negate_centered(centered), -centered);
        let encoded = oracle::centered(value * RADIX) as i16;
        assert_eq!(field::to_montgomery(centered), encoded);
        assert_eq!(field::from_montgomery(encoded), centered);
        assert_eq!(
            field::from_montgomery(field::to_montgomery(centered)),
            centered
        );

        let canonical = value as u16;
        assert_eq!(field::add(canonical, 0), canonical);
        assert_eq!(field::subtract(canonical, canonical), 0);
        assert_eq!(field::add(canonical, field::negate(canonical)), 0);
        assert_eq!(field::multiply_barrett(canonical, 0), 0);
        assert_eq!(field::multiply_barrett(canonical, 1), canonical);
        let identity = oracle::centered(RADIX) as i16;
        assert_eq!(field::add_centered(encoded, 0), encoded);
        assert_eq!(field::subtract_centered(encoded, encoded), 0);
        assert_eq!(
            field::add_centered(encoded, field::negate_centered(encoded)),
            0
        );
        assert_eq!(field::montgomery_multiply(encoded, 0), 0);
        assert_eq!(
            oracle::centered(
                field::montgomery_multiply(encoded, identity).into()
            ),
            encoded.into()
        );
        if value != 0 {
            let inverse = oracle::inverse(value, Q).unwrap();
            assert_eq!(oracle::multiply(value, inverse), 1);
            assert_eq!(oracle::power(value, (Q - 2) as u32), inverse);
            assert_eq!(field::multiply_barrett(canonical, inverse as u16), 1);
            let inverse_encoded = oracle::centered(inverse * RADIX) as i16;
            assert_eq!(
                oracle::centered(
                    field::montgomery_multiply(encoded, inverse_encoded).into()
                ),
                identity.into()
            );
        } else {
            assert_eq!(oracle::inverse(0, Q), None);
        }
    }
    // Covers both endpoints and the neighbors of every quotient change.
    for value in -4993..=6657 {
        let actual = i64::from(field::normalize_canonical(value));
        let shifted = (i32::from(value) - 1664) as i16;
        let original = i64::from(field::center_i16(shifted)) + 1664;
        assert_eq!(actual, oracle::canonical(value.into()), "input {value}");
        assert_eq!(actual, original, "input {value}");
        assert!((0..Q).contains(&actual), "input {value}");
    }
    for value in -3329..=3328 {
        assert_eq!(
            i64::from(comparison::mask_correct(value)),
            oracle::canonical(value.into())
        );
    }
    for value in i16::MIN..=i16::MAX {
        assert_eq!(
            i64::from(field::center_i16(value)),
            oracle::centered(value.into())
        );
    }
}

fn check_montgomery(value: i64, representative: i16, inverse: i64) {
    assert!((-3328..=3328).contains(&representative));
    assert_eq!(
        oracle::canonical(representative.into()),
        oracle::multiply(value, inverse),
        "Montgomery input {value}"
    );
}

fn check_radix256(value: i64, inverse: i64) {
    let representative = comparison::radix256_reduce(value as i32);
    assert!((-4993..=1664).contains(&representative));
    assert_eq!(
        oracle::canonical(representative.into()),
        oracle::multiply(value, inverse),
        "radix-256 input {value}"
    );
    assert_eq!(
        i64::from(field::center_i16(representative)),
        oracle::centered(oracle::multiply(value, inverse))
    );
}

#[test]
fn exhaustive_pairs() {
    let inverse = oracle::inverse(RADIX, Q).unwrap();
    let modulus_inverse = oracle::inverse(Q, RADIX).unwrap();
    for left in 0..Q {
        let left_centered = oracle::centered(left) as i16;
        let left_encoded = oracle::centered(left * RADIX) as i16;
        for right in 0..Q {
            let right_centered = oracle::centered(right) as i16;
            let right_encoded = oracle::centered(right * RADIX) as i16;
            let (a, b) = (left as u16, right as u16);
            let sum = oracle::add(left, right);
            let difference = oracle::subtract(left, right);
            let product = oracle::multiply(left, right);
            assert_eq!(i64::from(field::add(a, b)), sum);
            assert_eq!(field::add(a, b), field::add(b, a));
            assert_eq!(
                field::add_centered(left_centered, right_centered),
                field::add_centered(right_centered, left_centered)
            );
            assert_eq!(i64::from(field::subtract(a, b)), difference);
            assert_eq!(
                i64::from(field::add_centered(left_centered, right_centered)),
                oracle::centered(sum)
            );
            assert_eq!(
                i64::from(field::subtract_centered(
                    left_centered,
                    right_centered
                )),
                oracle::centered(difference)
            );
            assert_eq!(i64::from(field::multiply_barrett(a, b)), product);
            assert_eq!(
                field::multiply_barrett(a, b),
                field::multiply_barrett(b, a)
            );
            assert_eq!(
                i64::from(comparison::multiply_remainder(a, b)),
                product
            );

            for (left, right, expected) in [
                (left_centered, right_centered, product * inverse),
                (left_centered, right_encoded, product),
                (left_encoded, right_encoded, product * RADIX),
            ] {
                let raw_product = i64::from(left) * i64::from(right);
                let actual = field::montgomery_multiply(left, right);
                assert_eq!(actual, field::montgomery_multiply(right, left));
                check_montgomery(raw_product, actual, inverse);
                assert_eq!(
                    actual,
                    exact_montgomery(raw_product, modulus_inverse)
                );
                assert_eq!(
                    oracle::canonical(actual.into()),
                    oracle::canonical(expected)
                );
                check_radix256(raw_product, inverse);
                let canonical = oracle::canonical(expected);
                assert_eq!(
                    i64::from(field::normalize_canonical(actual)),
                    canonical
                );
                let radix = comparison::radix256_reduce(raw_product as i32);
                assert_eq!(
                    i64::from(field::normalize_canonical(radix)),
                    canonical
                );
            }
        }
    }
}

// Xorshift32. Shifts discard overflowing bits of the unsigned word.
// Seeds are fixed nonzero states and the updated state is the output.
fn sample(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

fn exact_montgomery(value: i64, modulus_inverse: i64) -> i16 {
    let correction =
        (value * modulus_inverse + RADIX / 2).rem_euclid(RADIX) - RADIX / 2;
    let numerator = value - correction * Q;
    assert_eq!(numerator % RADIX, 0);
    (numerator / RADIX) as i16
}

#[test]
fn signed_reduction_boundaries_and_samples() {
    let inverse = oracle::inverse(RADIX, Q).unwrap();
    let modulus_inverse = oracle::inverse(Q, RADIX).unwrap();
    let check = |value: i64| {
        if (-LIMIT..LIMIT).contains(&value) {
            let actual = field::montgomery_reduce(value as i32);
            check_montgomery(value, actual, inverse);
            assert_eq!(actual, exact_montgomery(value, modulus_inverse));
            check_radix256(value, inverse);
        }
    };
    for value in [-LIMIT, -LIMIT + 1, -1, 0, 1, LIMIT - 2, LIMIT - 1] {
        check(value);
    }
    assert_eq!(field::montgomery_reduce(-LIMIT as i32), 0);
    assert_eq!(comparison::radix256_reduce((-LIMIT + 29439) as i32), -4993);
    assert_eq!(comparison::radix256_reduce((1664 * RADIX) as i32), 1664);
    for quotient in -1665..=1665 {
        for offset in [-1, 0, 1, 254, 255, 256, 257, 32767, 32768] {
            check(quotient * RADIX + offset);
        }
        for correction in [-32768, -32767, -32766, 32765, 32766, 32767] {
            check(quotient * RADIX + correction * Q);
        }
    }
    for quotient in -32768..=32768 {
        for offset in -1..=1 {
            check(quotient * Q + offset);
        }
    }
    for lazy in -24960..=24960 {
        for constant in [-1664, -1044, -1, 0, 1, 1044, 1664] {
            let value = i64::from(lazy) * i64::from(constant);
            check(value);
            assert_eq!(
                field::montgomery_multiply(lazy, constant),
                exact_montgomery(value, modulus_inverse)
            );
        }
    }
    let mut seed = 0x789a_bcde;
    for _ in 0..65536 {
        let value =
            ((i64::from(sample(&mut seed)) * (2 * LIMIT)) >> 32) - LIMIT;
        check(value);
    }
}

#[test]
fn unsigned_reduction_boundaries_and_samples() {
    let check = |value: u64| {
        if let Ok(value) = u32::try_from(value) {
            assert_eq!(
                i64::from(field::reduce_u32(value)),
                oracle::canonical(value.into()),
                "unsigned input {value}"
            );
        }
    };
    check(0);
    check(u32::MAX.into());
    for shift in 0..=32 {
        let power = 1_u64 << shift;
        for value in power - 1..=power + 1 {
            check(value);
        }
    }
    for quotient in 1..=BARRETT_RECIPROCAL {
        let exact_boundary = quotient * Q as u64;
        let estimate_boundary =
            (quotient * BARRETT_BASE).div_ceil(BARRETT_RECIPROCAL);
        for boundary in [exact_boundary, estimate_boundary] {
            for value in boundary - 1..=boundary + 1 {
                check(value);
            }
        }
    }
    let mut seed = 0x12ab_34cd;
    for _ in 0..65536 {
        check(sample(&mut seed).into());
    }
}

#[test]
fn algebraic_triples() {
    let mut seed = 0x3141_5926;
    for _ in 0..65536 {
        let [a, b, c] = [(); 3]
            .map(|()| oracle::canonical(sample(&mut seed).into()) as u16);
        let add = field::add;
        let multiply = field::multiply_barrett;
        assert_eq!(add(add(a, b), c), add(a, add(b, c)));
        assert_eq!(multiply(multiply(a, b), c), multiply(a, multiply(b, c)));
        assert_eq!(multiply(a, add(b, c)), add(multiply(a, b), multiply(a, c)));
    }
}

#[test]
fn fixed_schedule_and_bounds() {
    assert_eq!(i64::from(i32::MAX) / PRODUCT, 775);
    assert_eq!((LIMIT - 1) / PRODUCT, 39);
    const {
        assert!(776 * PRODUCT > i32::MAX as i64);
        assert!(40 * PRODUCT >= LIMIT);
    };
    let stage_seven = Q / 2 + 7 * (Q - 1);
    assert_eq!(stage_seven, 24960);
    assert!(stage_seven < 32768);
    assert_eq!(stage_seven * 1664, 41533440);
    assert!(stage_seven * 1664 < LIMIT);

    let inverse = oracle::inverse(RADIX, Q).unwrap();
    let mut seed = 0x1357_9bdf;
    for pattern in 0..8 {
        let mut left = [[0; 39]; 2];
        let mut right = [[0; 39]; 2];
        let mut expected = 0;
        for (index, (left, right)) in left
            .iter_mut()
            .flatten()
            .zip(right.iter_mut().flatten())
            .enumerate()
        {
            let index = index as i64;
            (*left, *right) = match pattern {
                0 => (0, 0),
                1 if index % 37 == 0 => (1664, 21),
                1 => (0, 11),
                2 => (1664, 1664),
                3 => (-1664, -1664),
                4 => (-1664, 1664),
                5 => ((-1_i16).pow(index as u32) * 1664, 1664),
                6 => (index as i16 - 40, (index * index % 311) as i16),
                _ => (
                    oracle::centered(sample(&mut seed).into()) as i16,
                    oracle::centered(sample(&mut seed).into()) as i16,
                ),
            };
            let product = oracle::multiply((*left).into(), (*right).into());
            expected =
                oracle::add(expected, oracle::multiply(product, inverse));
        }
        let (actual, reductions) =
            comparison::scheduled_products(&left, &right);
        assert_eq!(i64::from(actual), oracle::centered(expected));
        assert_eq!(reductions, 2);
    }
}
