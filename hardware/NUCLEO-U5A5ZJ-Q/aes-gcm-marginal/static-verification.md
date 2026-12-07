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
