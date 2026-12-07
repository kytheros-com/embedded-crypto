# Marginal AES-256-GCM static verification

The linked footprints below are from locked release builds for
`thumbv8m.main-none-eabi` using Rust 1.98.1. Flash bytes sum the
file-backed Flash load segments. Static SRAM includes `.bss` and the
separately retained hardware journal where applicable. Stack use is
outside these figures. Each image has three 16,384-byte working buffers
and zero initialized-data bytes.

| Image | Flash bytes | `.bss` bytes | Retained bytes | Result symbol, address and bytes |
| --- | ---: | ---: | ---: | --- |
| Software default | 34,608 | 83,920 | 0 | `BENCH_RESULTS`, `0x20000000`, 34,756 |
| Software marginal | 25,896 | 64,236 | 0 | `BENCH_RESULTS`, `0x20000000`, 15,072 |
| Fast AES default | 25,748 | 60,028 | 64 | `FAST_AES_RESULTS`, `0x2000c00c`, 10,860 |
| Fast AES marginal | 24,496 | 59,196 | 64 | `FAST_AES_RESULTS`, `0x2000c00c`, 10,028 |

The software ABI keeps its 344-byte header and 516-byte diagnostic
trailer. The 187 × 76-byte records move the trailer to byte offset
14,556. Compile-time assertions check the evidence layout. The fast AES
ABI keeps its 304-byte header and 52-byte records. The linker places the
64-byte hardware execution journal at `0x200bffc0` outside normal RAM,
separate from the result capture. The memory regions remain the existing
4 MiB Flash and 768 KiB SRAM1, with the hardware image reserving its last
64 bytes. Use the result symbol from the exact ELF selected for capture.

The release disassembly retains an indirect callback between the
barrier-bracketed DWT reads in each timing harness. The hardware image
retains the payload transfer routine with input writes, completion
polling, output reads, acknowledgement and status access. The shared
source retains status publication and the original 2²⁴-cycle limit.
The default hardware retained-journal tests exercise sequencing and
interrupted commits. Synthetic decoder tests exercise matrix ordering,
bad evidence, modular timing diagnostics, raw ordering and host arithmetic.
Timing limits, preflight execution, correctness on the board and hardware
clock behavior remain to be observed in an authorized run.

Repeat from the board directory after building the two marginal images:

```sh
for suite in aes-gcm-benchmark fast-aes-gcm-benchmark; do
  artifacts="$suite/target/marginal"
  elf="$artifacts/thumbv8m.main-none-eabi/release/stm32u5-$suite"
  arm-none-eabi-readelf -W -l -S "$elf"
  arm-none-eabi-nm -CS --defined-only "$elf"
  arm-none-eabi-size -A "$elf"
  arm-none-eabi-objdump -dC "$elf" > "$artifacts/disassembly.txt"
done
(cd aes-gcm-marginal && python3 -B -m unittest)
```

## ICACHE extension

These checks used the pinned Rust 1.98.1 release profile and GNU Arm
binutils. The default and disabled images were rebuilt alongside the
enabled images. For the layout comparison, the reviewed
`495c85549873d9a9e2b9a917beac07e16fd39d5d` marginal images were also
built from a separate clean source export.

| Current image | Flash extent | Padded binary | Static SRAM including journal | Evidence symbol address and bytes | Flash pages |
| --- | ---: | ---: | ---: | --- | --- |
| Software default | 34,608 | 34,608 | 83,920 | `BENCH_RESULTS` `0x20000000`, 34,756 | 0–4 |
| Software marginal, disabled | 25,896 | 25,904 | 64,236 | `BENCH_RESULTS` `0x20000000`, 15,072 | 0–3 |
| Software marginal, two-way | 25,740 | 25,744 | 64,300 | `BENCH_RESULTS` `0x20000000`, 15,136 | 0–3 |
| Fast AES default | 25,788 | 25,792 | 60,092 | `FAST_AES_RESULTS` `0x2000c00c`, 10,860 | 0–3 |
| Fast AES marginal, disabled | 24,520 | 24,528 | 59,260 | `FAST_AES_RESULTS` `0x2000c00c`, 10,028 | 0–2 |
| Fast AES marginal, two-way | 25,340 | 25,344 | 59,324 | `FAST_AES_RESULTS` `0x2000c00c`, 10,092 | 0–3 |

Every inspected image had three nonempty file-backed Flash sections
and no initialized SRAM data. The reset vector was `0x08000259`.
Initial MSP was `0x200c0000` for software and `0x200bffc0` for fast
AES. The fast AES 64-byte journal remained in its own zero-file-size
load segment. The new software header is 408 bytes and moves the
diagnostic trailer to byte 14,620. The new fast AES header is 368 bytes.
Both keep their 187-record capacities and original record strides.

The disassembly comparison accounts for address relocation. In both
pairs, the DWT timing entry retained the same instructions around the
indirect callback, including DSB/ISB, the two reads, and guard handling.
The inspected software payload and complete-operation callback bodies,
quarantine helper, and AES paired-block routine had the same
instruction sequences apart from address relocations. Their addresses
and alignment changed. For example, the timer moved from
`0x08003d32` to `0x08002064` and paired AES moved from
`0x080041b6` to `0x08003cfe`.

Fast AES load, init, payload and finish retained the same inspected
transfer sequences, with the payload routine moving from `0x08003210`
to `0x08003548` and the timer from `0x080033d0` to `0x08003708`.
In the two complete-operation callbacks, the immediate selecting the
Flash-resident key changed with relocation. Inspection confirmed the
per-block writes, polling, reads, acknowledgement and error checks.
The different placement and linker/LTO decisions can influence cache
sets and fetch behavior. The static comparison establishes timing
boundaries for the inspected paths, with physical timings still pending.

Executed verification included workspace format, check, strict Clippy,
114 all-target tests, 17 doctests, strict Rustdoc link checking,
`thumbv6m-none-eabi` checking, and the Rust source line-length check.
Both standalone crates passed formatting and strict target Clippy for
all three feature selections, and all six release images built.
Three timing tests, one matrix test and eight fast AES host library
tests passed. Across the AES, SHA and campaign suites, 74 Python unit
tests passed. Synthetic CLI checks produced 187 raw and 402 derived
rows per capture, compared enabled evidence against both current and
reviewed disabled builds, and rejected a reused capture UUID and a
tampered padded binary. All six linked artifact reports passed
`firmware.py --check`. The board, SWD, programming, physical timing,
and physical monitor evidence were outside this verification.
