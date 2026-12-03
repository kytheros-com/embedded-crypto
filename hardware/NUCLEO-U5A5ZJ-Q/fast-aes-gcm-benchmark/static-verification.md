# Static verification of the fast AES benchmark ELF

The inspected [ELF](target/thumbv8m.main-none-eabi/release/stm32u5-fast-aes-gcm-benchmark),
[linker map](benchmark.map), and [build metadata](target/benchmark-build.json)
are local build artifacts. This inspection is for human review before a
separate deployment decision.

- Build ID `5ffad8328fdd507ff62b585daa1a02aff639390b6a4e068c83b73d4fab7324ca`
- ELF SHA-256 `6487d5a63e4710160cd960b11e4b770ae10f49de11b57c7ae657a0f8829ca62a`
- Rust 1.98.1, `thumbv8m.main-none-eabi`, release profile with fat LTO

`readelf -W -l -A` identified a little-endian ARM executable for
Armv8-M Mainline, with Thumb entry `0x08000259`. The load ranges below
use exclusive end addresses.

| Region | Start | End |
| --- | --- | --- |
| Flash vector table | `0x08000000` | `0x08000258` |
| Flash code | `0x08000258` | `0x08005fc8` |
| Flash read-only data | `0x08005fc8` | `0x08006118` |
| SRAM1 zero-initialized data | `0x20000000` | `0x2000ea70` |
| Linker stack region | `0x2000ea70` | `0x200c0000` |

There is no initialized SRAM load data. `nm -S --defined-only`
placed `FAST_AES_RESULTS` at `0x2000c00c`, size `0x2a60` (10,848
bytes), in the zero-initialized region. The span ends at
`0x2000ea6c`. Capture addresses are specific to this ELF. The stack
range describes linker allocation. Stack high-water use was not measured.

The Flash load span is 24,856 bytes and intersects four 8 KiB pages.
The ELF has segment starts that are not 16-byte programming
boundaries. Any later programming package needs separate review
against the [board flash procedure](../FIRMWARE.md).

Host formatting, workspace check, Clippy with denied warnings,
workspace tests, doctests, strict rustdoc, and the CI
`thumbv6m-none-eabi` check passed. The standalone benchmark passed
formatting, the 80-column source check, release Clippy, release link,
three shared timing tests, and three Python decoder tests. An
end-to-end decoder check used synthetic SRAM data tied to the actual
ELF and manifest. It confirmed 203 CSV records, exclusive CSV
creation, and preservation of a rejected raw capture.

Board-dependent verification remains open. It includes fast AES
known-answer execution on revision X, the GCM empty and partial-block
paths, VDDIO2 readiness and LED timing, board reset evidence, and
repeatable cycle measurements.
