# STM32U5A5 accelerator consolidation — physical correctness verification

**Date:** 2026-12-07  
**Operator:** Jason Worth Martin  
**Result:** PASS

## Objective

Verify that the extracted, reusable `kytheros_stm32u5` AES-256-GCM and
SHA-256 accelerator implementations retain physical correctness after
repository consolidation. This is a correctness campaign, not a timing
benchmark or cryptographic module validation.

## Source and build identity

- Branch: `integration/primitive-consolidation`
- Tested commit: `00e62c1c9e6fac3cd4f0a3bff7a4d334e56dd26a`
- Working-tree status: empty output from `git status --short`, as
  reported by the operator (ignored files are outside this check).
- Harness: `hardware/NUCLEO-U5A5ZJ-Q/accelerator-check`
- Platform crate: `crates/platform/stm32u5`
- Build: `cargo build --release --locked`
- Target: `thumbv8m.main-none-eabi`
- Release profile: optimization level 3, fat LTO, one codegen unit,
  panic abort, debug level 1.

Compiler record:

```text
rustc 1.98.1 (48a229cea 2026-09-01)
binary: rustc
commit-hash: 48a229ceaefd4985c50990b14116b6d856af0985
commit-date: 2026-09-01
host: aarch64-apple-darwin
release: 1.98.1
LLVM version: 22.1.8
```

## Hardware and execution configuration

| Property | Value |
|---|---|
| Board | NUCLEO-U5A5ZJ-Q |
| MCU | STM32U5A5ZJ, Cortex-M33 |
| Device ID | `0x481` |
| Silicon revision | X; harness requires `0x3001` |
| Target voltage reported by programmer | 3.27 V |
| ST-LINK firmware | V3J10M3 |
| Programmer | STM32CubeProgrammer 2.24.0 |
| SWD | Hot Plug, 8000 kHz |
| Clock policy | Reset clock profile; no benchmark clock setup |
| TrustZone | TZEN clear, checked by harness |
| Interrupts | Masked by harness |
| DMA | Not configured by harness |

The harness does not configure the clock tree, ICACHE, protection, or
option bytes. The reset profile assumes normal SRAM attributes and
unaligned word accesses enabled. No independent clock-frequency or
complete option-byte readback is included in this record.

## Image validation and deployment

The retained board image validator was invoked in `software` layout
mode with `--check`. This selects the ordinary SRAM1 layout, not a
software-only cryptographic implementation. The local checksum checks
passed for the ELF, binary, and image manifest.

| Property | Value |
|---|---|
| Flash origin | `0x08000000` |
| File-backed extent and binary size | 19,616 bytes |
| Erase pages | 0–2 |
| Exclusive erase end | `0x08006000` |
| Initial MSP | `0x200C0000` |
| Reset vector | `0x08000259` |
| Static SRAM allocation | 20 bytes |
| CHECK_RESULT address | `0x20000000` |
| CHECK_RESULT size | 16 bytes |
| AES full-block helper size | 226 bytes |
| AES tail helper size | 244 bytes |

Programming log reports erasure of internal sectors `[0 2]`, successful
19,616-byte download at `0x08000000`, and `Download verified successfully`.
Programming verification completed before the execution result was read.
The operator followed the reset-and-run procedure and supplied the
subsequent SWD result. No mass erase or option-byte write was requested
by the programming command.

### Artifact SHA-256 digests

```text
d18f8a790da5d52769d7f6810d6a2ec63421b72e9913cab0804644c96d238e33  firmware.elf
6bb5a9db9530e9dd6e1445d8242fcba0e246e2d064253b0a1493039cfd2ee7f0  firmware.bin
f5e56d8d8399431f568e52e4be806d11b2c150752141f5d1a3f8c15fad4e34f9  firmware-image.json
4cbbd8ca5215b8d161aec181a74b694f4e24b001d5b081dc0030ed797a8973e0  check-result.bin
```

## Physical execution result

The programmer successfully uploaded exactly 16 bytes from SRAM at
`0x20000000` using SWD Hot Plug. The operator supplied this hexdump:

```text
00000000  01 00 00 00 00 00 00 00  00 00 00 00 00 00 00 00
00000010
```

Decoded as four little-endian unsigned 32-bit words:

| Word | Value |
|---|---|
| Status | `0x00000001` |
| Stage | `0x00000000` |
| Diagnostic 1 | `0x00000000` |
| Diagnostic 2 | `0x00000000` |

Status 1 is the harness's successful terminal status. The SHA-256 of
these reconstructed 16 bytes independently matches the operator's
recorded evidence checksum. The original binary capture was not
independently opened by the reviewer.

## Coverage and interpretation

The tested harness reaches status 1 only after the device checks and
both accelerator campaigns return success and their cleanup routines
have been invoked. The following coverage is inferred from the reviewed
source and successful aggregate terminal result; individual cases do
not publish separate evidence records.

- Device identification, revision X, and TZEN clear.
- AES-256 ECB known-answer test.
- AES-256-GCM known-answer tests, including empty input and a partial
  payload with nonempty AAD.
- Full-tag comparison and rejection of an altered tag by the comparison
  helper.
- Hardware AES-GCM encryption and decryption compared with portable
  AES-GCM, using buffer offsets 1, 2, and 3 and message lengths
  0, 1, 15, 16, 17, 31, 32, 33, 1500, and 16384 bytes.
- SHA-256 known-answer tests.
- Hardware SHA-256 compared with portable SHA-256 for message lengths
  0, 1, 3, 55, 56, 63, 64, 65, 127, 128, 129, and 16384 bytes,
  with update fragments of 7, 64, and 128 bytes.
- AES reset and clock gating, followed by HASH reset and clock gating
  through the respective cleanup paths.
- Successful terminal SRAM evidence publication.

The fixed keys and IVs are public test fixtures only. This campaign
checks tag comparison, not an integrated authenticated-decryption
release gate. It does not independently establish physical behavior for
all possible buffer alignments or simulated transfer failures tested by
host-side unit tests.

## Evidence retention and limitations

Supporting artifacts are retained locally under the operator's
`Documents/Kytheros/verification-results/accelerator-check/2026-12-07_195854/`
directory. These include the image manifest, exact ELF and binary,
checksum records, compiler and Git records, symbol and layout reports,
disassembly, programming log, SWD log, and terminal result capture.
This Markdown record preserves their relevant identities and findings.

The review relies on operator-provided build metadata, programming
output, and SWD evidence. The reviewer did not independently build,
program, or execute the image, or verify the original ELF and binary
bytes. Helper sizes were confirmed from the symbol table; this alone
does not prove machine-code identity with historical benchmark builds.

This successful execution establishes physical correctness for the
exercised cases in the tested configuration. It is not exhaustive
correctness evidence, a worst-case timing measurement, proof of secure
zeroization, or evidence of MCL/PIL isolation or module validation.
Peripheral ownership, fault recovery, SSP lifecycle, and authenticated
plaintext quarantine remain integration requirements.

## Disposition

The physical correctness acceptance criterion for primitive
consolidation is satisfied. The tested integration revision is suitable
for repository integration, subject to the usual repository checks.
No additional performance experiment is required by this verification.

## Follow-up: board operator indicators

The tested image does not use status LEDs. For future board-specific
harnesses, retain the operator's established convention:

- Reset: cycle through LD1–LD3 to indicate reset and check all LEDs.
- Testing: LD2 steady on, LD1 and LD3 off.
- Success: LD1 heartbeat, LD2 and LD3 off.
- Detected failure: LD2 blinking at 50% duty cycle, LD1 and LD3 off.

Keep LED signaling outside the reusable accelerator library and outside
measured intervals in future timing experiments. SRAM evidence remains
authoritative. This follow-up is not a property of the tested image.
