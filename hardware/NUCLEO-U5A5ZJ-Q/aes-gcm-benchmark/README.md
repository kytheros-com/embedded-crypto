# STM32U5A5ZJ software AES-256-GCM cycle benchmark

This standalone, allocation-free `no_std` image uses the board's Cortex-M
runtime, its STM32U5A5 peripheral definitions and the pinned software
`kytheros_aes` primitive. It runs once from reset. The results contain
measurements and metadata for public fixtures. Human review and a
separate deployment decision are required.

For the nominal 152 MHz experiment, use the [experimental procedure](experimental-152mhz.md)
for clock setup, SRAM ABI v3, image inspection and deployment review.
The 4 MHz clock, ABI v1, addresses and capture commands below describe
the preserved baseline on benchmark/stm32u5-aes-gcm.

## Build and design references

Run from this directory with Rust 1.98.1 and the
`thumbv8m.main-none-eabi` target installed.

```sh
python3 build.py
python3 -m unittest -v
cargo fmt --all --check
```

The board's parent Cargo configuration supplies `-Tlink.x`. Release uses
`opt-level=3`, one codegen unit, fat LTO, abort-on-panic and line debug
information. The ELF is in `target/thumbv8m.main-none-eabi/release/`.
`build.py` derives the embedded build ID from the compiler identity,
command and hashed inputs and writes `target/benchmark-build.json`
with the ELF SHA-256. Preserve that file with the reviewed ELF. Debug
paths and host toolchains can affect byte-for-byte ELF reproducibility.

The scope follows the repository's architecture, project scope, MCL FSM
and module interfaces. This is a separate platform experiment with
local test fixtures and internal SRAM, outside the module service and
mailbox interfaces. The AES-GCM design and its counter and field
conventions are in the primitive's `GCM.md`. Source revisions are
`4d3f7f6575b41dd79a25a0b831521879c5334772` for AES and
`b7dc167dcdc4b100e77e036ff3228a0a29f194eb` for the board files.

## Reset clock and cycle counter

RM0456 Rev. 7, §11.4 (MSI, pp. 489–491 and Table 113) and the
`RCC_CR`, `RCC_ICSCR1`, `RCC_CFGR1`, `RCC_CFGR2` and `RCC_CSR`
register descriptions establish MSIS as SYSCLK after hardware reset.
MSIS is nominally 4 MHz, with range 4 and unity CPU/AHB prescaling.
With `MSIRGSEL=0`, the active range comes from `RCC_CSR.MSISSRANGE`.
The firmware captures the registers before and after the matrix, and
marks a difference as invalid. It makes no writes to RCC, Flash or PWR.
It records a 4 MHz estimate only when live fields match the reset MSIS
source, range, divider and disabled MSI autocalibration. A zero
frequency field means the configuration was outside that interpretation.
Any conversion using 4 MHz is an inference subject to oscillator
tolerance, trim and operating conditions. Report cycles as primary.

The board records identify device ID `0x481`, silicon X (ES0553 Rev. 6,
Table 2, `REV_ID=0x3001`), Cortex-M33 r0p4 (`CPUID=0x410fd214`),
TZEN=0 and RDP Level 0. See [board inventory](../README.md) and the
[reference catalog](../references.md). DWT implementation and access
are checked by firmware on each boot. Consult Arm Cortex-M33 TRM
100230_0004_00_en §§C3.1–C3.2, and Arm DDI0553B.z
§§D1.2.37, D1.2.58–D1.2.59 for DEMCR, DWT_CTRL and CYCCNT.
The firmware sets `DEMCR.TRCENA`, checks `NOCYCCNT`, writes CYCCNT
zero and sets `CYCCNTENA` with read-modify-write for the control fields.
It checks enable readback and observes advancement across a short
instruction sequence. It leaves debug lock, security, profiling,
watchpoint and fault-control settings alone. A failed probe yields
status 1. A fault before publication leaves the result incomplete.

Each window reads DWT twice around a dedicated callback. The
timestamps have compiler memory clobbers and hardware DSB/ISB.
A separate core-clock SysTick down-counter with exceptions disabled
is cleared immediately before each window. The harness rejects a
SysTick wrap, a DWT wrap or reversal, a zero window, a disabled
`CYCCNTENA` or a delta outside 1 through 2²⁴−1. A SysTick timeout
bounds elapsed processor cycles below a full 32-bit CYCCNT period
even if the DWT value could otherwise alias. See PM0264 Rev. 8
§§4.4.1–4.4.3, pp. 205–206. SysTick supplies only a rejection guard.
If DWT fails on the actual board, a separate reviewed alternative
could calibrate core-clock SysTick as a timestamp source, verify
progress and guard rollover and access overhead independently, and
use a distinct format or measurement-source field.

PRIMASK masks configurable interrupts for the run. NMI, faults and
debug effects are still possible. Run disconnected without halts,
single-stepping, register polling or breakpoints during sampling.
Whether timing works under the recorded hardware configuration is
pending the first authorized run.

## Matrix and timing boundaries

Each of 446 records has nine samples, in execution order. Min, median
and max are calculated after each series. The run uses
reused code and buffers in a fixed order with no explicit cache
flushes. Raw cycles include dispatch, the closing barriers and
operation-specific call, loop, copy and return costs. The empty
callback measures a baseline separately. Decoder subtraction is an
optional estimate based on the empty median, emitted only when all
samples in the record meet or exceed that baseline.

| ID | Timed operation |
| --- | --- |
| 0 | Empty callback through the common timing function |
| 1 | Construct AES-256 schedule and move it to callback output |
| 2 | Encrypt one in-place 16-byte block with preexpanded key |
| 3 | Encrypt two distinct in-place 16-byte blocks with preexpanded key |
| 4 | Encrypt the same two independent chains for 32 iterations with preexpanded key, reported per batch |
| 5 | Public GF(2¹²⁸) multiplication including word representation conversion and setup of powers |
| 6 | GHASH update loop with preconstructed GHASH state |
| 7 | GHASH finalization, including moving state and any partial-block padding |
| 8 | Encryptor construction including GHASH key and tag-mask setup |
| 9 | AAD loop in 7-byte chunks or one empty call |
| 10–11 | Encrypt or decrypt payload update loop, including domain transition, with decryption copying into quarantine |
| 12–13 | Generate or verify tag with prepared operation, including any partial padding and the lengths block |
| 14–15 | Complete encryption or decryption with preexpanded key |
| 16–17 | Complete encryption or decryption including key expansion |

Complete decryption includes successful tag comparison. Cleartext
comparison runs after successful authentication and outside timing.
Complete encryption includes ciphertext production and tag
generation. Buffer resets, reference computation, comparisons and
statistics are outside the windows. AAD chunking is constant across
the payload chunking comparison. At zero payload, the harness makes
one empty update. Payloads are 0, 16, 64, 128, 256, 512, 1024, 1500,
4096 and 16384 bytes. GCM uses both 0 and 20 AAD bytes. Payload
granularity 0 means one contiguous call, and 7 means 7-byte
chunks with a possible shorter final call. The fragmented pattern
precludes 32-byte counter pairs in payload updates. Prioritize
64, 128, 256, 512 and 1500 bytes when comparing the four GCM
configurations for communications workloads.

Inputs are public and deterministic. Payload byte `i` is
`(73 * i + 19) mod 256`. Repeated fixed IV/key combinations are
offline benchmark fixtures. AES follows SP 800-38A §F.1.5 for two
ECB blocks. GCM uses NIST CAVP `gcmEncryptExtIV256.rsp`, Count 0,
IVlen 96, PTlen 104, AADlen 160, Taglen 128, from the archived
[fixture provenance](../../../crates/cryptographic_primitives/kytheros_aes/GCM.md).
The MCU preflight checks single AES, paired AES, GCM ciphertext, tag,
authenticated decryption, altered-tag rejection, 7-byte AAD and
payload fragmentation and a separately derived GHASH field product.
Bits 0 through 7 encode those checks in that order. Per-case output
also checks the timed workloads against contiguous output, public
expected plaintext or a single-block equivalent for repeated pairs.
The GHASH update/final records compare against contiguous GHASH
with the same implementation. Field words and counter blocks are
big-endian with the GHASH coefficient order from SP 800-38D §6.3.
A failed check invalidates the associated records and the decoder
rejects the run. Unexpected panics stop before the completion marker.

## SRAM evidence ABI v1

Locate `BENCH_RESULTS` by ELF symbol and use its full size. The reviewed
build places it at `0x20000000`, size `0x8560` (34144 decimal),
alignment 4. The table is in zero-initialized SRAM from runtime reset
until the next reset or loss of SRAM retention. Metadata, records and
the final volatile completion word are separated by a publication
barrier. A clean terminal run and a terminal run with reported errors
both publish DONE. Check the flags before using either as evidence.

Every integer is an unsigned little-endian 32-bit word.

| Header offset | Contents |
| --- | --- |
| 0, 4, 8, 12 | ASCII `GCB1`, version 1, header size 248, record size 76 |
| 16, 20 | Completion word (ASCII `DONE` when finalized), record count |
| 24, 28 | Status and correctness bitmaps |
| 32–84 | Nominal Hz, RCC CR, ICSCR1, CFGR1, CFGR2, CSR, Flash ACR, PWR VOSR, DBGMCU IDCODE, CPUID, RCC ICSCR2, ICSCR3, PLL1CFGR, PLL1DIVR |
| 88–100 | PRIMASK bit, median empty cycles, DEMCR, DWT_CTRL |
| 104–143 | AES source SHA-1 as ASCII hex |
| 144–183 | Board source SHA-1 as ASCII hex |
| 184–247 | Build ID as ASCII hex |

Status bits 0–3 indicate counter probe failed, vector preflight failed,
invalid record, or clock snapshot changed. Each 76-byte record holds
category, payload bytes, AAD bytes, payload update bytes, iteration
count, sample count, raw min/median/max, flags, then nine raw cycle
words. Record bits 0 and 1 mean case correctness failure and invalid
timing respectively. A zero raw word is the invalid-sample sentinel.

The result region contains only those fields. Three other static
buffers hold mutable payload, reference ciphertext and quarantine.
Quarantine is internal SRAM, and the SWD workflow reads only the
symbol span. The current RDP and debug configuration permit
arbitrary SRAM reads by a debugger, so only use these public
fixtures and avoid reading any other RAM. Secure scrubbing is deferred.

## Mac capture and deployment review

1. Verify the ELF digest on the Mac with `shasum -a 256` and save its
   build JSON. Review [static evidence](static-verification.md) and
   [board programming and recovery guardrails](../FIRMWARE.md). Before
   any programming, verify the factory backup and preserve the current
   Flash image if it contains a previous experiment. Confirm device
   identity and compare option bytes read-only against the board
   baseline.
2. After explicit deployment authorization, use the reviewed padded
   binary at `0x08000000` with verify enabled and autorun disabled.
   The inspected five 8 KiB Flash pages cover the image. Review the page
   erase plan, leaving full-chip erase, option-byte writes, protection
   changes and ST-LINK upgrades disabled. The ELF has segment starts
   at `0x08000258` and `0x08008e38` which are unsuitable as standalone
   16-byte programming boundaries. Use the contiguous padded image
   described in static evidence. Disconnect and perform hardware reset
   with the existing configuration and wiring.
3. Let the firmware run without debugger activity. Reconnect using SWD
   Hot Plug after the run. Read only the result symbol's full span into
   a new file. With the reviewed addresses the CLI invocation is below.
   If a capture is incomplete, retain it, disconnect and try another
   Hot Plug read later. Keep each capture separately identified. See
   [UM2237 Rev. 31 §§3.1 and 3.2.6](https://www.st.com/resource/en/user_manual/dm00403500-stm32cubeprogrammer-software-description-stmicroelectronics.pdf).
4. Retain the raw bytes, programmer transcripts and build evidence.
   Confirm DONE, all correctness bits, 446 records and no flags through
   the decoder. Independently review matching MCU and register
   snapshots and repeat from another hardware reset before drawing
   performance conclusions. Follow the existing recovery procedure
   if deployment verification or recovery is required.

```sh
STM32_Programmer_CLI -c port=SWD mode=HOTPLUG \
  --upload 0x20000000 34144 results.bin
shasum -a 256 results.bin
python3 decode.py results.bin benchmark-build.json results.csv
```

Use the Mac installation's CLI path if it is outside `PATH`. The
decoder opens the CSV exclusively, preserves the original capture,
includes its SHA-256 and build IDs, and reports raw cycles and
cycles per byte where applicable. Use `--use-nominal-hz` only for a
configuration-inferred throughput column. Record elapsed time or
throughput as measured only when a separate frequency measurement
provides that basis.

## Marginal AES-256-GCM experiment

The optional [marginal timing configuration](../aes-gcm-marginal/README.md)
measures contiguous, block-aligned workloads with zero AAD and exports
SUPERCOP-style and per-interval costs from a separate evidence ABI.

The [ICACHE variant](../aes-gcm-marginal/icache.md) adds a separate
cache-enabled build, validated programming image, and capture comparison.
