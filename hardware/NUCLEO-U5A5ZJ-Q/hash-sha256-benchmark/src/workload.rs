//! Known-answer gate and timed CPU-driven HASH operations.

use core::hint::black_box;

use crate::{
    accelerator::{Digest, Engine, Failure, Message, Result},
    evidence as ev,
    platform::Timer,
    vectors,
};

const LENGTHS: [usize; 19] = [
    0, 1, 16, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 256, 512, 1024,
    1500, 4096, 16_384,
];
const FINAL_LENGTHS: [usize; 13] =
    [0, 1, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 1500];
const CHUNKS: [usize; 3] = [7, 64, 128];

fn feed(hash: &mut Message, input: &[u8], chunk_in_bytes: usize) -> Result<()> {
    if chunk_in_bytes == 0 || input.is_empty() {
        return hash.update(input);
    }
    for chunk in input.chunks(chunk_in_bytes) {
        hash.update(chunk)?;
    }
    Ok(())
}

fn complete(
    engine: &Engine<'_>,
    input: &[u8],
    chunk_in_bytes: usize,
    gate_clock: bool,
) -> Result<Digest> {
    let mut hash = engine.start(gate_clock)?;
    feed(&mut hash, input, chunk_in_bytes)?;
    let digest = hash.finish()?;
    if gate_clock {
        engine.stop();
    }
    Ok(digest)
}

fn verify(digest: Digest, expected: &[u8]) -> Result<()> {
    if digest.bytes != expected {
        let difference = digest
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.as_chunks::<4>().0)
            .find(|(actual, want)| actual != want);
        let xor = difference.map_or(0, |(actual, want)| {
            u32::from_be_bytes(*actual) ^ u32::from_be_bytes(*want)
        });
        return Err(Failure {
            stage: 1,
            sr: digest.sr,
            cr: xor,
        });
    }
    Ok(())
}

fn preflight(engine: &Engine<'_>, message: &[u8]) -> Result<()> {
    for (i, &(input, expected)) in vectors::KAT256.iter().enumerate() {
        ev::set(18, (i + 1) as u32);
        verify(complete(engine, input, 0, true)?, expected)?;
        ev::set(7, ev::get(7) | (1 << i));
    }
    for (i, (size_in_bytes, expected)) in
        LENGTHS.into_iter().zip(vectors::MATRIX256).enumerate()
    {
        let bit = vectors::KAT256.len() + i;
        ev::set(18, (bit + 1) as u32);
        for chunk_in_bytes in [0, 7, 64, 128] {
            verify(
                complete(
                    engine,
                    &message[..size_in_bytes],
                    chunk_in_bytes,
                    true,
                )?,
                expected,
            )?;
        }
        ev::set(7, ev::get(7) | (1 << bit));
    }
    Ok(())
}

fn sample<T>(
    timer: &mut Timer,
    index: usize,
    op: impl FnOnce() -> Result<T>,
) -> Result<T> {
    ev::set(18, index as u32);
    let mut op = Some(op);
    let mut output = None;
    let cycles = timer.measure(&mut || output = Some(op.take().unwrap()()));
    ev::set(index, cycles);
    let value = output.unwrap()?;
    if cycles == 0 {
        return Err(Failure {
            stage: 2,
            sr: 0,
            cr: 0,
        });
    }
    Ok(black_box(value))
}

fn matrix(
    engine: &Engine<'_>,
    timer: &mut Timer,
    message: &[u8],
) -> Result<()> {
    let init = ev::record(0, 0, 0);
    for i in 0..ev::SAMPLES {
        let ctx = sample(timer, init + i, || engine.start(true))?;
        verify(ctx.finish()?, vectors::MATRIX256[0])?;
        engine.stop();
    }
    for (size_in_bytes, expected) in LENGTHS.into_iter().zip(vectors::MATRIX256)
    {
        let input = &message[..size_in_bytes];
        complete_cases(engine, timer, input, expected)?;
        if size_in_bytes != 0 && size_in_bytes % 64 == 0 {
            let rec = ev::record(3, size_in_bytes, 0);
            for i in 0..ev::SAMPLES {
                ev::set(18, (rec + i) as u32);
                let mut hash = engine.start(true)?;
                let input = black_box(input);
                sample(timer, rec + i, || {
                    hash.update(input)?;
                    hash.wait_processing()
                })?;
                verify(hash.finish()?, expected)?;
                engine.stop();
            }
        }
        if FINAL_LENGTHS.contains(&size_in_bytes) {
            let rec = ev::record(4, size_in_bytes, 0);
            for i in 0..ev::SAMPLES {
                ev::set(18, (rec + i) as u32);
                let mut hash = engine.start(true)?;
                hash.update(input)?;
                let pending = hash.prepare_final()?;
                verify(sample(timer, rec + i, || pending.read())?, expected)?;
                engine.stop();
            }
        }
    }
    ev::set(18, 0);
    Ok(())
}

fn complete_cases(
    engine: &Engine<'_>,
    timer: &mut Timer,
    input: &[u8],
    expected: &[u8],
) -> Result<()> {
    for (category, chunk_in_bytes) in [(1, 0), (2, 0)]
        .into_iter()
        .chain(CHUNKS.map(|chunk| (5, chunk)))
    {
        let rec = ev::record(category, input.len(), chunk_in_bytes);
        let gate_clock = category != 2;
        if !gate_clock {
            ev::set(18, rec as u32);
            engine.start(true)?;
        }
        for i in 0..ev::SAMPLES {
            let input = black_box(input);
            let digest = sample(timer, rec + i, || {
                complete(engine, input, chunk_in_bytes, gate_clock)
            })?;
            verify(digest, expected)?;
        }
        if !gate_clock {
            engine.stop();
        }
    }
    Ok(())
}

pub fn run(
    engine: &Engine<'_>,
    timer: &mut Timer,
) -> core::result::Result<(), u32> {
    let message = cortex_m::singleton!(: [u8; 16_384] = [0; 16_384]).unwrap();
    for (i, byte) in message.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }
    for status in [2, 3] {
        let outcome = if status == 2 {
            preflight(engine, message)
        } else {
            matrix(engine, timer, message)
        };
        if let Err(failure) = outcome {
            ev::save(13, &[failure.stage, failure.sr, failure.cr]);
            return Err(status);
        }
    }
    Ok(())
}

const _: () = {
    assert!(vectors::KAT256.len() == 4);
    assert!(vectors::MATRIX256.len() == LENGTHS.len());
    assert!(ev::COUNT == 1 + LENGTHS.len() * 5 + 7 + FINAL_LENGTHS.len());
};
