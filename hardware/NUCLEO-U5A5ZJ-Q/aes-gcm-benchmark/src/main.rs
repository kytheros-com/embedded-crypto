//! Software-only AES-256-GCM benchmark for the NUCLEO-U5A5ZJ-Q.

#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

mod cases;
mod platform;
mod results;
mod vectors;

use core::panic::PanicInfo;
use cortex_m_rt::entry;

const BUFFER_IN_BYTES: usize = 16_384;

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
        results.clock = platform::snapshot();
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
        cases::run(results, &mut timer, message, ciphertext, quarantine);
        if results.clock != platform::snapshot() {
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
