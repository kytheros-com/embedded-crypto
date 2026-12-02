//! Read-only clock snapshot and bounded DWT timing windows.

use cortex_m::{
    asm,
    peripheral::{DWT, SYST, syst::SystClkSource},
};
use stm32u5::stm32u5a5::{DBGMCU, FLASH, PWR, RCC};

pub const LIMIT: u32 = 1 << 24;

pub fn snapshot() -> [u32; 14] {
    // SAFETY: Read-only access from the sole benchmark entry point.
    let (rcc, flash, pwr, debug) = unsafe {
        (RCC::steal(), FLASH::steal(), PWR::steal(), DBGMCU::steal())
    };
    // SAFETY: CPUID is an aligned, read-only Cortex-M33 PPB register.
    let cpuid = unsafe { core::ptr::read_volatile(0xe000_ed00 as *const u32) };
    let cr = rcc.cr().read();
    let icscr1 = rcc.icscr1().read();
    let cfgr1 = rcc.cfgr1().read();
    let cfgr2 = rcc.cfgr2().read();
    let csr = rcc.csr().read();
    let nominal_hz = if cr.msisrdy().bit_is_set()
        && cr.msipllen().bit_is_clear()
        && icscr1.msirgsel().bit_is_clear()
        && csr.msissrange().bits() == 4
        && cfgr1.sws().bits() == 0
        && cfgr2.hpre().bits() < 8
    {
        4_000_000
    } else {
        0
    };
    [
        nominal_hz,
        cr.bits(),
        icscr1.bits(),
        cfgr1.bits(),
        cfgr2.bits(),
        csr.bits(),
        flash.acr().read().bits(),
        pwr.vosr().read().bits(),
        debug.idcode().read().bits(),
        cpuid,
        rcc.icscr2().read().bits(),
        rcc.icscr3().read().bits(),
        rcc.pll1cfgr().read().bits(),
        rcc.pll1divr().read().bits(),
    ]
}

pub fn counter_config() -> [u32; 2] {
    // SAFETY: Aligned privileged reads of DEMCR and DWT_CTRL on this core.
    unsafe {
        [
            core::ptr::read_volatile(0xe000_edfc as *const u32),
            core::ptr::read_volatile(0xe000_1000 as *const u32),
        ]
    }
}

pub struct Timer {
    syst: SYST,
}

impl Timer {
    pub fn start(mut core: cortex_m::Peripherals) -> Option<Self> {
        core.DCB.enable_trace();
        asm::dsb();
        asm::isb();
        if !DWT::has_cycle_counter() {
            return None;
        }
        core.DWT.set_cycle_count(0);
        core.DWT.enable_cycle_counter();
        asm::dsb();
        asm::isb();

        // Use SysTick only as an independent long-window rejection guard.
        core.SYST.disable_interrupt();
        core.SYST.set_clock_source(SystClkSource::Core);
        core.SYST.set_reload(LIMIT - 1);
        core.SYST.clear_current();
        core.SYST.enable_counter();
        let syst_before = SYST::get_current();
        let before = stamp();
        for _ in 0..32 {
            asm::nop();
        }
        let after = stamp();
        let syst_after = SYST::get_current();
        (DWT::cycle_counter_enabled()
            && after > before
            && syst_after != syst_before)
            .then_some(Self { syst: core.SYST })
    }

    #[inline(never)]
    pub fn measure(&mut self, operation: &mut dyn FnMut()) -> u32 {
        self.syst.clear_current();
        let before = stamp();
        // Obscure the callback identity even under fat LTO so all windows
        // contain the same indirect dispatch and return sequence.
        core::hint::black_box(operation)();
        let after = stamp();
        if self.syst.has_wrapped() || !DWT::cycle_counter_enabled() {
            return 0;
        }
        after
            .checked_sub(before)
            .filter(|cycles| (1..LIMIT).contains(cycles))
            .unwrap_or_default()
    }
}

#[inline(always)]
fn stamp() -> u32 {
    let value;
    // SAFETY: Privileged Cortex-M33 PPB read after DWT capability checking.
    // The default compiler memory clobber and hardware barriers order the
    // callback's memory operations with respect to both timestamps.
    unsafe {
        core::arch::asm!(
            "dsb sy",
            "isb sy",
            "ldr {value}, [{counter}]",
            value = out(reg) value,
            counter = in(reg) 0xe000_1004u32,
            options(nostack, preserves_flags),
        );
    }
    value
}
