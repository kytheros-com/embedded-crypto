//! GCM vectors, independent specification oracle and streaming tests.

mod support;

use kytheros_aes::{
    Aes256,
    gcm::{Decryptor, Encryptor, Error},
    ghash::{Ghash, multiply},
};

type Block = [u8; 16];

fn xor(a: Block, b: Block) -> Block {
    core::array::from_fn(|i| a[i] ^ b[i])
}

// SP 800-38D §6.3 Algorithm 1. Read coefficients MSB first from X.
// A right shift multiplies V by x. An outgoing coefficient selects R.
fn scalar_multiply(x: Block, y: Block) -> Block {
    let mut v = u128::from_be_bytes(y);
    let mut z = 0;
    for byte in x {
        for bit in (0..8).rev() {
            if byte & (1 << bit) != 0 {
                z ^= v;
            }
            let reduce = v & 1 != 0;
            v >>= 1;
            if reduce {
                v ^= 0xe1000000000000000000000000000000;
            }
        }
    }
    z.to_be_bytes()
}

fn scalar_hash(h: Block, domains: &[&[u8]]) -> Block {
    let mut y = [0; 16];
    for domain in domains {
        for input in domain.chunks(16) {
            let mut block = [0; 16];
            block[..input.len()].copy_from_slice(input);
            y = scalar_multiply(xor(y, block), h);
        }
    }
    y
}

fn scalar_encrypt(
    key: &[u8; 32],
    iv: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, Block) {
    let mut j0 = [0; 16];
    j0[..12].copy_from_slice(iv);
    j0[15] = 1;
    let mut ciphertext = plaintext.to_vec();
    for (i, chunk) in ciphertext.chunks_mut(16).enumerate() {
        let mut counter = j0;
        counter[12..].copy_from_slice(&(i as u32 + 2).to_be_bytes());
        for (byte, mask) in chunk.iter_mut().zip(support::encrypt(key, counter))
        {
            *byte ^= mask;
        }
    }
    let mut lengths = [0; 16];
    lengths[..8].copy_from_slice(&(aad.len() as u64 * 8).to_be_bytes());
    lengths[8..].copy_from_slice(&(ciphertext.len() as u64 * 8).to_be_bytes());
    let h = support::encrypt(key, [0; 16]);
    let hash = scalar_hash(h, &[aad, &ciphertext, &lengths]);
    (ciphertext, xor(hash, support::encrypt(key, j0)))
}

#[test]
fn field_basis_and_algebra() {
    let basis = |degree: usize| (1u128 << (127usize - degree)).to_be_bytes();
    for x in 0..128 {
        for y in 0..128 {
            assert_eq!(
                multiply(&basis(x), &basis(y)),
                scalar_multiply(basis(x), basis(y))
            );
        }
    }
    let mut seed = 0xfafb_4db6_2345_a5a3;
    for _ in 0..256 {
        let a = support::sample(&mut seed);
        let b = support::sample(&mut seed);
        let c = support::sample(&mut seed);
        assert_eq!(multiply(&a, &[0; 16]), [0; 16]);
        assert_eq!(multiply(&a, &basis(0)), a);
        let ab = scalar_multiply(a, b);
        let bc = scalar_multiply(b, c);
        assert_eq!(multiply(&a, &b), ab);
        assert_eq!(multiply(&ab, &c), multiply(&a, &bc));
        assert_eq!(multiply(&a, &xor(b, c)), xor(ab, multiply(&a, &c)));
    }
}

#[test]
fn hash_padding_and_chunking() {
    let mut seed = 0xd606_da10_4347_e09b;
    let h = support::sample(&mut seed);
    let input: [u8; 65] = support::sample(&mut seed);
    assert_eq!(Ghash::new(&h).finalize(), [0; 16]);
    for end_in_bytes in 0..=input.len() {
        for split_in_bytes in 0..=end_in_bytes {
            let mut hash = Ghash::new(&h);
            hash.update(&input[..split_in_bytes]);
            hash.update(&[]);
            hash.update(&input[split_in_bytes..end_in_bytes]);
            hash.pad_domain();
            hash.pad_domain();
            hash.update(&input[..17]);
            assert_eq!(
                hash.finalize(),
                scalar_hash(h, &[&input[..end_in_bytes], &input[..17]])
            );
        }
    }
}

// None requests byte-at-a-time processing.
fn partitions(
    input: &[u8],
    split_in_bytes: Option<usize>,
) -> impl Iterator<Item = &[u8]> {
    let split = split_in_bytes.unwrap_or(0).min(input.len());
    let (first, rest) = input.split_at(split);
    let chunk_size_in_bytes = if split_in_bytes.is_some() {
        rest.len().max(1)
    } else {
        1
    };
    [first].into_iter().chain(rest.chunks(chunk_size_in_bytes))
}

const SPLITS_IN_BYTES: [Option<usize>; 10] = [
    Some(0),
    Some(1),
    Some(15),
    Some(16),
    Some(17),
    Some(31),
    Some(32),
    Some(33),
    Some(64),
    None,
];

struct Case<'a> {
    iv: &'a [u8; 12],
    aad: &'a [u8],
    plaintext: Option<&'a [u8]>,
    ciphertext: &'a [u8],
    tag: &'a Block,
}

impl Case<'_> {
    fn check(
        &self,
        aes: &Aes256,
        aad_split: Option<usize>,
        data_split: Option<usize>,
    ) {
        let mut dec = Decryptor::new(aes, self.iv);
        let mut quarantine = Vec::new();
        let mut enc = Encryptor::new(aes, self.iv);
        enc.encrypt_in_place(&mut []).unwrap();
        dec.decrypt_into_quarantine(&[], &mut []).unwrap();
        for chunk in partitions(self.aad, aad_split) {
            dec.update_aad(chunk).unwrap();
            enc.update_aad(chunk).unwrap();
        }
        for chunk in partitions(self.ciphertext, data_split) {
            let mut output = vec![0; chunk.len()];
            dec.decrypt_into_quarantine(chunk, &mut output).unwrap();
            quarantine.extend(output);
        }
        if let Some(plaintext) = self.plaintext {
            // The test harness owns protected synthetic fixtures.
            assert_eq!(quarantine, plaintext);
            assert_eq!(dec.finalize(self.tag), Ok(()));
            let mut ciphertext = Vec::new();
            for chunk in partitions(plaintext, data_split) {
                let mut output = chunk.to_vec();
                enc.encrypt_in_place(&mut output).unwrap();
                ciphertext.extend(output);
            }
            assert_eq!(ciphertext, self.ciphertext);
            assert_eq!(&enc.finalize().unwrap(), self.tag);
        } else {
            assert_eq!(
                dec.finalize(self.tag),
                Err(Error::AuthenticationFailed)
            );
        }
        assert_eq!(dec.finalize(self.tag), Err(Error::Inactive));
        assert_eq!(dec.update_aad(&[]), Err(Error::Inactive));
    }
}

fn hex(field: &str) -> Vec<u8> {
    if field == "-" {
        return Vec::new();
    }
    let (pairs, remainder) = field.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty(), "odd fixture hex length");
    pairs
        .iter()
        .map(|pair| {
            u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap()
        })
        .collect()
}

#[test]
fn published_vectors_and_independent_partitions() {
    let mut count = [0; 3];
    for line in include_str!("fixtures/gcm256.txt").lines().skip(1) {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [file, pt_bits, aad_bits, id, key, iv, aad, pt, ct, tag] =
            fields[..]
        else {
            panic!("malformed fixture record: {line}")
        };
        let key = hex(key).try_into().unwrap();
        let iv = hex(iv).try_into().unwrap();
        let aad = hex(aad);
        let ciphertext = hex(ct);
        let tag = hex(tag).try_into().unwrap();
        assert_eq!(aad.len() * 8, aad_bits.parse().unwrap());
        assert_eq!(ciphertext.len() * 8, pt_bits.parse().unwrap());
        let plaintext = (pt != "FAIL").then(|| hex(pt));
        let index = match (file, plaintext.is_some()) {
            ("gcmEncryptExtIV256.rsp", true) => 0,
            ("gcmDecrypt256.rsp", true) => 1,
            ("gcmDecrypt256.rsp", false) => 2,
            _ => panic!("unexpected fixture source or result: {line}"),
        };
        count[index] += 1;
        let aes = Aes256::new(&key);
        let case = Case {
            iv: &iv,
            aad: &aad,
            plaintext: plaintext.as_deref(),
            ciphertext: &ciphertext,
            tag: &tag,
        };
        for aad_split in SPLITS_IN_BYTES {
            for data_split in SPLITS_IN_BYTES {
                case.check(&aes, aad_split, data_split);
            }
        }
        if let Some(pt) = plaintext {
            assert_eq!(
                scalar_encrypt(&key, &iv, &aad, &pt),
                (ciphertext, tag),
                "{file}, PTlen {pt_bits}, AADlen {aad_bits}, Count {id}"
            );
        }
    }
    assert_eq!(count, [25, 25, 25]);
}

#[test]
fn deterministic_scalar_cases() {
    let mut seed = 0x8945_cdef_2345_aa2a;
    for i in 0..130 {
        let key = support::sample(&mut seed);
        let iv = support::sample(&mut seed);
        let aad: [u8; 128] = support::sample(&mut seed);
        let plaintext: [u8; 1025] = support::sample(&mut seed);
        let aad = &aad[..i.min(aad.len())];
        let size_in_bytes = match i {
            128 => 17,
            129 => 1025,
            _ => (i * 83) % 193,
        };
        let plaintext = &plaintext[..size_in_bytes];
        let (ciphertext, tag) = scalar_encrypt(&key, &iv, aad, plaintext);
        let case = Case {
            iv: &iv,
            aad,
            plaintext: Some(plaintext),
            ciphertext: &ciphertext,
            tag: &tag,
        };
        let aes = Aes256::new(&key);
        if i >= 128 {
            for split in SPLITS_IN_BYTES {
                case.check(&aes, None, split);
            }
        } else {
            case.check(&aes, Some(i % 34), Some((i * 7) % 34));
        }
    }
}

#[test]
fn tampering_rejects_and_disables_operation() {
    let key = [0x9e; 32];
    let aes = Aes256::new(&key);
    let iv = [0x13; 12];
    let aad = [0x27; 33];
    let (ciphertext, tag) = scalar_encrypt(&key, &iv, &aad, &[0x42; 51]);
    let reject = |iv, aad: &[u8], ct: &[u8], tag: &Block| {
        let mut op = Decryptor::new(&aes, iv);
        op.update_aad(aad).unwrap();
        op.decrypt_into_quarantine(ct, &mut vec![0; ct.len()])
            .unwrap();
        assert_eq!(op.finalize(tag), Err(Error::AuthenticationFailed));
        assert_eq!(op.finalize(tag), Err(Error::Inactive));
        assert_eq!(
            op.decrypt_into_quarantine(&[], &mut []),
            Err(Error::Inactive)
        );
    };
    let mut changed = ciphertext.clone();
    changed[20] ^= 1;
    reject(&iv, &aad, &changed, &tag);
    let mut changed = aad;
    changed[5] ^= 1;
    reject(&iv, &changed, &ciphertext, &tag);
    let mut changed = iv;
    changed[5] ^= 1;
    reject(&changed, &aad, &ciphertext, &tag);
    reject(&iv, &aad[..32], &ciphertext, &tag);
    reject(&iv, &aad, &ciphertext[..50], &tag);
    for index in 0..16 {
        let mut changed = tag;
        changed[index] ^= 1;
        reject(&iv, &aad, &ciphertext, &changed);
    }
    let changed = tag.map(|byte| !byte);
    reject(&iv, &aad, &ciphertext, &changed);
}

#[test]
fn ordering_and_output_contract() {
    let aes = Aes256::new(&[0; 32]);
    let mut enc = Encryptor::new(&aes, &[0; 12]);
    enc.encrypt_in_place(&mut []).unwrap();
    enc.update_aad(&[1]).unwrap();
    enc.encrypt_in_place(&mut [2]).unwrap();
    assert_eq!(enc.update_aad(&[]), Err(Error::AadAfterPayload));
    assert_eq!(enc.finalize(), Err(Error::Inactive));
    assert_eq!(enc.encrypt_in_place(&mut []), Err(Error::Inactive));

    let mut enc = Encryptor::new(&aes, &[0; 12]);
    enc.finalize().unwrap();
    assert_eq!(enc.finalize(), Err(Error::Inactive));
    assert_eq!(enc.encrypt_in_place(&mut []), Err(Error::Inactive));

    let mut dec = Decryptor::new(&aes, &[0; 12]);
    let mut out = [0xa5; 2];
    assert_eq!(
        dec.decrypt_into_quarantine(&[0], &mut out),
        Err(Error::LengthMismatch)
    );
    assert_eq!(out, [0xa5; 2]);
    assert_eq!(dec.finalize(&[0; 16]), Err(Error::Inactive));
}
