//! FIPS 202 Algorithms 8–9 over explicit logical bit strings.

use std::vec::Vec;

use crate::{State, keccak_f1600};

pub(super) fn bits(
    bytes: &[u8],
    offset_in_bits: usize,
    len_in_bits: usize,
) -> Vec<bool> {
    (offset_in_bits..offset_in_bits + len_in_bits)
        .map(|index| bytes[index / 8] & (1 << (index % 8)) != 0)
        .collect()
}

pub(super) fn write_bits(
    bytes: &mut [u8],
    offset_in_bits: usize,
    bits: &[bool],
) {
    for (index, &bit) in (offset_in_bits..).zip(bits) {
        if bit {
            bytes[index / 8] |= 1 << (index % 8);
        } else {
            bytes[index / 8] &= !(1 << (index % 8));
        }
    }
}

pub(super) fn xor_bits(state: &mut State, offset: usize, bits: &[bool]) {
    for (index, &bit) in (offset..).zip(bits) {
        if bit {
            state[index / 64] ^= 1 << (index % 64);
        }
    }
}

pub(super) fn padded(
    message: &[bool],
    domain: &[bool],
    rate_in_bits: usize,
) -> Vec<bool> {
    let mut padded = message.to_vec();
    padded.extend_from_slice(domain);
    // Algorithm 9: j = (-m - 2) mod r.
    let zeros =
        (rate_in_bits - (padded.len() + 2) % rate_in_bits) % rate_in_bits;
    padded.push(true);
    padded.resize(padded.len() + zeros, false);
    padded.push(true);
    assert_eq!(padded.len() % rate_in_bits, 0);
    padded
}

pub(super) fn absorb(state: &mut State, padded: &[bool], rate_in_bits: usize) {
    assert_eq!(padded.len() % rate_in_bits, 0);
    for block in padded.chunks(rate_in_bits) {
        xor_bits(state, 0, block);
        keccak_f1600(state);
    }
}

pub(super) fn extract(
    state: &State,
    offset_in_bits: usize,
    len_in_bits: usize,
) -> Vec<bool> {
    (offset_in_bits..offset_in_bits + len_in_bits)
        .map(|index| state[index / 64] & (1 << (index % 64)) != 0)
        .collect()
}

pub(super) fn squeeze(
    state: &mut State,
    rate_in_bits: usize,
    len_in_bits: usize,
) -> Vec<bool> {
    let mut output = Vec::with_capacity(len_in_bits);
    while output.len() < len_in_bits {
        if !output.is_empty() {
            keccak_f1600(state);
        }
        let remaining_in_bits = len_in_bits - output.len();
        output.extend(extract(state, 0, rate_in_bits.min(remaining_in_bits)));
    }
    output
}
