//! Standalone NUCLEO-U5A5ZJ-Q hardware SHA-256 benchmark.

#![no_std]
#![no_main]

mod accelerator;
mod evidence;
#[path = "../../fast-aes-gcm-benchmark/src/leds.rs"]
mod leds;
#[path = "../../fast-aes-gcm-benchmark/src/retained.rs"]
mod retained;
mod workload;

#[path = "../../aes-gcm-benchmark/src/clock.rs"]
mod clock;
#[path = "../../aes-gcm-benchmark/src/platform.rs"]
mod platform;
use stm32u5_hash_sha256_benchmark::timing;
// The shared retained-memory binding resolves its original crate path.
extern crate stm32u5_hash_sha256_benchmark as stm32u5_fast_aes_gcm_benchmark;
#[path = "../../sha2-benchmark/src/vectors.rs"]
pub mod vectors;

use core::panic::PanicInfo;
use cortex_m_rt::entry;
use stm32u5::stm32u5a5::Peripherals;

#[entry]
fn main() -> ! {
    cortex_m::interrupt::disable();
    let p = Peripherals::take().unwrap();
    let mut core = cortex_m::Peripherals::take().unwrap();
    let reset = p.RCC.csr().read().bits();
    evidence::initialize(reset);
    p.RCC.csr().modify(|_, w| w.rmvf().set_bit());
    evidence::set(16, cortex_m::register::primask::read_raw() & 1);
    let options = p.FLASH.optr().read();
    evidence::set(17, options.bits());
    let leds_ready = leds::initialize(&mut core.SYST, &p);
    if !leds_ready || options.tzen().bit() {
        evidence::complete(if leds_ready { 7 } else { 5 });
        leds::terminal_systick(&mut core.SYST, 4_000_000);
    }
    match retained::advance(reset, options.bits()) {
        Ok(update) => evidence::execution(update.sequence, update.state as u32),
        Err(error) => {
            evidence::set(13, error as u32);
            evidence::complete(8);
            leds::terminal_systick(&mut core.SYST, 4_000_000);
        }
    }
    let result = run(&p, core);
    let status = result.err().unwrap_or(0);
    evidence::complete(status);
    let hz = if evidence::get(38) == 152_000_000 {
        152_000_000
    } else {
        // A failed transition can leave a different actual core rate.
        4_000_000
    };
    leds::terminal(status == 0, hz)
}

fn run(p: &Peripherals, mut core: cortex_m::Peripherals) -> Result<(), u32> {
    let setup = clock::initialize(p);
    let before = clock::snapshot(p);
    evidence::save(19, &before);
    evidence::save(76, &hash_clock(p));
    if let Err(stage) = setup {
        evidence::save(38, &before);
        evidence::save(78, &hash_clock(p));
        evidence::complete(stage as u32);
        let hz = if before[0] == 152_000_000 {
            before[0]
        } else {
            // The reused transition can fail before reaching final HCLK.
            4_000_000
        };
        leds::terminal_systick(&mut core.SYST, hz);
    }
    let result = (|| {
        if !uncached(&before) || !hash_idle(p) {
            return Err(4u32);
        }
        let mut timer = platform::Timer::start(core).ok_or(1u32)?;
        evidence::save(11, &platform::counter_config());
        let engine = accelerator::Engine(&p.RCC);
        let result = workload::run(&engine, &mut timer);
        engine.stop();
        result
    })();
    let after = clock::snapshot(p);
    evidence::save(38, &after);
    evidence::save(78, &hash_clock(p));
    result?;
    if clock::unchanged(&before, &after) && uncached(&after) && hash_idle(p) {
        Ok(())
    } else {
        Err(4)
    }
}

fn hash_clock(p: &Peripherals) -> [u32; 2] {
    [
        p.RCC.ahb2enr1().read().bits(),
        p.RCC.ahb2rstr1().read().bits(),
    ]
}

fn hash_idle(p: &Peripherals) -> bool {
    hash_clock(p).iter().all(|word| word & (1 << 17) == 0)
}

fn uncached(snapshot: &[u32; clock::WORDS]) -> bool {
    snapshot[6] & 0x100 == 0 && snapshot[17] & 1 == 0
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    evidence::complete(6);
    leds::terminal(false, 4_000_000)
}
