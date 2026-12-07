//! Software-only AES-256-GCM benchmark for the NUCLEO-U5A5ZJ-Q.

#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

mod cases;
mod clock;
mod platform;
mod results;
mod timing;
mod vectors;

#[path = "../../aes-gcm-marginal/icache.rs"]
mod icache;
#[path = "../../aes-gcm-marginal/matrix.rs"]
mod marginal;

use core::panic::PanicInfo;
use cortex_m_rt::entry;

const BUFFER_IN_BYTES: usize = marginal::MAX_IN_BYTES;

#[entry]
fn main() -> ! {
    cortex_m::interrupt::disable();
    let message = cortex_m::singleton!(: [u8; BUFFER_IN_BYTES] =
        [0; BUFFER_IN_BYTES])
    .unwrap();
    let ciphertext = cortex_m::singleton!(: [u8; BUFFER_IN_BYTES] =
        [0; BUFFER_IN_BYTES])
    .unwrap();
    let quarantine = cortex_m::singleton!(: [u8; BUFFER_IN_BYTES] =
        [0; BUFFER_IN_BYTES])
    .unwrap();

    results::run(|results| {
        results.primask = cortex_m::register::primask::read_raw() & 1;
        let p = stm32u5::stm32u5a5::Peripherals::take().unwrap();
        let setup = clock::initialize(&p);
        results.clock = clock::snapshot(&p);
        if let Err(stage) = setup {
            results.status = stage as u32;
            return;
        }
        if icache::ENABLED {
            let ready = icache::initialize(&p);
            results.clock = clock::snapshot(&p);
            if !ready || !icache::clock_profile(&results.clock) {
                results.status = 0x110;
                return;
            }
        }
        let core = cortex_m::Peripherals::take().unwrap();
        let timer = platform::Timer::start(core);
        results.counter = platform::counter_config();
        let Some(mut timer) = timer else {
            results.status = 1;
            return;
        };
        results.checks = vectors::verify(&mut quarantine[..13]);
        if results.checks != results::EXPECTED_CHECKS {
            results.status = 2;
            return;
        }
        let monitor = if icache::ENABLED {
            let Some(before) = icache::start(&p) else {
                results.status = 0x111;
                return;
            };
            Some(before)
        } else {
            None
        };
        cases::run(results, &mut timer, message, ciphertext, quarantine);
        if let Some(before) = monitor {
            let (words, ok) = icache::stop(&p, before);
            results.cache_evidence(words);
            if !ok {
                results.status |= 8;
            }
        }
        results.clock_after = clock::snapshot(&p);
        if !clock::unchanged(&results.clock, &results.clock_after)
            || (icache::ENABLED && !icache::clock_profile(&results.clock_after))
        {
            results.status |= 8;
        }
    })
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    loop {
        cortex_m::asm::nop();
    }
}
