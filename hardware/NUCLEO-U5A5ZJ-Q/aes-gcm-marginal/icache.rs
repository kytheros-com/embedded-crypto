//! STM32U5A5 reset-default two-way ICACHE and aggregate matrix monitoring.

use cortex_m::asm;
use stm32u5::stm32u5a5::{ICACHE, Peripherals};

pub const ENABLED: bool = cfg!(feature = "icache");
pub const WORDS: usize = 16;
const CONFIG_WORDS: usize = 7;
const RESET: u32 = 4;
const ACTIVE: u32 = 5;
const MONITORING: u32 = ACTIVE | (3 << 16);
const WAIT_POLLS: usize = 100_000;

const _: () = assert!(!ENABLED || crate::marginal::ENABLED);

fn snapshot(cache: &ICACHE) -> [u32; CONFIG_WORDS] {
    [
        cache.cr().read().bits(),
        cache.sr().read().bits(),
        cache.ier().read().bits(),
        cache.crr0().read().bits(),
        cache.crr1().read().bits(),
        cache.crr2().read().bits(),
        cache.crr3().read().bits(),
    ]
}

fn valid(words: &[u32; CONFIG_WORDS], control: u32) -> bool {
    words[0] == control
        && words[1] & !2 == 0
        && words[2..] == [0, 0x200, 0x200, 0x200, 0x200]
}

pub fn clock_profile(words: &[u32; crate::clock::WORDS]) -> bool {
    // FLASH_ACR.PRFTEN, RM0456 §7.9.1. A fresh clock snapshot has CR=5.
    words[6] & (1 << 8) == 0 && words[17] == ACTIVE
}

pub fn initialize(p: &Peripherals) -> bool {
    let cache = &p.ICACHE;
    // RM0456 §§8.4.2 and 8.4.5: reset release starts invalidation.
    // C-AHB supplies the clock. There is no run-mode RCC enable bit.
    if !(0..WAIT_POLLS).any(|_| cache.sr().read().bits() == 2)
        || !valid(&snapshot(cache), RESET)
        || p.FLASH.acr().read().prften().bit()
    {
        return false;
    }
    asm::dsb();
    cache.cr().modify(|_, w| w.en().set_bit());
    asm::dsb();
    asm::isb();
    valid(&snapshot(cache), ACTIVE)
}

pub fn start(p: &Peripherals) -> Option<[u32; CONFIG_WORDS]> {
    let cache = &p.ICACHE;
    if !valid(&snapshot(cache), ACTIVE) {
        return None;
    }
    cache
        .cr()
        .modify(|_, w| w.hitmrst().set_bit().missmrst().set_bit());
    asm::dsb();
    if cache.hmonr().read().bits() != 0 || cache.mmonr().read().bits() != 0 {
        return None;
    }
    cache.cr().modify(|_, w| {
        w.hitmrst()
            .clear_bit()
            .missmrst()
            .clear_bit()
            .hitmen()
            .set_bit()
            .missmen()
            .set_bit()
    });
    asm::dsb();
    let before = snapshot(cache);
    valid(&before, MONITORING).then_some(before)
}

pub fn stop(
    p: &Peripherals,
    before: [u32; CONFIG_WORDS],
) -> ([u32; WORDS], bool) {
    let cache = &p.ICACHE;
    let after = snapshot(cache);
    cache
        .cr()
        .modify(|_, w| w.hitmen().clear_bit().missmen().clear_bit());
    asm::dsb();
    let hits = cache.hmonr().read().bits();
    let misses = cache.mmonr().read().bits();
    let mut words = [0; WORDS];
    words[..CONFIG_WORDS].copy_from_slice(&before);
    words[CONFIG_WORDS..2 * CONFIG_WORDS].copy_from_slice(&after);
    words[14..].copy_from_slice(&[hits, misses]);
    let ok = valid(&after, MONITORING)
        && valid(&snapshot(cache), ACTIVE)
        && misses <= u16::MAX as u32;
    (words, ok)
}
