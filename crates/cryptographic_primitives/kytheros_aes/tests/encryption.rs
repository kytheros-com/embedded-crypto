//! Public API verification against NIST vectors and a scalar FIPS oracle.

mod support;

use kytheros_aes::Aes256;

#[test]
fn nist_ecb_aes256_blocks() {
    // SP 800-38A Appendix F.1.5 and NIST AES_Core256.pdf, all four blocks.
    let key = [
        0x603deb1015ca71be2b73aef0857d7781u128.to_be_bytes(),
        0x1f352c073b6108d72d9810a30914dff4u128.to_be_bytes(),
    ];
    let cipher = Aes256::new(key.as_flattened().try_into().unwrap());
    let plaintexts = [
        0x6bc1bee22e409f96e93d7e117393172a,
        0xae2d8a571e03ac9c9eb76fac45af8e51,
        0x30c81c46a35ce411e5fbc1191a0a52ef,
        0xf69f2445df4f9b17ad2b417be66c3710,
    ]
    .map(u128::to_be_bytes);
    let ciphertexts = [
        0xf3eed1bdb5d2a03c064b5a7e3db181f8,
        0x591ccb10d410ed26dc5ba74a31362870,
        0xb6ed21b99ca6f4f9f153e7b1beafed1d,
        0x23304b7a39f9f3ff067d8d8f9e24ecc7,
    ]
    .map(u128::to_be_bytes);
    for (mut block, expected) in plaintexts.into_iter().zip(ciphertexts) {
        cipher.encrypt_block(&mut block);
        assert_eq!(block, expected);
    }
    for i in [0, 2] {
        let (mut a, mut b) = (plaintexts[i], plaintexts[i + 1]);
        cipher.encrypt_blocks(&mut a, &mut b);
        assert_eq!([a, b], [ciphertexts[i], ciphertexts[i + 1]]);
    }
}

#[test]
fn scalar_reference_and_lane_independence() {
    let mut key_seed = 0x65a4_0cef_332e_9121;
    let mut data_seed = 0xa39f_7b1f_d102_89c5;
    for case in 0..256 {
        let key = support::sample(&mut key_seed);
        let cipher = Aes256::new(&key);
        for [a, b] in [
            [[0; 16], [case as u8; 16]],
            [
                support::sample(&mut data_seed),
                support::sample(&mut data_seed),
            ],
        ] {
            let expected =
                [support::encrypt(&key, a), support::encrypt(&key, b)];
            let (mut x, mut y) = (a, b);
            cipher.encrypt_block(&mut x);
            cipher.encrypt_block(&mut y);
            assert_eq!([x, y], expected, "single, case {case}");

            (x, y) = (a, b);
            cipher.encrypt_blocks(&mut x, &mut y);
            assert_eq!([x, y], expected, "pair, case {case}");

            (x, y) = (b, a);
            cipher.encrypt_blocks(&mut x, &mut y);
            assert_eq!([y, x], expected, "swapped, case {case}");

            (x, y) = (a, b.map(|byte| !byte));
            cipher.encrypt_blocks(&mut x, &mut y);
            assert_eq!(x, expected[0], "first lane, case {case}");

            (x, y) = (a.map(|byte| !byte), b);
            cipher.encrypt_blocks(&mut x, &mut y);
            assert_eq!(y, expected[1], "second lane, case {case}");
        }
    }
}

#[test]
fn fips_197_appendix_c3() {
    // FIPS 197 (2001), Appendix C.3, AES-256 forward cipher.
    let key = core::array::from_fn(|i| i as u8);
    let mut block = 0x00112233445566778899aabbccddeeffu128.to_be_bytes();
    Aes256::new(&key).encrypt_block(&mut block);
    assert_eq!(block, 0x8ea2b7ca516745bfeafc49904b496089u128.to_be_bytes());
}

#[test]
fn nist_aesavs_repeated_bytes() {
    // KAT_AES.zip, ECBVarKey256.rsp, [ENCRYPT] COUNT = 0.
    let mut key = [0; 32];
    key[0] = 0x80;
    let mut zeros = [0; 16];
    Aes256::new(&key).encrypt_block(&mut zeros);
    assert_eq!(zeros, 0xe35a6dcb19b201a01ebcfa8aa22b5759u128.to_be_bytes());

    // KAT_AES.zip, ECBVarTxt256.rsp, [ENCRYPT] COUNT = 127.
    let mut ones = [0xff; 16];
    Aes256::new(&[0; 32]).encrypt_block(&mut ones);
    assert_eq!(ones, 0xacdace8078a32b1a182bfa4987ca1347u128.to_be_bytes());
}
