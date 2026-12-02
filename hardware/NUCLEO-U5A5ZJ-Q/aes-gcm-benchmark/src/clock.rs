//! Reset-only clock transition for STM32U5A5. See experimental-156mhz.md.

use cortex_m::asm;
use stm32_metapac as meta;
use stm32u5::stm32u5a5::Peripherals;

pub const WORDS: usize = 19;
const HSI_HZ: u32 = 16_000_000;
const M: u32 = 3;
const N: u32 = 58;
const FRAC_SCALE: u64 = 8192;
const FRAC_N: u32 = 4096;
const R: u32 = 2;
const BOOST_DIV: u32 = 2;
const fn vco_scaled(source_hz: u32) -> u64 {
    source_hz as u64 * (N as u64 * FRAC_SCALE + FRAC_N as u64)
}

const fn pll_r_hz(source_hz: u32) -> u32 {
    (vco_scaled(source_hz) / (M as u64 * R as u64 * FRAC_SCALE)) as u32
}

const NOMINAL_HZ: u32 = pll_r_hz(HSI_HZ);
const PLL_CONFIG_UNLATCHED: u32 = 0x41202;
const PLL_CONFIG: u32 = PLL_CONFIG_UNLATCHED | (1 << 4);
const PLL_FRACTION: u32 = FRAC_N << 3;
const PLL_DIVIDERS: u32 = ((R - 1) << 24) | (N - 1);
const WAIT_POLLS: u32 = 100_000;

// 1024 decrement/branch iterations give at least 1024 core cycles.
// Even at the final nominal rate, this exceeds the required 5 us.
const DWELL_CYCLES: u32 = 1024;

#[repr(u32)]
pub enum Failure {
    ResetState = 0x101,
    RegisterClock = 0x102,
    Regulator = 0x103,
    Hsi = 0x104,
    PllConfig = 0x105,
    Voltage = 0x106,
    Booster = 0x107,
    Memory = 0x108,
    IntermediateDivider = 0x109,
    PllLock = 0x10a,
    Switch = 0x10b,
    IntermediateState = 0x10c,
    FinalState = 0x10d,
}

fn wait(mut ready: impl FnMut() -> bool) -> bool {
    (0..WAIT_POLLS).any(|_| ready())
}

fn require(ok: bool, code: Failure) -> Result<(), Failure> {
    ok.then_some(()).ok_or(code)
}

pub fn initialize(p: &Peripherals) -> Result<(), Failure> {
    let rcc = &p.RCC;
    let cr = rcc.cr().read();
    require(
        p.DBGMCU.idcode().read().bits() & 0xffff0fff == 0x30010481
            && crate::platform::cpuid() == 0x410fd214
            && cr.msisrdy().bit_is_set()
            && cr.msipllen().bit_is_clear()
            && rcc.icscr1().read().msirgsel().bit_is_clear()
            && rcc.csr().read().msissrange().bits() == 4
            && rcc.cfgr1().read().bits() & 0xf == 0
            && rcc.cfgr2().read().bits() & 0x77f == 0
            && rcc.icscr3().read().bits() & 0x1f0000 == 0x100000
            && rcc.pll1fracr().read().bits() & 0xfff8 == 0
            && !cr.pll1on().bit()
            && !cr.pll1rdy().bit(),
        Failure::ResetState,
    )?;

    rcc.ahb3enr().modify(|_, w| w.pwren().set_bit());
    rcc.ahb1enr().modify(|_, w| w.ramcfgen().set_bit());
    require(
        rcc.ahb3enr().read().pwren().bit()
            && rcc.ahb1enr().read().ramcfgen().bit(),
        Failure::RegisterClock,
    )?;
    asm::dsb();

    // LDO is the reset regulator. Keep its selection and verify active mode.
    require(
        p.PWR.cr3().read().bits() & 2 == 0
            && wait(|| p.PWR.svmsr().read().bits() & 2 == 0),
        Failure::Regulator,
    )?;
    require(
        p.PWR.vosr().read().bits() & ((1 << 18) | (1 << 14)) == 0,
        Failure::ResetState,
    )?;

    rcc.cr().modify(|_, w| w.hsion().set_bit());
    require(
        wait(|| rcc.cr().read().bits() & 0x500 == 0x500),
        Failure::Hsi,
    )?;

    // DS13543 Table 74: allow HSI16 to stabilize at the reset clock.
    asm::delay(64);

    // RM0456 §10.5.4 requires the booster source before the VOS change.
    rcc.pll1cfgr().modify(|_, w| {
        w.pll1src()
            .hsi16()
            .pll1rge()
            .range1()
            .pll1m()
            .div3()
            .pll1mboost()
            .div2()
            .pll1fracen()
            .clear_bit()
            .pll1pen()
            .disabled()
            .pll1qen()
            .disabled()
            .pll1ren()
            .enabled()
    });
    require(
        rcc.pll1cfgr().read().bits() == PLL_CONFIG_UNLATCHED,
        Failure::PllConfig,
    )?;

    p.PWR.vosr().modify(|_, w| w.vos().range1());
    require(
        wait(|| {
            p.PWR.vosr().read().bits() & 0x38000 == 0x38000
                && p.PWR.svmsr().read().bits() & 0x38002 == 0x38000
        }),
        Failure::Voltage,
    )?;
    p.PWR.vosr().modify(|_, w| w.boosten().set_bit());
    require(wait(|| power_ready(p)), Failure::Booster)?;

    // Only LATENCY changes. RAMCFG §6.3.4 Table 47 allows SRAM1 at 0 WS.
    require(p.FLASH.acr().read().bits() & 0x800 == 0, Failure::Memory)?;
    meta::FLASH.acr().modify(|w| w.set_latency(4));
    require(memory_ready(p), Failure::Memory)?;
    asm::dsb();
    asm::isb();

    rcc.cfgr2().modify(|_, w| w.hpre().div2());
    require(
        rcc.cfgr2().read().bits() & 0xf == 8,
        Failure::IntermediateDivider,
    )?;
    // PLL1 is still off. P and Q are disabled, with their dividers at zero.
    meta::RCC
        .pll1divr()
        .write_value(meta::rcc::regs::Plldivr(PLL_DIVIDERS));
    require(
        rcc.pll1divr().read().bits() == PLL_DIVIDERS,
        Failure::PllConfig,
    )?;
    // RM0456 §11.4.6, Fig. 42: write FRACN with FRACEN clear, then
    // latch it before enabling PLL1. Leave it untouched once enabled.
    meta::RCC
        .pll1fracr()
        .modify(|w| w.set_pllfracn(FRAC_N as u16));
    require(
        rcc.pll1fracr().read().bits() == PLL_FRACTION,
        Failure::PllConfig,
    )?;
    rcc.pll1cfgr().modify(|_, w| w.pll1fracen().set_bit());
    require(
        rcc.pll1cfgr().read().bits() == PLL_CONFIG,
        Failure::PllConfig,
    )?;
    rcc.cr().modify(|_, w| w.pll1on().set_bit());
    require(
        wait(|| rcc.cr().read().bits() & 0x3000000 == 0x3000000),
        Failure::PllLock,
    )?;
    // Keep executing from divided MSIS after first lock indication.
    // This adds settling time. PLL1RDY is not a frequency measurement.
    asm::delay(DWELL_CYCLES);
    require(
        rcc.cr().read().bits() & 0x3000500 == 0x3000500
            && power_ready(p)
            && memory_ready(p)
            && rcc.cfgr2().read().bits() & 0x77f == 8,
        Failure::IntermediateState,
    )?;

    rcc.cfgr1().modify(|_, w| w.sw().pll());
    require(
        wait(|| rcc.cfgr1().read().bits() & 0xf == 0xf),
        Failure::Switch,
    )?;
    asm::dsb();
    asm::isb();
    require(configured(&snapshot(p), 8), Failure::IntermediateState)?;
    asm::delay(DWELL_CYCLES);
    require(configured(&snapshot(p), 8), Failure::IntermediateState)?;

    rcc.cfgr2().modify(|_, w| w.hpre().div1());
    asm::dsb();
    asm::isb();
    require(configured(&snapshot(p), 0), Failure::FinalState)
}

fn power_ready(p: &Peripherals) -> bool {
    p.PWR.cr3().read().bits() & 2 == 0
        && p.PWR.vosr().read().bits() & 0x7c000 == 0x7c000
        && p.PWR.svmsr().read().bits() & 0x38002 == 0x38000
}

fn ram_control(p: &Peripherals) -> u32 {
    if p.RCC.ahb1enr().read().ramcfgen().bit() {
        p.RAMCFG.m1cr().read().bits()
    } else {
        u32::MAX
    }
}

fn memory_ready(p: &Peripherals) -> bool {
    p.FLASH.acr().read().bits() & 0x80f == 4 && ram_control(p) & 0x70000 == 0
}

fn configured(s: &[u32; WORDS], hpre: u32) -> bool {
    s[1] & 0x3000500 == 0x3000500
        && s[3] & 0xf == 0xf
        && s[4] & 0x77f == hpre
        && s[6] & 0x80f == 4
        && s[7] & 0x7c000 == 0x7c000
        && s[11] & 0x1f0000 == 0x100000
        && s[12] == PLL_CONFIG
        && s[13] == PLL_DIVIDERS
        && s[14] & 2 == 0
        && s[15] & 0x38002 == 0x38000
        && s[16] & 0x70000 == 0
        && s[18] == PLL_FRACTION
}

pub fn snapshot(p: &Peripherals) -> [u32; WORDS] {
    let rcc = &p.RCC;
    let powered = rcc.ahb3enr().read().pwren().bit();
    let mut s = [
        0,
        rcc.cr().read().bits(),
        rcc.icscr1().read().bits(),
        rcc.cfgr1().read().bits(),
        rcc.cfgr2().read().bits(),
        rcc.csr().read().bits(),
        p.FLASH.acr().read().bits(),
        if powered {
            p.PWR.vosr().read().bits()
        } else {
            u32::MAX
        },
        p.DBGMCU.idcode().read().bits(),
        crate::platform::cpuid(),
        rcc.icscr2().read().bits(),
        rcc.icscr3().read().bits(),
        rcc.pll1cfgr().read().bits(),
        rcc.pll1divr().read().bits(),
        if powered {
            p.PWR.cr3().read().bits()
        } else {
            u32::MAX
        },
        if powered {
            p.PWR.svmsr().read().bits()
        } else {
            u32::MAX
        },
        ram_control(p),
        p.ICACHE.cr().read().bits(),
        rcc.pll1fracr().read().bits(),
    ];
    if configured(&s, 0) {
        s[0] = NOMINAL_HZ;
    }
    s
}

pub fn unchanged(before: &[u32; WORDS], after: &[u32; WORDS]) -> bool {
    configured(before, 0)
        && configured(after, 0)
        && before[6] & 0x100 == after[6] & 0x100
        && before[17] == after[17]
}

const _: () = {
    // DS13543 Rev. 3 Tables 74/79, and RM0456 §10.5.4.
    let hsi_min = 15_650_000;
    let hsi_max = 16_250_000;
    assert!(hsi_min >= 4_000_000 * M && hsi_max <= 8_000_000 * M);
    assert!(hsi_min >= 4_000_000 * BOOST_DIV);
    assert!(hsi_max <= 16_000_000 * BOOST_DIV);
    assert!(vco_scaled(hsi_min) >= 128_000_000 * M as u64 * FRAC_SCALE);
    assert!(vco_scaled(hsi_max) <= 544_000_000 * M as u64 * FRAC_SCALE);
    assert!(NOMINAL_HZ == 156_000_000);
    assert!(pll_r_hz(hsi_max) == 158_437_500);
    assert!(pll_r_hz(hsi_max) < 160_000_000);
    assert!(pll_r_hz(hsi_max) / 2 < 80_000_000);
};
