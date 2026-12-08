#![no_std]

//! Portable AES-256 block encryption with two-block semi-fixslicing.
//!
//! Implements FIPS 197 (May 2023), §5.1 and §5.2. In serialized blocks,
//! byte `4 * column + row` is state element `(row, column)` (§3.4,
//! Eqs. (3.6)–(3.7)). Bit `i` of each byte is coefficient `i` in the
//! polynomial representation (§3.2, Eq. (3.1)).
//!
//! The implementation uses safe Rust, fixed-size arrays, and no allocation.
//! See the crate README for the round representation and verification scope.
//! The [GHASH](ghash) and [AES-256-GCM](gcm) modules provide incremental
//! processing for protected internal buffers.

mod fixslice;
pub mod gcm;
pub mod ghash;
mod sbox;

use fixslice::{Planes, pack, unpack};
use sbox::sub_bytes;

const KEY_SIZE_IN_BYTES: usize = 32;
const BLOCK_SIZE_IN_BYTES: usize = 16;
const ROUNDS: usize = 14;

type Block = [u8; BLOCK_SIZE_IN_BYTES];

/// Reusable AES-256 block encryption context with a 480-byte key schedule.
///
/// The context may be moved or shared across execution contexts using normal
/// Rust ownership rules (`Send + Sync`). The caller controls where key material
/// may reside. Construction borrows the caller's key and stores only the packed
/// round keys. Temporary key and state values can occupy registers and stack
/// slots. Ordinary destruction provides no secure erasure guarantee.
pub struct Aes256 {
    round_keys: [Planes; ROUNDS + 1],
}

impl Aes256 {
    /// Expands exactly 32 key bytes in FIPS 197 §5.2 order.
    ///
    /// The input stays caller-owned. This operation is infallible.
    ///
    /// ```
    /// use kytheros_aes::Aes256;
    ///
    /// let cipher = Aes256::new(&[0; 32]);
    /// let mut block = [0; 16];
    /// cipher.encrypt_block(&mut block);
    /// assert_eq!(block, [
    ///     0xdc, 0x95, 0xc0, 0x78, 0xa2, 0x40, 0x89, 0x89,
    ///     0xad, 0x48, 0xa2, 0x14, 0x92, 0x84, 0x20, 0x87,
    /// ]);
    /// ```
    pub fn new(key: &[u8; KEY_SIZE_IN_BYTES]) -> Self {
        // Algorithm 2, steps 2–16. Keep only the last eight conventional
        // words and emit four words at a time into the packed schedule.
        let mut window = core::array::from_fn(|i| {
            key.as_chunks::<BLOCK_SIZE_IN_BYTES>().0[i]
        });
        let mut round_keys = [[0; 8]; ROUNDS + 1];
        let mut rcon = 1u8;
        for (round, packed) in round_keys.iter_mut().enumerate() {
            let [first, second] = &mut window;
            let even = round % 2 == 0;
            let (current, previous) = if even {
                (first, second)
            } else {
                (second, first)
            };
            *packed = pack(current, current);
            if !even {
                fixslice::inverse_shift_rows(packed);
            }
            if round >= ROUNDS - 1 {
                continue;
            }

            let mut word = previous.as_chunks::<4>().0[3];
            if even {
                word.rotate_left(1);
            }
            sub_word(&mut word);
            if even {
                word[0] ^= rcon;
                // §4.2, Eqs. (4.5)–(4.6), and §5.2, Table 5.
                rcon = (rcon << 1) ^ (0x1b & 0u8.wrapping_sub(rcon >> 7));
            }
            for column in current.as_chunks_mut::<4>().0 {
                for (byte, previous) in column.iter_mut().zip(&mut word) {
                    *byte ^= *previous;
                    *previous = *byte;
                }
            }
        }
        Self { round_keys }
    }

    /// Encrypts one caller-owned block in place using the expanded key.
    ///
    /// The second lane processes a zero dummy block and its output is
    /// discarded. Both lanes evaluate independently. This is infallible.
    pub fn encrypt_block(&self, block: &mut Block) {
        self.encrypt_blocks(block, &mut [0; BLOCK_SIZE_IN_BYTES]);
    }

    /// Encrypts two independent caller-owned blocks in place under one key.
    ///
    /// This is the native parallel granularity. No key expansion occurs
    /// during encryption. This operation is infallible.
    pub fn encrypt_blocks(&self, first: &mut Block, second: &mut Block) {
        let mut state = pack(first, second);
        self.encrypt_packed(&mut state, |_, _| {});
        unpack(&mut state, first, second);
    }

    // FIPS 197 §5.1, Algorithm 1. Even boundaries have conventional
    // layout. Odd boundaries have inverse ShiftRows applied to the state.
    // The observer is monomorphized away at the public entry point.
    fn encrypt_packed(
        &self,
        state: &mut Planes,
        mut observe: impl FnMut(usize, &Planes),
    ) {
        add_round_key(state, &self.round_keys[0]);
        observe(0, state);
        for (pair, keys) in
            self.round_keys[1..].as_chunks::<2>().0.iter().enumerate()
        {
            sub_bytes(state);
            fixslice::mix_columns::<true>(state);
            add_round_key(state, &keys[0]);
            observe(2 * pair + 1, state);

            sub_bytes(state);
            fixslice::double_shift_rows(state);
            if pair != ROUNDS / 2 - 1 {
                fixslice::mix_columns::<false>(state);
            }
            add_round_key(state, &keys[1]);
            observe(2 * pair + 2, state);
        }
    }
}

// FIPS 197 §5.1.4, Eq. (5.9). Both operands have the same representation.
fn add_round_key(state: &mut Planes, key: &Planes) {
    for (plane, key_plane) in state.iter_mut().zip(key) {
        *plane ^= key_plane;
    }
}

// FIPS 197 §5.2, Eq. (5.11). Use the low four lanes of the same circuit.
fn sub_word(word: &mut [u8; 4]) {
    let mut planes = [0; 8];
    for (plane, packed) in planes.iter_mut().enumerate() {
        for (lane, byte) in word.iter().enumerate() {
            *packed |= u32::from((byte >> (7 - plane)) & 1) << lane;
        }
    }
    sub_bytes(&mut planes);
    for (lane, byte) in word.iter_mut().enumerate() {
        *byte = 0;
        for packed in planes {
            *byte = (*byte << 1) | ((packed >> lane) as u8 & 1);
        }
    }
}

#[cfg(test)]
mod tests;
