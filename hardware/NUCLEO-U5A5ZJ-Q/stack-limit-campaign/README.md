# FLT-05-001–002 shared static and physical campaign

**Status:** Prospective; no physical execution or hardware PASS.

The separate [PSP](../2026-11-29-cortex-m33-stack-limit-psp-procedure.md)
and [MSP](../2026-11-29-cortex-m33-stack-limit-msp-procedure.md)
procedures supply acceptance criteria. The [test ledger](../test-ledger.md)
tracks lifecycle. This campaign uses a local copy of the established
FLT-04 host workflow without changing its historical implementation.

| Build | Thread stack / limit | Intended second SUB |
|---|---|---|
| `001-permissive` | PSP / `20001E00` | Descend to `20001EF8`, restore |
| `001-restrictive` | PSP / `20001F00` | STKOF, frame at `20001FE0` |
| `002-permissive` | MSP / `20002E00` | Descend to `20002EF8`, restore |
| `002-restrictive` | MSP / `20002F00` | STKOF, frame at `20002FE0` |

The source is [`stack-limit/`](../stack-limit/). Within each pair,
complete probe machine code must match byte for byte. The inspector
checks linked geometry, vectors, SUB/ADD encodings, probe identity,
frame entry wrapper, MPU windows, image alignment, and Flash page
containment. The generated full disassembly requires human review.

## Diagnostic layout

The 70-word protected record starts at `20002004`; protected sentinel
`A5C35A3C` is at `20002000`. Each index is a 32-bit little-endian
word, address `20002004 + 4*i`.

| Indices | Fields in order |
|---|---|
| 0–11 | Status, Phase, BuildMode, StartControl, StartIpsr, StartMsp, InitialMspLim, InitialPspLim, InitialCcr, ConfiguredCcr, ConfiguredMspLim, ConfiguredPspLim |
| 12–23 | MpuType, InitialMpuCtrl, MpuCtrl, Mair0, Mair1, FlashRbar, FlashRlar, UserRbar, UserRlar, SupervisorRbar, SupervisorRlar, UnusedEnabledMask |
| 24–29 | InitialShcsr, ConfiguredShcsr, InitialCfsr, InitialHfsr, ClearedCfsr, ClearedHfsr |
| 30–38 | PositiveAddress, RestoreAddress, StimulusAddress, ContinuationAddress, PositiveEncoding, RestoreEncoding, SecondEncoding, ProtectedBefore, ProtectedAfter |
| 39–49 | HandlerIpsr, HandlerControl, HandlerSp, HandlerMsp, HandlerPsp, HandlerMspLim, HandlerPspLim, ExcReturn, Primask, Basepri, Faultmask |
| 50–56 | Icsr, Shcsr, Cfsr, Hfsr, Mmfar, Bfar, FrameValid |
| 57–64 | Original basic frame R0, R1, R2, R3, R12, LR, PC, xPSR |
| 65–69 | GuardPspBelow, GuardPspAt, GuardMspBelow, GuardMspAt, UnexpectedIpsr |

The 16-word user record at `20001000` is: working value,
initial SP, positive SP, first restored SP, intended second SP,
positive marker, first restoration marker, pre-stimulus marker,
actual second SP, second restored SP, second-operation marker,
continuation marker, failure marker, user sentinel, probe CONTROL,
probe IPSR. Both configuration
pairs run the same probe instructions. User data and protected data
are separate; guard words are at `20001EF0`, `20001F00`, `20002EF0`,
and `20002F00` with synthetic pattern `13579BDF`. Guard equality
checks selected locations only and is not general isolation evidence.

Restrictive runs directly read eight frame words from `20001FE0`
(PSP) or `20002FE0` (MSP). Permissive runs do not read or interpret
an exception frame. External reads include CCR (`E000ED14`), ICSR
(`E000ED04`), SHCSR/CFSR/HFSR (`E000ED24`), raw MMFAR/BFAR
(`E000ED34`) and CPUID (`E000ED00`). FAR values are retained whether
valid or invalid; CFSR validity and fault attribution govern meaning.
The runner captures complete raw stdout and stderr for every programmer
command and keeps interrupted/failed evidence for review.

## Linux reference and macOS reproduction

Run from the repository root on Linux:

```sh
python3 hardware/NUCLEO-U5A5ZJ-Q/stack-limit-campaign/build.py \
  --output /tmp/flt-05-001-002-reference-final-v3
```

From macOS, transfer the exact reference manifest and run from the
reviewed checkout (replace VM host):

```sh
scp jason_kytheros_com@<VM-SSH-HOST>:/tmp/flt-05-001-002-reference-final-v3/manifest.json \
  /tmp/flt-05-001-002-linux-manifest.json && \
python3 hardware/NUCLEO-U5A5ZJ-Q/stack-limit-campaign/build.py \
  --output /tmp/flt-05-001-002-macos \
  --reference-manifest /tmp/flt-05-001-002-linux-manifest.json
```

The command runs root and standalone formatting, release checks,
Clippy, documentation, optimized builds, ELF inspection, independent
GNU objcopy comparison and full disassembly collection. The cross-host
check requires matching source-file, campaign-script, Flash payload,
and image identities; complete ELF containers can differ.

Package only the compact macOS review files with:

```sh
python3 hardware/NUCLEO-U5A5ZJ-Q/stack-limit-campaign/package-review.py \
  --input /tmp/flt-05-001-002-macos \
  --output /tmp/flt-05-001-002-macos-results.tgz
```

This fixed allowlist includes the manifest, root check log, and each
configuration's ELF, payload, image, objcopy output, readelf,
disassembly, inspection and build log. It excludes `targets/` and all
generated Rust documentation trees. Linux build intermediates under
`/tmp` are disposable after cross-host and physical evidence review;
retain sizes, SHA-256, provenance and outcomes in Git-controlled records.

Host-only acceptance tests:

```sh
python3 -m unittest discover \
  -s hardware/NUCLEO-U5A5ZJ-Q/stack-limit-campaign \
  -p 'test_*.py' -v
```

## Physical runner after human image review

Inspect the plan without contacting the board:

```sh
python3 hardware/NUCLEO-U5A5ZJ-Q/stack-limit-campaign/runner.py \
  --campaign --dry-run \
  --manifest /tmp/flt-05-001-002-macos/manifest.json \
  --reference-manifest /tmp/flt-05-001-002-linux-manifest.json \
  --programmer /path/to/STM32_Programmer_CLI \
  --output /path/to/new/flt-05-001-002-evidence
```

For actual deployment, remove `--dry-run` only after human review of
images, erase-page impact, recovery route and disassembly. The runner
requires a typed image-specific authorization before programming each
image. It checks board identity, revision, ST-LINK, CPUID and 35
option-byte fields before each deployment, then requires two separately
operator-confirmed physical RESET executions per configuration. It
requires the three-slow-green-flash LD1 pattern for restrictive runs;
permissive LD1 darkness is corroborative only. Raw diagnostics and
validity checks determine provisional acceptance. Each image is
uploaded and byte-compared before replacement. The runner retains
failed and incomplete execution directories and reports address-level
repeat differences, including incidental values. Its PASS is
provisional pending independent engineering review.
