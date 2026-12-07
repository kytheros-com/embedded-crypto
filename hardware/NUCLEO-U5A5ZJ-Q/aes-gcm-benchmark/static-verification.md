# Static verification for the reviewed ELF

This record covers a host build and static inspection. Target-side
self-tests, clock observations, DWT availability and measurements
require an authorized device run.

## Build and layout

The build uses Rust 1.98.1 (48a229cea, LLVM 22.1.8), Cargo lockfile
resolution, `thumbv8m.main-none-eabi`, release opt-level 3, one codegen
unit, fat LTO, panic abort and debug level 1. Link flags are
`-Tlink.x`, `-Map=benchmark.map` and rust-lld's normal GC and EABI flags.
The build used release overflow-check defaults. The application uses the
board's existing memory map and set-VTOR runtime.

| Item | Observed static value |
| --- | --- |
| ELF | `target/thumbv8m.main-none-eabi/release/stm32u5-aes-gcm-benchmark` |
| ELF SHA-256 | `b35b2dd0093a317c566b9cef4dcbeb6386792a9c60647fca07b6c29849c6decf` |
| Build ID | `519349d98a29451d2ed3edc082d3b853be8828cd2dadef9f521a243ac95f7f02` |
| ELF file size | 343168 bytes |
| ELF properties | ARM ELF32 little-endian EXEC, EABI5 soft float, Thumb v8-M mainline, entry `0x08000259` |
| Flash | 37148 bytes at `0x08000000` through `0x0800911b` inclusive |
| Flash contents | Vector table 600 bytes, text 35808 bytes, read-only data 740 bytes |
| SRAM | 83308 bytes of static BSS at `0x20000000`, zero bytes initialized data |
| Results | `BENCH_RESULTS` at `0x20000000`, 34144 bytes, four-byte aligned |
| Buffers | 3 × 16384 bytes (49152 total), plus singleton state and alignment |
| Stack | MSP starts at `0x200c0000`, static allocation ends at `0x2001456c` |

Three buffer singleton backing objects start at `0x20008560`,
`0x2000c564` and `0x20010568`. Each object includes the singleton
occupancy byte. All are separate from the published result region.
The compile-time target size checks give AES 480 bytes, GHASH
100 bytes, and GCM encryptor and decryptor 176 bytes each. A GCM
context borrows an AES context. The linker maps the internal 768 KiB
window used by the existing board project and uses MSP throughout.

The normal-path peak stack estimate is approximately 4.7 KiB
(`3216 + 40 + 32 + 8 + 816 + 624 + 72 + 108 = 4916` bytes as a
conservative sum of relevant simultaneous frames and entry allowance).
The outer harness frame at `0x08000338` accounts for 3216 bytes.
The largest complete GCM callback uses 816 bytes, and key expansion,
SubWord and the S-box allocate 624, 72 and 108 bytes respectively.
The key expansion path is deeper than the payload chain. The estimate
excludes exception frames and fault-handler stack, and comes from
prologues and call sites rather than a target watermark. Configurable
interrupts are masked. Reserve at least 8 KiB for reviewed operation.

The compiler copies context-size data, including the expanded
480-byte AES schedule at `0x0800791e` and when returning the timed
expansion. GCM initialization and GHASH finalization move context
data. Decryption copies each public-length ciphertext chunk to static
quarantine before applying the counter stream. No 16 KiB payload
temporary was found on the normal stack. The result rows and small
sorting copies contribute to the harness frame.

## Code inspected

Addresses refer to the ELF hash above. GNU Arm Embedded binutils 2.42
provided headers, symbols, size, unwind information and disassembly.

| Location | Observed instruction shape |
| --- | --- |
| `0x08006840` timing function | SysTick reset at `0x08006858`. CYCCNT loads at `0x08006866` and `0x08006880`. The common indirect callback at `0x08006876` is inside those loads with closing DSB/ISB. Guard read and unsigned delta checks follow the second load. |
| `0x08006118` and following vtable shims | Empty callback returns immediately. One-block and paired shims enter AES. The repeated-pair shim reaches the repeated work at `0x0800545e`. The 32 pair calls remain after optimization. |
| `0x08006d22`, `0x080072c2`, `0x080074fe`, `0x0800792c` | AES rounds and key expansion call the fixed Boolean S-box network. The S-box has fixed-offset state and stack accesses and uses logical operations. Key-expansion and block-round branches reviewed use public round or word indices. |
| `0x08007b34`, `0x08007c50` | Incremental GHASH branches on public buffered length and remaining input. In the multiplier, secret bit expansion uses SBFX or AND/RSB, with fixed spill slots and AND/XOR selection. The two branch backedges at `0x08007df4` and `0x08007dfe` consume fixed loop counters. Operand words are indexed by the public word loop. No recurrence of the secret-dependent mask selection was observed in this binary. |
| `0x08007e16`, `0x08007f02`, `0x080085dc` | GCM preflights lengths and counter limits. REV makes the 32-bit counter big-endian. The 32-byte path calls paired AES at `0x08008060`. Partial updates and final padding use public lengths and saved-keystream occupancy. |
| `0x080087ae` | The tag routine loads all 16 bytes of both tags at fixed offsets, reduces XOR differences with OR, then uses CLZ and shift for the final equality bit. Branches on the returned authentication decision occur afterwards. |
| `0x0800884c`, `0x080088c0` through `0x08008e24` | Early-exit memcmp is used by public, untimed harness comparisons. Tag verification calls its own comparator. The copy and clear helpers used in measurements branch on pointer alignment or public size. |
| `0x08000328` through `0x08000330` | A DSB orders result stores before one aligned store of DONE at header offset 16. A second DSB precedes the terminal loop. |

The reviewed instructions retain the intended workloads and timing
boundaries. This inspection is limited to this linked configuration and
the cited paths. It supplies no physical side-channel or timing evidence.

## Local build artifacts

The local `target/static/` directory contains the full disassembly,
ELF headers/sections, linker map, size and symbol output, unwind
table, and a padded raw binary. These are generated artifacts.
To reproduce the inspection, use the following commands after
`python3 build.py`.

```sh
elf=target/thumbv8m.main-none-eabi/release/stm32u5-aes-gcm-benchmark
mkdir -p target/static
arm-none-eabi-readelf -h -l -SW -A "$elf" > target/static/elf.txt
arm-none-eabi-readelf --debug-dump=frames-interp "$elf" > target/static/frames.txt
arm-none-eabi-nm -nCS "$elf" > target/static/symbols.txt
arm-none-eabi-objdump -dC "$elf" > target/static/disassembly.txt
arm-none-eabi-size -Ax "$elf" > target/static/size.txt
cp benchmark.map target/static/linker.map
arm-none-eabi-objcopy -O binary -j .vector_table -j .text -j .rodata \
  --gap-fill 0xff --pad-to 0x08009120 "$elf" target/static/benchmark.bin
sha256sum "$elf" target/static/benchmark.bin
```

For this ELF, the padded binary is 37152 bytes, including four
trailing `ff` bytes. Its SHA-256 is
`ce3911eedf754e3cb0ee484357087c41358d0d47b3c8f52b259819ee560edb9a`.
Before reusing the conversion on a different ELF, review the Flash
loadable sections, data initialization and padded endpoint.

## Executed checks

Workspace formatting, all-targets check and Clippy, all-targets tests,
doctests, and documentation with broken intra-doc links denied passed.
The portable workspace checked on `thumbv6m-none-eabi`,
`thumbv7em-none-eabi` and `thumbv8m.main-none-eabi`. The benchmark's
release target build, formatting, Clippy with warnings denied and
80-character Rust source check passed. Three Python decoder tests
passed. A host-compiled invocation of the same public fixture checks
returned all eight bits set. This exercised the fixture code on x86-64.

The unstaged and benchmark-source whitespace checks passed after Git
registration. The staged board import agrees with the pinned hardware
tree. When diffed against the AES-only branch, the imported hardware
tree includes existing Markdown hard breaks, blank lines and
transcript trailing whitespace flagged by `git diff --cached --check`.
These historical bytes were preserved. There are no introduced lint
suppressions or skipped tests.

See [marginal configuration static verification](../aes-gcm-marginal/static-verification.md)
for the optional image's linker footprint and evidence layout checks.
