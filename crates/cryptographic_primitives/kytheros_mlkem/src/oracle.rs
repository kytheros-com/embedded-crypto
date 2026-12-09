//! Hosted mathematical oracle using signed widened integer arithmetic.
//! Addition, subtraction and multiplication accept i32-sized operands.
//! Canonical and centered reduction accept any i64.

pub(super) const Q: i64 = 3329;

pub(super) fn canonical(value: i64) -> i64 {
    value.rem_euclid(Q)
}

pub(super) fn centered(value: i64) -> i64 {
    let residue = canonical(value);
    if residue > Q / 2 {
        residue - Q
    } else {
        residue
    }
}

pub(super) fn add(left: i64, right: i64) -> i64 {
    canonical(left + right)
}

pub(super) fn subtract(left: i64, right: i64) -> i64 {
    canonical(left - right)
}

pub(super) fn negate(value: i64) -> i64 {
    canonical(-value)
}

pub(super) fn multiply(left: i64, right: i64) -> i64 {
    canonical(left * right)
}

pub(super) fn power(mut base: i64, mut exponent: u32) -> i64 {
    base = canonical(base);
    let mut result = 1;
    while exponent != 0 {
        if exponent % 2 == 1 {
            result = multiply(result, base);
        }
        base = multiply(base, base);
        exponent /= 2;
    }
    result
}

pub(super) fn inverse(value: i64, modulus: i64) -> Option<i64> {
    // Track the coefficient of value in the extended Euclidean algorithm.
    // The verification callers use positive moduli at most 65536.
    let (mut old, mut new) = (modulus, value.rem_euclid(modulus));
    let (mut old_factor, mut new_factor) = (0, 1);
    while new != 0 {
        let quotient = old / new;
        (old, new) = (new, old - quotient * new);
        (old_factor, new_factor) =
            (new_factor, old_factor - quotient * new_factor);
    }
    (old == 1).then(|| old_factor.rem_euclid(modulus))
}
