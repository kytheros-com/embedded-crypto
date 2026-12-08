//! Polling SHA-256 interface for the RM0456 chapter 51 HASH peripheral.

use crate::hash_packing::{Credits, Words};
use stm32_metapac::{HASH, hash::Hash};
use stm32u5::stm32u5a5::RCC;

const POLLS: u32 = 4096;
const DINIS: u32 = 1;
const DCIS: u32 = 2;
const DMAS: u32 = 4;
const BUSY: u32 = 8;

/// Stage and register snapshots from a failed peripheral operation.
#[derive(Debug)]
pub struct Failure {
    /// Operation stage.
    pub stage: u32,
    /// Status word, or AHB2 enable readback at stage 0x14.
    pub sr: u32,
    /// Control word, or AHB2 reset readback at stage 0x14.
    pub cr: u32,
}

/// Result of a HASH operation.
pub type Result<T> = core::result::Result<T, Failure>;

/// SHA-256 digest and final peripheral status.
pub struct Digest {
    /// Digest bytes in standard SHA-256 order.
    pub bytes: [u8; 32],
    /// Status at digest readiness.
    pub sr: u32,
}

/// HASH controller for callers that exclusively serialize the peripheral.
pub struct Engine<'a>(
    /// RCC register block.
    pub &'a RCC,
);

impl Engine<'_> {
    fn reset(&self) {
        let rcc = self.0;
        rcc.ahb2rstr1().modify(|_, w| w.hashrst().set_bit());
        let _ = rcc.ahb2rstr1().read();
        rcc.ahb2rstr1().modify(|_, w| w.hashrst().clear_bit());
        cortex_m::asm::dsb();
    }

    /// Initialize one SHA-256 message.
    ///
    /// With `gate_clock`, enable the HASH clock and pulse reset first.
    /// Otherwise, require the clock to be active and skip the reset.
    pub fn start(&self, gate_clock: bool) -> Result<Message> {
        let rcc = self.0;
        if gate_clock {
            rcc.ahb2enr1().modify(|_, w| w.hashen().set_bit());
        }
        let enabled = rcc.ahb2enr1().read();
        cortex_m::asm::dsb();
        if gate_clock && enabled.hashen().bit() {
            self.reset();
        }
        let reset = rcc.ahb2rstr1().read();
        if !enabled.hashen().bit() || reset.hashrst().bit() {
            return Err(Failure {
                stage: 0x14,
                sr: enabled.bits(),
                cr: reset.bits(),
            });
        }

        let hash = HASH;
        hash.str().write(|_| {});
        hash.cr().write(|w| {
            w.set_algo(3);
            w.set_datatype(2);
            w.set_init(true);
        });
        wait(hash, 0x1f_000f, 0x11_0001, 0x10)?;
        Ok(Message {
            hash,
            packing: Words::default(),
            credits: Credits::new(),
        })
    }

    /// Reset HASH and gate its clock if enabled.
    pub fn stop(&self) {
        let rcc = self.0;
        if rcc.ahb2enr1().read().hashen().bit() {
            self.reset();
            rcc.ahb2enr1().modify(|_, w| w.hashen().clear_bit());
            let _ = rcc.ahb2enr1().read();
            cortex_m::asm::dsb();
        }
    }
}

fn wait(hash: Hash, mask: u32, expected: u32, stage: u32) -> Result<u32> {
    let mut sr = 0;
    for _ in 0..POLLS {
        sr = hash.sr().read().0;
        if sr & (mask | DMAS) == expected {
            return Ok(sr);
        }
    }
    Err(Failure {
        stage,
        sr,
        cr: hash.cr().read().0,
    })
}

/// Active byte-oriented SHA-256 operation.
pub struct Message {
    hash: Hash,
    packing: Words,
    credits: Credits,
}

fn push(hash: Hash, credits: &mut Credits, word: u32) -> Result<()> {
    credits.push(
        || wait(hash, DINIS | BUSY, DINIS, 0x11).map(|_| ()),
        || hash.din().write_value(word),
    )
}

impl Message {
    /// Supply the next fragment. On failure abandon the operation.
    pub fn update(&mut self, input: &[u8]) -> Result<()> {
        self.packing
            .update(input, |word| push(self.hash, &mut self.credits, word))
    }

    fn wait_processing(&self) -> Result<()> {
        // A spent credit includes the look-ahead word that triggered a
        // block. On that boundary wait for the readiness handshake too.
        if self.credits.spent() {
            wait(self.hash, DINIS | BUSY, DINIS, 0x11)?;
        } else {
            wait(self.hash, BUSY, 0, 0x12)?;
        }
        Ok(())
    }

    fn prepare_final(mut self) -> Result<PendingDigest> {
        let hash = self.hash;
        let valid_in_bits =
            if let Some((word, valid_in_bits)) = self.packing.tail() {
                push(hash, &mut self.credits, word)?;
                valid_in_bits
            } else {
                0
            };
        self.wait_processing()?;
        Ok(PendingDigest {
            hash,
            valid_in_bits,
        })
    }

    /// Finalize the message and return the digest. The clock stays on.
    pub fn finish(self) -> Result<Digest> {
        self.prepare_final()?.read()
    }
}

struct PendingDigest {
    hash: Hash,
    valid_in_bits: u8,
}

impl PendingDigest {
    fn read(self) -> Result<Digest> {
        let hash = self.hash;
        // NBLW writes are ignored if DCAL is asserted in the same write.
        hash.str().write(|w| w.set_nblw(self.valid_in_bits));
        hash.str().modify(|w| w.set_dcal(true));
        let sr = wait(hash, DCIS | BUSY, DCIS, 0x13)?;
        let mut bytes = [0; 32];
        for (index, target) in
            bytes.as_chunks_mut::<4>().0.iter_mut().enumerate()
        {
            *target = hash.hr(index).read().to_be_bytes();
        }
        Ok(Digest { bytes, sr })
    }
}
