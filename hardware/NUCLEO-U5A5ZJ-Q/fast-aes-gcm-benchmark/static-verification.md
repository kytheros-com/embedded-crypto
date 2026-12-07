# Static verification of the retained-counter benchmark ELF

The inspected [ELF](target/thumbv8m.main-none-eabi/release/stm32u5-fast-aes-gcm-benchmark),
[linker map](benchmark.map), and [build metadata](target/benchmark-build.json)
are local build artifacts for human review.

- Build ID `7ae9166e56398f82c93713c7d67856e5abae9a07234c20886d4415d7957b1e94`
- ELF SHA-256 `21316afdc5af9303e56fc05b39ad6178d867fb0e938b0d2c9791e217708bf1d4`
- Rust 1.98.1 on `thumbv8m.main-none-eabi`, release with fat LTO

`readelf -W -l -S`, `nm -S`, and the linker map agree on the ranges
below. The ends are exclusive.

| Region | Start | End | ELF load file bytes |
| --- | --- | --- | --- |
| Flash vector table | `0x08000000` | `0x08000258` | `0x258` |
| Flash code | `0x08000258` | `0x0800637c` | `0x6124` |
| Flash read-only data | `0x0800637c` | `0x080064cc` | `0x150` |
| SRAM1 `.bss` | `0x20000000` | `0x2000ea7c` | 0 |
| Ordinary RAM available to stack | `0x2000ea7c` | `0x200bffc0` | — |
| SRAM1 `.noinit.counter` | `0x200bffc0` | `0x200c0000` | 0 |

The retained section is `SHT_NOBITS`, writable and allocatable (`WA`),
with alignment eight. It has its own `RW PT_LOAD` segment with
`p_filesz=0` and `p_memsz=0x40`. The map places
`__execution_journal` and `__execution_journal_end` at its boundaries.
The reserved address range is separate from ordinary RAM in
`memory.x`. An ELF loader may zero a memory-only load segment even
though the file supplies no bytes. Warm-reset testing uses the
already-running Flash image and read-only SWD capture.

`arm-none-eabi-objdump` showed vector MSP `0x200bffc0` and Thumb
entry `0x08000259`. In `Reset`, the first startup loop zeros from
`__sbss=0x20000000` to `__ebss=0x2000ea7c`. The second loop copies
from `__sidata=0x080064cc` into the empty interval
`__sdata=__edata=0x20000000`. The runtime then branches to `main`.
The empty runtime `.uninit` and heap anchor are at `0x2000ea7c`.
The linked feature list includes neither whole-RAM zeroing nor stack
painting. Stack high-water use was not measured.

`FAST_AES_RESULTS` is at `0x2000c00c`, size `0x2a6c` (10,860
bytes), ending at `0x2000ea78`. It remains in ordinary `.bss`.
Capture only this span when using this ELF. The linker reserves
separate space for the journal, .bss buffers, results, and stack.

The Flash load span is 25,804 bytes and intersects four 8 KiB pages.
Segment starts include addresses that are not valid 16-byte Flash
programming boundaries. Any later programming package requires
separate review against the [board flash procedure](../FIRMWARE.md).

The standalone build passed host timing and journal tests, Python
decoder tests for both ABIs, release Clippy, release link, formatting,
and the 80-column check. A decoder CLI check tied three synthetic
ABI v2 captures to the real ELF and manifest, emitted 203 rows
each, and preserved corrupted raw evidence without emitting a CSV.
The Rust journal tests simulate committed writes, corrupted fields,
and reset at each write prefix. Actual reset retention and writes
interrupted on the MCU remain unverified.

See [marginal configuration static verification](../aes-gcm-marginal/static-verification.md)
for the optional image's linker footprint and evidence layout checks.
