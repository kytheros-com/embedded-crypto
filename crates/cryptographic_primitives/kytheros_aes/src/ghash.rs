//! Incremental GHASH (SP 800-38D §§6.3–6.4, Algorithms 1 and 2).
//!
//! The most significant bit of byte 0 is the coefficient of x^0, and
//! the least significant bit of byte 15 is the coefficient of x^127.
//! The field identity is therefore `80 00 … 00` in serialized bytes.

type Block = [u8; 16];
type Words = [u32; 4];

fn decode(block: &Block) -> Words {
    let words = block.as_chunks::<4>().0;
    core::array::from_fn(|i| u32::from_be_bytes(words[i]))
}

fn encode(words: Words) -> Block {
    let mut block = [0; 16];
    for (dest, word) in block.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *dest = word.to_be_bytes();
    }
    block
}

// Keep LLVM from lowering select-by-mask into conditional loads or
// branches. Inspect output for each supported compiler configuration.
fn bit_mask(bit: u32) -> u32 {
    core::hint::black_box(0u32.wrapping_sub(bit))
}

fn times_x([a, b, c, d]: Words) -> Words {
    let reduction = bit_mask(d & 1) & 0xe100_0000;
    [
        (a >> 1) ^ reduction,
        (b >> 1) | (a << 31),
        (c >> 1) | (b << 31),
        (d >> 1) | (c << 31),
    ]
}

fn times_x4([a, b, c, d]: Words) -> Words {
    // Each outgoing bit contributes 0xe100_0000 shifted right by
    // 3, 2, 1 or 0. Distribute those four XORs across the nibble.
    let carry = d & 0xf;
    let reduction =
        (carry << 28) ^ (carry << 27) ^ (carry << 26) ^ (carry << 21);
    [
        (a >> 4) ^ reduction,
        (b >> 4) | (a << 28),
        (c >> 4) | (b << 28),
        (d >> 4) | (c << 28),
    ]
}

fn powers(h: Words) -> [Words; 4] {
    let xh = times_x(h);
    let x2h = times_x(xh);
    [h, xh, x2h, times_x(x2h)]
}

fn product(x: Words, [h, xh, x2h, x3h]: &[Words; 4]) -> Words {
    let mut z = [0; 4];
    // Horner evaluation from high to low polynomial degree. Each nibble
    // selects all four terms with masks and fixed-address loads.
    for mut word in x.into_iter().rev() {
        for _ in 0..8 {
            let m0 = bit_mask((word >> 3) & 1);
            let m1 = bit_mask((word >> 2) & 1);
            let m2 = bit_mask((word >> 1) & 1);
            let m3 = bit_mask(word & 1);
            z = times_x4(z);
            for (i, limb) in z.iter_mut().enumerate() {
                *limb ^=
                    (h[i] & m0) ^ (xh[i] & m1) ^ (x2h[i] & m2) ^ (x3h[i] & m3);
            }
            word >>= 4;
        }
    }
    z
}

/// Multiplies two field elements in SP 800-38D block order.
pub fn multiply(x: &Block, y: &Block) -> Block {
    encode(product(decode(x), &powers(decode(y))))
}

/// Incremental keyed GHASH accumulator with explicit zero-padding boundaries.
///
/// The subkey, accumulator and partial data are sensitive. Ordinary Rust
/// destruction provides no secure erasure guarantee.
pub struct Ghash {
    powers: [Words; 4],
    accumulator: Words,
    partial: Block,
    used_in_bytes: usize,
}

impl Ghash {
    /// Starts with the supplied subkey and a zero accumulator.
    pub fn new(h: &Block) -> Self {
        Self {
            powers: powers(decode(h)),
            accumulator: [0; 4],
            partial: [0; 16],
            used_in_bytes: 0,
        }
    }

    /// Appends bytes, processing full blocks and retaining any remainder.
    pub fn update(&mut self, mut input: &[u8]) {
        if self.used_in_bytes != 0 {
            let count_in_bytes = input.len().min(16 - self.used_in_bytes);
            let end_in_bytes = self.used_in_bytes + count_in_bytes;
            self.partial[self.used_in_bytes..end_in_bytes]
                .copy_from_slice(&input[..count_in_bytes]);
            self.used_in_bytes = end_in_bytes;
            if end_in_bytes != 16 {
                return;
            }
            self.absorb(decode(&self.partial));
            self.used_in_bytes = 0;
            input = &input[count_in_bytes..];
        }
        let (blocks, tail) = input.as_chunks::<16>();
        for block in blocks {
            self.absorb(decode(block));
        }
        self.partial[..tail.len()].copy_from_slice(tail);
        self.used_in_bytes = tail.len();
    }

    /// Pads an incomplete domain with zeros. An aligned domain adds no block.
    pub fn pad_domain(&mut self) {
        if self.used_in_bytes != 0 {
            self.partial[self.used_in_bytes..].fill(0);
            self.absorb(decode(&self.partial));
            self.used_in_bytes = 0;
        }
    }

    /// Pads the last domain and consumes the accumulator.
    pub fn finalize(mut self) -> Block {
        self.pad_domain();
        self.digest()
    }

    pub(super) fn digest(&self) -> Block {
        debug_assert_eq!(self.used_in_bytes, 0);
        encode(self.accumulator)
    }

    fn absorb(&mut self, block: Words) {
        for (limb, input) in self.accumulator.iter_mut().zip(block) {
            *limb ^= input;
        }
        self.accumulator = product(self.accumulator, &self.powers);
    }
}
