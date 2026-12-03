//! Correctness preflight and timed calls to the public SHA-2 contexts.

use core::hint::black_box;
use kytheros_sha2::{sha256::Sha256Context, sha512::Sha512Context};

use crate::{evidence as ev, platform::Timer, vectors};

const LENGTHS: [usize; 19] = [
    0, 1, 16, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 256, 512, 1024,
    1500, 4096, 16_384,
];
const FINAL_LENGTHS: [usize; 8] = [0, 55, 56, 64, 111, 112, 128, 1500];

trait Hash: Sized {
    type Workspace: Default;
    type Digest: AsRef<[u8]>;

    fn new() -> Self;
    fn update(&mut self, bytes: &[u8], work: &mut Self::Workspace);
    fn finish(self, work: &mut Self::Workspace) -> Self::Digest;
}

macro_rules! context {
    ($context:ty, $span:path, $word:ty, $digest:expr) => {
        impl Hash for $context {
            type Workspace = [$word; 16];
            type Digest = [u8; $digest];

            fn new() -> Self {
                Self::new()
            }

            fn update(&mut self, bytes: &[u8], work: &mut Self::Workspace) {
                let span = <$span>::new(bytes, 0, bytes.len() * 8).unwrap();
                self.update(span, work).unwrap();
            }

            fn finish(self, work: &mut Self::Workspace) -> Self::Digest {
                self.finalize(work)
            }
        }
    };
}

context!(Sha256Context, kytheros_sha2::sha256::BitSpan, u32, 32);
context!(Sha512Context, kytheros_sha2::sha512::BitSpan, u64, 64);

fn feed<H: Hash>(
    hash: &mut H,
    work: &mut H::Workspace,
    message: &[u8],
    chunk_in_bytes: usize,
) {
    if chunk_in_bytes == 0 || message.is_empty() {
        hash.update(message, work);
    } else {
        for chunk in message.chunks(chunk_in_bytes) {
            hash.update(chunk, work);
        }
    }
}

fn preflight<H: Hash>(vectors: &[vectors::Vector], shift: u32) -> bool {
    let mut work = H::Workspace::default();
    for (index, &(message, expected)) in vectors.iter().enumerate() {
        for chunk_in_bytes in [0, 7] {
            let mut context = H::new();
            feed(&mut context, &mut work, message, chunk_in_bytes);
            if context.finish(&mut work).as_ref() != expected {
                ev::save(13, &[1, shift / 4, index as u32]);
                ev::set(18, chunk_in_bytes as u32);
                return false;
            }
        }
        ev::set(7, ev::get(7) | (1 << (shift + index as u32)));
    }
    true
}

fn sample<T>(
    timer: &mut Timer,
    index: usize,
    operation: impl FnOnce() -> T,
) -> Result<T, u32> {
    ev::set(18, index as u32);
    let mut operation = Some(operation);
    let mut output = None;
    let cycles =
        timer.measure(&mut || output = Some(operation.take().unwrap()()));
    ev::set(index, cycles);
    if cycles == 0 {
        ev::save(13, &[2, index as u32, 0]);
        return Err(3);
    }
    Ok(black_box(output.unwrap()))
}

fn verify(digest: &[u8], expected: &[u8], index: usize) -> Result<(), u32> {
    if digest != expected {
        ev::save(13, &[3, index as u32, 0]);
        return Err(3);
    }
    ev::set(18, 0);
    Ok(())
}

fn matrix<H: Hash>(
    timer: &mut Timer,
    algorithm: u32,
    matrix: &[&[u8]],
    message: &[u8],
) -> Result<(), u32> {
    let mut work = H::Workspace::default();
    let init = ev::record(algorithm, 0, 0, 0);
    for i in 0..ev::SAMPLES {
        let ctx = sample(timer, init + i, H::new)?;
        verify(ctx.finish(&mut work).as_ref(), matrix[0], init + i)?;
    }
    for (size_in_bytes, &expected) in LENGTHS.into_iter().zip(matrix) {
        let message = &message[..size_in_bytes];
        for chunk_in_bytes in [0, 7, 64, 128] {
            let category = if chunk_in_bytes == 0 { 1 } else { 2 };
            let record =
                ev::record(algorithm, category, size_in_bytes, chunk_in_bytes);
            for i in 0..ev::SAMPLES {
                let input = black_box(message);
                let digest = sample(timer, record + i, || {
                    let mut ctx = H::new();
                    feed(&mut ctx, &mut work, input, chunk_in_bytes);
                    ctx.finish(&mut work)
                })?;
                verify(digest.as_ref(), expected, record + i)?;
            }
        }
        if FINAL_LENGTHS.contains(&size_in_bytes) {
            let record = ev::record(algorithm, 3, size_in_bytes, 0);
            for i in 0..ev::SAMPLES {
                let mut ctx = H::new();
                feed(&mut ctx, &mut work, black_box(message), 0);
                let ctx = black_box(ctx);
                let digest =
                    sample(timer, record + i, || ctx.finish(&mut work))?;
                verify(digest.as_ref(), expected, record + i)?;
            }
        }
    }
    Ok(())
}

pub fn run(timer: &mut Timer) -> Result<(), u32> {
    if !preflight::<Sha256Context>(vectors::KAT256, 0)
        || !preflight::<Sha512Context>(vectors::KAT512, 4)
    {
        return Err(2);
    }
    let message = cortex_m::singleton!(: [u8; 16_384] = [0; 16_384]).unwrap();
    for (i, byte) in message.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }
    matrix::<Sha256Context>(timer, 256, vectors::MATRIX256, message)?;
    matrix::<Sha512Context>(timer, 512, vectors::MATRIX512, message)
}

const _: () = {
    assert!(LENGTHS.len() == vectors::MATRIX256.len());
    assert!(LENGTHS.len() == vectors::MATRIX512.len());
    assert!(ev::COUNT == 2 * (1 + LENGTHS.len() * 4 + FINAL_LENGTHS.len()));
    assert!(size_of::<Sha256Context>() == 112);
    assert!(size_of::<Sha512Context>() == 216);
};
