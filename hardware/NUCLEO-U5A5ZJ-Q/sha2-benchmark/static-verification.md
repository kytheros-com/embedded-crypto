# Static verification of the SHA-2 benchmark ELF

The inspected [ELF](target/thumbv8m.main-none-eabi/release/stm32u5-sha2-benchmark),
[linker map](benchmark.map), and [build manifest](target/benchmark-build.json)
are local review artifacts.

- Build ID `ad8c997188c2dc3ee73c758b6b38cb1544a160cbfad359015793e78797a63cff`
- ELF SHA-256 `85573bec8e4643220f4a084451a05856b607139ae57543a69a53acf3de441f48`
- Rust 1.98.1 on `thumbv8m.main-none-eabi`, release with fat LTO

`readelf -W -l -S -A` identified an Armv8-M Mainline Thumb executable.
`nm -S` and the linker map agreed on the following layout. End addresses
are exclusive.

| Region | Start | End | ELF load file bytes |
| --- | --- | --- | --- |
| Flash vector table | `0x08000000` | `0x08000258` | `0x258` |
| Flash code | `0x08000258` | `0x08004af0` | `0x4894` |
| Flash read-only data | `0x08004af0` | `0x08005ba0` | `0x10b0` |
| SRAM1 ordinary `.bss` | `0x20000000` | `0x200063c0` | 0 |
| Ordinary SRAM1 available to stack | `0x200063c0` | `0x200bffc0` | — |
| SRAM1 `.noinit.counter` | `0x200bffc0` | `0x200c0000` | 0 |

The retained section is writable and allocatable `SHT_NOBITS`,
aligned to eight bytes. It has a separate writable load segment with
zero file bytes and 64 memory bytes. The heap anchor is
`0x200063c0` and the firmware uses no heap. Stack high-water use is
unmeasured. The vector table loads MSP from `0x200bffc0` and the
Thumb reset entry from `0x08000259`.

Disassembly of `Reset` and its literal pool confirms that startup
zeros only `[0x20000000, 0x200063c0)`. The initialized-data copy
targets the empty interval at `0x20000000`. The journal is outside
both intervals and above the descending stack. An ELF loader can
handle memory-only segments differently from a physical warm reset.

For this ELF, capture **9,144 bytes (0x23b8) at `0x20004004`**.
The ordinary `.bss` symbol `SHA2_RESULTS` ends at `0x200063bc`.
The Flash footprint is 23,456 bytes and intersects three 8 KiB pages
starting at `0x08000000`. Several load segment boundaries are
unsuitable as independent 16-byte Flash programming starts. See
the [board firmware procedure](../FIRMWARE.md) for deployment review.

Workspace formatting, the 80-column check, all-targets check,
Clippy, workspace tests, doctests, strict rustdoc, and the
`thumbv6m-none-eabi` check passed. The standalone image passed
formatting, release Clippy, release link, eight shared host
timing and journal tests, three Python decoder tests, and vector
table regeneration. An end-to-end decoder run used synthetic
evidence bound to this ELF and manifest. Board correctness, warm
retention, LED behavior, sample durations and throughput remain
unmeasured by this work.
