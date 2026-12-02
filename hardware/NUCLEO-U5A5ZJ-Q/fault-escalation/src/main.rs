//! STM32U5A5 disabled-configurable-fault escalation experiment.
//!
//! Standalone Platform Integration Layer characterization only. The MPU
//! does not protect HardFault execution when MPU_CTRL.HFNMIENA is zero.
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

const MEM_TEST: bool =
    cfg!(any(feature = "mem-enabled", feature = "mem-disabled"));
const FAULT_ENABLED: bool =
    !cfg!(any(feature = "usage-disabled", feature = "mem-disabled"));
const SENTINEL_VALUE: u32 = 0xA5C3_5A3C;
const WORKING_VALUE: u32 = 0xA607_4B19;
const LOAD_SENTINEL: u32 = 0xA55A_5AA5;
const MPU_TYPE: u32 = 0x800;
const MPU_CTRL: u32 = 5;
const MAIR0: u32 = 0x44;
const CFSR_W1C: u32 = 0x031F_BFBB;
const HFSR_W1C: u32 = (1 << 30) | (1 << 1);
const HFSR_DEBUGEVT_WRITE: u32 = 1 << 31;
const BASIC_FRAME_SIZE_IN_BYTES: usize = 32;

#[cfg(any(
    all(feature = "usage-disabled", feature = "mem-enabled"),
    all(feature = "usage-disabled", feature = "mem-disabled"),
    all(feature = "mem-enabled", feature = "mem-disabled")
))]
compile_error!("Select at most one fault-escalation mode feature");

#[repr(usize)]
enum Field {
    Status,
    Phase,
    BuildMode,
    StartControl,
    StartIpsr,
    StartMsp,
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
    ExpectedFaultAddress,
    ProbeFirstHalfword,
    ProbeSecondHalfword,
    PositiveAddress,
    ContinuationAddress,
    ProtectedBefore,
    ProtectedAfter,
    HandlerIpsr,
    HandlerControl,
    HandlerSp,
    HandlerMsp,
    HandlerPsp,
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
    Progress,
    Continuation,
    AuthorizedValue,
    LoadValue,
    FailureMarker,
    UnexpectedIpsr,
    Count,
}

#[unsafe(no_mangle)]
static flt_results: [AtomicU32; Field::Count as usize] =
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
    static mpu_work: [u32; 5];
    static positive_operation: u16;
    static faulting_instruction: u16;
    static unexpected_continuation: u16;
}

global_asm!(
    include_str!("transition.s"),
    startup = sym startup,
    record_fault = sym record_fault,
    record_unexpected = sym record_unexpected,
);
#[cfg(not(any(feature = "mem-enabled", feature = "mem-disabled")))]
global_asm!(include_str!("probe-usage.s"));
#[cfg(any(feature = "mem-enabled", feature = "mem-disabled"))]
global_asm!(include_str!("probe-mem.s"), sentinel = sym protected_sentinel);

fn record(field: Field, value: u32) {
    flt_results[field as usize].store(value, Relaxed);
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

/// Called once in privileged Thread mode; returns before PSP handoff.
extern "C" fn startup(startup_msp: u32) {
    for word in &flt_results {
        word.store(0, Relaxed);
    }
    let startup_control = control::read().bits();
    let startup_ipsr = ipsr();
    record(Field::StartControl, startup_control);
    record(Field::StartIpsr, startup_ipsr);
    record(Field::StartMsp, startup_msp);
    if startup_control != 0
        || startup_ipsr != 0
        || startup_msp < addr_of!(_stack_end).addr() as u32
        || startup_msp > addr_of!(_stack_start).addr() as u32
        || startup_msp & 7 != 0
    {
        fail(0x81);
    }
    // SAFETY: Startup uniquely owns these peripherals before PSP handoff.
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
        if MEM_TEST {
            if FAULT_ENABLED { 3 } else { 4 }
        } else if FAULT_ENABLED {
            1
        } else {
            2
        },
    );
    record(
        Field::ExpectedFaultAddress,
        addr_of!(faulting_instruction).addr() as u32,
    );
    record(
        Field::PositiveAddress,
        addr_of!(positive_operation).addr() as u32,
    );
    record(
        Field::ContinuationAddress,
        addr_of!(unexpected_continuation).addr() as u32,
    );
    // SAFETY: Startup owns both synthetic memory areas before handoff.
    unsafe {
        let work = addr_of!(mpu_work).cast_mut().cast::<u32>();
        write_volatile(work, WORKING_VALUE);
        write_volatile(work.add(1), 0);
        write_volatile(work.add(2), 0);
        write_volatile(work.add(3), LOAD_SENTINEL);
        write_volatile(work.add(4), 0);
        write_volatile(addr_of_mut!(protected_sentinel), SENTINEL_VALUE);
        record(
            Field::ProtectedBefore,
            read_volatile(addr_of!(protected_sentinel)),
        );
    }
    configure_mpu(&mut core.MPU, &mut core.SCB);
    record(Field::Phase, 3);
    dsb();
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
    if !MEM_TEST || FAULT_ENABLED {
        scb.enable(Exception::MemoryManagement);
    } else {
        scb.disable(Exception::MemoryManagement);
    }
    if MEM_TEST || FAULT_ENABLED {
        scb.enable(Exception::UsageFault);
    } else {
        scb.disable(Exception::UsageFault);
    }
    let shcsr = scb.shcsr.read();
    record(Field::ConfiguredShcsr, shcsr);
    record(Field::ClearedCfsr, scb.cfsr.read());
    record(Field::ClearedHfsr, scb.hfsr.read());
    if shcsr != expected_shcsr_base()
        || scb.cfsr.read() != 0
        || scb.hfsr.read() != 0
    {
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

fn expected_shcsr_base() -> u32 {
    if MEM_TEST {
        if FAULT_ENABLED {
            0x0005_0000
        } else {
            0x0004_0000
        }
    } else if FAULT_ENABLED {
        0x0005_0000
    } else {
        0x0001_0000
    }
}

fn expected_handler() -> u32 {
    if FAULT_ENABLED {
        if MEM_TEST { 4 } else { 6 }
    } else {
        3
    }
}

fn expected_cfsr() -> u32 {
    if MEM_TEST { 0x82 } else { 0x0001_0000 }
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

/// Validate one terminal fault without changing or returning from its frame.
extern "C" fn record_fault(
    psp: *const u32,
    exc_return: u32,
    handler_sp: u32,
    handler_msp: u32,
) -> ! {
    let (icsr, shcsr, cfsr, hfsr, mmfar, _bfar) = record_scb();
    let (primask, basepri, faultmask) = masks();
    let handler_ipsr = ipsr();
    let handler_control = control::read().bits();
    record(Field::HandlerIpsr, handler_ipsr);
    record(Field::HandlerControl, handler_control);
    record(Field::HandlerSp, handler_sp);
    record(Field::HandlerMsp, handler_msp);
    record(Field::HandlerPsp, psp.addr() as u32);
    record(Field::ExcReturn, exc_return);
    record(Field::Primask, primask);
    record(Field::Basepri, basepri);
    record(Field::Faultmask, faultmask);
    record(Field::FrameValid, 0);
    let psp_top = addr_of!(_psp_top).addr();
    let psp_bottom = addr_of!(_psp_bottom).addr();
    let active_bit = match handler_ipsr {
        3 => 4,
        4 => 1,
        6 => 8,
        _ => 0,
    };
    let entry_valid = handler_ipsr == expected_handler()
        && icsr & 0x1ff == handler_ipsr
        && shcsr & 0xf == active_bit
        && shcsr & 0x0007_0000 == expected_shcsr_base()
        && handler_control == 1
        && handler_sp == handler_msp
        && handler_msp == addr_of!(_stack_start).addr() as u32
        && exc_return == 0xffff_ffbc
        && psp.addr() == psp_top - BASIC_FRAME_SIZE_IN_BYTES
        && psp.addr() >= psp_bottom
        && psp.addr() & 7 == 0
        && cfsr == expected_cfsr()
        && hfsr == if FAULT_ENABLED { 0 } else { 0x4000_0000 }
        && (!MEM_TEST || mmfar == addr_of!(protected_sentinel).addr() as u32)
        && primask == 0
        && basepri == 0
        && faultmask == 0;
    if !entry_valid {
        record(Field::UnexpectedIpsr, handler_ipsr);
        fail(0x85);
    }
    // SAFETY: Bounds, exact basic PSP frame and no stacking fault
    // syndrome have been verified before dereferencing.
    let frame: [u32; 8] = unsafe { read_volatile(psp.cast()) };
    let [r0, r1, r2, r3, r12, lr, pc, xpsr] = frame;
    record(Field::FrameValid, 1);
    record(Field::StackedR0, r0);
    record(Field::StackedR1, r1);
    record(Field::StackedR2, r2);
    record(Field::StackedR3, r3);
    record(Field::StackedR12, r12);
    record(Field::StackedLr, lr);
    record(Field::StackedPc, pc);
    record(Field::StackedXpsr, xpsr);
    // SAFETY: The linked stimulus is in the executable Flash window.
    let probe = addr_of!(faulting_instruction);
    let first = unsafe { read_volatile(probe) };
    let second = if MEM_TEST {
        // SAFETY: Second halfword of the linked 32-bit LDR.W.
        unsafe { read_volatile(probe.add(1)) }
    } else {
        0
    };
    record(Field::ProbeFirstHalfword, u32::from(first));
    record(Field::ProbeSecondHalfword, u32::from(second));
    let work = addr_of!(mpu_work).cast::<u32>();
    // SAFETY: Five user words are in the MPU user region.
    let values = unsafe {
        [
            read_volatile(work),
            read_volatile(work.add(1)),
            read_volatile(work.add(2)),
            read_volatile(work.add(3)),
            read_volatile(work.add(4)),
        ]
    };
    record(Field::AuthorizedValue, values[0]);
    record(Field::Progress, values[1]);
    record(Field::Continuation, values[2]);
    record(Field::LoadValue, values[3]);
    record(Field::FailureMarker, values[4]);
    // SAFETY: This value is in privileged Supervisor SRAM.
    let sentinel = unsafe { read_volatile(addr_of!(protected_sentinel)) };
    record(Field::ProtectedAfter, sentinel);
    if pc != probe.addr() as u32
        || xpsr & 0x0100_03ff != 0x0100_0000
        || r0 != 3
        || r1 != 0
        || r2 != psp_top as u32
        || values != [WORKING_VALUE, 1, 0, LOAD_SENTINEL, 0]
        || sentinel != SENTINEL_VALUE
        || first != if MEM_TEST { 0xf8dc } else { 0xde42 }
        || (MEM_TEST && second != 0x6000)
        || addr_of!(unexpected_continuation).addr()
            != probe.addr() + if MEM_TEST { 4 } else { 2 }
        || flt_results[Field::Phase as usize].load(Relaxed) != 3
    {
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
