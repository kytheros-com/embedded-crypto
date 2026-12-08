//! Bit-array implementation of FIPS 202 §§3.1–3.3 for host tests.

use crate::State;

// Coordinate access is [y][x][z]. The only state encoding boundary is
// the conversion to and from canonical lanes.
pub(super) type Bits = [[[bool; 64]; 5]; 5];

pub(super) fn decode(state: &State) -> Bits {
    core::array::from_fn(|y| {
        core::array::from_fn(|x| {
            core::array::from_fn(|z| state[5 * y + x] & (1 << z) != 0)
        })
    })
}

pub(super) fn encode(bits: &Bits) -> State {
    core::array::from_fn(|lane| {
        bits[lane / 5][lane % 5]
            .iter()
            .enumerate()
            .map(|(z, &bit)| u64::from(bit) << z)
            .sum()
    })
}

pub(super) fn theta(input: &Bits) -> Bits {
    let column_parity =
        |x: usize, z: usize| (0..5).fold(false, |p, y| p ^ input[y][x][z]);
    core::array::from_fn(|y| {
        core::array::from_fn(|x| {
            core::array::from_fn(|z| {
                input[y][x][z]
                    ^ column_parity((x + 4) % 5, z)
                    ^ column_parity((x + 1) % 5, (z + 63) % 64)
            })
        })
    })
}

pub(super) fn rho(input: &Bits, offsets: &[u8; 25]) -> Bits {
    core::array::from_fn(|y| {
        core::array::from_fn(|x| {
            let offset_in_bits = usize::from(offsets[5 * y + x]);
            core::array::from_fn(|z| {
                input[y][x][(z + 64 - offset_in_bits) % 64]
            })
        })
    })
}

pub(super) fn pi(input: &Bits) -> Bits {
    core::array::from_fn(|y| {
        core::array::from_fn(|x| input[x][(x + 3 * y) % 5])
    })
}

pub(super) fn chi(input: &Bits) -> Bits {
    core::array::from_fn(|y| {
        core::array::from_fn(|x| {
            core::array::from_fn(|z| {
                // Flip when the next position is clear and its successor
                // is set, using only scalar Boolean decisions.
                if !input[y][(x + 1) % 5][z] && input[y][(x + 2) % 5][z] {
                    !input[y][x][z]
                } else {
                    input[y][x][z]
                }
            })
        })
    })
}

pub(super) fn round(input: &Bits, offsets: &[u8; 25], constant: u64) -> Bits {
    let mut output = chi(&pi(&rho(&theta(input), offsets)));
    for (z, bit) in output[0][0].iter_mut().enumerate() {
        if constant & (1 << z) != 0 {
            *bit = !*bit;
        }
    }
    output
}
