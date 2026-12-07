//! Known-answer gating and nine-sample comparison matrix.

use kytheros_aes::{Aes256, gcm::Encryptor};

use crate::{
    accelerator::{Accelerator, Failure, Result, matches_tag},
    empty, evidence as ev, icache, marginal,
    platform::Timer,
    vectors::*,
};

const SIZES_IN_BYTES: [usize; 10] =
    [0, 16, 64, 128, 256, 512, 1024, 1500, 4096, 16_384];

fn correctness(aes: &Accelerator<'_>) -> Result<()> {
    aes.load(&AES_KEY)?;
    check(0, aes.ecb(&AES_PT)? == AES_CT)?;
    aes.load(&GCM_KEY)?;
    let mut out = [0; 13];
    aes.start(&IV, &AAD, false)?;
    aes.payload(&PT, &mut out, false)?;
    check(1, out == CT)?;
    check(2, aes.finish(AAD.len(), PT.len())? == TAG)?;

    for bad in [false, true] {
        aes.start(&IV, &AAD, true)?;
        aes.payload(&CT, &mut out, true)?;
        let tag = aes.finish(AAD.len(), CT.len())?;
        let mut expected = TAG;
        expected[15] ^= u8::from(bad);
        let accepted = matches_tag(&expected, &tag);
        if bad {
            out.fill(0);
            check(4, !accepted && tag == TAG)?;
        } else {
            check(3, accepted && out == PT)?;
        }
    }
    aes.load(&empty::KEY)?;
    aes.start(&empty::IV, &[], false)?;
    check(5, aes.finish(0, 0)? == empty::TAG)?;
    if cfg!(feature = "optimized-payload") {
        mixed_alignment(aes)?;
    }
    Ok(())
}

// A mixed full/tail payload with nonempty AAD and deliberately different
// input and output alignments exercises the board path before timing.
fn mixed_alignment(aes: &Accelerator<'_>) -> Result<()> {
    const PAYLOAD_IN_BYTES: usize = 33;
    #[repr(align(4))]
    struct Buffer([u8; PAYLOAD_IN_BYTES + 3]);

    let mut source = Buffer([0; PAYLOAD_IN_BYTES + 3]);
    let mut output = Buffer([0; PAYLOAD_IN_BYTES + 3]);
    let mut recovered = Buffer([0; PAYLOAD_IN_BYTES + 3]);
    let plaintext = &mut source.0[1..1 + PAYLOAD_IN_BYTES];
    let ciphertext = &mut output.0[2..2 + PAYLOAD_IN_BYTES];
    let recovered = &mut recovered.0[3..3 + PAYLOAD_IN_BYTES];
    for (i, byte) in plaintext.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }

    let soft = Aes256::new(&AES_KEY);
    let mut reference = Encryptor::new(&soft, &IV);
    let mut expected = [0; PAYLOAD_IN_BYTES];
    expected.copy_from_slice(plaintext);
    reference.update_aad(&AAD).unwrap();
    reference.encrypt_in_place(&mut expected).unwrap();
    let expected_tag = reference.finalize().unwrap();

    aes.load(&AES_KEY)?;
    aes.start(&IV, &AAD, false)?;
    aes.payload(plaintext, ciphertext, false)?;
    let tag = aes.finish(AAD.len(), PAYLOAD_IN_BYTES)?;
    if ciphertext != expected || !matches_tag(&expected_tag, &tag) {
        return Err(Failure(0x106, 0, 0));
    }
    aes.start(&IV, &AAD, true)?;
    aes.payload(ciphertext, recovered, true)?;
    let tag = aes.finish(AAD.len(), PAYLOAD_IN_BYTES)?;
    if !matches_tag(&expected_tag, &tag) || recovered != plaintext {
        return Err(Failure(0x107, 0, 0));
    }
    Ok(())
}

fn check(bit: u32, passed: bool) -> Result<()> {
    if !passed {
        return Err(Failure(0x100 + bit, 0, 0));
    }
    ev::set(7, ev::get(7) | (1 << bit));
    Ok(())
}

fn sample<T>(
    timer: &mut Timer,
    index: usize,
    op: impl FnOnce() -> Result<T>,
) -> Result<T> {
    ev::set(18, index as u32);
    let mut op = Some(op);
    let mut result = None;
    let cycles = timer.measure(&mut || result = Some(op.take().unwrap()()));
    ev::set(index, cycles);
    let value = result.unwrap()?;
    if cycles == 0 {
        return Err(Failure(0x200, index as u32, 0));
    }
    ev::set(18, 0);
    Ok(value)
}

pub fn run(
    aes: &Accelerator<'_>,
    timer: &mut Timer,
    p: &stm32u5::stm32u5a5::Peripherals,
) -> core::result::Result<(), u32> {
    if let Err(Failure(stage, sr, isr)) = correctness(aes) {
        ev::save(13, &[stage, sr, isr]);
        return Err(2);
    }
    let monitor = if icache::ENABLED {
        Some(icache::start(p).ok_or(0x111u32)?)
    } else {
        None
    };
    let result = matrix(aes, timer);
    let mut valid = true;
    if let Some(before) = monitor {
        let (words, ok) = icache::stop(p, before);
        ev::cache_evidence(&words);
        valid = ok;
    }
    if let Err(Failure(stage, sr, isr)) = result {
        ev::save(13, &[stage, sr, isr]);
        return Err(3);
    }
    valid.then_some(()).ok_or(4)
}

fn matrix(aes: &Accelerator<'_>, timer: &mut Timer) -> Result<()> {
    let empty = ev::record(0, 0, 0, false);
    if marginal::ENABLED {
        for i in 0..ev::SAMPLES {
            sample(timer, empty + i, || Ok(()))?;
        }
    } else {
        let setup = ev::record(1, 0, 0, false);
        let ecb = ev::record(2, 16, 0, false);
        for i in 0..ev::SAMPLES {
            sample(timer, empty + i, || Ok(()))?;
            sample(timer, setup + i, || aes.load(&AES_KEY))?;
            if sample(timer, ecb + i, || aes.ecb(&AES_PT))? != AES_CT {
                return Err(Failure(0x300, (ecb + i) as u32, 0));
            }
        }
    }
    const BUFFER_IN_BYTES: usize = marginal::MAX_IN_BYTES;
    let input = cortex_m::singleton!(: [u8; BUFFER_IN_BYTES] =
        [0; BUFFER_IN_BYTES])
    .unwrap();
    let cipher = cortex_m::singleton!(: [u8; BUFFER_IN_BYTES] =
        [0; BUFFER_IN_BYTES])
    .unwrap();
    let work = cortex_m::singleton!(: [u8; BUFFER_IN_BYTES] =
        [0; BUFFER_IN_BYTES])
    .unwrap();
    for (i, byte) in input.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }
    let soft = Aes256::new(&AES_KEY);
    let (sizes_in_bytes, aads): (&[usize], &[&[u8]]) = if marginal::ENABLED {
        (&marginal::LENGTHS_IN_BYTES, &[&[]])
    } else {
        (&SIZES_IN_BYTES, &[&[], &AAD])
    };
    for &size_in_bytes in sizes_in_bytes {
        for &aad in aads {
            let plain = &input[..size_in_bytes];
            let ct = &mut cipher[..size_in_bytes];
            let work = &mut work[..size_in_bytes];
            ct.copy_from_slice(plain);
            let mut reference = Encryptor::new(&soft, &IV);
            reference.update_aad(aad).unwrap();
            reference.encrypt_in_place(ct).unwrap();
            let tag = reference.finalize().unwrap();
            let outcome = (|| {
                for dec in [false, true] {
                    let (source, expected): (&[u8], &[u8]) =
                        if dec { (ct, plain) } else { (plain, ct) };
                    let record = |category| {
                        ev::record(category, size_in_bytes, aad.len(), dec)
                    };
                    let init = (!marginal::ENABLED).then(|| record(3));
                    let payload = record(4);
                    let final_ = (!marginal::ENABLED).then(|| record(5));
                    let loaded = record(6);
                    let full = record(7);
                    aes.load(&AES_KEY)?;
                    for i in 0..ev::SAMPLES {
                        if let Some(init) = init {
                            sample(timer, init + i, || {
                                aes.start(&IV, aad, dec)
                            })?;
                        } else {
                            aes.start(&IV, aad, dec)?;
                        }
                        sample(timer, payload + i, || {
                            aes.payload(source, work, dec)
                        })?;
                        let final_op = || {
                            finish(
                                aes,
                                aad.len(),
                                size_in_bytes,
                                dec.then_some(&tag),
                            )
                        };
                        let actual = if let Some(final_) = final_ {
                            sample(timer, final_ + i, final_op)?
                        } else {
                            final_op()?
                        };
                        check_tag(&tag, &actual)?;
                        verify(expected, work, final_.unwrap_or(payload) + i)?;
                        let loaded = loaded + i;
                        let full = full + i;
                        let actual = sample(timer, loaded, || {
                            aes.start(&IV, aad, dec)?;
                            aes.payload(source, work, dec)?;
                            finish(
                                aes,
                                aad.len(),
                                size_in_bytes,
                                dec.then_some(&tag),
                            )
                        })?;
                        check_tag(&tag, &actual)?;
                        verify(expected, work, loaded)?;
                        let actual = sample(timer, full, || {
                            aes.load(&AES_KEY)?;
                            aes.start(&IV, aad, dec)?;
                            aes.payload(source, work, dec)?;
                            finish(
                                aes,
                                aad.len(),
                                size_in_bytes,
                                dec.then_some(&tag),
                            )
                        })?;
                        check_tag(&tag, &actual)?;
                        verify(expected, work, full)?;
                    }
                }
                Ok(())
            })();
            work.fill(0);
            outcome?;
        }
    }
    Ok(())
}

fn finish(
    aes: &Accelerator<'_>,
    aad_in_bytes: usize,
    payload_in_bytes: usize,
    expected: Option<&[u8; 16]>,
) -> Result<[u8; 16]> {
    let tag = aes.finish(aad_in_bytes, payload_in_bytes)?;
    if let Some(expected) = expected {
        check_tag(expected, &tag)?;
    }
    Ok(tag)
}

fn check_tag(expected: &[u8; 16], actual: &[u8; 16]) -> Result<()> {
    if !matches_tag(expected, actual) {
        return Err(Failure(0x301, 0, 0));
    }
    Ok(())
}

fn verify(expected: &[u8], work: &mut [u8], index: usize) -> Result<()> {
    let equal = expected == work;
    work.fill(0);
    if !equal {
        return Err(Failure(0x300, index as u32, 0));
    }
    Ok(())
}
