//! Fast AES, polling and normal software-loaded keys (RM0456 ch. 49).

use stm32u5::stm32u5a5::{AES, RCC};

const POLLS: u32 = 4096;
const LENGTH_MISMATCH: u32 = 0x302;
const LENGTH_LIMIT: u32 = 0x303;

/// Transfer failure with a stage and two diagnostic words.
#[derive(Clone, Copy, Debug)]
pub struct Failure(
    /// Stage, with bit 7 set for a peripheral polling timeout.
    pub u32,
    /// AES status or the input byte length for a length mismatch.
    pub u32,
    /// AES interrupt status or output byte length for a length mismatch.
    pub u32,
);

/// Result of an AES peripheral operation.
pub type Result<T> = core::result::Result<T, Failure>;

/// Register access for a caller-serialized fast AES peripheral.
pub struct Accelerator<'a>(
    /// Fast AES register block.
    pub &'a AES,
    /// RCC register block.
    pub &'a RCC,
);

impl Accelerator<'_> {
    /// Enable the AES clock and pulse the peripheral reset.
    pub fn reset(&self) {
        self.1.ahb2enr1().modify(|_, w| w.aesen().set_bit());
        let _ = self.1.ahb2enr1().read();
        self.1.ahb2rstr1().modify(|_, w| w.aesrst().set_bit());
        let _ = self.1.ahb2rstr1().read();
        self.1.ahb2rstr1().modify(|_, w| w.aesrst().clear_bit());
        cortex_m::asm::dsb();
    }

    fn wait(&self, mask: u32, stage: u32) -> Result<()> {
        for _ in 0..POLLS {
            let sr = self.0.sr().read().bits();
            let isr = self.0.isr().read().bits();
            if sr & 6 != 0 || isr & 6 != 0 {
                return Err(Failure(stage, sr, isr));
            }
            if sr & mask != 0 {
                return Ok(());
            }
        }
        Err(Failure(
            stage | 0x80,
            self.0.sr().read().bits(),
            self.0.isr().read().bits(),
        ))
    }

    /// Reset the peripheral and load a normal AES-256 key.
    pub fn load(&self, key: &[u8; 32]) -> Result<()> {
        self.reset();
        let aes = self.0;
        aes.cr().write(|w| w.keysize().aes256());
        let [a, b, c, d, e, f, g, h] = words(key);
        aes.keyr7().write(|w| w.key().set(a));
        aes.keyr6().write(|w| w.key().set(b));
        aes.keyr5().write(|w| w.key().set(c));
        aes.keyr4().write(|w| w.key().set(d));
        aes.keyr3().write(|w| w.aes_keyr3().set(e));
        aes.keyr2().write(|w| w.keyr().set(f));
        aes.keyr1().write(|w| w.key().set(g));
        aes.keyr0().write(|w| w.key().set(h));
        self.wait(0x80, 1)
    }

    fn clear_completion(&self) {
        self.0.icr().write(|w| w.ccf().clear());
    }

    fn write_and_wait(&self, input: [u32; 4]) -> Result<()> {
        for word in input {
            self.0.dinr().write(|w| w.din().set(word));
        }
        self.wait(1, 2)
    }

    fn acknowledge_and_check(&self) -> Result<()> {
        self.clear_completion();
        let sr = self.0.sr().read().bits();
        let isr = self.0.isr().read().bits();
        if sr & 6 != 0 || isr & 6 != 0 {
            return Err(Failure(3, sr, isr));
        }
        Ok(())
    }

    fn block(&self, input: [u32; 4], output: bool) -> Result<[u8; 16]> {
        self.write_and_wait(input)?;
        let mut bytes = [0; 16];
        if output {
            for chunk in bytes.as_chunks_mut::<4>().0 {
                let word = self.0.doutr().read().bits();
                *chunk = word.to_be_bytes();
            }
        }
        self.acknowledge_and_check()?;
        Ok(bytes)
    }

    fn payload_words(&self, input: [u32; 4]) -> Result<[u32; 4]> {
        self.write_and_wait(input)?;
        let words = core::array::from_fn(|_| self.0.doutr().read().bits());
        self.acknowledge_and_check()?;
        Ok(words)
    }

    /// Encrypt one ECB block after key loading for known-answer checks.
    pub fn ecb(&self, input: &[u8; 16]) -> Result<[u8; 16]> {
        self.0.cr().modify(|_, w| w.en().enabled());
        let result = self.block(words(input), true);
        self.0.cr().modify(|_, w| w.en().disabled());
        result
    }

    /// Start GCM with a 96-bit IV and feed the entire AAD domain.
    pub fn start(&self, iv: &[u8; 12], aad: &[u8], dec: bool) -> Result<()> {
        length_in_bits(aad.len())?;
        let aes = self.0;
        aes.cr().write(|w| {
            let w = w.keysize().aes256().chmod().gcm();
            if dec {
                w.mode().mode3()
            } else {
                w.mode().mode1()
            }
        });
        let [a, b, c] = words(iv);
        aes.ivr3().write(|w| w.ivi().set(a));
        aes.ivr2().write(|w| w.ivi().set(b));
        aes.ivr1().write(|w| w.ivi().set(c));
        aes.ivr0().write(|w| w.ivi().set(2));
        aes.cr().modify(|_, w| w.en().enabled());
        self.wait(1, 4)?;
        self.clear_completion();
        if !aad.is_empty() {
            aes.cr().modify(|_, w| w.gcmph().header().en().enabled());
            for chunk in aad.chunks(16) {
                self.block(padded(chunk), false)?;
            }
        }
        Ok(())
    }

    /// Process the entire payload once into equal-length working storage.
    ///
    /// Decryption output is unauthenticated until the caller verifies the
    /// final tag. Keep it in protected quarantine and discard it on failure.
    /// Pass the same direction as in [Self::start].
    pub fn payload(
        &self,
        input: &[u8],
        output: &mut [u8],
        dec: bool,
    ) -> Result<()> {
        length_in_bits(input.len())?;
        let length_error =
            Failure(LENGTH_MISMATCH, input.len() as u32, output.len() as u32);
        crate::aes_payload::process(
            input,
            output,
            dec,
            length_error,
            || self.enter_payload(),
            |words, padding_in_bytes| {
                if padding_in_bytes != 0 {
                    self.set_padding(padding_in_bytes);
                }
                self.payload_words(words)
            },
        )
    }

    fn enter_payload(&self) {
        self.0
            .cr()
            .modify(|_, w| w.gcmph().payload().en().enabled());
    }

    fn set_padding(&self, padding_in_bytes: u8) {
        self.0.cr().modify(|_, w| w.npblb().set(padding_in_bytes));
    }

    /// Produce the calculated tag and disable the active AES operation.
    ///
    /// Supply the exact unpadded byte lengths used in this operation.
    /// The caller compares the calculated tag for authenticated decryption.
    pub fn finish(
        &self,
        aad_in_bytes: usize,
        payload_in_bytes: usize,
    ) -> Result<[u8; 16]> {
        let aad_in_bits = length_in_bits(aad_in_bytes)?;
        let payload_in_bits = length_in_bits(payload_in_bytes)?;
        self.0.cr().modify(|_, w| w.gcmph().final_().en().enabled());
        let tag = self.block([0, aad_in_bits, 0, payload_in_bits], true);
        self.0.cr().modify(|_, w| w.en().disabled());
        tag
    }
}

// Keep the former driver's zero high words in the two 64-bit lengths.
fn length_in_bits(length_in_bytes: usize) -> Result<u32> {
    u32::try_from(length_in_bytes)
        .ok()
        .and_then(|length| length.checked_mul(8))
        .ok_or(Failure(LENGTH_LIMIT, 0, 0))
}

fn words<const N: usize>(bytes: &[u8]) -> [u32; N] {
    core::array::from_fn(|i| {
        u32::from_be_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap())
    })
}

fn padded(input: &[u8]) -> [u32; 4] {
    let mut block = [0; 16];
    block[..input.len()].copy_from_slice(input);
    words(&block)
}

/// Compare all tag bytes using an XOR accumulator.
pub fn matches_tag(expected: &[u8; 16], actual: &[u8; 16]) -> bool {
    expected
        .iter()
        .zip(actual)
        .fold(0, |diff, (a, b)| diff | (a ^ b))
        == 0
}

#[test]
fn tag_comparison_checks_every_byte() {
    let tag = [0xa5; 16];
    assert!(matches_tag(&tag, &tag));
    for i in 0..tag.len() {
        let mut altered = tag;
        altered[i] ^= 1;
        assert!(!matches_tag(&tag, &altered));
    }
}

#[test]
fn final_lengths_reject_truncation() {
    let max_in_bytes = (u32::MAX / 8) as usize;
    assert_eq!(length_in_bits(0).unwrap(), 0);
    assert_eq!(length_in_bits(13).unwrap(), 104);
    assert_eq!(length_in_bits(max_in_bytes).unwrap(), u32::MAX - 7);
    assert_eq!(
        length_in_bits(max_in_bytes + 1).unwrap_err().0,
        LENGTH_LIMIT
    );
}
