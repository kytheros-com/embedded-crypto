//! STM32U5A5 ordinary instruction stack-limit characterization.
//!
//! Standalone Platform Integration Layer experiment only. Stack limits
//! constrain checked SP updates; they are not memory-access boundaries.
//! SWD words are little-endian; bit zero is least significant.

#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

use core::arch::{asm, global_asm};
use core::panic::PanicInfo;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use cortex_m::asm::{dsb, isb, nop};
use cortex_m::peripheral::scb::Exception;
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m::peripheral::{MPU, SCB};
use cortex_m::register::control;
use cortex_m_rt as _;
use stm32u5::stm32u5a5::{GPIOC, RCC};

const MSP_TEST: bool =
    cfg!(any(feature = "msp-permissive", feature = "msp-restrictive"));
const RESTRICTIVE: bool = cfg!(any(
    feature = "psp-restrictive",
    feature = "msp-restrictive"
));
const SENTINEL_VALUE: u32 = 0xA5C3_5A3C;
const WORKING_VALUE: u32 = 0xA607_4B19;
const USER_SENTINEL: u32 = 0x5A3C_A5C3;
const GUARD_VALUE: u32 = 0x1357_9BDF;
const MPU_TYPE: u32 = 0x800;
const MPU_CTRL: u32 = 5;
const MAIR0: u32 = 0x44;
const CFSR_W1C: u32 = 0x031F_BFBB;
const HFSR_W1C: u32 = (1 << 30) | (1 << 1);
const HFSR_DEBUGEVT_WRITE: u32 = 1 << 31;
const FRAME_SIZE_IN_BYTES: usize = 32;
const PSP_TOP: u32 = 0x2000_2000;
const MSP_TOP: u32 = 0x2000_3000;
const PSP_GUARD_BELOW: usize = 0x2000_1EF0;
const PSP_GUARD_AT: usize = 0x2000_1F00;
const MSP_GUARD_BELOW: usize = 0x2000_2EF0;
const MSP_GUARD_AT: usize = 0x2000_2F00;

#[cfg(any(
    all(feature = "psp-restrictive", feature = "msp-permissive"),
    all(feature = "psp-restrictive", feature = "msp-restrictive"),
    all(feature = "msp-permissive", feature = "msp-restrictive")
))]
compile_error!("Select at most one stack-limit mode feature");

#[repr(usize)]
enum Field {
    Status,
    Phase,
    BuildMode,
    StartControl,
    StartIpsr,
    StartMsp,
    InitialMspLim,
    InitialPspLim,
    InitialCcr,
    ConfiguredCcr,
    ConfiguredMspLim,
    ConfiguredPspLim,
    MpuType,
    InitialMpuCtrl,
    MpuCtrl,
    Mair0,
    Mair1,
    FlashRbar,
    FlashRlar,
    UserRbar,
    UserRlar,
    SupervisorRbar,
    SupervisorRlar,
    UnusedEnabledMask,
    InitialShcsr,
    ConfiguredShcsr,
    InitialCfsr,
    InitialHfsr,
    ClearedCfsr,
    ClearedHfsr,
    PositiveAddress,
    RestoreAddress,
    StimulusAddress,
    ContinuationAddress,
    PositiveEncoding,
    RestoreEncoding,
    SecondEncoding,
    ProtectedBefore,
    ProtectedAfter,
    HandlerIpsr,
    HandlerControl,
    HandlerSp,
    HandlerMsp,
    HandlerPsp,
    HandlerMspLim,
    HandlerPspLim,
    ExcReturn,
    Primask,
    Basepri,
    Faultmask,
    Icsr,
    Shcsr,
    Cfsr,
    Hfsr,
    Mmfar,
    Bfar,
    FrameValid,
    StackedR0,
    StackedR1,
    StackedR2,
    StackedR3,
    StackedR12,
    StackedLr,
    StackedPc,
    StackedXpsr,
    GuardPspBelow,
    GuardPspAt,
    GuardMspBelow,
    GuardMspAt,
    UnexpectedIpsr,
    Count,
}

#[unsafe(no_mangle)]
static stack_results: [AtomicU32; Field::Count as usize] =
    [const { AtomicU32::new(0) }; Field::Count as usize];
#[unsafe(no_mangle)]
static mut protected_sentinel: u32 = 0;

unsafe extern "C" {
    static _mpu_flash_start: u8;
    static _mpu_flash_end: u8;
    static _mpu_user_start: u8;
    static _mpu_user_end: u8;
    static _mpu_supervisor_start: u8;
    static _mpu_supervisor_end: u8;
    static _stack_start: u8;
    static _stack_end: u8;
    static _psp_bottom: u8;
    static _psp_top: u8;
    static mpu_work: [u32; 16];
    static positive_sub: u16;
    static positive_restore: u16;
    static second_sub: u16;
    static unexpected_continuation: u16;
}

global_asm!(
    include_str!("transition.s"),
    startup = sym startup,
    record_fault = sym record_fault,
    record_unexpected = sym record_unexpected,
    msp = const MSP_TEST as u32,
);
#[cfg(not(any(feature = "msp-permissive", feature = "msp-restrictive")))]
global_asm!(include_str!("probe-psp.s"));
#[cfg(any(feature = "msp-permissive", feature = "msp-restrictive"))]
global_asm!(include_str!("probe-msp.s"));
fn record(field: Field, value: u32) {
    stack_results[field as usize].store(value, Relaxed);
}

fn ipsr() -> u32 {
    let value;
    // SAFETY: MRS IPSR only reads the current exception number.
    unsafe { asm!("mrs {}, IPSR", out(reg) value, options(nomem, nostack)) };
    value
}

/// Terminal failure holds LD1 on after GPIO setup, when available.
fn fail(status: u32) -> ! {
    record(Field::Status, status);
    dsb();
    // SAFETY: Privileged terminal path uses the previously configured GPIO.
    unsafe { GPIOC::steal() }
        .bsrr()
        .write(|w| w.bs7().set_bit());
    loop {
        nop();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Region {
    rbar: u32,
    rlar: u32,
}

impl Region {
    /// Encode a linker-asserted 32-byte aligned window with MAIR index 0.
    fn new(start: *const u8, end: *const u8, permissions: u32) -> Self {
        Self {
            rbar: start.addr() as u32 | permissions,
            rlar: ((end.addr() as u32 - 1) & !31) | 1,
        }
    }
}

/// Privileged setup before the stackless assembly probe.
extern "C" fn startup(startup_msp: u32) {
    for word in &stack_results {
        word.store(0, Relaxed);
    }
    let start_control = control::read().bits();
    let start_ipsr = ipsr();
    record(Field::StartControl, start_control);
    record(Field::StartIpsr, start_ipsr);
    record(Field::StartMsp, startup_msp);
    if start_control != 0
        || start_ipsr != 0
        || startup_msp != MSP_TOP
        || startup_msp & 7 != 0
    {
        fail(0x81);
    }
    // SAFETY: Privileged startup owns the selected peripherals.
    let (rcc, gpio, mut core) = unsafe {
        (RCC::steal(), GPIOC::steal(), cortex_m::Peripherals::steal())
    };
    rcc.ahb2enr1().modify(|_, w| w.gpiocen().set_bit());
    let _ = rcc.ahb2enr1().read();
    gpio.bsrr().write(|w| w.br7().set_bit());
    gpio.otyper().modify(|_, w| w.ot7().clear_bit());
    gpio.ospeedr().modify(|_, w| w.ospeed7().low_speed());
    gpio.pupdr().modify(|_, w| w.pupd7().floating());
    gpio.moder().modify(|_, w| w.mode7().output());
    record(Field::Phase, 1);
    record(
        Field::BuildMode,
        match (MSP_TEST, RESTRICTIVE) {
            (false, false) => 1,
            (false, true) => 2,
            (true, false) => 3,
            (true, true) => 4,
        },
    );
    record(Field::PositiveAddress, addr_of!(positive_sub).addr() as u32);
    record(
        Field::RestoreAddress,
        addr_of!(positive_restore).addr() as u32,
    );
    record(Field::StimulusAddress, addr_of!(second_sub).addr() as u32);
    record(
        Field::ContinuationAddress,
        addr_of!(unexpected_continuation).addr() as u32,
    );
    // SAFETY: Startup owns synthetic data and unused guard locations.
    // The MSP guard locations are below the verified startup stack path.
    unsafe {
        let work = addr_of!(mpu_work).cast_mut().cast::<u32>();
        for index in 0..16 {
            write_volatile(work.add(index), 0);
        }
        write_volatile(work, WORKING_VALUE);
        write_volatile(work.add(13), USER_SENTINEL);
        write_volatile(addr_of_mut!(protected_sentinel), SENTINEL_VALUE);
        record(
            Field::ProtectedBefore,
            read_volatile(addr_of!(protected_sentinel)),
        );
        for place in
            [PSP_GUARD_BELOW, PSP_GUARD_AT, MSP_GUARD_BELOW, MSP_GUARD_AT]
        {
            write_volatile(place as *mut u32, GUARD_VALUE);
        }
    }
    configure_mpu(&mut core.MPU, &mut core.SCB);
    configure_limits(&core.SCB);
    record(Field::Phase, 3);
    dsb();
}

fn special(name: &str) -> u32 {
    let value: u32;
    // SAFETY: These MRS instructions only read privileged core state.
    unsafe {
        match name {
            "MSPLIM" => asm!("mrs {}, MSPLIM", out(reg) value,
                              options(nomem, nostack)),
            "PSPLIM" => asm!("mrs {}, PSPLIM", out(reg) value,
                              options(nomem, nostack)),
            _ => unreachable!(),
        }
    }
    value
}

fn configured_limits() -> (u32, u32) {
    let msp = if MSP_TEST && !RESTRICTIVE {
        0x2000_2E00
    } else {
        0x2000_2F00
    };
    let psp = if !MSP_TEST && RESTRICTIVE {
        0x2000_1F00
    } else {
        0x2000_1E00
    };
    (msp, psp)
}

fn configure_limits(scb: &SCB) {
    let initial_msp = special("MSPLIM");
    let initial_psp = special("PSPLIM");
    let initial_ccr = scb.ccr.read();
    record(Field::InitialMspLim, initial_msp);
    record(Field::InitialPspLim, initial_psp);
    record(Field::InitialCcr, initial_ccr);
    if initial_msp != 0 || initial_psp != 0 || initial_ccr & 0x600 != 0x200 {
        fail(0x89);
    }
    let (msp, psp) = configured_limits();
    // SAFETY: Both values are aligned, within reserved stacks, and below
    // the deepest verified startup MSP. A separate static report checks
    // the optimized startup and terminal paths before deployment.
    unsafe {
        asm!("msr MSPLIM, {}", in(reg) msp, options(nostack));
        asm!("msr PSPLIM, {}", in(reg) psp, options(nostack));
    }
    dsb();
    isb();
    let actual_msp = special("MSPLIM");
    let actual_psp = special("PSPLIM");
    let ccr = scb.ccr.read();
    record(Field::ConfiguredMspLim, actual_msp);
    record(Field::ConfiguredPspLim, actual_psp);
    record(Field::ConfiguredCcr, ccr);
    if (actual_msp, actual_psp) != (msp, psp) || ccr != initial_ccr {
        fail(0x89);
    }
}
/// Install and read back the complete three-region configuration.
fn configure_mpu(mpu: &mut MPU, scb: &mut SCB) {
    let kind = mpu._type.read();
    let initial_ctrl = mpu.ctrl.read();
    record(Field::MpuType, kind);
    record(Field::InitialMpuCtrl, initial_ctrl);
    if kind != MPU_TYPE || initial_ctrl != 0 {
        fail(0x83);
    }

    let cfsr = scb.cfsr.read();
    let hfsr = scb.hfsr.read();
    record(Field::InitialCfsr, cfsr);
    record(Field::InitialHfsr, hfsr);

    let regions = [
        // AP=11, XN=0. Privileged and unprivileged read/execute.
        Region::new(addr_of!(_mpu_flash_start), addr_of!(_mpu_flash_end), 6),
        // AP=01, XN=1. Privileged and unprivileged read/write.
        Region::new(addr_of!(_mpu_user_start), addr_of!(_mpu_user_end), 3),
        // AP=00, XN=1. Privileged read/write.
        Region::new(
            addr_of!(_mpu_supervisor_start),
            addr_of!(_mpu_supervisor_end),
            1,
        ),
    ];
    dsb();
    // SAFETY: The observed MPU is disabled. Startup is the only writer
    // and the linker asserts region boundaries. W1C writes clear only
    // observed, documented status bits after capturing the raw values.
    unsafe {
        scb.cfsr.write(cfsr & CFSR_W1C);
        // PM0264 Rev. 8 §4.3.13 requires a one in bit 31
        // on any HFSR write; observed W1C bits remain explicit.
        scb.hfsr.write((hfsr & HFSR_W1C) | HFSR_DEBUGEVT_WRITE);
        mpu.mair[0].write(MAIR0);
        mpu.mair[1].write(0);
        for index in 0..8 {
            mpu.rnr.write(index);
            mpu.rlar.write(0);
        }
        for (index, region) in regions.iter().enumerate() {
            mpu.rnr.write(index as u32);
            mpu.rbar.write(region.rbar);
            mpu.rlar.write(region.rlar);
        }
    }
    record(Field::InitialShcsr, scb.shcsr.read());
    if scb.shcsr.read() != 0 {
        fail(0x84);
    }
    scb.enable(Exception::MemoryManagement);
    scb.enable(Exception::UsageFault);
    let shcsr = scb.shcsr.read();
    record(Field::ConfiguredShcsr, shcsr);
    record(Field::ClearedCfsr, scb.cfsr.read());
    record(Field::ClearedHfsr, scb.hfsr.read());
    if shcsr != 0x0005_0000 || scb.cfsr.read() != 0 || scb.hfsr.read() != 0 {
        fail(0x84);
    }

    // SAFETY: Flash, MSP and supervisor data are covered. Device MMIO
    // remains reachable through the privileged background map.
    unsafe { mpu.ctrl.write(MPU_CTRL) };
    dsb();
    isb();

    let ctrl = mpu.ctrl.read();
    let mair0 = mpu.mair[0].read();
    let mair1 = mpu.mair[1].read();
    record(Field::MpuCtrl, ctrl);
    record(Field::Mair0, mair0);
    record(Field::Mair1, mair1);
    let mut matches = ctrl == MPU_CTRL && mair0 == MAIR0 && mair1 == 0;
    let fields = [
        (Field::FlashRbar, Field::FlashRlar),
        (Field::UserRbar, Field::UserRlar),
        (Field::SupervisorRbar, Field::SupervisorRlar),
    ];
    for (index, ((base, limit), expected)) in
        fields.into_iter().zip(regions).enumerate()
    {
        // SAFETY: RNR selects which registers are read, with no MPU
        // region changes. The startup path is the sole selector user.
        unsafe { mpu.rnr.write(index as u32) };
        let actual = Region {
            rbar: mpu.rbar.read(),
            rlar: mpu.rlar.read(),
        };
        record(base, actual.rbar);
        record(limit, actual.rlar);
        matches &= actual == expected;
    }
    let mut unused_enabled = 0;
    for index in 3..8 {
        // SAFETY: Same selector ownership as above.
        unsafe { mpu.rnr.write(index) };
        unused_enabled |= (mpu.rlar.read() & 1) << index;
    }
    record(Field::UnusedEnabledMask, unused_enabled);
    if !matches || unused_enabled != 0 {
        fail(0x83);
    }
}

fn record_scb() -> (u32, u32, u32, u32, u32, u32) {
    // SAFETY: Handler has privileged read access to the SCB.
    let scb = unsafe { &*SCB::PTR };
    let values = (
        scb.icsr.read(),
        scb.shcsr.read(),
        scb.cfsr.read(),
        scb.hfsr.read(),
        scb.mmfar.read(),
        scb.bfar.read(),
    );
    record(Field::Icsr, values.0);
    record(Field::Shcsr, values.1);
    record(Field::Cfsr, values.2);
    record(Field::Hfsr, values.3);
    record(Field::Mmfar, values.4);
    record(Field::Bfar, values.5);
    values
}

fn masks() -> (u32, u32, u32) {
    let primask: u32;
    let basepri: u32;
    let faultmask: u32;
    // SAFETY: MRS reads processor state without changing it.
    unsafe {
        asm!("mrs {}, PRIMASK", out(reg) primask,
             options(nomem, nostack));
        asm!("mrs {}, BASEPRI", out(reg) basepri,
             options(nomem, nostack));
        asm!("mrs {}, FAULTMASK", out(reg) faultmask,
             options(nomem, nostack));
    }
    (primask, basepri, faultmask)
}

fn snapshot_guards() -> bool {
    let locations =
        [PSP_GUARD_BELOW, PSP_GUARD_AT, MSP_GUARD_BELOW, MSP_GUARD_AT];
    let fields = [
        Field::GuardPspBelow,
        Field::GuardPspAt,
        Field::GuardMspBelow,
        Field::GuardMspAt,
    ];
    let mut valid = true;
    for (place, field) in locations.into_iter().zip(fields) {
        // SAFETY: Linked SRAM reserves contain these initialized words.
        let value = unsafe { read_volatile(place as *const u32) };
        record(field, value);
        valid &= value == GUARD_VALUE;
    }
    valid
}

fn work_matches(fault: bool) -> bool {
    let expected = expected_work(fault);
    let mut valid = true;
    let ptr = addr_of!(mpu_work).cast::<u32>();
    for (i, value) in expected.iter().enumerate() {
        // SAFETY: The array is the linked 16-word user record.
        let observed = unsafe { read_volatile(ptr.add(i)) };
        valid &= observed == *value;
    }
    valid
}

fn expected_work(fault: bool) -> [u32; 16] {
    let top = if MSP_TEST { MSP_TOP } else { PSP_TOP };
    let mut v = [0; 16];
    v[0] = WORKING_VALUE;
    v[1] = top;
    v[2] = top - 256;
    v[3] = top;
    v[4] = top - 264;
    v[5] = 1;
    v[6] = 1;
    v[7] = 1;
    if !fault {
        v[8] = top - 264;
        v[9] = top;
        v[10] = 1;
        v[11] = 1;
    }
    v[13] = USER_SENTINEL;
    v[14] = if MSP_TEST { 0 } else { 3 };
    v[15] = 0;
    v
}

fn probe_words() -> bool {
    let positive = addr_of!(positive_sub);
    let restore = addr_of!(positive_restore);
    let second = addr_of!(second_sub);
    // SAFETY: These linked halfwords are in executable Flash.
    let a = unsafe { read_volatile(positive) };
    let b = unsafe { read_volatile(restore) };
    let c = unsafe { read_volatile(second) };
    record(Field::PositiveEncoding, u32::from(a));
    record(Field::RestoreEncoding, u32::from(b));
    record(Field::SecondEncoding, u32::from(c));
    a == 0xB0C0
        && b == 0xB040
        && c == 0xB0C2
        && addr_of!(unexpected_continuation).addr() == second.addr() + 2
}

fn final_sentinel() -> bool {
    // SAFETY: The sentinel is linked in supervisor SRAM.
    let value = unsafe { read_volatile(addr_of!(protected_sentinel)) };
    record(Field::ProtectedAfter, value);
    value == SENTINEL_VALUE
}

/// Validate the intended STKOF without modifying or returning from its frame.
extern "C" fn record_fault(
    frame_ptr: *const u32,
    exc_return: u32,
    handler_sp: u32,
    handler_msp: u32,
) -> ! {
    let (icsr, shcsr, cfsr, hfsr, _, _) = record_scb();
    let (primask, basepri, faultmask) = masks();
    let handler_ipsr = ipsr();
    let handler_control = control::read().bits();
    let handler_psp: u32;
    // SAFETY: MRS PSP observes the inactive or interrupted process SP.
    unsafe {
        asm!("mrs {}, PSP", out(reg) handler_psp,
                  options(nomem, nostack))
    };
    let handler_msp_lim = special("MSPLIM");
    let handler_psp_lim = special("PSPLIM");
    record(Field::HandlerIpsr, handler_ipsr);
    record(Field::HandlerControl, handler_control);
    record(Field::HandlerSp, handler_sp);
    record(Field::HandlerMsp, handler_msp);
    record(Field::HandlerPsp, handler_psp);
    record(Field::HandlerMspLim, handler_msp_lim);
    record(Field::HandlerPspLim, handler_psp_lim);
    record(Field::ExcReturn, exc_return);
    record(Field::Primask, primask);
    record(Field::Basepri, basepri);
    record(Field::Faultmask, faultmask);
    record(Field::FrameValid, 0);
    let top = if MSP_TEST { MSP_TOP } else { PSP_TOP };
    let frame_base = top - FRAME_SIZE_IN_BYTES as u32;
    let bottom = if MSP_TEST {
        addr_of!(_stack_end).addr() as u32
    } else {
        addr_of!(_psp_bottom).addr() as u32
    };
    let (msp_lim, psp_lim) = configured_limits();
    let entry_sp = if MSP_TEST { frame_base } else { MSP_TOP };
    let valid = RESTRICTIVE
        && handler_ipsr == 6
        && icsr & 0x1ff == 6
        && shcsr & 0x0007_000f == 0x0005_0008
        && cfsr == 0x0010_0000
        && hfsr == 0
        && handler_control == if MSP_TEST { 0 } else { 1 }
        && handler_sp == entry_sp
        && handler_msp == entry_sp
        && frame_ptr.addr() as u32 == frame_base
        && frame_base >= bottom
        && frame_base >= msp_lim.min(psp_lim)
        && frame_base & 7 == 0
        && exc_return == if MSP_TEST { 0xFFFF_FFB8 } else { 0xFFFF_FFBC }
        && handler_msp_lim == msp_lim
        && handler_psp_lim == psp_lim
        && (!MSP_TEST || frame_base >= msp_lim)
        && (!MSP_TEST || handler_psp == PSP_TOP)
        && (MSP_TEST || handler_psp == frame_base)
        && (primask, basepri, faultmask) == (0, 0, 0);
    if !valid {
        record(Field::UnexpectedIpsr, handler_ipsr);
        fail(0x85);
    }
    // SAFETY: Exact frame address, basic EXC_RETURN, stack bounds and
    // absence of stacking syndromes were checked before dereference.
    let frame: [u32; 8] = unsafe { read_volatile(frame_ptr.cast()) };
    let [r0, r1, r2, r3, r12, lr, pc, xpsr] = frame;
    record(Field::FrameValid, 1);
    for (field, value) in [
        Field::StackedR0,
        Field::StackedR1,
        Field::StackedR2,
        Field::StackedR3,
        Field::StackedR12,
        Field::StackedLr,
        Field::StackedPc,
        Field::StackedXpsr,
    ]
    .into_iter()
    .zip(frame)
    {
        record(field, value);
    }
    let original_sp = if MSP_TEST { MSP_TOP } else { PSP_TOP };
    if r0 != if MSP_TEST { 0 } else { 3 }
        || r1 != 0
        || r2 != original_sp
        || pc != addr_of!(second_sub).addr() as u32
        || xpsr & 0x0100_03ff != 0x0100_0000
        || !work_matches(true)
        || !snapshot_guards()
        || !final_sentinel()
        || !probe_words()
        || stack_results[Field::Phase as usize].load(Relaxed) != 3
    {
        let _ = (r3, r12, lr);
        fail(0x86);
    }
    record(Field::Phase, 4);
    indicate_success()
}

extern "C" fn record_unexpected() -> ! {
    record(Field::UnexpectedIpsr, ipsr());
    let _ = record_scb();
    fail(0x87)
}

fn indicate_success() -> ! {
    // SAFETY: Reached only after startup relinquished these handles.
    let (gpio, mut systick) =
        unsafe { (GPIOC::steal(), cortex_m::Peripherals::steal().SYST) };
    systick.set_clock_source(SystClkSource::Core);
    systick.disable_interrupt();
    systick.set_reload(2_000_000 - 1);
    systick.clear_current();
    systick.enable_counter();
    record(Field::Status, 1);
    dsb();
    loop {
        for _ in 0..3 {
            gpio.bsrr().write(|w| w.bs7().set_bit());
            while !systick.has_wrapped() {}
            gpio.bsrr().write(|w| w.br7().set_bit());
            while !systick.has_wrapped() {}
        }
        for _ in 0..4 {
            while !systick.has_wrapped() {}
        }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    fail(0x88)
}
