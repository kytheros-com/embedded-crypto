//! Shared FIPS 202 sponge with eager absorption and lazy squeezing.

use crate::{BitSpan, BitSpanMut, State, keccak_f1600};

mod transfer;
use transfer::Transfer;

#[cfg(all(test, not(target_os = "none")))]
mod tests;

#[derive(Clone, Copy)]
pub(crate) enum Domain {
    Hash,
    Extendable,
}

/// The rate is supplied by the private instantiation in each context.
pub(crate) struct Sponge<const RATE_IN_LANES: usize> {
    state: State,
    position_in_bits: usize,
    #[cfg(all(test, not(target_os = "none")))]
    permutations: usize,
}

impl<const RATE_IN_LANES: usize> Sponge<RATE_IN_LANES> {
    const RATE_IN_BITS: usize = RATE_IN_LANES * 64;

    pub(crate) const fn new() -> Self {
        Self {
            state: [0; 25],
            position_in_bits: 0,
            #[cfg(all(test, not(target_os = "none")))]
            permutations: 0,
        }
    }

    #[cfg(all(test, not(target_os = "none")))]
    pub(crate) fn snapshot(&self) -> (&State, usize, usize) {
        (&self.state, self.position_in_bits, self.permutations)
    }

    fn permute(&mut self) {
        keccak_f1600(&mut self.state);
        self.position_in_bits = 0;
        #[cfg(all(test, not(target_os = "none")))]
        {
            self.permutations += 1;
        }
    }

    /// FIPS 202 §4, Algorithm 8, absorption.
    pub(crate) fn absorb(&mut self, span: BitSpan<'_>) {
        let (input, mut offset_in_bits, mut remaining_in_bits) = span.parts();
        while remaining_in_bits != 0 {
            let path = Transfer::select(
                self.position_in_bits,
                offset_in_bits,
                remaining_in_bits,
                Self::RATE_IN_BITS,
            );
            let len_in_bits = path.len_in_bits(Self::RATE_IN_BITS);
            self.absorb_transfer(input, offset_in_bits, path);
            offset_in_bits += len_in_bits;
            remaining_in_bits -= len_in_bits;
        }
    }

    fn absorb_transfer(
        &mut self,
        input: &[u8],
        offset_in_bits: usize,
        path: Transfer,
    ) {
        let position_in_bits = self.position_in_bits;
        let offset_in_bytes = offset_in_bits / 8;
        match path {
            Transfer::Bit => transfer::absorb_bit(
                &mut self.state,
                position_in_bits,
                input,
                offset_in_bits,
            ),
            Transfer::Byte => transfer::absorb_byte(
                &mut self.state,
                position_in_bits,
                input[offset_in_bytes],
            ),
            Transfer::Lane => transfer::absorb_lane(
                &mut self.state[position_in_bits / 64],
                input[offset_in_bytes..].first_chunk::<8>().unwrap(),
            ),
            Transfer::Block => transfer::absorb_block(
                &mut self.state[..RATE_IN_LANES],
                input[offset_in_bytes..][..RATE_IN_LANES * 8]
                    .as_chunks::<8>()
                    .0,
            ),
        }
        self.position_in_bits += path.len_in_bits(Self::RATE_IN_BITS);
        if self.position_in_bits == Self::RATE_IN_BITS {
            self.permute();
        }
    }

    /// FIPS 202 §5.1, Algorithm 9, and §§6.1–6.2.
    ///
    /// The validated suffix holds the domain bits and the first padding
    /// one. If that one fills the block, absorption permutes it eagerly.
    /// The final padding one then belongs to the next block.
    pub(crate) fn finish(&mut self, domain: Domain) {
        let (suffix, len_in_bits): (&[u8], usize) = match domain {
            Domain::Hash => (&[0x06], 3),
            Domain::Extendable => (&[0x1f], 5),
        };
        self.absorb(BitSpan::new(suffix, 0, len_in_bits).unwrap());
        self.state[RATE_IN_LANES - 1] ^= 1 << 63;
        self.permute();
    }

    /// Fixed digests occupy a byte prefix of the initial output block.
    pub(crate) fn digest<const LEN_IN_BYTES: usize>(
        &self,
    ) -> [u8; LEN_IN_BYTES] {
        let mut output = [0; LEN_IN_BYTES];
        let (lanes, tail) = output.as_chunks_mut::<8>();
        transfer::squeeze_block(&self.state[..lanes.len()], lanes);
        if !tail.is_empty() {
            let final_lane = self.state[lanes.len()].to_le_bytes();
            tail.copy_from_slice(&final_lane[..tail.len()]);
        }
        output
    }

    /// FIPS 202 §4, Algorithm 8, squeezing with lazy block renewal.
    pub(crate) fn squeeze(&mut self, span: BitSpanMut<'_>) {
        let (output, mut offset_in_bits, mut remaining_in_bits) = span.parts();
        while remaining_in_bits != 0 {
            if self.position_in_bits == Self::RATE_IN_BITS {
                self.permute();
            }
            let path = Transfer::select(
                self.position_in_bits,
                offset_in_bits,
                remaining_in_bits,
                Self::RATE_IN_BITS,
            );
            let len_in_bits = path.len_in_bits(Self::RATE_IN_BITS);
            self.squeeze_transfer(output, offset_in_bits, path);
            offset_in_bits += len_in_bits;
            remaining_in_bits -= len_in_bits;
        }
    }

    fn squeeze_transfer(
        &mut self,
        output: &mut [u8],
        offset_in_bits: usize,
        path: Transfer,
    ) {
        let position_in_bits = self.position_in_bits;
        let offset_in_bytes = offset_in_bits / 8;
        match path {
            Transfer::Bit => transfer::squeeze_bit(
                &self.state,
                position_in_bits,
                output,
                offset_in_bits,
            ),
            Transfer::Byte => {
                output[offset_in_bytes] =
                    transfer::squeeze_byte(&self.state, position_in_bits);
            }
            Transfer::Lane => transfer::squeeze_lane(
                self.state[position_in_bits / 64],
                output[offset_in_bytes..].first_chunk_mut::<8>().unwrap(),
            ),
            Transfer::Block => transfer::squeeze_block(
                &self.state[..RATE_IN_LANES],
                output[offset_in_bytes..][..RATE_IN_LANES * 8]
                    .as_chunks_mut::<8>()
                    .0,
            ),
        }
        self.position_in_bits += path.len_in_bits(Self::RATE_IN_BITS);
    }
}
