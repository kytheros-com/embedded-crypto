//! Host-only AES-256-GCM measurements with synthetic keys and messages.

use kytheros_aes::{
    Aes256,
    gcm::{Decryptor, Encryptor},
    ghash::{Ghash, multiply},
};
use std::{hint::black_box, mem::size_of, time::Instant};

// Fixed-operation SP 800-38D Algorithm 1 baseline using 32-bit limbs.
fn bit_serial(x: [u8; 16], y: [u8; 16]) -> [u8; 16] {
    let mut z = [0; 4];
    let words: &[[u8; 4]; 4] = y.as_chunks::<4>().0.try_into().unwrap();
    let mut v = words.map(u32::from_be_bytes);
    for byte in x {
        for i in (0..8).rev() {
            let mask = 0u32.wrapping_sub(u32::from((byte >> i) & 1));
            for (acc, limb) in z.iter_mut().zip(v) {
                *acc ^= limb & mask;
            }
            let [a, b, c, d] = v;
            v = [
                (a >> 1) ^ (0u32.wrapping_sub(d & 1) & 0xe100_0000),
                (b >> 1) | (a << 31),
                (c >> 1) | (b << 31),
                (d >> 1) | (c << 31),
            ];
        }
    }
    z.map(u32::to_be_bytes).as_flattened().try_into().unwrap()
}

// Prepare contexts outside the clock for update/finalize-only measurements.
fn measure<T>(
    name: &str,
    size_in_bytes: usize,
    iterations: usize,
    mut prepare: impl FnMut() -> T,
    mut run: impl FnMut(T),
) {
    let mut elapsed = std::time::Duration::ZERO;
    for _ in 0..iterations.div_ceil(32) {
        let inputs: [_; 32] = std::array::from_fn(|_| prepare());
        let start = Instant::now();
        for input in inputs {
            run(input);
        }
        elapsed += start.elapsed();
    }
    let seconds = elapsed.as_secs_f64() / (iterations.div_ceil(32) * 32) as f64;
    let per_second = size_in_bytes as f64 / seconds;
    println!(
        "{name:24} {:5} B {:10.1} ns/op {:12.0} B/s {:9.2} Mbps",
        size_in_bytes,
        seconds * 1e9,
        per_second,
        per_second * 8e-6
    );
}

fn main() {
    let key = [0x35; 32];
    let iv = [0x64; 12];
    let aes = Aes256::new(&key);
    let h = [0xa5; 16];
    let x = [0x73; 16];
    assert_eq!(bit_serial(x, h), multiply(&x, &h));

    println!("Host, synthetic inputs. Byte rates count payload only.");
    println!(
        "AES {} B, GHASH {} B, encryptor {} B, decryptor {} B",
        size_of::<Aes256>(),
        size_of::<Ghash>(),
        size_of::<Encryptor<'_>>(),
        size_of::<Decryptor<'_>>()
    );
    measure(
        "AES expansion",
        0,
        20_000,
        || (),
        |()| {
            black_box(Aes256::new(black_box(&key)));
        },
    );
    measure(
        "AES block",
        16,
        20_000,
        || x,
        |mut block| {
            aes.encrypt_block(black_box(&mut block));
            black_box(block);
        },
    );
    measure(
        "AES block pair",
        32,
        20_000,
        || (x, h),
        |(mut a, mut b)| {
            aes.encrypt_blocks(black_box(&mut a), black_box(&mut b));
            black_box((a, b));
        },
    );
    measure(
        "GHASH multiply",
        16,
        20_000,
        || (),
        |()| {
            black_box(multiply(black_box(&x), black_box(&h)));
        },
    );
    measure(
        "GHASH bit-serial",
        16,
        20_000,
        || (),
        |()| {
            black_box(bit_serial(black_box(x), black_box(h)));
        },
    );
    measure(
        "GCM initialization",
        0,
        20_000,
        || (),
        |()| {
            black_box(Encryptor::new(black_box(&aes), black_box(&iv)));
        },
    );
    measure(
        "GCM finalization",
        0,
        20_000,
        || Encryptor::new(&aes, &iv),
        |mut op| {
            black_box(op.finalize().unwrap());
        },
    );
    measure(
        "GCM empty complete",
        0,
        20_000,
        || (),
        |()| {
            let mut op = Encryptor::new(black_box(&aes), black_box(&iv));
            black_box(op.finalize().unwrap());
        },
    );

    for size_in_bytes in [64, 128, 256, 512, 1024, 1500, 4096, 16384] {
        let iterations = (1_000_000 / size_in_bytes).max(128);
        let plaintext = vec![0x95; size_in_bytes];
        let mut buffer = plaintext.clone();
        measure(
            "GHASH update+finalize",
            size_in_bytes,
            iterations,
            || Ghash::new(&h),
            |mut op| {
                op.update(black_box(&plaintext));
                black_box(op.finalize());
            },
        );

        for aad_in_bytes in [0, 20] {
            let aad = &[0x33; 20][..aad_in_bytes];
            println!("AAD {aad_in_bytes} B");
            let mut ciphertext = plaintext.clone();
            let mut fixture = Encryptor::new(&aes, &iv);
            fixture.update_aad(aad).unwrap();
            fixture.encrypt_in_place(&mut ciphertext).unwrap();
            let tag = fixture.finalize().unwrap();

            measure(
                "GCM encrypt",
                size_in_bytes,
                iterations,
                || Encryptor::new(&aes, &iv),
                |mut op| {
                    op.update_aad(black_box(aad)).unwrap();
                    op.encrypt_in_place(black_box(&mut buffer)).unwrap();
                    black_box(op.finalize().unwrap());
                },
            );
            measure(
                "GCM decrypt+verify",
                size_in_bytes,
                iterations,
                || Decryptor::new(&aes, &iv),
                |mut op| {
                    op.update_aad(black_box(aad)).unwrap();
                    op.decrypt_into_quarantine(
                        black_box(&ciphertext),
                        black_box(&mut buffer),
                    )
                    .unwrap();
                    op.finalize(black_box(&tag)).unwrap();
                    black_box(&buffer);
                },
            );
            for chunk_in_bytes in [size_in_bytes, 7] {
                let name = if chunk_in_bytes == size_in_bytes {
                    "GCM complete"
                } else {
                    "GCM complete (7 B)"
                };
                measure(
                    name,
                    size_in_bytes,
                    iterations,
                    || (),
                    |()| {
                        let mut op = Encryptor::new(black_box(&aes), &iv);
                        op.update_aad(black_box(aad)).unwrap();
                        for chunk in buffer.chunks_mut(chunk_in_bytes) {
                            op.encrypt_in_place(black_box(chunk)).unwrap();
                        }
                        black_box(op.finalize().unwrap());
                    },
                );
            }
        }
    }
}
