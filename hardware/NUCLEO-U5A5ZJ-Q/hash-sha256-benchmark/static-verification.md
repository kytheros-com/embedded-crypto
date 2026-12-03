# Static verification of the HASH SHA-256 benchmark ELF

The inspected [ELF](target/thumbv8m.main-none-eabi/release/stm32u5-hash-sha256-benchmark),
[linker map](benchmark.map), and [build manifest](target/benchmark-build.json)
are local review artifacts.

- Build ID `bf1608980cfca1bea9b9640d8c6275baebe0e9b4024b753068c0bde506ca5bb2`
- ELF SHA-256 `1a206c4ebcaa582d1f46bd0f3bb2f725f8b5f1f329e0cb5679e63d5cacd3e6a8`
- Rust 1.98.1, `thumbv8m.main-none-eabi`, release with fat LTO

`readelf -W -l -S -A`, `nm -S`, and the map place the Armv8-M
Mainline Thumb image in the following ranges. End addresses are
exclusive.

| Region | Start | End | File bytes |
| --- | --- | --- | --- |
| Flash vector table | `0x08000000` | `0x08000258` | `0x258` |
| Flash code | `0x08000258` | `0x08004a4c` | `0x47f4` |
| Flash read-only data | `0x08004a4c` | `0x08004f60` | `0x514` |
| SRAM1 `.bss` | `0x20000000` | `0x200058d8` | 0 |
| Ordinary SRAM1 available to stack | `0x200058d8` | `0x200bffc0` | — |
| SRAM1 retained journal | `0x200bffc0` | `0x200c0000` | 0 |

The vector table contains initial MSP `0x200bffc0` and Thumb reset
entry `0x08000259`. Startup disassembly shows the zero loop bounded
by `0x20000000` and `0x200058d8`, followed by the copy into an
empty `.data` interval at `0x20000000`. The journal is writable,
allocatable `SHT_NOBITS`, aligned to eight bytes. Its own load
segment has zero file bytes and 64 memory bytes. It lies outside
runtime initialization and above the descending stack. Dynamic
allocation is absent and stack high-water use is unmeasured.

For this ELF, capture **6,352 bytes (0x18d0) at `0x20004004`**.
The `HASH_SHA256_RESULTS` symbol ends at `0x200058d4`.
The Flash footprint is 20,320 bytes and intersects three 8 KiB erase
pages starting at `0x08000000`. The load segments include starts
that are unsuitable as separate 16-byte Flash programming boundaries.
Apply the [board firmware procedure](../FIRMWARE.md) during human
deployment review.

Workspace formatting, 80-column limits, all-targets checks, Clippy,
unit and integration tests, doctests, strict rustdoc and the
`thumbv6m-none-eabi` check passed. The standalone checks passed
formatting, release Clippy, release compilation and link, ten
Rust host tests (including two packing tests), and four Python
decoder tests. A CLI check used synthetic evidence and software
CSV data with the actual ELF and manifest. It verified matching
comparison rows, exclusive CSV creation and raw capture preservation
on rejection.

The host tests cover carry across update boundaries and the valid
bit count for each partial word. Hardware padding, FIFO handshakes,
empty-message behavior, digest extraction, clock reuse, timing
margins, and cycle comparisons remain to be confirmed on the MCU.
