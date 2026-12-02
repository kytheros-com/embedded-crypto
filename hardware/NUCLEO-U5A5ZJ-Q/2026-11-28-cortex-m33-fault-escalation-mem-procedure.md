# FLT-04-002 — MemManage escalation

**Date:** 2026-11-28

**Lifecycle:** Implemented and statically inspected; physical execution
pending.

**Scope:** Reversible fault-escalation characterization, not production
PIL fault policy.

## Architectural question and prospective result

ARM-ARM DDI0553B.z §B3.31 (p. 143, RTKCW/RDQRR) governs
escalation of a disabled configurable MemManage fault while retaining
the original faulting-load return address and setting HFSR.FORCED.
§B3.12 defines data access violation and MMARVALID; §B3.18
(p. 105, RQLHB) and §B3.19 define fault PC and basic frame.
SHCSR (§D1.2.233, pp. 1837–1843) and ICSR (§D1.2.126,
pp. 1675–1679) define handler activity. ARM-EXCEPTIONS §3.5,
PM0264 §§4.3.12.1 and 4.3.13, and RM0456 §§3.6.3, 3.7.1
provide supporting implementation context. The stimulus reuses
the [HW-003 read denial](2026-11-23-cortex-m33-mpu-read-denial-procedure.md).

The [reference catalogue](references.md) identifies the local Arm,
ST, processor errata, and revision-X silicon errata editions.
The r0p4 and revision-X entries previously reviewed for aligned,
static-priority, inactive-FP experiments do not supply an applicable
escalation workaround here. Before deployment, review the complete
optimized exception paths against those same local errata.

## Configuration-specific acceptance

| Configuration | SHCSR before fault | Handler / IPSR | CFSR | HFSR | SHCSR active bit |
|---|---:|---:|---:|---:|---:|
| `002-enabled` | `00050000` | MemManage / 4 | `00000082` | `00000000` | bit 0 |
| `002-disabled` | `00040000` | HardFault / 3 | `00000082` | `40000000` | bit 2 |

Both images share identical assembly probe bytes and unchanged MPU
permissions. An authorized User SRAM read must return `A6074B19`
and publish progress=1. A word-aligned `LDR.W` then reads the
linked Supervisor SRAM `protected_sentinel`, which unprivileged
Thread mode cannot access. CFSR bit 1 DACCVIOL and bit 7
MMARVALID must be the only set syndrome bits; MMFAR must equal the
linked prohibited address. The stacked PC must identify the linked
load; EXC_RETURN=`FFFFFFBC`, the basic PSP frame is structural,
interrupted IPSR=0 and Thumb T=1 with no alignment padding.
ICSR.VECTACTIVE and SHCSR active bit must identify the actual
handler as shown; do not assert unrelated pending bits. BFARVALID
is zero: retain BFAR raw contents without treating them as a fault
address. The protected sentinel stays `A5C35A3C`; positive marker
is 1, unexpected continuation and failure markers zero, and
user load-result publication sentinel remains `A55A5AA5`.
An unchanged publication sentinel is not, by itself, a claim about
the architecture's post-fault destination-register value.


The handler's own record must preserve startup and configured MPU,
SHCSR, and initial CFSR/HFSR, and verify sticky-status clearing
before the stimulus. Require matching direct physical PSP-frame
words and independent external register reads. If the actual handler,
syndrome, frame, linked instruction, positive control, or progress
contradicts these criteria, classify a valid run as FAIL. A missing
read or harness defect is INCONCLUSIVE, not a hardware-mechanism FAIL.

## Common configuration and observation plan

The standalone source is [`fault-escalation/`](fault-escalation/). It uses
NUCLEO-U5A5ZJ-Q, STM32U5A5ZJ revision X, Cortex-M33 r0p4
(`CPUID=410FD214`), original [option bytes](stm32u5a5zj-original-option-bytes.txt)
with TZEN=0/RDP Level 0, Rust 1.98.1, and `thumbv8m.main-none-eabi`.
Privileged startup configures three MPU regions: Flash
`08000006/08001FE1`, User SRAM `20001003/20001FE1`, and Supervisor
SRAM `20002001/20002FE1`; MPU_CTRL=5 and MAIR0=`44`.
The probe runs in unprivileged Thread mode with PSP=`20002000`;
handlers run privileged. Priorities remain at reset defaults,
PRIMASK/BASEPRI/FAULTMASK are zero, no ordinary interrupt source is
enabled, and no FP context is active. The implementation does not
change option bytes or unrelated peripherals. All values are synthetic.

MPU_CTRL.HFNMIENA=0: **the MPU is not enforced during HardFault**.
A successful HardFault observation does not demonstrate MPU containment
of the handler. The protected sentinel at linked `protected_sentinel`
is a controlled stimulus and diagnostic, not a general isolation proof.

The 61-word supervisor record starts at `20002000`; the five user words
start at `20001000`; the protected sentinel follows the record at its
linked address. The basic PSP frame occupies `[20001FE0,20002000)`;
the MSP reserve is `[20002800,20003000)`. The complete field map is
in the [campaign README](fault-escalation-campaign/README.md). The
runner reads the record, user words, eight direct PSP-frame words,
sentinel, ICSR, SHCSR/CFSR/HFSR, MMFAR/BFAR, and CPUID after each
run. It retains every raw programmer transcript. Values are 32-bit
little-endian words, with bit zero least significant; instruction
halfwords use architectural hexadecimal notation.

The assembly vector wrapper captures PSP, EXC_RETURN, active SP and MSP
before any software stack allocation. It rejects an unexpected PSP,
MSP or EXC_RETURN before calling Rust. The Rust validator checks frame
bounds, basic-frame type, fault syndrome, active handler and priority
masks before dereferencing eight original frame words. Both intended
handlers remain terminal. Unexpected vectors and harness failures
leave a non-success status and the established failure LED indication.
The three-slow-green-flash LD1 pattern corroborates success but is not
sufficient on its own.

## Five separate interpretation axes

| Axis | What this experiment can establish |
|---|---|
| Originating context | The probe checks unprivileged Thread mode on PSP before the stimulus. |
| Underlying class | CFSR and, for the data fault, valid MMFAR classify the originating fault. |
| Handler entered | Handler IPSR, ICSR.VECTACTIVE and SHCSR active bits identify the actual exception. |
| Frame availability | Exact EXC_RETURN, bounds and syndrome checks permit an eight-word frame read; `FrameValid=1` is structural only. |
| Observed containment | Terminal diagnostics and markers show the controlled path; HardFault MPU containment is not claimed. |

## Physical procedure and evidence limits

Build and inspect all four images on Linux and macOS with the
[consolidated campaign](fault-escalation-campaign/README.md). Require
source, payload and programming-image digest agreement and human
review of the optimized disassembly before deploying. The operator
must explicitly authorize each image. Before each deployment, read
board identity, CPUID and all 35 option-byte fields against the
original baseline. For **each** configuration, collect two separate
physical RESET executions and a direct physical PSP frame after each.
Upload and compare the complete programmed image interval before
replacing it with the next configuration. Preserve incomplete and
failed evidence without retries hidden in accepted runs.

Record each run separately. The runner's PASS is provisional pending
independent review of raw transcripts, physical readback, decoded
records, operator observations, and both runs' differences. Raw FAR
contents and incidental stacked-register/flag differences must be
retained without retroactive acceptance limits. Option-byte display
is a predeployment measurement, not proof of physical BOOT0 voltage
or subsequent configuration. RESET and LED observations are operator
reports, not instrumented timing measurements. The Flash upload
covers the reviewed image interval, not the complete erase page.

This experiment does not establish containment of the HardFault
handler, production fault handling, arbitrary-fault recovery,
TrustZone behavior, or module validation. It excludes nested-priority
escalation, FAULTMASK/PRIMASK experiments, HFNMIENA=1, corrupted
frames, stacking/unstacking failure, faults in HardFault, lockup,
BusFault stimuli, and TrustZone changes. No production Platform
Integration Layer (PIL) or power-on self-test (POST) code is included.

