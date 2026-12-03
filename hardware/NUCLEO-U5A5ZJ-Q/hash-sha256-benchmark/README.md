# STM32U5A5 HASH SHA-256 benchmark

This standalone NUCLEO-U5A5ZJ-Q experiment uses the HASH peripheral
for unkeyed SHA-256 with CPU-driven word transfers. The peripheral's
supported digest algorithms exclude SHA-512. The existing SHA-2 and
AES-GCM implementations are used as reference infrastructure and
fixtures. The image runs outside the reference module boundary described
in the repository architecture §§4–5 and module interfaces §1.
No DMA, cache, interrupt, protection or option-byte features are enabled
by the HASH driver.

## Hardware basis

The authoritative references below were inspected in
`~/Hardware_Manuals`. See the [board catalog](../references.md).

| Reference | Register behavior used here |
| --- | --- |
| RM0456 Rev. 7 §§11.8.22 and 11.8.30 | `RCC_AHB2ENR1.HASHEN` and `RCC_AHB2RSTR1.HASHRST` are bit 17. Enable with a readback and barrier, pulse reset with readback and separation, then verify the gate and reset state before accessing HASH. Cleanup pulses the peripheral reset again and gates its clock. |
| RM0456 §§51.4.5 and 51.6.1 | `HASH_CR.ALGO=11` selects SHA2-256. Set `MODE=0`, `DATATYPE=10`, and `INIT=1` to initialize the core for each message. `INIT` clears the digest and old completion. `DMAE`, `MDMAT`, and `HASH_IMR` enables remain clear. |
| DS13543 Rev. 3 §3.44 and RM0456 §§51.4.4, 51.6.1–2, Figure 502 | The HASH AHB interface requires 32-bit accesses. Write the first four bytes as a little-endian numeric word into `HASH_DIN`, then subsequent words in message order. Byte swapping in hardware puts the bytes in hash-message order, MSb-first within each byte. |
| RM0456 §§51.4.4–5, 51.4.8 and 51.6.6 | The input path has a 16-word FIFO plus a staging word. In CPU mode the first word of the next block triggers intermediate processing. `NBWE=17` initially, and subsequent handshakes allow batches of 16 words. The driver waits for `BUSY=0` and `DINIS=1` after each look-ahead write before using the next batch of slots. It does not poll `DINIS` before each word because writing DIN clears it. |
| RM0456 §§51.4.6 and 51.6.3 | The final partial word is written once with zeroes in unused byte positions. `HASH_STR.NBLW` is 8, 16 or 24 for one, two or three valid bytes. Zero means all bits of a written final word are valid. For empty input, zero DIN writes followed by DCAL computes the empty digest. Write `NBLW` with `DCAL=0`, then set `DCAL` in a separate write. HASH appends the FIPS 180-4 §5.1.1 padding and length. |
| RM0456 §§51.6.4 and 51.6.6, Table 485 | Poll `HASH_SR.DCIS=1` and `BUSY=0` before reading `HASH_HR0..7`. Serialize the words most significant first, with big-endian bytes within each word. |
| RM0456 §51.4.10 | HASH has no dedicated error flags. Bounded polling preserves the latest status and control words on expiry. An AHB fault or a bus stall that prevents software execution can leave incomplete evidence. |
| RM0456 §2.2.2 Table 4 and §7.9.13 | HASH is securable by GTZC when TrustZone is active. This image checks the board's existing `TZEN=0` and uses the ordinary mapping. No GTZC or protection settings are changed. |
| ES0553 Rev. 6 Table 2 and §2 | The clock gate requires device 0x481 and silicon revision X (0x3001). The errata does not list a HASH-specific revision X workaround. |

ST's U5 HAL `HASH_Start`, `HASH_WriteData` and `HASH_GetDigest`
corroborate INIT, byte-swapped tail loading, starting an empty message
without data writes, and waiting for DCIS before reading the digest.
The U5 LL bus driver confirms HASH's AHB2 group 1 mapping and the RCC
gate/readback/reset sequence. [STM32U5 HAL HASH source](https://github.com/STMicroelectronics/stm32u5xx-hal-driver/blob/main/Src/stm32u5xx_hal_hash.c)
· [STM32U5 LL bus source](https://github.com/STMicroelectronics/stm32u5xx-hal-driver/blob/main/Inc/stm32u5xx_ll_bus.h)

DS13543 §3.44 publishes 66 clocks per SHA-256 block. RM0456 §51.4.11
Table 486 separates 16 clocks of FIFO load and 50 clocks of intermediate
computation. Table 484 identifies `hash_hclk` as the AHB bus clock.
The unchanged [152 MHz clock setup](../aes-gcm-benchmark/experimental-152mhz.md)
verifies PLL1R SYSCLK and a unity HCLK prescaler, so HCLK and the CPU
are both nominally 152 MHz in this run. The documented 66-HCLK
intermediate budget corresponds to about 147.4 decimal MB/s at that
nominal clock for uninterrupted 64-byte blocks under ST's table
conditions. It excludes the benchmark's CPU software costs and final
block processing. The measured CPU service and full-operation rates
use different timing boundaries.

## Correctness and measurements

The firmware uses the archived CAVP SHA-256 vectors and independently
generated matrix digests directly from the [software SHA-2 benchmark](../sha2-benchmark/README.md).
The input buffer uses the same byte sequence `(73*i + 19) mod 256`.
Preflight runs four published cases, followed by every matrix length
with contiguous and 7-, 64-, and 128-byte feeds. That includes empty,
one-byte, padding boundaries, non-word-aligned and multi-block cases,
1,500 bytes, and 16,384 bytes. A mismatch or bounded-polling failure
stops the run. The checks are development evidence and establish no
algorithm or module validation.

All 19 lengths get B, C and three F records. A runs once as a
nine-sample case. D covers the seven nonempty exact multiples of
64 bytes in the matrix. E covers 0, 1, 55, 56, 63, 64, 65, 111, 112,
127, 128, 129, and 1,500 bytes. Each of the 116 records has nine
raw samples in execution order.

| ID | Category and exact callback boundary |
| --- | --- |
| 0 | A. Start with the HASH clock gated. Time clock enable, readback, reset pulse, initialization, and the initial FIFO readiness check. End when the initialized session is returned. Complete an empty hash and reset the peripheral outside timing. |
| 1 | B. Start with the clock gated. Perform A, feed one contiguous message, flush the final partial word if needed, set NBLW and DCAL, wait for digest, extract the eight words, reset and gate HASH. End with the returned digest. This matches the software one-shot application boundary. |
| 2 | C. Leave the clock enabled across nine samples. Time new-message INIT, readiness, contiguous feed, pending word submission, finalization and digest extraction. Prior digest state is discarded for each message. Reset and gate the peripheral at the end of the series outside timing. |
| 3 | D. Initialize outside timing. Time packing, FIFO MMIO writes and intermediate readiness/completion waits for the entire aligned input. Accepted input includes the last full block, which remains for DCAL. For N supplied blocks, N−1 have been processed before the window closes. Complete and check the digest outside timing. This is CPU-driven peripheral service, including any internal execution stalls. |
| 4 | E. Initialize, feed all words including the last partial word, and wait for triggered intermediate work outside timing. Start with the NBLW write, then time DCAL, polling, and digest extraction. This includes the pending last block and hardware padding. Cleanup follows outside timing. |
| 5 | F. Same full boundary as B. Feed consecutive 7-, 64-, or 128-byte slices and allow a shorter last slice. The driver keeps up to three bytes between calls. Padding is generated only at finalization. This matches the software incremental application boundary. |

The reused DWT callback includes dispatch, return and timestamp
barriers. Input opacity and output verification are outside the window.
No GPIO or SRAM result writes occur inside the windows. Bounded poll
loops allow 4,096 register reads per wait. Modular DWT subtraction and
the SysTick guard accept values from 1 to 16,777,215 cycles. Zero or
rejected windows terminate the matrix. No substitute timing is
reported. Actual timing margins need board measurements.

## Performance report and capture

The decoder emits minimum, median and maximum CPU cycles and all nine
samples. Complete and feed rows with nonzero input have cycles per
input byte and nominal decimal MB/s, calculated as
`bytes × 152,000,000 / median_cycles / 1,000,000`. Feed rows also
report intermediate blocks processed and cycles per supplied block.
Those rows can be placed alongside Table 486 for context, with the
last block and software overhead accounted for. They do not measure
isolated engine latency. Initialization and finalization are reported
in cycles. Incremental overhead is the F median minus the B median
for the same byte count.

The optional software CSV is expected to be the preserved output
of the nominal-152 MHz software decoder. The comparison checks its
sample ranges and medians, complete SHA-256 descriptor set, and
consistent capture and build identity. Compare B to SHA-256 one-shot
and F to SHA-256 incremental at the same message and chunk lengths.
Other rows have no speedup field. The acceleration factor is the
software median divided by the matched hardware median. The
reported 16 KiB software value of 7,172,958 cycles remains
unconfirmed in this checkout. The decoder identifies that reference
and, with a software CSV supplied, reports whether its median agrees.
Retain the original software raw capture and provenance for independent
confirmation. No hardware speedup is asserted before capture.

Build with `python3 build.py` in this directory. The pinned Rust
1.98.1 Cortex-M33 build uses optimization level 3, fat LTO, one codegen
unit, abort-on-panic and line debug information. It reuses the shared
clock and timing checks, flash four-wait-state profile, uncached
configuration, LED signaling, and SRAM1 journal. The journal location
and format are shared with the existing benchmarks. The sequence
can continue across images if SRAM survives and the reset qualifies.
See [journal behavior](../fast-aes-gcm-benchmark/retained-counter.md).

The [static verification report](static-verification.md) records the ELF,
build ID and exact `HASH_SHA256_RESULTS` capture span. For any later
authorized deployment follow the [board firmware procedure](../FIRMWARE.md).
Use a reviewed contiguous Flash image with SRAM segments excluded.
After a terminal LED indication, hot-plug SWD without resetting and
read only the result symbol. Keep raw bytes, capture UUID, build
manifest, ELF, reset notes, and the SWD transcript. Each CSV is
created exclusively. Decoder failures leave the capture unchanged.

```sh
python3 decode.py raw.bin target/benchmark-build.json \
  target/thumbv8m.main-none-eabi/release/stm32u5-hash-sha256-benchmark \
  results.csv --capture-id <capture-uuid> --software-csv software.csv
```

Omit `--software-csv` for a hardware-only report.

## Evidence ABI v1

The capture consists of 80 header words and 116 records of 13 words,
all 32-bit little-endian, for 6,352 bytes.

| Words | Fields |
| --- | --- |
| 0–7 | ASCII `HSB1`, version 1, header bytes, record bytes, `DONE`, allocated records, status, correctness bitmap |
| 8–12 | Execution-counter scheme, state, raw reset CSR, DEMCR, DWT_CTRL |
| 13–18 | Diagnostic stage and two details, PRIMASK, FLASH_OPTR, failure location |
| 19–37, 38–56 | Before and after clock snapshots in the software ABI field order |
| 57–72 | Build ID as ASCII |
| 73–75 | Execution sequence low and high words, execution-header CRC |
| 76–79 | RCC AHB2 enable/reset registers, first before and then after the run |

Records hold algorithm ID 256, operation category, input bytes,
update bytes and nine raw cycle samples. Correctness bits 0–3 cover
the CAVP fixtures. Bits 4–22 cover the matrix lengths in order.
Statuses 0–8 and 0x101–0x10d follow the software SHA-2 benchmark
with status 2 for preflight and 3 for matrix failure. In those
statuses, diagnostic stage 1 holds digest completion SR and the
first mismatched word's XOR. Stage 2 means DWT/SysTick rejection.
Stages 0x10–0x13 identify initial readiness, FIFO readiness,
intermediate idle, or digest completion timeout, with HASH_SR and
HASH_CR. Stage 0x14 reports failed HASH clock/reset readback with
the two RCC words. Failure location gives the one-based preflight
case or the absolute sample word index in the matrix. The execution
journal uses the existing failure definitions on status 8.
