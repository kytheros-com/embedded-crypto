# FLT-05-002 — Ordinary checked MSP stack-limit violation

**Date:** 2026-11-29

**Lifecycle:** Implemented and statically inspected; physical execution pending.

**Scope:** Standalone Platform Integration Layer (PIL) characterization.

## Architectural question and prospective result

ARM-ARM DDI0553B.z §B3.21 IKDPG/RTCXN permits a checked MSP descent
exactly to its doubleword-aligned limit. §C2.4.237 makes `SUB SP,#imm`
subject to `RSPCheck`; §§E2.1.356 and E2.1.12 predict that a checked
ordinary update below MSPLIM raises STKOF without installing the
attempted SP. §B3.12 classifies STKOF; §B3.18 RQLHB selects the faulting
SUB as stacked PC; §B3.19 constructs the basic frame. §B3.21 RDKSR and
RZLZG address *exception-entry* stacking-limit violations with different
SP consequences; they are outside this experiment. RBRLT limits
extrapolation to other SP updates, RGGRH excludes unstacking checks,
and RBRCX governs instruction memory accesses when STKOF occurs. The
selected SUB has no memory access.

The [reference catalogue](references.md) identifies applicable PM0264,
RM0456, ARM-EXCEPTIONS, Cortex-M33 r0p4 errata, and revision-X device
errata editions. Their reviewed conditions supply no workaround for
this ordinary, static-priority, no-FP, TZEN=0 path. Complete optimized
paths require static review before physical deployment.

## Geometry and configuration

Privileged Thread mode uses CONTROL=0 and initial MSP=`20003000`.
`002-permissive` sets MSPLIM=`20002E00`; `002-restrictive` sets
MSPLIM=`20002F00`. Both set inactive PSPLIM=`20001E00`, and
initialize inactive PSP=`20002000` within its reserved stack. The
first `SUB SP,#256` reaches `20002F00` exactly; checked restoration
returns to `20003000`. The second `SUB SP,#264` attempts `20002EF8`.
The permissive path completes and restores MSP. The restrictive path
predicts a basic frame at `[20002FE0,20003000)` because the ordinary
SP update is rejected. Handler entry SP/MSP=`20002FE0`.

The MSP reserve is `[20002800,20003000)`, with restrictive limit
`20002F00`. The hardware frame consumes 32 bytes; the same MSP then
serves the terminal handler. The [static report](stack-limit-campaign/static-verification.md)
must verify combined frame, handler, and callee consumption stays above
`20002F00`, with ABI alignment. The user stack reserve begins above the
16-word user record at `20001040`. Synthetic guards at `20001EF0`,
`20001F00`, `20002EF0`, and `20002F00` detect unexpected writes in
those locations without establishing general memory isolation.

The board and reversible MPU configuration are the same as
[FLT-05-001](2026-11-29-cortex-m33-stack-limit-psp-procedure.md):
NUCLEO-U5A5ZJ-Q, STM32U5A5ZJ revision X, Cortex-M33 r0p4
(`CPUID=410FD214`), original [option-byte baseline](stm32u5a5zj-original-option-bytes.txt)
with TZEN=0/RDP Level 0, Rust 1.98.1, `thumbv8m.main-none-eabi`,
Flash/User/Supervisor MPU regions, MPU_CTRL=5, MAIR0=`44`, and
HFNMIENA=0. UsageFault and MemManage are enabled, priorities stay at
reset defaults, masks are clear, and no ordinary interrupt or FP
context is active. No option bytes, unrelated peripherals, or
production PIL code are changed.

Capture architectural warm-reset MSPLIM/PSPLIM=0 and initial CCR.
CCR bit 9 is architecturally RES1/eight-byte frame alignment and
bit 10 STKOFHFNMIGN must be zero. PM0264 Rev. 8 §4.3.9
incorrectly labels bit 9 RES0 relative to ARM-ARM §D1.2.9 and
the previous observed board CCR=`00000201`; this discrepancy
requires human review before deployment.
Program both limits from privileged startup with synchronization and
readback. The actual startup stack low point must remain above the
restrictive MSPLIM; all software frames must be released before the
MSP probe. Do not enable a restrictive limit before static verification
of that startup path. No negative-priority fault-ignore test is included.

## Prospective acceptance

| Condition | `002-permissive` | `002-restrictive` |
|---|---|---|
| MSPLIM / PSPLIM | `20002E00` / `20001E00` | `20002F00` / `20001E00` |
| CONTROL and initial active SP | 0 / `20003000` | 0 / `20003000` |
| Positive SP, restored SP | `20002F00`, `20003000` | Same |
| Intended second SP | `20002EF8` | `20002EF8` |
| Second SP, final restore | `20002EF8`, `20003000` | Neither published |
| Markers: positive / restore / pre / second / continuation / failure | `1/1/1/1/1/0` | `1/1/1/0/0/0` |
| Handler and syndrome | No handler; CFSR/HFSR=0 | UsageFault IPSR=6; CFSR=`00100000` only, HFSR=0 |
| EXC_RETURN / Handler CONTROL | No frame | `FFFFFFB8` / 0 |
| Entry SP/MSP; frame base | No frame | `20002FE0`; MSP frame `20002FE0` |
| Stacked PC/xPSR | No frame | Linked second SUB; Thumb Thread, no padding |
| LD1 | Dark, corroborative only | Repeating three slow green flashes |

Both configurations execute byte-identical complete assembly probe code.
The checked halfwords are `B0C0` (`SUB SP,#256`), `B040`
(`ADD SP,#256`), and `B0C2` (`SUB SP,#264`); no push or
store-multiple is the stimulus. The continuation is two bytes after
the second SUB. Neither probe calls Rust while MSP is lowered.
Permissive acceptance requires complete SP and marker evidence and
external zero syndrome; LD1 darkness alone is insufficient. Any
restrictive continuation is a failure.

The entry wrapper captures frame address, entry SP/MSP and EXC_RETURN
before software stack allocation. The handler validates exact metadata,
active UsageFault, CFSR/HFSR and frame bounds before reading eight
original frame words. It must use the saved entry MSP, not its own
subsequently lowered MSP, to identify the hardware frame. Compare its
protected frame copy with a direct physical MSP read. The handler
never modifies the frame or attempts return. Structural validation
does not authenticate an arbitrary frame.

The [protected diagnostic map](stack-limit-campaign/README.md) also
captures initial/configured CCR and stack limits, MPU and SHCSR,
initial/cleared syndrome, markers, guards, raw FAR contents, and
unexpected-handler/harness failure. Do not interpret MMFAR or BFAR
without their respective validity bits and attribution. Invalid FAR
contents have no fixed acceptance value. A valid run contradicting an
acceptance predicate is FAIL; missing evidence is INCONCLUSIVE. Runner
PASS remains provisional pending independent review.

## Physical procedure and limits

Use the [consolidated campaign](stack-limit-campaign/README.md),
cross-host source/payload/image comparison, full optimized disassembly
review and explicit human authority before each image. Read board,
CPUID and 35 original option-byte fields before every deployment.
Collect two independently confirmed physical RESET executions per
configuration; read the physical MSP frame for restrictive runs only.
Retain complete raw transcripts, failed and incomplete executions,
repeat differences, and physical Flash uploads with byte comparison.

Stack limits and MPU permissions are complementary, not interchangeable.
This experiment does not cover exception-entry stacking violations,
unstacking failures, PUSH/STM, nested faults, lockup, arbitrary recovery,
TrustZone, general isolation, or production POST. HFNMIENA=0 means MPU
protection during HardFault is not demonstrated. RESET and LED are
operator reports; the static intended-path stack assessment is not a
runtime measurement or general bound. No hardware PASS is assigned
without independent physical evidence review.
