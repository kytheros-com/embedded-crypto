//! Incremental AES-256-GCM with 96-bit IVs and 128-bit tags.
//!
//! SP 800-38D (2007) §§6.2, 6.4–6.5 and 7 define the counter, GHASH,
//! GCTR and authentication. The caller must enforce IV uniqueness per
//! encryption key (see §8). Operations take only protected internal
//! buffers and provide no memory isolation or secure erasure.

use super::{Aes256, Block, ghash::Ghash};

const MAX_AAD_IN_BYTES: u64 = u64::MAX / 8;
const MAX_PAYLOAD_IN_BYTES: u64 = (1 << 36) - 32;

/// A rejected GCM operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// AAD arrived after the start of payload processing.
    AadAfterPayload,
    /// The operation already completed or failed.
    Inactive,
    /// The input and output slices differ in length.
    LengthMismatch,
    /// The operation would exceed a length or counter bound.
    LimitExceeded,
    /// The final authentication tag did not match.
    AuthenticationFailed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Aad,
    Payload,
    Finalized,
    Failed,
}

/// Incremental authenticated encryption under a borrowed expanded AES key.
///
/// The caller must ensure IV uniqueness for this key across all encryption
/// operations and enforce any module-level usage and message limits.
/// The first nonempty payload update closes AAD. Any rejected update on an
/// active operation invalidates it. Discard its partial result on failure.
pub struct Encryptor<'key>(Operation<'key>);

impl<'key> Encryptor<'key> {
    /// Starts an encryption operation using a unique caller-supplied IV.
    pub fn new(aes: &'key Aes256, iv: &[u8; 12]) -> Self {
        Self(Operation::new(aes, iv))
    }

    /// Appends AAD. After payload starts, even empty AAD is rejected.
    pub fn update_aad(&mut self, input: &[u8]) -> Result<(), Error> {
        self.0.update_aad(input)
    }

    /// Overwrites an internal plaintext slice with ciphertext.
    ///
    /// An empty slice leaves an active operation in its current phase.
    pub fn encrypt_in_place(&mut self, data: &mut [u8]) -> Result<(), Error> {
        self.0.start_payload(data.len())?;
        self.0.counter.xor(self.0.aes, data);
        self.0.hash.update(data);
        Ok(())
    }

    /// Completes authentication and returns the 16-byte tag once.
    pub fn finalize(&mut self) -> Result<[u8; 16], Error> {
        let tag = self.0.tag()?;
        self.0.phase = Phase::Finalized;
        Ok(tag)
    }
}

/// Incremental authenticated decryption into MCL-owned internal quarantine.
///
/// The caller must keep every output slice inaccessible to external readers
/// and must withhold it from authenticated use until finalization succeeds.
/// The primitive supplies no memory isolation or publication control.
/// On any failure, the caller must discard and securely invalidate every
/// provisional byte. The borrowed AES context can still be used.
pub struct Decryptor<'key>(Operation<'key>);

impl<'key> Decryptor<'key> {
    /// Starts a decryption operation with the message IV.
    pub fn new(aes: &'key Aes256, iv: &[u8; 12]) -> Self {
        Self(Operation::new(aes, iv))
    }

    /// Appends AAD. After payload starts, even empty AAD is rejected.
    pub fn update_aad(&mut self, input: &[u8]) -> Result<(), Error> {
        self.0.update_aad(input)
    }

    /// Writes provisional bytes into a same-length protected output slice.
    ///
    /// The first nonempty update closes AAD. An empty update leaves an
    /// active operation in its current phase. Any rejected update on an
    /// active operation invalidates it without modifying this output slice.
    pub fn decrypt_into_quarantine(
        &mut self,
        ciphertext: &[u8],
        quarantine: &mut [u8],
    ) -> Result<(), Error> {
        self.0.check_active()?;
        if ciphertext.len() != quarantine.len() {
            return self.0.fail(Error::LengthMismatch);
        }
        self.0.start_payload(ciphertext.len())?;
        self.0.hash.update(ciphertext);
        quarantine.copy_from_slice(ciphertext);
        self.0.counter.xor(self.0.aes, quarantine);
        Ok(())
    }

    /// Verifies the complete tag once and reports authentication status.
    ///
    /// Success allows the MCL to consider publication under its policy.
    /// Failure invalidates the operation and every provisional output.
    pub fn finalize(&mut self, expected: &[u8; 16]) -> Result<(), Error> {
        let tag = self.0.tag()?;
        if !tags_equal(&tag, expected) {
            return self.0.fail(Error::AuthenticationFailed);
        }
        self.0.phase = Phase::Finalized;
        Ok(())
    }
}

struct Operation<'key> {
    aes: &'key Aes256,
    hash: Ghash,
    counter: Counter,
    tag_mask: Block,
    aad_in_bytes: u64,
    payload_in_bytes: u64,
    phase: Phase,
}

impl<'key> Operation<'key> {
    fn new(aes: &'key Aes256, iv: &[u8; 12]) -> Self {
        let mut h = [0; 16];
        let mut tag_mask = counter_block(iv, 1);
        aes.encrypt_blocks(&mut h, &mut tag_mask);
        Self {
            aes,
            hash: Ghash::new(&h),
            counter: Counter {
                iv: *iv,
                last: 1,
                stream: [0; 16],
                remaining_in_bytes: 0,
            },
            tag_mask,
            aad_in_bytes: 0,
            payload_in_bytes: 0,
            phase: Phase::Aad,
        }
    }

    fn check_active(&self) -> Result<(), Error> {
        match self.phase {
            Phase::Aad | Phase::Payload => Ok(()),
            Phase::Finalized | Phase::Failed => Err(Error::Inactive),
        }
    }

    fn fail<T>(&mut self, error: Error) -> Result<T, Error> {
        self.phase = Phase::Failed;
        Err(error)
    }

    fn update_aad(&mut self, input: &[u8]) -> Result<(), Error> {
        self.check_active()?;
        if self.phase != Phase::Aad {
            return self.fail(Error::AadAfterPayload);
        }
        let Some(total) =
            checked_length(self.aad_in_bytes, input.len(), MAX_AAD_IN_BYTES)
        else {
            return self.fail(Error::LimitExceeded);
        };
        self.aad_in_bytes = total;
        self.hash.update(input);
        Ok(())
    }

    fn start_payload(&mut self, count_in_bytes: usize) -> Result<(), Error> {
        self.check_active()?;
        let Some(total) = checked_length(
            self.payload_in_bytes,
            count_in_bytes,
            MAX_PAYLOAD_IN_BYTES,
        ) else {
            return self.fail(Error::LimitExceeded);
        };
        if !self.counter.can_xor(count_in_bytes) {
            return self.fail(Error::LimitExceeded);
        }
        if count_in_bytes != 0 && self.phase == Phase::Aad {
            self.hash.pad_domain();
            self.phase = Phase::Payload;
        }
        self.payload_in_bytes = total;
        Ok(())
    }

    // SP 800-38D §7.1 steps 5–6 and §7.2 steps 6–7.
    fn tag(&mut self) -> Result<Block, Error> {
        self.check_active()?;
        let mut lengths = [0; 16];
        // Preflight bounds both products before processing any input.
        lengths[..8].copy_from_slice(&(self.aad_in_bytes * 8).to_be_bytes());
        lengths[8..]
            .copy_from_slice(&(self.payload_in_bytes * 8).to_be_bytes());
        self.hash.pad_domain();
        self.hash.update(&lengths);
        let mut tag = self.hash.digest();
        xor_bytes(&mut tag, &self.tag_mask);
        Ok(tag)
    }
}

fn checked_length(
    total_in_bytes: u64,
    count_in_bytes: usize,
    limit_in_bytes: u64,
) -> Option<u64> {
    let total_in_bytes =
        total_in_bytes.checked_add(u64::try_from(count_in_bytes).ok()?)?;
    (total_in_bytes <= limit_in_bytes).then_some(total_in_bytes)
}

struct Counter {
    iv: [u8; 12],
    last: u32,
    stream: Block,
    remaining_in_bytes: usize,
}

impl Counter {
    fn can_xor(&self, count_in_bytes: usize) -> bool {
        let fresh_in_bytes =
            count_in_bytes.saturating_sub(self.remaining_in_bytes);
        let blocks = fresh_in_bytes.div_ceil(16);
        u32::try_from(blocks)
            .ok()
            .and_then(|count| self.last.checked_add(count))
            .is_some()
    }

    fn next(&mut self) -> Block {
        // Preflight reserves every new block before any output is written.
        self.last = self.last.checked_add(1).expect("preflighted counter");
        counter_block(&self.iv, self.last)
    }

    fn xor(&mut self, aes: &Aes256, mut data: &mut [u8]) {
        let count_in_bytes = data.len().min(self.remaining_in_bytes);
        let start_in_bytes = 16 - self.remaining_in_bytes;
        let end_in_bytes = start_in_bytes + count_in_bytes;
        let (prefix, tail) = data.split_at_mut(count_in_bytes);
        xor_bytes(prefix, &self.stream[start_in_bytes..end_in_bytes]);
        self.remaining_in_bytes -= count_in_bytes;
        data = tail;

        let (pairs, tail) = data.as_chunks_mut::<32>();
        for pair in pairs {
            let mut first = self.next();
            let mut second = self.next();
            aes.encrypt_blocks(&mut first, &mut second);
            let (left, right) = pair.split_at_mut(16);
            xor_bytes(left, &first);
            xor_bytes(right, &second);
        }
        let (blocks, tail) = tail.as_chunks_mut::<16>();
        if let Some(block) = blocks.first_mut() {
            let mut first = self.next();
            if tail.is_empty() {
                aes.encrypt_block(&mut first);
            } else {
                let mut second = self.next();
                aes.encrypt_blocks(&mut first, &mut second);
                self.save_tail(second, tail);
                xor_bytes(block, &first);
                return;
            }
            xor_bytes(block, &first);
        }
        if !tail.is_empty() {
            let mut stream = self.next();
            aes.encrypt_block(&mut stream);
            self.save_tail(stream, tail);
        }
    }

    fn save_tail(&mut self, stream: Block, tail: &mut [u8]) {
        xor_bytes(tail, &stream[..tail.len()]);
        self.stream = stream;
        self.remaining_in_bytes = 16 - tail.len();
    }
}

fn counter_block(iv: &[u8; 12], counter: u32) -> Block {
    let mut block = [0; 16];
    block[..12].copy_from_slice(iv);
    block[12..].copy_from_slice(&counter.to_be_bytes());
    block
}

fn xor_bytes(output: &mut [u8], mask: &[u8]) {
    for (dest, source) in output.iter_mut().zip(mask) {
        *dest ^= source;
    }
}

// Isolate the complete comparison so generated code can be inspected.
#[inline(never)]
fn tags_equal(actual: &Block, expected: &Block) -> bool {
    let mut difference = 0;
    for (a, b) in actual.iter().zip(expected) {
        difference |= a ^ b;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_counter_exhaustion_preflight() {
        let aes = Aes256::new(&[0; 32]);
        let mut op = Encryptor::new(&aes, &[0; 12]);
        op.0.aad_in_bytes = MAX_AAD_IN_BYTES - 1;
        assert_eq!(op.update_aad(&[0]), Ok(()));
        assert_eq!(op.update_aad(&[0]), Err(Error::LimitExceeded));
        assert_eq!(op.finalize(), Err(Error::Inactive));

        let mut op = Encryptor::new(&aes, &[0; 12]);
        op.0.payload_in_bytes = MAX_PAYLOAD_IN_BYTES - 16;
        op.0.counter.last = u32::MAX - 1;
        assert_eq!(op.encrypt_in_place(&mut [0]), Ok(()));
        assert_eq!(op.0.counter.last, u32::MAX);
        assert_eq!(op.0.counter.remaining_in_bytes, 15);
        assert_eq!(op.encrypt_in_place(&mut [0; 15]), Ok(()));
        assert_eq!(op.0.payload_in_bytes, MAX_PAYLOAD_IN_BYTES);
        assert_eq!(op.encrypt_in_place(&mut []), Ok(()));
        let mut untouched = [0xa5];
        assert_eq!(
            op.encrypt_in_place(&mut untouched),
            Err(Error::LimitExceeded)
        );
        assert_eq!(untouched, [0xa5]);

        // Exercise the independent counter guard with a test-only fixture.
        let mut op = Encryptor::new(&aes, &[0; 12]);
        op.0.counter.last = u32::MAX;
        assert_eq!(
            op.encrypt_in_place(&mut untouched),
            Err(Error::LimitExceeded)
        );
        assert_eq!(untouched, [0xa5]);
        assert_eq!(checked_length(u64::MAX, 1, u64::MAX), None);
        assert_eq!(
            checked_length(0, usize::MAX, MAX_AAD_IN_BYTES),
            u64::try_from(usize::MAX)
                .ok()
                .filter(|n| *n <= MAX_AAD_IN_BYTES)
        );
    }
}
