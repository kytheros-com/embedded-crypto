#![no_std]
#![forbid(unsafe_code)]

//! Portable `Keccak-f[1600]` as defined by FIPS 202 §§3.1–3.4.
//!
//! This crate provides the in-place 24-round permutation. The caller supplies
//! internal working storage. MCL state ownership and PIL isolation and
//! zeroization remain integration responsibilities. See the crate README
//! for the functional evidence and its assurance limits.

/// The 1600-bit state in canonical lane order, `x + 5*y`.
///
/// Bit `z` has weight `2^z` within its lane and state bit index
/// `64*(x + 5*y) + z`. Canonical serialization encodes each lane as
/// little-endian bytes in ascending lane order (FIPS 202 §3.1.2 and
/// Appendix A.2). The permutation operates on integers.
pub type State = [u64; 25];

// FIPS 202 §3.2.2, Table 2, reduced modulo 64 in canonical lane order.
const RHO_OFFSETS_IN_BITS: [u32; 25] = [
    0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8,
    18, 2, 61, 56, 14,
];

// FIPS 202 §3.2.5, Algorithms 5 and 6, for round indices 0 through 23.
const ROUND_CONSTANTS: [u64; 24] = [
    0x0000_0000_0000_0001,
    0x0000_0000_0000_8082,
    0x8000_0000_0000_808a,
    0x8000_0000_8000_8000,
    0x0000_0000_0000_808b,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8009,
    0x0000_0000_0000_008a,
    0x0000_0000_0000_0088,
    0x0000_0000_8000_8009,
    0x0000_0000_8000_000a,
    0x0000_0000_8000_808b,
    0x8000_0000_0000_008b,
    0x8000_0000_0000_8089,
    0x8000_0000_0000_8003,
    0x8000_0000_0000_8002,
    0x8000_0000_0000_0080,
    0x0000_0000_0000_800a,
    0x8000_0000_8000_000a,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8080,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8008,
];

/// Replaces the caller's working state with `Keccak-f[1600]` of that state.
///
/// All lane values are valid. The exclusive borrow lasts for the call.
/// Rounds run in ascending order per FIPS 202 §§3.3–3.4. Temporary data
/// consists of theta parity and delta words, words carried through pi, and
/// a five-word snapshot of the current chi row. Scratch erasure is an
/// integration responsibility.
///
/// ```
/// use kytheros_sha3::{State, keccak_f1600};
///
/// let mut state: State = [0; 25];
/// keccak_f1600(&mut state);
/// assert_eq!(state[0], 0xf125_8f79_40e1_dde7);
/// ```
pub fn keccak_f1600(state: &mut State) {
    for round_constant in ROUND_CONSTANTS.iter().copied() {
        round(state, round_constant);
    }
}

/// FIPS 202 §3.3, Algorithm 7, round composition.
fn round(state: &mut State, round_constant: u64) {
    h(state);
    chi(state);
    iota(state, round_constant);
}

/// Linear prefix of the round, in application order.
fn h(state: &mut State) {
    theta(state);
    rho(state);
    pi(state);
}

/// FIPS 202 §3.2.1, Algorithm 1.
fn theta(state: &mut State) {
    let [a, b, c, d, e] = core::array::from_fn(|x| {
        state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20]
    });
    let delta = [
        e ^ b.rotate_left(1),
        a ^ c.rotate_left(1),
        b ^ d.rotate_left(1),
        c ^ e.rotate_left(1),
        d ^ a.rotate_left(1),
    ];
    for row in state.as_chunks_mut::<5>().0 {
        for (lane, column_delta) in row.iter_mut().zip(delta.iter()) {
            *lane ^= column_delta;
        }
    }
}

/// FIPS 202 §3.2.2, Algorithm 2.
fn rho(state: &mut State) {
    for (lane, &offset_in_bits) in state.iter_mut().zip(&RHO_OFFSETS_IN_BITS) {
        *lane = lane.rotate_left(offset_in_bits);
    }
}

/// FIPS 202 §3.2.3, Algorithm 3, using the forward lane map.
fn pi(state: &mut State) {
    // The nonzero coordinates form one cycle. Save the displaced lane
    // before writing each destination. The origin is a fixed point.
    let (mut x, mut y) = (1, 0);
    let mut carried = state[1];
    for _ in 0..24 {
        (x, y) = (y, (2 * x + 3 * y) % 5);
        carried = core::mem::replace(&mut state[x + 5 * y], carried);
    }
}

/// FIPS 202 §3.2.4, Algorithm 4.
fn chi(state: &mut State) {
    for row in state.as_chunks_mut::<5>().0 {
        let [a, b, c, d, e] = *row;
        *row = [
            a ^ (!b & c),
            b ^ (!c & d),
            c ^ (!d & e),
            d ^ (!e & a),
            e ^ (!a & b),
        ];
    }
}

/// FIPS 202 §3.2.5, Algorithm 6.
fn iota(state: &mut State, round_constant: u64) {
    state[0] ^= round_constant;
}

#[cfg(all(test, not(target_os = "none")))]
mod tests;
