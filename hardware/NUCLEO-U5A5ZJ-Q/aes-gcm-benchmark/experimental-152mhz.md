# STM32U5A5ZJ software AES-256-GCM at nominal 152 MHz

This standalone image starts from board reset on the recorded silicon X,
Cortex-M33 r0p4 and existing board configuration. The 4 MHz baseline is
on benchmark/stm32u5-aes-gcm at c0a2d10. The experiment follows the
repository architecture and project scope for standalone hardware work.

## References

- Local **RM0456 Rev. 7** §§10.5.1–10.5.4 cover the main LDO, VOS and
  EPOD. §§10.10.3–10.10.4 and 10.10.16 describe the power registers. §§11.4.2,
  11.4.6 (including Figure 42), 11.4.9–11.4.10 and §11.8 describe HSI16, PLL1, SYSCLK,
  prescalers and the PWR and RAMCFG clock gates (§§11.8.29, 11.8.32).
- RM0456 §7.3.3 Table 54 and §7.9.1 require **four Flash wait states**
  above 128 MHz through 160 MHz in Range 1 with LPM clear. AN5652 Rev. 3 §2.3 Figure 4 gives
  three for its power-optimization example. Use the reference-manual
  table. RM0456 §6.3.4 Table 47 and §6.6.1 permit SRAM1 at zero wait
  states in Range 1. RM0456 §10.5.4 requires **5 µs** at the
  intermediate rate. AN5766's power section gives 3 µs.
- Local **DS13543 Rev. 3** §5.3.1 Table 33 gives the Range 1 CPU and bus ceilings.
  §§5.3.9–5.3.10 Tables 74 and 79 cover
  HSI16 tolerance and PLL limits. Local **ES0553 Rev. 6** Table 2
  identifies silicon X. §2.2.13 covers Stop/Standby/Shutdown entry
  with Flash prefetch and four or more wait states. This image
  stays in Run mode and uses no low-power entry. §2.2.14 covers MSI
  autocalibration unlock. That mode is disabled.
- [AN5373 clocks](https://www.st.com/content/st_com/en/technical-documents/an5373-getting-started-with-stm32u5-mcu-hardware-development-stmicroelectronics_asset/chunk-005-topic-an5373-an5611-clocks.html)
  describes the internal clock choices. ST's
  [same-board GPIO example](https://github.com/STMicroelectronics/STM32CubeU5/blob/main/Projects/NUCLEO-U5A5ZJ-Q/Examples/GPIO/GPIO_IOToggle/Src/main.c)
  uses a nominal 160 MHz internal-RC PLL and four wait states, with
  MSI as its source.

## Clock calculation and deployment review

HSI16 uses factory calibration and default user trim. RM0456 §11.4.6
gives VCO = HSI16 / M × N in integer mode and PLL1R = VCO / R.
This image uses M=3, N=57, R=2, and FRACN=0 with FRACEN clear.
The independent EPOD divider is two. P and Q are disabled. APB
dividers and peripheral muxes retain their reset configuration.

| Quantity | Nominal | HSI16 endpoints at the configured ratio | Required range or ceiling |
| --- | --- | --- | --- |
| HSI16 | 16 MHz | 15.65–16.25 MHz | DS13543 Table 74 characterization |
| PLL reference | 5.333333 MHz | 5.216667–5.416667 MHz | DS13543 Table 79: 4–16 MHz; selected band 4–8 MHz |
| EPOD input | 8 MHz | 7.825–8.125 MHz | RM0456 §10.5.4: 4–16 MHz |
| VCO | 304 MHz | 297.35–308.75 MHz | Range 1: 128–544 MHz |
| PLL1R and final SYSCLK, HCLK and CPU | 152 MHz | 148.675–154.375 MHz | Range 1, Flash at 4 WS and SRAM1 at 0 WS: 160 MHz |
| Intermediate HCLK and final step | 76 MHz | 74.3375–77.1875 MHz | RM0456 §10.5.4: 80 MHz maximum step |

The table propagates the characterized HSI16 endpoints (−40 to
130 °C junction, subject to the part's own operating limits).
DS13543 Table 74 lists HSI16 output duty cycle of 45–55%. Table 79
lists PLL input duty cycle of 10–90%.

**Calculated PLL-ready margin.** RM0456 §11.4.6 and DS13543 Table 79
note 4 describe a ±2% frequency window at PLL1RDY assertion. Applying
that window at both oscillator endpoints gives **145.7015–157.4625 MHz**
at PLL1R and **291.403–314.925 MHz** at the VCO. The upper bound
leaves **2.5375 MHz** below the CPU and memory-clock ceiling.
The maximum intermediate HCLK and the maximum final step are
**78.73125 MHz**, leaving **1.26875 MHz** below the step limit.
The step from divided MSIS is smaller because it begins above zero.
The full bounded final range remains above the 128 MHz limit for
three Flash wait states. Range 1, EPOD, four Flash wait states
with LPM disabled, and zero SRAM1 wait states are retained.

The image waits on divided MSIS after PLL1RDY, then checks readiness
again before selecting PLL1R with HPRE=/2. The following
1,024-cycle dwell is at least 6.4 µs even using 160 MHz as a
conservative timing basis, exceeding the required 5 µs.
DS13543 Table 79 gives 50 µs maximum to integer PLL ready.
The PLL-ready arithmetic is a bound calculated from the cited
criterion and characterized oscillator range. The manuals do not
provide an instantaneous peak transient or jitter bound for this
sequence. Host checks cannot verify those effects or measure
frequency on this board.

## Reset sequence and expected register values

Every ready poll is bounded to 100,000 iterations. A failed stage
terminates without running the benchmark. Masks omit unrelated bits.

| Step | Action and readback |
| --- | --- |
| 1 | Verify die, reset-default MSIS, prescalers, HSI trim and PLL1 disabled. Enable RCC_AHB3ENR.PWREN and RCC_AHB1ENR.RAMCFGEN, read back and issue DSB. Verify PWR_CR3.REGSEL=0 and SVMSR.REGS=0 for reset main LDO. |
| 2 | Enable HSI16 and confirm RCC_CR & 0x500 = 0x500, then allow 64 core cycles for HSI16 stabilization. While PLL1 and EPOD are off, select HSI16 and set PLL1CFGR=0x00041202, including the booster divider, with FRACEN clear. |
| 3 | Request VOS=3. Wait for VOSRDY and active Range 1 with ACTVOSRDY. Enable EPOD and wait for BOOSTRDY. VOSR & 0x7c000 = 0x7c000, SVMSR & 0x38002 = 0x38000. |
| 4 | Check LPM=0. Set and read back FLASH_ACR.LATENCY=4. Verify zero SRAM1 WSC in RAMCFG_M1CR with read access only. DSB/ISB before the transition. |
| 5 | Set HPRE=/2 and read back 8. Write and verify PLL1DIVR=0x01000038. FRACEN stays clear and PLL1FRACR retains its reset value. Wait for RCC_CR & 0x03000500 = 0x03000500. Hold on divided MSIS for 1,024 cycles, then recheck PLL readiness, power, memory and dividers. |
| 6 | Select PLL1R and wait for CFGR1 & 0xf = 0xf. Execute DSB/ISB and check the intermediate configuration. The bounded decrement-and-branch dwell executes at least 1,024 core cycles, over 6 µs even at 160 MHz. Recheck the intermediate state before HPRE=/1. |
| 7 | Read back final settings after DSB/ISB. CFGR2 & 0x77f = 0, FLASH_ACR & 0x80f = 4, RAMCFG_M1CR & 0x70000 = 0, ICSCR3 & 0x1f0000 = 0x100000, and PLL1FRACR & 0xfff8 = 0. Start DWT/SysTick and run preflight only after this succeeds. |

Clock writes cover the two RCC register-interface gates, HSI16 and PLL1
controls, SYSCLK/HPRE, VOS/EPOD and Flash ACR latency. The pinned
stm32-metapac dependency supplies safe register writes for PLL1DIVR
and Flash ACR. Source review found no clock-init writes to Flash
programming, option-byte, protection, watchdog, DMA, cache or accelerator
registers. Reset Flash prefetch and instruction cache are both disabled
(RM0456 §§7.9.1, 8.7.1). Both retain their settings. Flash read latency
and layout differ from the 4 MHz image, so raw cycles can differ even
with identical workloads and timing boundaries.

## SRAM evidence and failures

The original ABI v2 keeps GCB1 magic and the 76-byte record format. Its 344-byte
header uses unsigned little-endian words. The original 14 clock words
are followed by PWR_CR3, PWR_SVMSR, RAMCFG_M1CR, ICACHE_CR and
RCC_PLL1FRACR. PRIMASK, overhead, DEMCR, DWT_CTRL and the three IDs
follow. The final 76 header bytes hold the second 19-word snapshot.
The first snapshot is captured after initialization or on reported
failure. Gated PWR or RAMCFG values are represented by 0xffffffff.
Successful runs require recognized before and after configurations and
stable cache/prefetch state. Unrelated read-only status can change.

| Code | Clock setup stage |
| --- | --- |
| 0x101 | Device or reset state |
| 0x102 | Register clock |
| 0x103 | LDO |
| 0x104 | HSI16 |
| 0x105 | PLL configuration |
| 0x106 | Range 1 |
| 0x107 | EPOD |
| 0x108 | Memory latency |
| 0x109 | Intermediate divider |
| 0x10a | PLL lock |
| 0x10b | SYSCLK switch |
| 0x10c | Intermediate state |
| 0x10d | Final state |

A reported clock failure publishes DONE, the stage and register snapshot,
with zero records and no crypto preflight. A fault before publication
can leave an incomplete capture. The decoder verifies build provenance
before reporting a clock failure and rejects CSV output for failed runs.
Status bits 1, 2, 4 and 8 retain their baseline meanings. Version 1
captures remain decodable. ABI v3 preserves the v2 prefix and appends the diagnostic trailer. Decode superseded nominal 156 or 160 MHz v2 builds with their own
matching decoder revision. The 446 cases and nine samples per case are
preserved. The guard and decoder reject any of the 4,014 samples outside
1 through 2²⁴−1 cycles. Target measurements are needed to confirm that
all windows pass. Compare raw medians by case first, then separately
compare inferred elapsed time with --use-nominal-hz.

## Diagnostic run for the rejected sample

The original ABI v2 capture had status 0x04 and checks 0xff.
Record 443 (gcm_decrypt_expanded, 16,384 payload bytes, 20 AAD bytes,
7-byte updates) contained one zero at zero-based sample index 7.
The other eight samples were 15,900,372 cycles each. The gap to
2²⁴ cycles was 876,844 cycles, about 5.5% of that valid count.
This was timing headroom, and the valid counts showed no variation.
Retain the original capture separately with SHA-256
efe79b02cfb47bf42491bffb31b4f9507eb13fa1db0c292263a6515995931287.
It contains no per-sample diagnostic timestamps.

### What a zero means

The timer clears the SysTick current register and COUNTFLAG before
the opening timestamp. SysTick runs from the core clock, with reload
2²⁴−1 and its interrupt disabled. Each timestamp uses DSB and ISB
before the volatile DWT load. The assembly's compiler memory clobber
keeps memory operations ordered around the timed callback. PRIMASK
masks configurable interrupts. NMI, faults and debugger interference
remain possible. See PM0264 Rev. 8 §§4.4.1–4.4.3 and the DWT
references in the [benchmark README](README.md).

After the closing timestamp, the firmware reads SysTick CSR once
through has_wrapped, consuming COUNTFLAG. It also observes
DWT_CTRL.CYCCNTENA. The prior source short-circuited that second
read on timeout. The diagnostic source reads both in all cases.
It records failure data only on rejection. COUNTFLAG covers the
guard interval from the SysTick clear until the CSR read, which
brackets the narrower DWT measurement interval.

| Code | Rejection in precedence order |
| --- | --- |
| 1 | SysTick COUNTFLAG was set at the post-window read |
| 2 | DWT CYCCNTENA was clear at the post-window read |
| 3 | Closing DWT count was lower than opening count, so checked_sub failed |
| 4 | DWT timestamps were equal, giving zero progress |
| 5 | Non-reversed DWT delta was at least 2²⁴ cycles |

Valid samples retain the original checked subtraction and the
1 through 2²⁴−1 limit. A rejected sample remains zero and sets the
same flags. Code 3 with COUNTFLAG=0, CYCCNTENA=1 and a nonzero
modular delta near 15,900,372 would support rollover in the
reported case. The two endpoint reads cannot independently rule
out external counter writes or transient counter disablement.

### ABI v3

The original 344-byte header and 446 × 76-byte records retain their
offsets. The header version word is 3. A 516-byte trailer starts at
capture offset 34,240 (0x85c0). It has a total zero-sample count
followed by 16 entries of eight unsigned little-endian 32-bit words.
Each entry contains zero-based case and sample indices, reason code,
opening DWT count, closing DWT count, unsigned modular difference,
COUNTFLAG and CYCCNTENA. The first 16 failures are retained in
occurrence order, with later failures counted and unused slots zero.
The trailer is published with the existing DONE barrier.

The decoder validates provenance, 152 MHz clock snapshots, correctness,
matrix, statistics, flags and the correspondence between diagnostics and
raw zeros. Status 0x04 still fails decoding. The diagnostic message on
stderr contains the timer values and any omitted count. No CSV is
created for a failed capture. V1 and the 152 MHz v2 format still decode.

If the new capture identifies rollover, review a separate change to
use wrapping_sub after the existing guard checks, retaining the
nonzero and <2²⁴ filters. With uninterrupted core-clock SysTick,
a clear COUNTFLAG bounds the bracketed window below 2²⁴ core cycles,
well below one 2³²-cycle DWT period. That rules out multiple wraps
within the interval and makes the modular difference unambiguous
even if the counter crosses zero. This reasoning assumes continuous
DWT enablement and no debugger or other writes to the counters.

## Host build and independent ELF inspection

Build from a separate checkout if the baseline's ignored build files
are still in this directory. Run `python3 build.py` with the pinned
1.98.1 toolchain and thumbv8m.main-none-eabi target. Keep the ELF,
link map and target/benchmark-build.json together.

| Reviewed Linux release | Value |
| --- | --- |
| Build ID | ff6b4d76c5d4f76145ec9307bf84341cba4726d64ecb3469055d8baf9df02aea |
| ELF SHA-256 | 2f765beafb6962634469bf57741cf75ba930cc06c770d04bc0a4dfee25196b20 |
| Flash load starts | 0x08000000, 0x08000258, 0x0800847c |
| Entry and initial MSP | 0x08000259, 0x200c0000 |
| Flash image | 34,656 bytes through 0x0800875f |
| Padded image | 34,656 bytes through 0x0800875f. Bank 1 pages 0–4, each 8 KiB |
| Padded image SHA-256 | 07c32a86d2f323c607f1be2a66a6a141179e551c165b583d0b5450ed9dad0307 |
| BENCH_RESULTS | 0x20000000, 34,756 bytes (0x87c4) |
| Zeroed SRAM span | 0x20000000 up to 0x200147d0, exclusive |

GNU readelf, nm and objdump independently checked load segments,
entry, SRAM symbols and the linked divider/switch/dwell sequence.
Both dwells lower to 1,025-iteration decrement/branch loops. The
image has no file-backed SRAM data. GNU ARM objcopy and Python
produced and checked the contiguous image, which was already 16-byte
aligned. Objdump shows the same timing-window instruction sequence
(callback dispatch and closing barriers) as the previous ELF, with
register allocation differences. Diagnostic reads and stores follow
the closing DWT load. Code layout and untimed work can shift the
point in the run where CYCCNT crosses zero.

The twelve Python tests and three pure Rust tests cover the ABI,
strict decoder checks, rejection paths, guard precedence and bounded
logging. Formatting, 80-column scanning, embedded release Clippy and
release build passed. To rerun the host window tests, build
`rustc --test src/timing.rs -o /tmp/stm32-timing-tests` and execute
`/tmp/stm32-timing-tests`.
These host checks establish the compiled layout and control flow.
Silicon clocks, Flash timing, and all 4,014 real sample limits remain
to be verified. A Mac rebuild can have a different ELF digest.
Re-inspect its Flash segments and exact SRAM symbol before use.

Generate the binary on macOS with GNU Arm Embedded objcopy. For the
reviewed ELF, the three named sections cover every file-backed load
byte. Recheck that property if the ELF changes. Explicit section
selection avoids introducing a large gap to empty RAM sections.

```sh
elf=target/thumbv8m.main-none-eabi/release/stm32u5-aes-gcm-benchmark
shasum -a 256 "$elf"
arm-none-eabi-objcopy -O binary --gap-fill 0xff \
  -j .vector_table -j .text -j .rodata "$elf" aes-gcm-152.raw.bin
python3 - aes-gcm-152.raw.bin aes-gcm-152.bin <<'PY'
from pathlib import Path
import sys
data = Path(sys.argv[1]).read_bytes()
with Path(sys.argv[2]).open("xb") as out:
    out.write(data + b"\xff" * (-len(data) % 16))
PY
wc -c aes-gcm-152.bin
shasum -a 256 aes-gcm-152.bin
```

## Human-only programming and diagnostic capture

Follow the [board programming and recovery procedure](../FIRMWARE.md).
Review the calculated margins and residual transient uncertainty,
and obtain deployment approval first.
Verify device identity, existing option bytes read-only and the
backup of the currently installed image. Review the page-limited
erase plan before programming. Keep full-chip erase, option-byte
operations, ST-LINK firmware updates and autorun disabled.
Use the [UM2237 MCU CLI](https://dev.st.com/stm32cube-docs/prog/2.23.0/en/docs/markup/CubeProg_Command_Lines.html)
to connect under reset and program/verify the contiguous image:

```sh
STM32_Programmer_CLI -c port=SWD mode=UR \
  -d aes-gcm-152.bin 0x08000000 -v
```

1. Disconnect the debugger and reset the board. Let the run finish
   without polling or halts. Reconnect using SWD Hot Plug for readback.
   Use a fresh directory for each run and copy the exact build JSON
   into it alongside the capture and programmer transcript.
2. Execute the following read/decoding commands in each run directory.
   Keep the raw capture even if the decoder reports a failure.

```sh
STM32_Programmer_CLI -c port=SWD mode=HOTPLUG \
  --upload 0x20000000 34756 results-v3.bin
shasum -a 256 results-v3.bin
python3 /path/to/aes-gcm-benchmark/decode.py \
  results-v3.bin benchmark-build.json results.csv --use-nominal-hz \
  2> timing-diagnostics.txt
```

3. Retain the raw capture, its digest, matching build metadata and
   timing-diagnostics.txt even if the decoder exits with status 2.
   Preserve any successful CSV separately. Repeat from a separate
   hardware reset if needed to reproduce a rejection. Review DONE, status, checks, clock snapshots,
   all 446 records and raw sample limits before comparing cycles and
   inferred elapsed time. The diagnostic target run is pending.
4. Use Connect Under Reset with NRST connected if Hot Plug fails or
   boot stalls. Hardware reset restores the reset clock; if the same
   image boots again it will attempt the transition again. Restore the
   backed-up 4 MHz image with the reviewed page-limited recovery
   procedure to return to baseline operation across resets.
