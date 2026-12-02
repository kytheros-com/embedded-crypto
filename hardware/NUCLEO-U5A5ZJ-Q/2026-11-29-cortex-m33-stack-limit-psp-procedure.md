# FLT-05-001 — Ordinary checked PSP stack-limit violation

**Date:** 2026-11-29

**Lifecycle:** Implemented and statically inspected; physical execution pending.

**Scope:** Standalone Platform Integration Layer (PIL) characterization.

## Architectural question and prospective result

ARM-ARM DDI0553B.z §B3.21 (printed pp. 115–117) permits descent to an
aligned limit (IKDPG/RTCXN). An ordinary checked update below it generates
STKOF (IBJHX/RQFPF); §C2.4.237 applies `RSPCheck` to `SUB SP,#imm`.
§E2.1.356 routes that assignment to §E2.1.12 `_SP`, which handles the
exception without installing the attempted SP on this instruction path.
This differs from §B3.21 RZLZG's special handling of a violation during
hardware exception stacking. §B3.18 RQLHB predicts the faulting SUB as
stacked PC; §B3.19 specifies the basic frame. §B3.12 and the UFSR/CFSR
register definitions assign STKOF to CFSR bit 20. RBRLT excludes general
claims about all SP-writing mechanisms; RBRCX governs instruction memory
accesses when STKOF occurs. This probe's SUB performs no memory access.

The [reference catalogue](references.md) identifies local PM0264, RM0456,
ARM-EXCEPTIONS, Cortex-M33 r0p4 errata, and revision-X device errata.
These were reviewed for this static-priority, no-FP, TZEN=0 configuration;
no applicable stack-limit workaround was identified. Recheck complete
optimized paths before deployment.

## Geometry and configuration

The initial unprivileged Thread PSP is `20002000` with CONTROL=3. The
permissive PSPLIM is `20001E00`; the restrictive PSPLIM is `20001F00`.
Both configurations set inactive MSPLIM=`20002F00` within the reserved
MSP stack. The first `SUB SP,#256` reaches `20001F00`, which equals the
restrictive limit. After checked restoration to `20002000`, the second
`SUB SP,#264` attempts `20001EF8`. The predicted restrictive basic PSP
frame is `[20001FE0,20002000)` because the checked ordinary update is
rejected. The permissive path descends to `20001EF8` and restores PSP;
it has no expected exception frame. All addresses are doubleword-aligned.

The user stack reserve starts above the 16-word user record at
`20001040`; the supervisor MSP reserve is `[20002800,20003000)`.
Synthetic guard words at `20001EF0`, `20001F00`, `20002EF0`, and
`20002F00` allow independent checking for unexpected writes. The
hardware frame and intended handler software stack use MSP in this
experiment; the configured inactive MSPLIM leaves 256 bytes from top.
Neither guards nor stack limits establish general memory-access isolation.

Board baseline: NUCLEO-U5A5ZJ-Q, STM32U5A5ZJ revision X, Cortex-M33
r0p4 (`CPUID=410FD214`), TZEN=0/RDP Level 0 and original
[option bytes](stm32u5a5zj-original-option-bytes.txt), Rust 1.98.1,
`thumbv8m.main-none-eabi`. Established Flash/User/Supervisor MPU regions
are `08000006/08001FE1`, `20001003/20001FE1`, and
`20002001/20002FE1`; MPU_CTRL=5, MAIR0=`44`, HFNMIENA=0. Both
configurable faults are enabled. Priorities remain reset defaults;
PRIMASK/BASEPRI/FAULTMASK are clear; no ordinary interrupt or FP
context is active. Data are synthetic. Option bytes and unrelated
peripherals are not changed.

Capture initial MSPLIM/PSPLIM (architectural warm-reset zero), CCR,
MPU and fault registers; program both limits from privileged startup,
synchronize, and read them back. CCR bit 9 is architecturally RES1 (enforcing eight-byte frame
alignment) and bit 10 STKOFHFNMIGN must be zero. PM0264 Rev. 8
§4.3.9 labels bit 9 RES0, in conflict with ARM-ARM DDI0553B.z
§D1.2.9 and prior physical CCR=`00000201` observations. The
architectural rule and measured board baseline control this
prospective predicate; the documentation conflict requires human
review before deployment. No negative-priority fault-ignore
condition is tested. The optimized startup stack must remain above
MSPLIM before that limit is installed; it must release all frames
before Thread/PSP handoff.

## Prospective acceptance

| Condition | `001-permissive` | `001-restrictive` |
|---|---|---|
| PSPLIM / MSPLIM | `20001E00` / `20002F00` | `20001F00` / `20002F00` |
| CONTROL and initial active SP | 3 / `20002000` | 3 / `20002000` |
| Positive SP, restored SP | `20001F00`, `20002000` | Same |
| Intended second SP | `20001EF8` | `20001EF8` |
| Second SP, final restore | `20001EF8`, `20002000` | Neither published |
| Markers: positive / restore / pre / second / continuation / failure | `1/1/1/1/1/0` | `1/1/1/0/0/0` |
| Handler and syndrome | No handler; CFSR/HFSR=0 | UsageFault IPSR=6; CFSR=`00100000` (STKOF only), HFSR=0 |
| EXC_RETURN / Handler CONTROL | No exception frame | `FFFFFFBC` / 1 |
| Entry SP/MSP; frame base | No frame | `20003000`; PSP frame `20001FE0` |
| Stacked PC/xPSR | No frame | Linked second SUB; Thumb Thread, no padding |
| LD1 | Dark, corroborative only | Repeating three slow green flashes |

Both configurations execute byte-identical complete assembly probe code.
The labeled checked halfwords are `B0C0` (`SUB SP,#256`), `B040`
(`ADD SP,#256`), and `B0C2` (`SUB SP,#264`); the continuation is
exactly two bytes after the second SUB. Require no push, store-multiple,
Rust call, or software stack frame while SP is lowered. The separate
markers, exact SP values, restored SP, and external zero syndrome
are required for permissive success. The protected record retains
startup Status=0/Phase=3 because this path never enters a handler;
LD1 darkness alone is insufficient. Any restrictive continuation must fail acceptance.

For a restrictive run, validate active exception, CFSR/HFSR, exact
EXC_RETURN, expected entry stack and frame bounds before dereferencing
all eight words. Compare the protected frame copy against a direct
physical PSP read. The handler captures the original entry metadata
before its own stack frame, never edits the exception frame, and never
returns. The frame check establishes structure, not arbitrary frame
authenticity. Capture both limit registers from the privileged handler;
unprivileged reads cannot establish their configured values.

The protected [diagnostic layout](stack-limit-campaign/README.md) also
contains initial/configured CCR, MPU and SHCSR, initial and cleared
CFSR/HFSR, full user markers, guards, raw MMFAR/BFAR, and unexpected
handler/harness-failure fields. Interpret FAR only with the corresponding
validity and attribution evidence established by FLT-04; invalid raw
values have no fixed acceptance value. A valid run contradicting an
acceptance predicate is FAIL; incomplete programmer evidence is
INCONCLUSIVE. The runner's PASS is provisional pending independent review.

## Physical procedure and limits

Use the [consolidated campaign](stack-limit-campaign/README.md) on Linux
and macOS; compare source, payload and image digests, inspect complete
optimized disassembly, and obtain explicit human programming authority.
Before each image, read board identity, CPUID and all 35 option-byte
baseline fields. Collect two separate operator-confirmed physical RESET
executions and complete raw SWD transcripts. For restrictive runs,
independently read the physical PSP frame. Upload and byte-compare the
complete image interval before replacing the configuration. Retain
failed and incomplete evidence and all address-level repeat differences.

This is an ordinary instruction-induced check, not an exception-entry
stacking-limit experiment. Stack-limit enforcement and MPU protection
are complementary: a limit register is not a general memory boundary.
The tests do not establish general fault recovery, nested-fault safety,
HardFault containment, TrustZone behavior, or production POST. HFNMIENA=0
means the MPU is not enforced during HardFault. RESET and LED observations
are operator reports. The intended-path stack calculation is not a
runtime high-water measurement or arbitrary-fault bound. No physical
PASS is recorded before independent evidence review.
