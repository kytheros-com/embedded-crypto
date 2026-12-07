//! Fixed SRAM evidence ABI. See README.md for field definitions.

use core::{mem::size_of, ptr};

use crate::{
    icache, marginal,
    platform::{Timer, TimingFailure},
};

pub const SAMPLES: usize = 9;
pub const RECORDS: usize = if marginal::ENABLED {
    marginal::RECORDS
} else {
    446
};
const VERSION: u32 = if icache::ENABLED {
    5
} else if marginal::ENABLED {
    4
} else {
    3
};
const CACHE_WORDS: usize = if icache::ENABLED { icache::WORDS } else { 0 };
pub const MAGIC: u32 = u32::from_le_bytes(*b"GCB1");
pub const DONE: u32 = u32::from_le_bytes(*b"DONE");
pub const EXPECTED_CHECKS: u32 = 0xff;
pub const SOURCE: &[u8; 40] = b"4d3f7f6575b41dd79a25a0b831521879c5334772";
pub const BOARD: &[u8; 40] = b"b7dc167dcdc4b100e77e036ff3228a0a29f194eb";
pub const BUILD: &[u8; 64] = env!("BENCH_BUILD_ID")
    .as_bytes()
    .as_array()
    .expect("BENCH_BUILD_ID must contain 64 ASCII hex characters");

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Record {
    category: u32,
    payload_in_bytes: u32,
    aad_in_bytes: u32,
    update_in_bytes: u32,
    iterations: u32,
    sample_count: u32,
    min: u32,
    median: u32,
    max: u32,
    flags: u32,
    raw: [u32; SAMPLES],
}

impl Record {
    pub const EMPTY: Self = Self {
        category: 0,
        payload_in_bytes: 0,
        aad_in_bytes: 0,
        update_in_bytes: 0,
        iterations: 0,
        sample_count: 0,
        min: 0,
        median: 0,
        max: 0,
        flags: 0,
        raw: [0; SAMPLES],
    };

    pub fn new(
        category: u32,
        payload_in_bytes: usize,
        aad_in_bytes: usize,
        update_in_bytes: usize,
        iterations: u32,
    ) -> Self {
        Self {
            category,
            payload_in_bytes: payload_in_bytes as u32,
            aad_in_bytes: aad_in_bytes as u32,
            update_in_bytes: update_in_bytes as u32,
            iterations,
            ..Self::EMPTY
        }
    }

    fn add(&mut self, cycles: u32) {
        self.raw[self.sample_count as usize] = cycles;
        self.sample_count += 1;
    }

    fn finish(&mut self, correct: bool) {
        let mut sorted = self.raw;
        sorted.sort_unstable();
        self.min = sorted[0];
        self.median = sorted[SAMPLES / 2];
        self.max = sorted[SAMPLES - 1];
        self.flags = u32::from(!correct) | (u32::from(self.min == 0) << 1);
    }
}

const DIAGNOSTIC_CAPACITY: usize = 16;

#[repr(C)]
#[derive(Clone, Copy)]
struct Diagnostic {
    case_index: u32,
    sample_index: u32,
    failure: TimingFailure,
}

impl Diagnostic {
    const EMPTY: Self = Self {
        case_index: 0,
        sample_index: 0,
        failure: TimingFailure::EMPTY,
    };
}

#[repr(C)]
struct Diagnostics {
    total: u32,
    entries: [Diagnostic; DIAGNOSTIC_CAPACITY],
}

#[repr(C)]
pub struct Results {
    magic: u32,
    version: u32,
    header_in_bytes: u32,
    record_in_bytes: u32,
    complete: u32,
    count: u32,
    pub status: u32,
    pub checks: u32,
    pub clock: [u32; crate::clock::WORDS],
    pub primask: u32,
    overhead: u32,
    pub counter: [u32; 2],
    source: [u8; 40],
    board: [u8; 40],
    build: [u8; 64],
    pub clock_after: [u32; crate::clock::WORDS],
    cache: [u32; CACHE_WORDS],
    records: [Record; RECORDS],
    diagnostics: Diagnostics,
}

const HEADER_IN_BYTES: usize = 344 + 4 * CACHE_WORDS;
const _: () =
    assert!(core::mem::offset_of!(Results, records) == HEADER_IN_BYTES);
const _: () = assert!(size_of::<Record>() == 76);
const _: () = assert!(size_of::<Diagnostic>() == 32);
const _: () = assert!(size_of::<Diagnostics>() == 516);
const RECORDS_END: usize = HEADER_IN_BYTES + RECORDS * size_of::<Record>();
const _: () =
    assert!(size_of::<Results>() == RECORDS_END + size_of::<Diagnostics>());
const _: () =
    assert!(core::mem::offset_of!(Results, diagnostics) == RECORDS_END);

#[used]
// SAFETY: Unique externally visible symbol, in zero-initialized SRAM.
#[unsafe(no_mangle)]
static mut BENCH_RESULTS: Results = Results {
    magic: 0,
    version: 0,
    header_in_bytes: 0,
    record_in_bytes: 0,
    complete: 0,
    count: 0,
    status: 0,
    checks: 0,
    clock: [0; crate::clock::WORDS],
    primask: 0,
    overhead: 0,
    counter: [0; 2],
    source: [0; 40],
    board: [0; 40],
    build: [0; 64],
    clock_after: [0; crate::clock::WORDS],
    cache: [0; CACHE_WORDS],
    records: [Record::EMPTY; RECORDS],
    diagnostics: Diagnostics {
        total: 0,
        entries: [Diagnostic::EMPTY; DIAGNOSTIC_CAPACITY],
    },
};

pub fn run(benchmark: impl FnOnce(&mut Results)) -> ! {
    let pointer = &raw mut BENCH_RESULTS;
    // SAFETY: Only the reset entry calls this function. Interrupts are
    // masked and no handler accesses the object. SWD reads after release.
    unsafe {
        let results = &mut *pointer;
        results.magic = MAGIC;
        results.version = VERSION;
        results.header_in_bytes = HEADER_IN_BYTES as u32;
        results.record_in_bytes = size_of::<Record>() as u32;
        results.source = *SOURCE;
        results.board = *BOARD;
        results.build = *BUILD;
        benchmark(results);
        // Expose all writes to the debugger before publishing DONE.
        cortex_m::asm::dsb();
        ptr::write_volatile(&raw mut (*pointer).complete, DONE);
        cortex_m::asm::dsb();
    }
    loop {
        cortex_m::asm::nop();
    }
}

impl Results {
    pub fn cache_evidence(&mut self, words: [u32; icache::WORDS]) {
        self.cache.copy_from_slice(&words);
    }

    pub fn measure(
        &mut self,
        record: &mut Record,
        timer: &mut Timer,
        operation: &mut dyn FnMut(),
    ) {
        let cycles = timer.measure(operation);
        if cycles == 0 {
            self.record_failure(record, timer.last_failure);
        }
        record.add(cycles);
    }

    #[cold]
    #[inline(never)]
    fn record_failure(&mut self, record: &Record, failure: TimingFailure) {
        // Each group publishes its records in category order after sampling.
        let offset = if marginal::ENABLED {
            match record.category {
                0 => 0,
                10..=11 => record.category - 10,
                14..=17 => record.category - 12,
                _ => unreachable!(),
            }
        } else {
            match record.category {
                0..=5 => record.category,
                6..=7 => record.category - 6,
                _ => record.category - 8,
            }
        };
        if let Some(entry) = self
            .diagnostics
            .entries
            .get_mut(self.diagnostics.total as usize)
        {
            *entry = Diagnostic {
                case_index: self.count + offset,
                sample_index: record.sample_count,
                failure,
            };
        }
        self.diagnostics.total += 1;
    }

    pub fn push(&mut self, mut record: Record, correct: bool) {
        record.finish(correct);
        if record.category == 0 {
            self.overhead = record.median;
        }
        if record.flags != 0 {
            self.status |= 4;
        }
        self.records[self.count as usize] = record;
        self.count += 1;
    }
}
