//! Boyar–Peralta–Calik Boolean circuit for FIPS 197 §5.1.1, Eq. (5.2).
//!
//! Plane 0 is the most significant bit, plane 7 the least significant.
//! Each word bit is an independent S-box input. The output complements
//! implement the affine constant and stay in this function for SubWord reuse.

// Copyright (c) 2020 Alexandre Adomnicai, NTU, Singapore
// alexandre.adomnicai@ntu.edu.sg
// Adapted from opt32/fixslicing/aes_encrypt.c (October 2020),
// revision 368cb107c2bda158a277cd34b77d1d5a1c4d6e4b. See LICENSE-MIT.

pub(super) fn sub_bytes(state: &mut [u32; 8]) {
    let mut t0 = state[3] ^ state[5];
    let mut t1 = state[0] ^ state[6];
    let mut t2 = t1 ^ t0;
    let mut t3 = state[4] ^ t2;
    let mut t4 = t3 ^ state[5];
    let mut t5 = t2 & t4;
    let mut t6 = t4 ^ state[7];
    let mut t7 = t3 ^ state[1];
    let t8 = state[0] ^ state[3];
    let t9 = t7 ^ t8;
    let mut t10 = t8 & t9;
    let mut t11 = state[7] ^ t9;
    let mut t12 = state[0] ^ state[5];
    let mut t13 = state[1] ^ state[2];
    let mut t14 = t4 ^ t13;
    let mut t15 = t14 ^ t9;
    let mut t16 = t0 & t15;
    let mut t17 = t16 ^ t10;
    state[1] = t14 ^ t12;
    state[2] = t12 & t14;
    state[2] ^= t10;
    state[4] = t13 ^ t9;
    state[5] = t1 ^ state[4];
    t3 = t1 & state[4];
    t10 = state[0] ^ state[4];
    t13 ^= state[7];
    state[3] ^= t13;
    t16 = state[3] & state[7];
    t16 ^= t5;
    t16 ^= state[2];
    state[1] ^= t16;
    state[0] ^= t13;
    t16 = state[0] & t11;
    t16 ^= t3;
    state[2] ^= t16;
    state[2] ^= t10;
    state[6] ^= t13;
    t10 = state[6] & t13;
    t3 ^= t10;
    t3 ^= t17;
    state[5] ^= t3;
    t3 = state[6] ^ t12;
    t10 = t3 & t6;
    t5 ^= t10;
    t5 ^= t7;
    t5 ^= t17;
    t7 = t5 & state[5];
    t10 = state[2] ^ t7;
    t7 ^= state[1];
    t5 ^= state[1];
    t16 = t5 & t10;
    state[1] ^= t16;
    t17 = state[1] & state[0];
    t11 &= state[1];
    t16 = state[5] ^ state[2];
    t7 &= t16;
    t7 ^= state[2];
    t16 = t10 ^ t7;
    state[2] &= t16;
    t10 ^= state[2];
    t10 &= state[1];
    t5 ^= t10;
    t10 = state[1] ^ t5;
    state[4] &= t10;
    t11 ^= state[4];
    t1 &= t10;
    state[6] &= t5;
    t10 = t5 & t13;
    state[4] ^= t10;
    state[5] ^= t7;
    state[2] ^= state[5];
    state[5] = t5 ^ state[2];
    t5 = state[5] & t14;
    t10 = state[5] & t12;
    t12 = t7 ^ state[2];
    t4 &= t12;
    t2 &= t12;
    t3 &= state[2];
    state[2] &= t6;
    state[2] ^= t4;
    t13 = state[4] ^ state[2];
    state[3] &= t7;
    state[1] ^= t7;
    state[5] ^= state[1];
    t6 = state[5] & t15;
    state[4] ^= t6;
    t0 &= state[5];
    state[5] = state[1] & t9;
    state[5] ^= state[4];
    state[1] &= t8;
    t6 = state[1] ^ state[5];
    t0 ^= state[1];
    state[1] = t3 ^ t0;
    t15 = state[1] ^ state[3];
    t2 ^= state[1];
    state[0] = t2 ^ state[5];
    state[3] = t2 ^ t13;
    state[1] = state[3] ^ state[5];
    state[1] = !state[1];
    t0 ^= state[6];
    state[5] = t7 & state[7];
    t14 = t4 ^ state[5];
    state[6] = t1 ^ t14;
    state[6] ^= t5;
    state[6] ^= state[4];
    state[2] = t17 ^ state[6];
    state[5] = t15 ^ state[2];
    state[2] ^= t6;
    state[2] ^= t10;
    state[2] = !state[2];
    t14 ^= t11;
    t0 ^= t14;
    state[6] ^= t0;
    state[6] = !state[6];
    state[7] = t1 ^ t0;
    state[7] = !state[7];
    state[4] = t14 ^ state[3];
}
