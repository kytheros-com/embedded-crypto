# FLT-05-001–002 Linux static verification

**Date:** 2026-11-29

**Status:** Four optimized configurations statically verified; no physical execution.

## Provenance and references

The build ran at Git HEAD `14fa23c12cbd5ce7262e65cab994caf57ccc8ca8` with the new FLT-05
source, campaign, procedures, and ledger changes uncommitted. The source
identities below describe that working tree, not the committed HEAD alone.
The exact generated reference manifest is
`/tmp/flt-05-001-002-reference-final-v3/manifest.json`. Build logs,
readelf output, complete disassemblies, inspected ELFs, payloads, images,
and independent objcopy files are under that disposable `/tmp` directory.
No production Platform Integration Layer (PIL) or POST code was changed.

Host: Linux `7.0.0-1018-gcp`,
`x86_64`; rustc 1.98.1 (48a229cea 2026-09-01);
cargo 1.98.1 (797e8a9bc 2026-08-05); Python `3.12.3 (main, Aug 31 2026, 10:18:26) [GCC 13.3.0]`;
GNU readelf (2.42-1ubuntu1+23) 2.42. The manifest also records OS build,
GNU objdump/objcopy versions, source hashes, and Git status.

Reviewed local [reference catalogue](../references.md) and ARM-ARM
DDI0553B.z §§B3.8, B3.12, B3.18–B3.19, B3.21,
C2.4.237, E2.1.12, E2.1.356, D1.2.177, D1.2.218 and relevant
CCR/CONTROL/UFSR/CFSR/HFSR/ICSR/SHCSR definitions; PM0264,
RM0456, ARM-EXCEPTIONS §3, Cortex-M33 r0p4 errata and
STM32U5A5 revision-X errata. No applicable erratum was identified
for this ordinary, static-priority path. ARM-ARM §B3.21 permits SP to
descend exactly to an aligned limit and assigns STKOF to a checked
ordinary descent below it; §§E2.1.356/E2.1.12 predict rejection of
the attempted SP assignment. Exception-entry stacking-limit failure
has separate architectural behavior and is not tested here.

**Reference discrepancy for human review:** ARM-ARM DDI0553B.z
CCR bit 9 is RES1, while PM0264 Rev. 8 §4.3.9 labels the bit RES0.
The earlier measured board CCR=`00000201` agrees with ARM-ARM. The
prospective check requires bit 9 set and STKOFHFNMIGN (bit 10) clear;
physical CCR readback remains required before interpreting results.

## Artifact identities and linked sites

Addresses in the last column are positive SUB / restoring ADD / second
SUB / unexpected continuation. The first and second SUB halfwords are
`B0C0` and `B0C2`; restoring ADD is `B040`.

| Configuration | ELF bytes / SHA-256 | Flash payload bytes / SHA-256 | Programming image bytes / SHA-256 | Linked sites |
|---|---|---|---|---|
| `001-permissive` | 141344 / `694cbd9fb91af1889ca8507e72e7f2accdd714bfcff7ff629ea06d6e45c378ee` | 2456 / `e87efa2480a4c9f39e2a837078df87652a62d71557a6a94c51396b956122f994` | 2464 / `a9941a8136c95965d242a012ab61775c0fc4a012f5e447eb5efdffdbdffa60ac` | `08000322/08000332/0800034C/0800034E` |
| `001-restrictive` | 141548 / `8e883b430ad4fb87fa7c362c246d92cd1444e844a09ef8b256760ed008cc93c2` | 3548 / `f73ce77cabe90597a0d106cf396a47581b740a72a22dd1fc1691eda49a42f452` | 3552 / `e8f75fbf61f4b4d220bf4ccd4f2425feaa41822ec44c4f5dbf3c92bc900159e6` | `08000322/08000332/0800034C/0800034E` |
| `002-permissive` | 141348 / `a846b47bef6d89857a508cea64de0dc830f2be7ffdb1731e29e3ad919cb4f55f` | 2460 / `15f2b043f4adceadc9e01f9e77048a81a71daae956ef679ef75f7b1dabe1adfe` | 2464 / `033a9a7793394c9989ec5896fe783067a5b92827fd7dcda320f694be43b893d6` | `08000314/08000324/0800033E/08000340` |
| `002-restrictive` | 141548 / `d70997c1d0be6d56aeb566c92485a04ca8d49137c5f64774288c342bab33fd31` | 3532 / `8927358311834630fc2297ac973bcdfd7626545d76ef191287ffb746a446e100` | 3536 / `6fe50d6bbbb230da73f02f73604a82c1b6839d502b71991e29715bd853dfa904` | `08000314/08000324/0800033E/08000340` |

All four image sizes are 16-byte aligned and remain within the first
8 KiB Flash page `[08000000,08002000)`. Payloads were reconstructed
from ELF load segments and independently matched GNU objcopy output;
image padding consists only of `FF`. The complete probe machine code
is byte-identical within each permissive/restrictive pair. Actual
vector contents route HardFault, MemManage, and UsageFault to the
shared entry wrapper. The complete optimized disassemblies and
inspector output are retained with the temporary build for review.

### Source-file SHA-256

Paths are relative to [`stack-limit/`](../stack-limit/); each file has
the same digest across all four configurations.

| Source | SHA-256 |
|---|---|
| `Cargo.toml` | `1647017e1b92e29ee5cfb1755fac77dec540b1a334309f1a5aaa95b8e2b2b0ea` |
| `Cargo.lock` | `593402f4c23de02a86ec2f01035ad5c855b8902c0a7dfc4a595a52156f76fcc7` |
| `build.rs` | `e03c4bf416547fd9c44ee88628f3b5c8010a3e18a9930c8500f9aeac65f12804` |
| `memory.x` | `75fe1b343070b6e66883fd9f8b552a9c9af5d8e8261bdf38dee83af6cd65c63f` |
| `inspect-elf.py` | `07139a4f43e0ab41b2fa64256d8442dcadaa2e3a42c14f31f6877acf49a33c2d` |
| `src/main.rs` | `e904d650ba33f421e0f58951400924ef6ee5fe732bd0cb528169bed0f87d76f6` |
| `src/transition.s` | `9cecbe72b81b7ffdd98b70173405fc93187299a6c61055beec0f0e4ed7a3e185` |
| `src/probe-msp.s` | `639f003e4cea70ac16699e114e36886f1960d6960399d27d5cd912ac3595cbd6` |
| `src/probe-psp.s` | `5c7e5a88540274c967cdaa09fb1139dce0e8758dc06796a2f1ccd96e35bfbfdc` |

### Campaign-script SHA-256

Paths are relative to this campaign directory.

| Script | SHA-256 |
|---|---|
| `build.py` | `88252dfa3ea190a82f2816dbc00ca7fd5ecc800fb6164d8d4aa8b375e3d075b5` |
| `runner.py` | `570f80779c1af6a4a08dcfd0f3613e520d0d854426cc98f4d7f2a8b8e677f412` |
| `package-review.py` | `a19790cb81ba329d0e2fe70bec589aca790c4ef77e1f98b3949d915dadddfdbb` |

The manifest binds `build.py` and `runner.py` for cross-host and physical
campaign identity. The packaging script digest is recorded here for
review provenance.

## Geometry and optimized-path inspection

The user record is `[20001000,20001040)` (16 words); the PSP reserve
ends at `20002000`. The protected sentinel is `20002000`, the 70-word
protected record is `[20002004,2000211C)`, and the MSP reserve is
`[20002800,20003000)`. Four guards are at `20001EF0`, `20001F00`,
`20002EF0`, `20002F00`. These are separate from the diagnostic record
and live startup frames. MPU regions encode Flash
`08000006/08001FE1`, User SRAM `20001003/20001FE1`, and Supervisor
SRAM `20002001/20002FE1`; MPU_CTRL=5, MAIR0=`44`, HFNMIENA=0.

Both checked first SUB operations descend 256 bytes to `20001F00`
(PSP) or `20002F00` (MSP), then restore the original SP. The second
SUB attempts `20001EF8` or `20002EF8`. The restrictive limits are
`20001F00`/`20002F00`; permissive limits are `20001E00`/`20002E00`.
Inactive limits are `20002F00` for the PSP experiment and `20001E00`
for the MSP experiment. Limits and target SPs are doubleword-aligned.
The predicted basic frame bases are `20001FE0` (PSP) and `20002FE0`
(MSP), after rejection of the ordinary SP update.

The entry wrapper captures frame pointer, EXC_RETURN, entry SP and MSP
before a prologue; it checks expected addresses and type before
branching to Rust. The Rust handler checks active UsageFault,
CFSR=`00100000`, HFSR=0, exact EXC_RETURN, stack bounds and limits
before dereferencing the eight original frame words. The wrapper and
intended fault handler neither edit the frame nor execute exception
return. Failure and success paths terminate; only validated restrictive
faults emit repeating three slow green LD1 flashes. The permissive
probe terminates stacklessly with LD1 dark and publishes all required
markers. Probe code has no push, store-multiple, Rust call, or other
stack operation while SP is lowered. Its SUB instructions make no
memory access. The main handoff releases the startup frame before
entering Thread/PSP or Thread/MSP probe code. CONTROL selection is 3
for PSP and 0 for MSP, with initialized inactive PSP in the MSP case.

Optimized startup has a 20-byte push, a 16-byte push, and a 52-byte
local allocation: 88 bytes total, giving lowest MSP=`20002FA8`
before its frame is released. No nested startup call occurs after
MSPLIM installation. In the terminal restrictive MSP path, hardware
stacks 32 bytes to `20002FE0`; `record_fault` uses 8+48=56 bytes,
then `snapshot_guards` or `indicate_success` uses 8 more bytes.
The intended minimum MSP is `20002FA0`: 96 bytes below initial MSP,
**160 bytes above restrictive MSPLIM=`20002F00`**. All listed call
boundaries retain eight-byte alignment. The same terminal handler
uses the independent MSP in the PSP experiment. This is an optimized
intended-path calculation, not a runtime high-water measurement or
an arbitrary-fault/nesting bound.

## Checks and remaining work

The consolidated build completed root workspace `cargo fmt --check`,
`cargo check --all-targets`, Clippy with `-D warnings`, unit tests,
doctests, rustdoc broken-link check, Rust line-length check, and
`thumbv6m-none-eabi` check. For each configuration it completed
standalone formatting, release check, release Clippy, rustdoc,
optimized release build, readelf, full disassembly, ELF inspection,
independent GNU objcopy comparison, and image containment checks.
Fourteen focused host-only acceptance tests passed. The consolidated
runner dry-run covered all four configurations and reserved direct
frame reads for restrictive cases. A trial compact review archive
contained the manifest, root log, and eight allowlisted artifacts per
configuration; it excluded Cargo targets and Rust documentation.

Cross-host reproduction, physical board checks, programming, two
independent RESET executions per configuration, direct frame readings,
physical Flash readback, and engineering evidence review remain
pending. The runner's acceptance is provisional. Stack-limit and MPU
mechanisms are complementary; neither this static review nor later
selected STKOF observations alone establish general fault recovery,
HardFault containment, or production security isolation. Physical
measurements must resolve the architectural predictions and the CCR
documentation discrepancy before any hardware PASS is recorded.
