//! Test-only scalar oracle derived from FIPS 197.

pub fn multiply(a: u8, b: u8) -> u8 {
    // Carryless multiplication followed by polynomial long division.
    let mut product = 0u16;
    for bit in 0..8 {
        if b & (1 << bit) != 0 {
            product ^= u16::from(a) << bit;
        }
    }
    for bit in (8..15).rev() {
        if product & (1 << bit) != 0 {
            product ^= 0x11b << (bit - 8);
        }
    }
    product as u8
}

pub fn sbox(value: u8) -> u8 {
    // Raise to 254 in GF(2^8), including 0 -> 0.
    let mut inverse = 1;
    let mut factor = value;
    for bit in 0..8 {
        if 254 & (1 << bit) != 0 {
            inverse = multiply(inverse, factor);
        }
        factor = multiply(factor, factor);
    }
    inverse
        ^ inverse.rotate_left(1)
        ^ inverse.rotate_left(2)
        ^ inverse.rotate_left(3)
        ^ inverse.rotate_left(4)
        ^ 0x63
}

pub fn shift_rows(block: [u8; 16], times: usize) -> [u8; 16] {
    core::array::from_fn(|i| {
        let (row, column) = (i % 4, i / 4);
        block[4 * ((column + times * row) % 4) + row]
    })
}

pub fn mix_columns(state: &mut [u8; 16]) {
    let matrix = [[2, 3, 1, 1], [1, 2, 3, 1], [1, 1, 2, 3], [3, 1, 1, 2]];
    for column in state.as_chunks_mut::<4>().0 {
        let input = *column;
        for (dest, coefficients) in column.iter_mut().zip(matrix) {
            *dest = coefficients
                .into_iter()
                .zip(input)
                .fold(0, |sum, (a, b)| sum ^ multiply(a, b));
        }
    }
}

pub fn expand(key: &[u8; 32]) -> [[u8; 4]; 60] {
    let mut words = [[0; 4]; 60];
    words[..8].copy_from_slice(key.as_chunks::<4>().0);
    for index in 8..60 {
        let mut temp = words[index - 1];
        match index % 8 {
            0 => {
                temp = [temp[1], temp[2], temp[3], temp[0]].map(sbox);
                temp[0] ^= 1 << (index / 8 - 1);
            }
            4 => temp = temp.map(sbox),
            _ => {}
        }
        words[index] = core::array::from_fn(|i| words[index - 8][i] ^ temp[i]);
    }
    words
}

pub fn encrypt(key: &[u8; 32], mut block: [u8; 16]) -> [u8; 16] {
    for (round, words) in expand(key).as_chunks::<4>().0.iter().enumerate() {
        if round != 0 {
            block = shift_rows(block.map(sbox), 1);
            if round != 14 {
                mix_columns(&mut block);
            }
        }
        for (byte, key_byte) in block.iter_mut().zip(words.as_flattened()) {
            *byte ^= key_byte;
        }
    }
    block
}

pub fn sample<const N: usize>(seed: &mut u64) -> [u8; N] {
    core::array::from_fn(|_| {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 56) as u8
    })
}
