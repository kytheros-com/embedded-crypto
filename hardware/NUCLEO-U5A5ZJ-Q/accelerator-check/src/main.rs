//! Public-fixture correctness checks for the STM32U5A5 accelerator drivers.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

mod aes_empty;
mod aes_vectors;
mod sha_vectors;

use core::{
    hint::black_box,
    panic::PanicInfo,
    sync::atomic::{
        AtomicU32,
        Ordering::{Relaxed, Release},
    },
};

use cortex_m_rt::entry;
use kytheros_aes::{Aes256, gcm::Encryptor};
use kytheros_sha2::sha256::{BitSpan, Sha256Context};
use kytheros_stm32u5::{aes_gcm, hash_sha256};
use stm32u5::stm32u5a5::Peripherals;

const MAX_IN_BYTES: usize = 16_384;

#[repr(align(4))]
struct Buffer([u8; MAX_IN_BYTES + 3]);

type Check = Result<(), [u32; 3]>;

// SWD reads this symbol at terminal status. Words are status and diagnostics.
static CHECK_RESULT: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

#[entry]
fn main() -> ! {
    cortex_m::interrupt::disable();
    let p = Peripherals::take().unwrap();
    if p.DBGMCU.idcode().read().bits() & 0xffff0fff != 0x30010481
        || p.FLASH.optr().read().tzen().bit()
    {
        terminal(2, [1, 0, 0]);
    }

    let mut source = Buffer([0; MAX_IN_BYTES + 3]);
    let mut output = Buffer([0; MAX_IN_BYTES + 3]);
    let mut work = Buffer([0; MAX_IN_BYTES + 3]);
    for (i, byte) in source.0.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }

    let aes = aes_gcm::Accelerator(&p.AES, &p.RCC);
    let result = check_aes(&aes).and_then(|()| {
        // Offsets 1, 2 and 3 exercise byte alignment in normal SRAM.
        let plaintext = &source.0[1..1 + MAX_IN_BYTES];
        let ciphertext = &mut output.0[2..2 + MAX_IN_BYTES];
        let quarantine = &mut work.0[3..3 + MAX_IN_BYTES];
        for n_in_bytes in [0, 1, 15, 16, 17, 31, 32, 33, 1500, MAX_IN_BYTES] {
            let n_in_bytes = black_box(n_in_bytes);
            check_round_trip(
                &aes,
                &plaintext[..n_in_bytes],
                &mut ciphertext[..n_in_bytes],
                &mut quarantine[..n_in_bytes],
            )?;
        }
        Ok(())
    });
    aes.reset();
    p.RCC.ahb2enr1().modify(|_, w| w.aesen().clear_bit());
    if let Err(detail) = result {
        terminal(2, detail);
    }

    let hash = hash_sha256::Engine(&p.RCC);
    let result = check_hash(&hash, &source.0[..MAX_IN_BYTES]);
    hash.stop();
    match result {
        Ok(()) => terminal(1, [0; 3]),
        Err(detail) => terminal(2, detail),
    }
}

fn check(condition: bool, stage: u32) -> Check {
    condition.then_some(()).ok_or([stage, 0, 0])
}

fn aes<T>(result: aes_gcm::Result<T>) -> Result<T, [u32; 3]> {
    result.map_err(|e| [0x10000 | e.0, e.1, e.2])
}

fn check_aes(driver: &aes_gcm::Accelerator<'_>) -> Check {
    use aes_vectors::*;

    aes(driver.load(&AES_KEY))?;
    check(aes(driver.ecb(&AES_PT))? == AES_CT, 0x101)?;
    aes(driver.load(&GCM_KEY))?;
    aes(driver.start(&IV, &AAD, false))?;
    let mut out = [0; PT.len()];
    aes(driver.payload(&PT, &mut out, false))?;
    check(out == CT, 0x102)?;
    check(aes(driver.finish(AAD.len(), PT.len()))? == TAG, 0x103)?;

    aes(driver.start(&IV, &AAD, true))?;
    aes(driver.payload(&CT, &mut out, true))?;
    let calculated = aes(driver.finish(AAD.len(), CT.len()))?;
    check(aes_gcm::matches_tag(&TAG, &calculated) && out == PT, 0x104)?;
    let mut altered = TAG;
    altered[15] ^= 1;
    check(!aes_gcm::matches_tag(&altered, &calculated), 0x105)?;

    aes(driver.load(&aes_empty::KEY))?;
    aes(driver.start(&aes_empty::IV, &[], false))?;
    aes(driver.payload(&[], &mut [], false))?;
    check(aes(driver.finish(0, 0))? == aes_empty::TAG, 0x106)
}

fn check_round_trip(
    driver: &aes_gcm::Accelerator<'_>,
    plaintext: &[u8],
    ciphertext: &mut [u8],
    quarantine: &mut [u8],
) -> Check {
    use aes_vectors::{AAD, AES_KEY, IV};

    // The reused key and IV are confined to these public fixtures.
    let soft = Aes256::new(&AES_KEY);
    let mut reference = Encryptor::new(&soft, &IV);
    reference.update_aad(&AAD).unwrap();
    quarantine.copy_from_slice(plaintext);
    reference.encrypt_in_place(quarantine).unwrap();
    let expected = reference.finalize().unwrap();

    aes(driver.load(&AES_KEY))?;
    aes(driver.start(&IV, &AAD, false))?;
    aes(driver.payload(plaintext, ciphertext, false))?;
    let actual = aes(driver.finish(AAD.len(), plaintext.len()))?;
    check(ciphertext == quarantine && actual == expected, 0x107)?;

    quarantine.fill(0);
    aes(driver.start(&IV, &AAD, true))?;
    aes(driver.payload(ciphertext, quarantine, true))?;
    let actual = aes(driver.finish(AAD.len(), ciphertext.len()))?;
    let ok =
        aes_gcm::matches_tag(&expected, &actual) && quarantine == plaintext;
    quarantine.fill(0);
    check(ok, 0x108)
}

fn hash<T>(result: hash_sha256::Result<T>) -> Result<T, [u32; 3]> {
    result.map_err(|e| [0x20000 | e.stage, e.sr, e.cr])
}

fn check_hash(engine: &hash_sha256::Engine<'_>, input: &[u8]) -> Check {
    for &(input, expected) in sha_vectors::KAT256 {
        let mut message = hash(engine.start(true))?;
        hash(message.update(input))?;
        check(hash(message.finish())?.bytes == expected, 0x201)?;
    }
    for n_in_bytes in [0, 1, 3, 55, 56, 63, 64, 65, 127, 128, 129, MAX_IN_BYTES]
    {
        let data = &input[..n_in_bytes];
        let mut software = Sha256Context::new();
        let mut schedule = [0; 16];
        let span = BitSpan::new(data, 0, data.len() * 8).unwrap();
        software.update(span, &mut schedule).unwrap();
        let expected = software.finalize(&mut schedule);
        for chunk_in_bytes in [7, 64, 128] {
            let mut message = hash(engine.start(false))?;
            for chunk in data.chunks(chunk_in_bytes) {
                hash(message.update(chunk))?;
            }
            check(hash(message.finish())?.bytes == expected, 0x202)?;
        }
    }
    Ok(())
}

fn terminal(status: u32, detail: [u32; 3]) -> ! {
    // Keep the complete SRAM result available to a post-run debugger.
    let result = black_box(&CHECK_RESULT);
    for (slot, word) in result[1..].iter().zip(detail) {
        slot.store(word, Relaxed);
    }
    result[0].store(status, Release);
    cortex_m::asm::dsb();
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    terminal(3, [0; 3])
}
