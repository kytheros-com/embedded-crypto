//! Bounded little-endian word ABI for post-run SWD capture.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

const BASE_HEADER: usize = 76;
pub const HEADER: usize = if crate::icache::ENABLED {
    BASE_HEADER + crate::icache::WORDS
} else {
    BASE_HEADER
};
pub const STRIDE: usize = 13;
pub const COUNT: usize = if crate::marginal::ENABLED {
    crate::marginal::RECORDS
} else {
    203
};
const VERSION: u32 = if crate::icache::ENABLED {
    4
} else if crate::marginal::ENABLED {
    3
} else {
    2
};
pub const SAMPLES: usize = 9;

static FAST_AES_RESULTS: [AtomicU32; HEADER + STRIDE * COUNT] =
    [const { AtomicU32::new(0) }; HEADER + STRIDE * COUNT];

pub fn get(index: usize) -> u32 {
    FAST_AES_RESULTS[index].load(Relaxed)
}

pub fn set(index: usize, value: u32) {
    FAST_AES_RESULTS[index].store(value, Relaxed);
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
            u32::from_le_bytes(*b"FAG1"),
            VERSION,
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

pub fn cache_evidence(words: &[u32; crate::icache::WORDS]) {
    save(BASE_HEADER, words);
}

pub fn complete(status: u32) {
    set(6, status);
    cortex_m::asm::dsb();
    set(4, u32::from_le_bytes(*b"DONE"));
    cortex_m::asm::dsb();
}

pub fn record(
    id: u32,
    size_in_bytes: usize,
    aad_in_bytes: usize,
    dec: bool,
) -> usize {
    let index = get(5) as usize;
    let offset = HEADER + index * STRIDE;
    save(
        offset,
        &[
            id,
            size_in_bytes as u32,
            aad_in_bytes as u32,
            u32::from(dec),
        ],
    );
    set(5, index as u32 + 1);
    offset + 4
}
