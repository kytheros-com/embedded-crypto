# FLT-04-001 — UsageFault escalation

**Date:** 2026-11-28

**Lifecycle:** Implemented and statically inspected; physical execution
pending.

**Scope:** Reversible fault-escalation characterization, not production
PIL fault policy.

## Architectural question and prospective result

ARM-ARM DDI0553B.z §B3.31 (p. 143, RTKCW) requires a disabled
configurable UsageFault to escalate when execution priority permits;
RDQRR retains the original return-address behavior and sets
HFSR.FORCED for the unpended escalation. RGNVS concerns equal/lower
priority synchronous exceptions and is not the stimulus here.
§B3.12 classifies UDF; §B3.18 (p. 105, RQLHB) selects the UDF PC;
§B3.19 defines the basic frame. SHCSR (§D1.2.233, pp. 1837–1843)
identifies enable and active bits; ICSR (§D1.2.126, pp. 1675–1679)
provides VECTACTIVE. CFSR/HFSR are defined in §D1.2.270 and their
individual register entries. ARM-EXCEPTIONS §3.5 and PM0264 §4.3.13
explain escalation; the ARM-ARM governs exact predictions.

The [reference catalogue](references.md) identifies the local Arm,
ST, processor errata, and revision-X silicon errata editions.
The r0p4 and revision-X entries previously reviewed for aligned,
static-priority, inactive-FP experiments do not supply an applicable
escalation workaround here. Before deployment, review the complete
optimized exception paths against those same local errata.

## Configuration-specific acceptance

| Configuration | SHCSR before fault | Handler / IPSR | CFSR | HFSR | SHCSR active bit |
|---|---:|---:|---:|---:|---:|
| `001-enabled` | `00050000` | UsageFault / 6 | `00010000` | `00000000` | bit 3 |
| `001-disabled` | `00010000` | HardFault / 3 | `00010000` | `40000000` | bit 2 |

Both images use the **same assembly probe bytes**. After an ordinary
authorized User SRAM read equals `A6074B19`, the probe publishes
progress=1, then executes linked `UDF #0x42` (`DE42`). The following
continuation must remain unexecuted. Both exception paths must capture
EXC_RETURN=`FFFFFFBC`, a structurally valid basic PSP frame,
stacked PC at the linked UDF, stacked Thread IPSR=0, Thumb T=1 and
no alignment padding. The independent external ICSR.VECTACTIVE
(bits 8:0) must be 6 or 3 respectively; SHCSR enable bits 18/16
must match the configuration and active bit 3 or 2 must identify
the entered handler. Do not assert unrelated pending bits. External
CFSR/HFSR must match the table. MMARVALID and BFARVALID are zero;
retain FAR register contents without interpreting them as addresses.
The protected sentinel stays `A5C35A3C`; the user load-result
sentinel remains `A55A5AA5`. The positive marker is 1,
continuation and failure markers zero. No exception return occurs.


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

