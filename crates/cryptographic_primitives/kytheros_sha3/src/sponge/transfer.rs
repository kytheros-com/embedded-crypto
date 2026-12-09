//! Rate transfers in the canonical little-endian lane representation.

use crate::State;

/// Dispatch depends only on buffer and cursor metadata. Every supported
/// rate is a whole number of lanes, so aligned lanes fit to the boundary.
#[derive(Clone, Copy)]
pub(super) enum Transfer {
    Bit,
    Byte,
    Lane,
    Block,
}

impl Transfer {
    pub(super) fn select(
        position_in_bits: usize,
        offset_in_bits: usize,
        remaining_in_bits: usize,
        rate_in_bits: usize,
    ) -> Self {
        if !(position_in_bits | offset_in_bits).is_multiple_of(8)
            || remaining_in_bits < 8
        {
            Self::Bit
        } else if position_in_bits == 0 && remaining_in_bits >= rate_in_bits {
            Self::Block
        } else if position_in_bits.is_multiple_of(64) && remaining_in_bits >= 64
        {
            Self::Lane
        } else {
            Self::Byte
        }
    }

    pub(super) fn len_in_bits(self, rate_in_bits: usize) -> usize {
        match self {
            Self::Bit => 1,
            Self::Byte => 8,
            Self::Lane => 64,
            Self::Block => rate_in_bits,
        }
    }
}

fn xor_unit(state: &mut State, position_in_bits: usize, word: u64) {
    state[position_in_bits / 64] ^= word << (position_in_bits % 64);
}

fn read_unit(state: &State, position_in_bits: usize) -> u64 {
    state[position_in_bits / 64] >> (position_in_bits % 64)
}

pub(super) fn absorb_bit(
    state: &mut State,
    position_in_bits: usize,
    input: &[u8],
    offset_in_bits: usize,
) {
    let bit = (input[offset_in_bits / 8] >> (offset_in_bits % 8)) & 1;
    xor_unit(state, position_in_bits, u64::from(bit));
}

pub(super) fn absorb_byte(
    state: &mut State,
    position_in_bits: usize,
    byte: u8,
) {
    xor_unit(state, position_in_bits, u64::from(byte));
}

pub(super) fn absorb_lane(lane: &mut u64, input: &[u8; 8]) {
    *lane ^= u64::from_le_bytes(*input);
}

pub(super) fn absorb_block(rate_lanes: &mut [u64], input: &[[u8; 8]]) {
    for (lane, bytes) in rate_lanes.iter_mut().zip(input) {
        absorb_lane(lane, bytes);
    }
}

pub(super) fn squeeze_bit(
    state: &State,
    position_in_bits: usize,
    output: &mut [u8],
    offset_in_bits: usize,
) {
    let bit = (read_unit(state, position_in_bits) & 1) as u8;
    let destination = &mut output[offset_in_bits / 8];
    let shift_in_bits = offset_in_bits % 8;
    *destination =
        (*destination & !(1 << shift_in_bits)) | (bit << shift_in_bits);
}

pub(super) fn squeeze_byte(state: &State, position_in_bits: usize) -> u8 {
    read_unit(state, position_in_bits) as u8
}

pub(super) fn squeeze_lane(lane: u64, output: &mut [u8; 8]) {
    *output = lane.to_le_bytes();
}

pub(super) fn squeeze_block(rate_lanes: &[u64], output: &mut [[u8; 8]]) {
    for (&lane, bytes) in rate_lanes.iter().zip(output) {
        squeeze_lane(lane, bytes);
    }
}
