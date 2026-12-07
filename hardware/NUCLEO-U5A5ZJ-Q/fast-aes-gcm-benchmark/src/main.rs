//! Standalone NUCLEO-U5A5ZJ-Q fast AES experiment.

#![no_std]
#![no_main]

mod accelerator;
mod empty;
mod evidence;
mod leds;
mod retained;
mod workload;

#[path = "../../aes-gcm-benchmark/src/clock.rs"]
mod clock;
#[path = "../../aes-gcm-benchmark/src/platform.rs"]
mod platform;
use stm32u5_fast_aes_gcm_benchmark::timing;
mod vectors;

#[path = "../../aes-gcm-marginal/icache.rs"]
mod icache;
#[path = "../../aes-gcm-marginal/matrix.rs"]
mod marginal;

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
    let mut before = clock::snapshot(p);
    evidence::save(19, &before);
    if let Err(stage) = setup {
        evidence::save(38, &before);
        evidence::complete(stage as u32);
        let hz = if before[0] == 152_000_000 {
            before[0]
        } else {
            // The reused transition can fail before reaching final HCLK.
            4_000_000
        };
        leds::terminal_systick(&mut core.SYST, hz);
    }
    if icache::ENABLED {
        let ready = icache::initialize(p);
        before = clock::snapshot(p);
        evidence::save(19, &before);
        if !ready || !icache::clock_profile(&before) {
            evidence::save(38, &before);
            return Err(0x110);
        }
    }
    let result = (|| {
        if !icache::ENABLED && !uncached(&before) {
            return Err(4u32);
        }
        let mut timer = platform::Timer::start(core).ok_or(1u32)?;
        evidence::save(11, &platform::counter_config());
        let aes = accelerator::Accelerator(&p.AES, &p.RCC);
        let result = workload::run(&aes, &mut timer, p);
        aes.reset();
        p.RCC.ahb2enr1().modify(|_, w| w.aesen().clear_bit());
        result
    })();
    let after = clock::snapshot(p);
    evidence::save(38, &after);
    result?;
    let cache_ok = if icache::ENABLED {
        icache::clock_profile(&after)
    } else {
        uncached(&after)
    };
    if clock::unchanged(&before, &after) && cache_ok {
        Ok(())
    } else {
        Err(4)
    }
}

fn uncached(snapshot: &[u32; clock::WORDS]) -> bool {
    snapshot[6] & 0x100 == 0 && snapshot[17] & 1 == 0
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    evidence::complete(6);
    leds::terminal(false, 4_000_000)
}
