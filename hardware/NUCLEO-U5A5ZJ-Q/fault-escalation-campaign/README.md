# FLT-04-001–002 shared static and physical campaign

**Status:** Prospective; no physical execution or hardware PASS.

The [UsageFault procedure](../2026-11-28-cortex-m33-fault-escalation-usage-procedure.md)
and [MemManage procedure](../2026-11-28-cortex-m33-fault-escalation-mem-procedure.md)
set separate acceptance criteria. The [ledger](../test-ledger.md)
tracks lifecycle. This campaign leaves the completed
[FLT-01 campaign](../campaign/README.md) and its historical evidence
unchanged.

| Build | Configurable handler | Fault stimulus |
|---|---|---|
| `001-enabled` | UsageFault enabled | `UDF #0x42` |
| `001-disabled` | UsageFault disabled | Same UDF |
| `002-enabled` | MemManage enabled | Protected data read |
| `002-disabled` | MemManage disabled | Same load |

The source is [`fault-escalation/`](../fault-escalation/). Each
configuration has a distinct image. The two configurations within
each pair must have byte-identical assembly probe machine code.
The independent ELF inspector checks vector routing, linked site
encodings, region placement, stack separation, and probe identity.
The complete generated disassembly still requires human review.

## Diagnostic word map

The 61-word protected record begins at `20002000`. Indices are decimal
32-bit words; the address of word *i* is `20002000 + 4*i`.

| Indices | Fields in order |
|---|---|
| 0–10 | Status, Phase, BuildMode, StartControl, StartIpsr, StartMsp, MpuType, InitialMpuCtrl, MpuCtrl, Mair0, Mair1 |
| 11–17 | FlashRbar, FlashRlar, UserRbar, UserRlar, SupervisorRbar, SupervisorRlar, UnusedEnabledMask |
| 18–23 | InitialShcsr, ConfiguredShcsr, InitialCfsr, InitialHfsr, ClearedCfsr, ClearedHfsr |
| 24–30 | ExpectedFaultAddress, ProbeFirstHalfword, ProbeSecondHalfword, PositiveAddress, ContinuationAddress, ProtectedBefore, ProtectedAfter |
| 31–39 | HandlerIpsr, HandlerControl, HandlerSp, HandlerMsp, HandlerPsp, ExcReturn, Primask, Basepri, Faultmask |
| 40–46 | Icsr, Shcsr, Cfsr, Hfsr, Mmfar, Bfar, FrameValid |
| 47–54 | StackedR0, StackedR1, StackedR2, StackedR3, StackedR12, StackedLr, StackedPc, StackedXpsr |
| 55–60 | Progress, Continuation, AuthorizedValue, LoadValue, FailureMarker, UnexpectedIpsr |

The five user words at `20001000` are authorized value, progress,
continuation, load-result sentinel, and failure. The protected
sentinel follows the record at its linked address. The direct PSP
frame is read independently at `20001FE0`. External reads include
ICSR (`E000ED04`), SHCSR/CFSR/HFSR (`E000ED24` onward),
MMFAR/BFAR (`E000ED34` onward), and CPUID (`E000ED00`).
The FAR registers are always retained as raw words; validity bits
in CFSR control their interpretation.

## Linux reference and macOS reproduction

Run the consolidated build on Linux from the repository root:

```sh
python3 hardware/NUCLEO-U5A5ZJ-Q/fault-escalation-campaign/build.py \
  --output /tmp/flt-04-001-002-reference-final
```

From the macOS host, transfer the exact Linux reference manifest
and run from an independently reproduced checkout at the reviewed
source revision (substitute the VM SSH host):

```sh
scp jason_kytheros_com@<VM-SSH-HOST>:/tmp/flt-04-001-002-reference-final/manifest.json \
  /tmp/flt-04-001-002-linux-manifest.json && \
python3 hardware/NUCLEO-U5A5ZJ-Q/fault-escalation-campaign/build.py \
  --output /tmp/flt-04-001-002-macos \
  --reference-manifest /tmp/flt-04-001-002-linux-manifest.json
```

This single command performs root and standalone checks, release
builds, ELF inspection, independent GNU objcopy comparisons, and
full disassembly collection. The reference comparison requires exact
source-file, payload, and programming-image size/digest agreement;
ELF containers can differ by host. Keep the manifest, source hashes,
artifact digests, disassembly and inspection results for review.
Generated Linux binaries and target directories are disposable after
cross-host evidence consolidation. Run host-only acceptance tests with:

```sh
python3 -m unittest discover \
  -s hardware/NUCLEO-U5A5ZJ-Q/fault-escalation-campaign \
  -p 'test_*.py' -v
```

## Physical runner after human image review

Inspect the plan without board access:

```sh
python3 hardware/NUCLEO-U5A5ZJ-Q/fault-escalation-campaign/runner.py \
  --campaign \
  --manifest /tmp/flt-04-001-002-macos/manifest.json \
  --reference-manifest /tmp/flt-04-001-002-linux-manifest.json \
  --programmer /path/to/STM32_Programmer_CLI \
  --output /path/to/new/flt-04-001-002-evidence --dry-run
```

The eventual physical command removes `--dry-run` only after human
review of the images, Flash page impact, recovery route and plan.
The runner requires a typed, image-specific authorization before
each programming action. It checks board ID, revision, ST-LINK,
all 35 option-byte fields, CPUID and image identity before deployment.
Each image receives two separately operator-confirmed physical RESET
executions. Raw SWD transcripts, decoded captures and operator
observations remain in distinct run directories. The runner reads
the complete record, user words, independent direct PSP frame,
protected sentinel, ICSR, SCB, FAR and CPUID values. It compares every
word between runs with address-level differences and classifies
incidental values without rejecting an otherwise accepted run.

After the two runs it uploads the entire reviewed programming-image
interval from `08000000`, hashes it, and compares bytes before moving
to the next image. Every programmer command has a complete UTC-timed
raw transcript. A failed or incomplete command stops the campaign;
existing evidence is never overwritten. Resumption rechecks manifest
identity, raw transcripts, accepted captures, and Flash upload.
`summary.json` is a compact index. Runner PASS is **provisional**
until independent engineering review of raw evidence. Physical
RESET and LED reports are operator observations, not measurements.
The runner neither changes option bytes nor accesses unrelated
peripherals; it does not provide production fault recovery.
