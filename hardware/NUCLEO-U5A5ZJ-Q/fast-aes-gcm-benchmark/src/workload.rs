//! Known-answer gating and nine-sample comparison matrix.

use kytheros_aes::{Aes256, gcm::Encryptor};

use crate::{
    accelerator::{Accelerator, Failure, Result, matches_tag},
    empty, evidence as ev,
    platform::Timer,
    vectors::*,
};

const SIZES: [usize; 10] = [0, 16, 64, 128, 256, 512, 1024, 1500, 4096, 16_384];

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
    check(5, aes.finish(0, 0)? == empty::TAG)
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
) -> core::result::Result<(), u32> {
    if let Err(Failure(stage, sr, isr)) = correctness(aes) {
        ev::save(13, &[stage, sr, isr]);
        return Err(2);
    }
    if let Err(Failure(stage, sr, isr)) = matrix(aes, timer) {
        ev::save(13, &[stage, sr, isr]);
        return Err(3);
    }
    Ok(())
}

fn matrix(aes: &Accelerator<'_>, timer: &mut Timer) -> Result<()> {
    let empty = ev::record(0, 0, 0, false);
    let setup = ev::record(1, 0, 0, false);
    let ecb = ev::record(2, 16, 0, false);
    for i in 0..ev::SAMPLES {
        sample(timer, empty + i, || Ok(()))?;
        sample(timer, setup + i, || aes.load(&AES_KEY))?;
        if sample(timer, ecb + i, || aes.ecb(&AES_PT))? != AES_CT {
            return Err(Failure(0x300, (ecb + i) as u32, 0));
        }
    }
    let input = cortex_m::singleton!(: [u8; 16_384] = [0; 16_384]).unwrap();
    let cipher = cortex_m::singleton!(: [u8; 16_384] = [0; 16_384]).unwrap();
    let work = cortex_m::singleton!(: [u8; 16_384] = [0; 16_384]).unwrap();
    for (i, byte) in input.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }
    let soft = Aes256::new(&AES_KEY);
    for size in SIZES {
        for aad in [&AAD[..0], &AAD[..]] {
            let plain = &input[..size];
            let ct = &mut cipher[..size];
            let work = &mut work[..size];
            ct.copy_from_slice(plain);
            let mut reference = Encryptor::new(&soft, &IV);
            reference.update_aad(aad).unwrap();
            reference.encrypt_in_place(ct).unwrap();
            let tag = reference.finalize().unwrap();
            let outcome = (|| {
                for dec in [false, true] {
                    let (source, expected): (&[u8], &[u8]) =
                        if dec { (ct, plain) } else { (plain, ct) };
                    let mut windows = [0; 5];
                    for (i, window) in windows.iter_mut().enumerate() {
                        *window =
                            ev::record(3 + i as u32, size, aad.len(), dec);
                    }
                    aes.load(&AES_KEY)?;
                    for i in 0..ev::SAMPLES {
                        let [init, payload, final_, loaded, full] =
                            windows.map(|start| start + i);
                        sample(timer, init, || aes.start(&IV, aad, dec))?;
                        sample(timer, payload, || {
                            aes.payload(source, work, dec)
                        })?;
                        let actual = sample(timer, final_, || {
                            finish(aes, aad.len(), size, dec.then_some(&tag))
                        })?;
                        check_tag(&tag, &actual)?;
                        verify(expected, work, final_)?;
                        let actual = sample(timer, loaded, || {
                            aes.start(&IV, aad, dec)?;
                            aes.payload(source, work, dec)?;
                            finish(aes, aad.len(), size, dec.then_some(&tag))
                        })?;
                        check_tag(&tag, &actual)?;
                        verify(expected, work, loaded)?;
                        let actual = sample(timer, full, || {
                            aes.load(&AES_KEY)?;
                            aes.start(&IV, aad, dec)?;
                            aes.payload(source, work, dec)?;
                            finish(aes, aad.len(), size, dec.then_some(&tag))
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
