//! Packing and linear maps for the two-block semi-fixsliced representation.
//!
//! Plane `p` holds byte bit `7 - p`. Within each plane, bit
//! `8 * row + 7 - 2 * column - lane` represents one byte from the FIPS 197
//! state at (row, column). Lane 0 is the first block. A byte within a plane
//! therefore holds one row of both blocks. Odd boundaries use the same
//! layout with column coordinates transformed by inverse ShiftRows.

// Packing and row permutations adapted from aes_encrypt.c,
// aes_keyschedule.c and internal-aes.h in opt32/fixslicing,
// revision 368cb107c2bda158a277cd34b77d1d5a1c4d6e4b.
// Copyright (c) 2020 Alexandre Adomnicai, NTU, Singapore
// alexandre.adomnicai@ntu.edu.sg
// See LICENSE-MIT.

use super::Block;

pub(super) type Planes = [u32; 8];

fn transpose_stage<const GROUP_WORDS: usize>(state: &mut Planes, mask: u32) {
    let shift_in_bits = GROUP_WORDS / 2;
    for group in state.as_chunks_mut::<GROUP_WORDS>().0 {
        let (low, high) = group.split_at_mut(shift_in_bits);
        for (low, high) in low.iter_mut().zip(high) {
            let swap = (*low ^ (*high >> shift_in_bits)) & mask;
            *low ^= swap;
            *high ^= swap << shift_in_bits;
        }
    }
}

pub(super) fn pack(first: &Block, second: &Block) -> Planes {
    let mut state = [0; 8];
    for (pair, (first, second)) in state.as_chunks_mut::<2>().0.iter_mut().zip(
        first
            .as_chunks::<4>()
            .0
            .iter()
            .zip(second.as_chunks::<4>().0),
    ) {
        pair[0] = u32::from_le_bytes(*first);
        pair[1] = u32::from_le_bytes(*second);
    }
    transpose_stage::<2>(&mut state, 0x5555_5555);
    transpose_stage::<4>(&mut state, 0x3333_3333);
    transpose_stage::<8>(&mut state, 0x0f0f_0f0f);
    state
}

pub(super) fn unpack(
    state: &mut Planes,
    first: &mut Block,
    second: &mut Block,
) {
    transpose_stage::<8>(state, 0x0f0f_0f0f);
    transpose_stage::<4>(state, 0x3333_3333);
    transpose_stage::<2>(state, 0x5555_5555);
    for (pair, (first, second)) in state.as_chunks::<2>().0.iter().zip(
        first
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(second.as_chunks_mut::<4>().0),
    ) {
        *first = pair[0].to_le_bytes();
        *second = pair[1].to_le_bytes();
    }
}

fn swap_within(word: u32, mask: u32, shift_in_bits: u32) -> u32 {
    let swap = (word ^ (word >> shift_in_bits)) & mask;
    word ^ swap ^ (swap << shift_in_bits)
}

// FIPS 197 §5.1.2, Eq. (5.5), applied twice. Only odd rows move.
pub(super) fn double_shift_rows(state: &mut Planes) {
    for plane in state {
        *plane = swap_within(*plane, 0x0f00_0f00, 4);
    }
}

// Inverse of FIPS 197 §5.1.2, Eq. (5.5), for odd round keys.
pub(super) fn inverse_shift_rows(state: &mut Planes) {
    for plane in state {
        *plane = swap_within(*plane, 0x0c0f_0300, 4);
        *plane = swap_within(*plane, 0x3300_3300, 2);
    }
}

fn next_row<const SHIFTED: bool>(word: u32) -> u32 {
    let word = if SHIFTED {
        // Conjugate the row rotation by ShiftRows. Move each column
        // pair two bits left within each row byte before rotating rows.
        ((word & 0x3f3f_3f3f) << 2) | ((word >> 6) & 0x0303_0303)
    } else {
        word
    };
    word.rotate_right(8)
}

// Let R select the following row in the active column representation.
// FIPS 197 §5.1.3, Eq. (5.8) is
// R(x) XOR R²(x XOR R(x)) XOR xtime(x XOR R(x)).
pub(super) fn mix_columns<const SHIFTED: bool>(state: &mut Planes) {
    let next = state.map(next_row::<SHIFTED>);
    let [d7, d6, d5, d4, d3, d2, d1, d0] =
        core::array::from_fn(|plane| state[plane] ^ next[plane]);
    let doubled = [d6, d5, d4, d3 ^ d7, d2 ^ d7, d1, d0 ^ d7, d7];
    for ((plane, next), doubled) in state.iter_mut().zip(next).zip(doubled) {
        let opposite = (*plane ^ next).rotate_right(16);
        let opposite = if SHIFTED {
            ((opposite & 0x0f0f_0f0f) << 4) | ((opposite >> 4) & 0x0f0f_0f0f)
        } else {
            opposite
        };
        *plane = next ^ opposite ^ doubled;
    }
}
