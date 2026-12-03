//! UM2861 §7.5 user LEDs on the default solder-bridge configuration.

use cortex_m::{
    asm,
    peripheral::{SYST, syst::SystClkSource},
};
use stm32_metapac::{GPIOB, GPIOC, GPIOG, RCC, gpio};

const LD1: (gpio::Gpio, usize) = (GPIOC, 7);
const LD2: (gpio::Gpio, usize) = (GPIOB, 7);
const LD3: (gpio::Gpio, usize) = (GPIOG, 2);

fn set((port, pin): (gpio::Gpio, usize), on: bool) {
    port.bsrr().write(|w| {
        w.set_bs(pin, on);
        w.set_br(pin, !on);
    });
}

pub fn initialize(
    syst: &mut SYST,
    p: &stm32u5::stm32u5a5::Peripherals,
) -> bool {
    RCC.ahb2enr1().modify(|w| {
        w.set_gpioben(true);
        w.set_gpiocen(true);
        w.set_gpiogen(true);
    });
    let _ = RCC.ahb2enr1().read();
    for (port, pin) in [LD1, LD2, LD3] {
        set((port, pin), false);
        port.moder()
            .modify(|w| w.set_moder(pin, gpio::vals::Moder::OUTPUT));
    }
    p.RCC.ahb3enr().modify(|_, w| w.pwren().set_bit());
    let _ = p.RCC.ahb3enr().read();
    p.PWR.svmcr().modify(|_, w| w.io2vmen().set_bit());
    let ready = (0..10_000).any(|_| p.PWR.svmsr().read().vddio2rdy().bit());
    if ready {
        p.PWR.svmcr().modify(|_, w| w.io2sv().set_bit());
    }
    p.PWR.svmcr().modify(|_, w| w.io2vmen().clear_bit());
    syst.set_clock_source(SystClkSource::Core);
    syst.disable_interrupt();
    for led in [LD1, LD2, LD3] {
        set(led, true);
        wait(syst, 1_200_000);
        set(led, false);
        wait(syst, 120_000);
    }
    set(LD2, true);
    ready
}

fn wait(syst: &mut SYST, cycles: u32) {
    syst.set_reload(cycles - 1);
    syst.clear_current();
    syst.enable_counter();
    while !syst.has_wrapped() {}
    syst.disable_counter();
}

pub fn terminal_systick(syst: &mut SYST, hz: u32) -> ! {
    heartbeat(false, |ms| {
        let mut cycles = hz / 1000 * ms;
        while cycles != 0 {
            let window = cycles.min(1 << 24);
            wait(syst, window);
            cycles -= window;
        }
    })
}

pub fn terminal(success: bool, hz: u32) -> ! {
    use cortex_m::peripheral::DWT;
    let before = DWT::cycle_count();
    asm::delay(16);
    let counting = DWT::cycle_counter_enabled() && DWT::cycle_count() != before;
    heartbeat(success, |ms| {
        let cycles = hz / 1000 * ms;
        if counting {
            let start = DWT::cycle_count();
            while DWT::cycle_count().wrapping_sub(start) < cycles {}
        } else {
            asm::delay(cycles);
        }
    })
}

fn heartbeat(success: bool, mut delay_ms: impl FnMut(u32)) -> ! {
    set(LD2, false);
    let (led, on, off) = if success {
        (LD1, 150, 850)
    } else {
        (LD3, 500, 500)
    };
    loop {
        set(led, true);
        delay_ms(on);
        set(led, false);
        delay_ms(off);
    }
}
