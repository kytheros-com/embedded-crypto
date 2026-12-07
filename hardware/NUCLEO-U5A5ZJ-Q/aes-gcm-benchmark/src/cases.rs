//! Measurement matrix and per-sample result checks.

use kytheros_aes::{
    Aes256,
    gcm::{Decryptor, Encryptor},
    ghash::{Ghash, multiply},
};

use crate::{
    marginal,
    platform::Timer,
    results::{Record, Results, SAMPLES},
    vectors::{AAD, AES_CT, AES_CT2, AES_KEY, AES_PT, AES_PT2, PRODUCT},
};

const LENGTHS_IN_BYTES: [usize; 10] =
    [0, 16, 64, 128, 256, 512, 1024, 1500, 4096, 16384];
const PAIRS: u32 = 32;

const _: () = {
    assert!(core::mem::size_of::<Aes256>() == 480);
    assert!(core::mem::size_of::<Ghash>() == 100);
    assert!(core::mem::size_of::<Encryptor<'static>>() == 176);
    assert!(core::mem::size_of::<Decryptor<'static>>() == 176);
};

pub fn run(
    results: &mut Results,
    timer: &mut Timer,
    message: &mut [u8],
    ciphertext: &mut [u8],
    quarantine: &mut [u8],
) {
    if marginal::ENABLED {
        empty(results, timer);
        for length_in_bytes in marginal::LENGTHS_IN_BYTES {
            gcm(
                results,
                timer,
                &mut message[..length_in_bytes],
                &mut ciphertext[..length_in_bytes],
                &mut quarantine[..length_in_bytes],
                &[],
                0,
            );
        }
        return;
    }
    primitives(results, timer);
    for length_in_bytes in LENGTHS_IN_BYTES {
        let message = &mut message[..length_in_bytes];
        let ciphertext = &mut ciphertext[..length_in_bytes];
        let quarantine = &mut quarantine[..length_in_bytes];
        fill(message);
        hash(results, timer, message);
        for aad in [&AAD[..0], &AAD[..]] {
            for update_in_bytes in [0, 7] {
                gcm(
                    results,
                    timer,
                    message,
                    ciphertext,
                    quarantine,
                    aad,
                    update_in_bytes,
                );
            }
        }
    }
}

fn empty(results: &mut Results, timer: &mut Timer) {
    let mut record = Record::new(0, 0, 0, 0, 1);
    for _ in 0..SAMPLES {
        results.measure(&mut record, timer, &mut || {});
    }
    results.push(record, true);
}

fn primitives(results: &mut Results, timer: &mut Timer) {
    let key = core::hint::black_box(&AES_KEY);
    let aes = Aes256::new(key);
    let mut records = [
        Record::new(0, 0, 0, 0, 1),
        Record::new(1, 0, 0, 0, 1),
        Record::new(2, 16, 0, 0, 1),
        Record::new(3, 32, 0, 0, 1),
        Record::new(4, 32 * PAIRS as usize, 0, 0, PAIRS),
        Record::new(5, 16, 0, 0, 1),
    ];
    let mut correct = [true; 6];
    let mut expected_pair = (AES_PT, AES_PT2);
    for _ in 0..PAIRS {
        aes.encrypt_block(&mut expected_pair.0);
        aes.encrypt_block(&mut expected_pair.1);
    }
    for _ in 0..SAMPLES {
        results.measure(&mut records[0], timer, &mut || {});
        let mut expanded = None;
        results.measure(&mut records[1], timer, &mut || {
            expanded = Some(Aes256::new(key));
        });
        let mut block = AES_PT;
        expanded.unwrap().encrypt_block(&mut block);
        correct[1] &= block == AES_CT;

        let mut block = AES_PT;
        results.measure(&mut records[2], timer, &mut || {
            aes.encrypt_block(&mut block)
        });
        correct[2] &= block == AES_CT;

        let mut pair = (AES_PT, AES_PT2);
        results.measure(&mut records[3], timer, &mut || {
            aes.encrypt_blocks(&mut pair.0, &mut pair.1);
        });
        correct[3] &= pair == (AES_CT, AES_CT2);

        let mut pair = (AES_PT, AES_PT2);
        results.measure(&mut records[4], timer, &mut || {
            for _ in 0..PAIRS {
                aes.encrypt_blocks(&mut pair.0, &mut pair.1);
            }
        });
        correct[4] &= pair == expected_pair;

        let mut product = [0; 16];
        let input = core::hint::black_box(&AES_PT);
        results.measure(&mut records[5], timer, &mut || {
            product = multiply(input, &AES_CT);
        });
        correct[5] &= product == PRODUCT;
    }
    for (record, correct) in records.into_iter().zip(correct) {
        results.push(record, correct);
    }
}

fn hash(results: &mut Results, timer: &mut Timer, message: &[u8]) {
    let mut reference = Ghash::new(&AES_CT);
    reference.update(message);
    let expected = reference.finalize();
    for update_in_bytes in [0, 7] {
        let mut update = Record::new(6, message.len(), 0, update_in_bytes, 1);
        let mut finalization =
            Record::new(7, message.len(), 0, update_in_bytes, 1);
        let mut correct = true;
        for _ in 0..SAMPLES {
            let mut hash = Ghash::new(&AES_CT);
            results.measure(&mut update, timer, &mut || {
                for chunk in chunks(message, update_in_bytes) {
                    hash.update(chunk);
                }
            });
            let mut hash = Some(hash);
            let mut digest = [0; 16];
            results.measure(&mut finalization, timer, &mut || {
                digest = hash.take().unwrap().finalize();
            });
            correct &= digest == expected;
        }
        results.push(update, correct);
        results.push(finalization, correct);
    }
}

fn gcm(
    results: &mut Results,
    timer: &mut Timer,
    message: &mut [u8],
    ciphertext: &mut [u8],
    quarantine: &mut [u8],
    aad: &[u8],
    update_in_bytes: usize,
) {
    let key = core::hint::black_box(&AES_KEY);
    let aes = Aes256::new(key);
    let iv = &crate::vectors::IV;

    // Untimed contiguous reference using the same primitive. Published
    // fixtures independently anchor correctness before entering this matrix.
    fill(ciphertext);
    let mut enc = Encryptor::new(&aes, iv);
    enc.update_aad(aad).unwrap();
    enc.encrypt_in_place(ciphertext).unwrap();
    let expected = enc.finalize().unwrap();

    let mut records: [Record; 10] = core::array::from_fn(|i| {
        Record::new(8 + i as u32, message.len(), aad.len(), update_in_bytes, 1)
    });
    let mut correct = true;
    for _ in 0..SAMPLES {
        fill(message);
        let mut enc = if marginal::ENABLED {
            let mut enc = Encryptor::new(&aes, iv);
            add_aad(&mut enc, aad);
            enc
        } else {
            let mut enc = None;
            results.measure(&mut records[0], timer, &mut || {
                enc = Some(Encryptor::new(&aes, iv));
            });
            let mut enc = enc.unwrap();
            results.measure(&mut records[1], timer, &mut || {
                add_aad(&mut enc, aad);
            });
            enc
        };
        results.measure(&mut records[2], timer, &mut || {
            encrypt(&mut enc, message, update_in_bytes);
        });
        let mut tag = [0; 16];
        if marginal::ENABLED {
            tag = enc.finalize().unwrap();
        } else {
            results.measure(&mut records[4], timer, &mut || {
                tag = enc.finalize().unwrap();
            });
        }
        correct &= message == ciphertext && tag == expected;

        let mut dec = Decryptor::new(&aes, iv);
        dec_aad(&mut dec, aad);
        results.measure(&mut records[3], timer, &mut || {
            decrypt(&mut dec, ciphertext, quarantine, update_in_bytes);
        });
        let mut accepted = false;
        if marginal::ENABLED {
            accepted = dec.finalize(&expected).is_ok();
        } else {
            results.measure(&mut records[5], timer, &mut || {
                accepted = dec.finalize(&expected).is_ok();
            });
        }
        correct &= accepted && matches_message(quarantine);

        for with_expansion in [false, true] {
            let index = if with_expansion { 8 } else { 6 };
            fill(message);
            results.measure(&mut records[index], timer, &mut || {
                let expanded;
                let aes = if with_expansion {
                    expanded = Aes256::new(key);
                    &expanded
                } else {
                    &aes
                };
                let mut enc = Encryptor::new(aes, iv);
                add_aad(&mut enc, aad);
                encrypt(&mut enc, message, update_in_bytes);
                tag = enc.finalize().unwrap();
            });
            correct &= message == ciphertext && tag == expected;
            results.measure(&mut records[index + 1], timer, &mut || {
                let expanded;
                let aes = if with_expansion {
                    expanded = Aes256::new(key);
                    &expanded
                } else {
                    &aes
                };
                let mut dec = Decryptor::new(aes, iv);
                dec_aad(&mut dec, aad);
                decrypt(&mut dec, ciphertext, quarantine, update_in_bytes);
                accepted = dec.finalize(&expected).is_ok();
            });
            correct &= accepted && matches_message(quarantine);
        }
    }
    for (i, record) in records.into_iter().enumerate() {
        if !marginal::ENABLED || matches!(i, 2 | 3 | 6..=9) {
            results.push(record, correct);
        }
    }
}

fn step(length_in_bytes: usize, update_in_bytes: usize) -> usize {
    if update_in_bytes == 0 {
        length_in_bytes.max(1)
    } else {
        update_in_bytes
    }
}

fn chunks(input: &[u8], update_in_bytes: usize) -> impl Iterator<Item = &[u8]> {
    input
        .chunks(step(input.len(), update_in_bytes))
        .chain(input.is_empty().then_some(input))
}

fn add_aad(enc: &mut Encryptor<'_>, aad: &[u8]) {
    for chunk in chunks(aad, 7) {
        enc.update_aad(chunk).unwrap();
    }
}

fn dec_aad(dec: &mut Decryptor<'_>, aad: &[u8]) {
    for chunk in chunks(aad, 7) {
        dec.update_aad(chunk).unwrap();
    }
}

fn encrypt(enc: &mut Encryptor<'_>, data: &mut [u8], update_in_bytes: usize) {
    if data.is_empty() {
        enc.encrypt_in_place(data).unwrap();
    }
    let width_in_bytes = step(data.len(), update_in_bytes);
    for chunk in data.chunks_mut(width_in_bytes) {
        enc.encrypt_in_place(chunk).unwrap();
    }
}

fn decrypt(
    dec: &mut Decryptor<'_>,
    input: &[u8],
    output: &mut [u8],
    update_in_bytes: usize,
) {
    if input.is_empty() {
        dec.decrypt_into_quarantine(input, output).unwrap();
    }
    let width_in_bytes = step(input.len(), update_in_bytes);
    for (a, b) in input
        .chunks(width_in_bytes)
        .zip(output.chunks_mut(width_in_bytes))
    {
        dec.decrypt_into_quarantine(a, b).unwrap();
    }
}

fn fixture(index: usize) -> u8 {
    (index as u8).wrapping_mul(73).wrapping_add(19)
}

fn fill(message: &mut [u8]) {
    for (index, byte) in message.iter_mut().enumerate() {
        *byte = fixture(index);
    }
}

fn matches_message(message: &[u8]) -> bool {
    message.iter().copied().eq((0..message.len()).map(fixture))
}
