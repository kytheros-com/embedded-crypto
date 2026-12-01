//! Internal representation and round-boundary verification.

#[path = "../tests/support/mod.rs"]
mod support;

use super::*;

fn unpacked(mut state: Planes) -> [Block; 2] {
    let (mut a, mut b) = ([0; 16], [0; 16]);
    unpack(&mut state, &mut a, &mut b);
    [a, b]
}

#[test]
fn sbox_scalar_and_packed_exhaustive() {
    let mut seen = [false; 256];
    for byte in 0..=255u8 {
        let expected = support::sbox(byte);
        assert!(!core::mem::replace(&mut seen[usize::from(expected)], true));
        let mut word = [byte; 4];
        sub_word(&mut word);
        assert_eq!(word, [expected; 4]);

        // Every input value occurs in every lane and position.
        let a = core::array::from_fn(|i| byte.wrapping_add(i as u8));
        let b = core::array::from_fn(|i| !byte.wrapping_add(i as u8));
        check_packed_sbox(a, b);
    }
    check_packed_sbox([0x55; 16], [0xaa; 16]);
    let mut seed = 0x479c_6a33_3bed_e874;
    for _ in 0..64 {
        check_packed_sbox(
            support::sample(&mut seed),
            support::sample(&mut seed),
        );
    }
}

fn check_packed_sbox(a: Block, b: Block) {
    let mut state = pack(&a, &b);
    sub_bytes(&mut state);
    assert_eq!(
        unpacked(state),
        [a.map(support::sbox), b.map(support::sbox)]
    );
}

#[test]
fn basis_vectors_for_packing_and_linear_maps() {
    for lane in 0..2 {
        for i in 0..16 {
            for bit in 0..8 {
                let mut blocks = [[0; 16]; 2];
                blocks[lane][i] = 1 << bit;
                let state = pack(&blocks[0], &blocks[1]);
                let mut expected = [0; 8];
                expected[7 - bit] = 1 << (8 * (i % 4) + 7 - 2 * (i / 4) - lane);
                assert_eq!(state, expected);
                assert_eq!(unpacked(state), blocks);
                check_packed_sbox(blocks[0], blocks[1]);
                check_packed_sbox(blocks[0].map(|b| !b), blocks[1].map(|b| !b));

                let mut odd = state;
                fixslice::inverse_shift_rows(&mut odd);
                assert_eq!(
                    unpacked(odd),
                    blocks.map(|b| support::shift_rows(b, 3))
                );
                let mut twice = state;
                fixslice::double_shift_rows(&mut twice);
                assert_eq!(
                    unpacked(twice),
                    blocks.map(|b| support::shift_rows(b, 2))
                );
                fixslice::double_shift_rows(&mut twice);
                assert_eq!(twice, state);

                let expected = blocks.map(|mut b| {
                    support::mix_columns(&mut b);
                    b
                });
                let mut even = state;
                fixslice::mix_columns::<false>(&mut even);
                assert_eq!(unpacked(even), expected);
                fixslice::mix_columns::<true>(&mut odd);
                assert_eq!(
                    unpacked(odd),
                    expected.map(|b| support::shift_rows(b, 3))
                );
            }
        }
    }
}

const NIST_KEY: [[u8; 16]; 2] = [
    0x603deb1015ca71be2b73aef0857d7781u128.to_be_bytes(),
    0x1f352c073b6108d72d9810a30914dff4u128.to_be_bytes(),
];

#[test]
fn storage_and_published_key_schedule() {
    assert_eq!(core::mem::size_of::<Aes256>(), 480);
    // FIPS 197-upd1 Appendix A.3, w[0] through w[59].
    let published = [
        0x603deb1015ca71be2b73aef0857d7781,
        0x1f352c073b6108d72d9810a30914dff4,
        0x9ba354118e6925afa51a8b5f2067fcde,
        0xa8b09c1a93d194cdbe49846eb75d5b9a,
        0xd59aecb85bf3c917fee94248de8ebe96,
        0xb5a9328a2678a647983122292f6c79b3,
        0x812c81addadf48ba24360af2fab8b464,
        0x98c5bfc9bebd198e268c3ba709e04214,
        0x68007bacb2df331696e939e46c518d80,
        0xc814e20476a9fb8a5025c02d59c58239,
        0xde1369676ccc5a71fa2563959674ee15,
        0x5886ca5d2e2f31d77e0af1fa27cf73c3,
        0x749c47ab18501ddae2757e4f7401905a,
        0xcafaaae3e4d59b349adf6acebd10190d,
        0xfe4890d1e6188d0b046df344706c631e,
    ]
    .map(u128::to_be_bytes);
    let key = NIST_KEY.as_flattened().try_into().unwrap();
    let context = Aes256::new(key);
    assert_eq!(
        support::expand(key).as_flattened(),
        published.as_flattened()
    );
    for (round, (packed, expected)) in
        context.round_keys.into_iter().zip(published).enumerate()
    {
        let canonical =
            unpacked(packed).map(|b| support::shift_rows(b, round % 2));
        assert_eq!(canonical, [expected; 2], "round key {round}");
    }
}

#[test]
fn published_round_boundaries() {
    // AES_Core256.pdf, first encryption block, every KeyAddition state.
    let context = Aes256::new(NIST_KEY.as_flattened().try_into().unwrap());
    let input = 0x6bc1bee22e409f96e93d7e117393172au128.to_be_bytes();
    let expected = [
        0x0bfc55f23b8aee28c24ed0e1f6ee60ab,
        0xd9103fb0cc3ffe1cd7c6a27096ad6e41,
        0xd7b1fe1ca70ccd8cf426458eb4ff38a6,
        0xe7cfdcd0b2ed8efa3e68ecd1519e5451,
        0x063cc23daa5e6bcb37f19b52c5459511,
        0x15c8b06890d4966d3f07bde92186cad6,
        0x679d65837ff7ca21d9c5aab6b63bb83c,
        0x7694375470609aeac14c6ab64dc06870,
        0x20d464940e33a1c9aecc4659216bf5b8,
        0xd5bc96872287aa859c27a187993515d2,
        0x66dddd3650208e64fbf0b2df45a81fdb,
        0x7220f0e1c2217a64bf81606e248d578e,
        0x214f6a74e5789109da0bed009fa80448,
        0xf3c9b7b250c53ba26a10f8f56523fab8,
        0xf3eed1bdb5d2a03c064b5a7e3db181f8,
    ]
    .map(u128::to_be_bytes);
    let mut visited = 0;
    context.encrypt_packed(&mut pack(&input, &input), |round, packed| {
        assert_eq!(round, visited);
        let states =
            unpacked(*packed).map(|b| support::shift_rows(b, round % 2));
        assert_eq!(states, [expected[round]; 2], "round {round}");
        visited += 1;
    });
    assert_eq!(visited, expected.len());
    assert_eq!(
        support::encrypt(NIST_KEY.as_flattened().try_into().unwrap(), input),
        expected[14]
    );
}
