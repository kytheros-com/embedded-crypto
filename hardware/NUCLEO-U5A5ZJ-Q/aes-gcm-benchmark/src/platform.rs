//! Read-only clock snapshot and bounded DWT timing windows.

use crate::timing::{LIMIT, Rejection, validate};
use cortex_m::{
    asm,
    peripheral::{DWT, SYST, syst::SystClkSource},
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TimingFailure {
    reason: u32,
    before: u32,
    after: u32,
    modular_delta: u32,
    countflag: u32,
    dwt_enabled: u32,
}

impl TimingFailure {
    pub const EMPTY: Self = Self {
        reason: 0,
        before: 0,
        after: 0,
        modular_delta: 0,
        countflag: 0,
        dwt_enabled: 0,
    };
}

pub fn cpuid() -> u32 {
    // SAFETY: CPUID is an aligned, read-only Cortex-M33 PPB register.
    unsafe { core::ptr::read_volatile(0xe000_ed00 as *const u32) }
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
    pub last_failure: TimingFailure,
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
            .then_some(Self {
                syst: core.SYST,
                last_failure: TimingFailure::EMPTY,
            })
    }

    #[inline(never)]
    pub fn measure(&mut self, operation: &mut dyn FnMut()) -> u32 {
        self.syst.clear_current();
        let before = stamp();
        // Obscure the callback identity even under fat LTO so all windows
        // contain the same indirect dispatch and return sequence.
        core::hint::black_box(operation)();
        let after = stamp();
        // This is the only CSR read after the interval. It clears COUNTFLAG.
        let countflag = self.syst.has_wrapped();
        let dwt_enabled = DWT::cycle_counter_enabled();
        match validate(before, after, countflag, dwt_enabled) {
            Ok(cycles) => cycles,
            Err(reason) => {
                self.remember_failure(
                    reason,
                    before,
                    after,
                    countflag,
                    dwt_enabled,
                );
                0
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn remember_failure(
        &mut self,
        reason: Rejection,
        before: u32,
        after: u32,
        countflag: bool,
        dwt_enabled: bool,
    ) {
        self.last_failure = TimingFailure {
            reason: reason as u32,
            before,
            after,
            modular_delta: after.wrapping_sub(before),
            countflag: u32::from(countflag),
            dwt_enabled: u32::from(dwt_enabled),
        };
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
