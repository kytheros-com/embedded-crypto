//! Bounded little-endian word ABI for post-run SWD capture.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const HEADER: usize = 76;
pub const STRIDE: usize = 13;
pub const COUNT: usize = 170;
pub const SAMPLES: usize = 9;

static SHA2_RESULTS: [AtomicU32; HEADER + STRIDE * COUNT] =
    [const { AtomicU32::new(0) }; HEADER + STRIDE * COUNT];

pub fn get(index: usize) -> u32 {
    SHA2_RESULTS[index].load(Relaxed)
}

pub fn set(index: usize, value: u32) {
    SHA2_RESULTS[index].store(value, Relaxed);
}

pub fn save(start: usize, words: &[u32]) {
    for (offset, &word) in words.iter().enumerate() {
        set(start + offset, word);
    }
}

pub fn initialize(reset: u32) {
    set(4, 0);
    cortex_m::asm::dsb();
    save(
        0,
        &[
            u32::from_le_bytes(*b"SHB1"),
            1,
            HEADER as u32 * 4,
            STRIDE as u32 * 4,
            0,
            0,
            0,
            0,
            stm32u5_fast_aes_gcm_benchmark::journal::SCHEME,
            4,
            reset,
        ],
    );
    // Preserve the complete build ID as a string in the linked image.
    let build = core::hint::black_box(env!("BENCH_BUILD_ID").as_bytes());
    for (i, chunk) in build.as_chunks::<4>().0.iter().enumerate() {
        set(57 + i, u32::from_le_bytes(*chunk));
    }
}

pub fn execution(sequence: u64, state: u32) {
    save(73, &[sequence as u32, (sequence >> 32) as u32]);
    set(9, state);
    set(
        75,
        stm32u5_fast_aes_gcm_benchmark::journal::evidence_checksum(
            get(10),
            state,
            sequence,
        ),
    );
}

pub fn complete(status: u32) {
    set(6, status);
    cortex_m::asm::dsb();
    set(4, u32::from_le_bytes(*b"DONE"));
    cortex_m::asm::dsb();
}

pub fn record(
    algorithm: u32,
    operation: u32,
    size_in_bytes: usize,
    chunk_in_bytes: usize,
) -> usize {
    let index = get(5) as usize;
    let offset = HEADER + index * STRIDE;
    save(
        offset,
        &[
            algorithm,
            operation,
            size_in_bytes as u32,
            chunk_in_bytes as u32,
        ],
    );
    set(5, index as u32 + 1);
    offset + 4
}
