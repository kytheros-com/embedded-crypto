# STM32U5A5ZJ software AES-256-GCM at nominal 160 MHz

This standalone image starts from board reset on the recorded silicon X,
Cortex-M33 r0p4 and existing board configuration. The 4 MHz baseline is
on benchmark/stm32u5-aes-gcm at c0a2d10. The experiment follows the
repository architecture and project scope for standalone hardware work.

## References

- Local **RM0456 Rev. 7** §§10.5.1–10.5.4 cover the main LDO, VOS and
  EPOD. §§10.10.3–10.10.4 and 10.10.16 describe the power registers. §§11.4.2,
  11.4.6, 11.4.9–11.4.10 and §11.8 describe HSI16, PLL1, SYSCLK,
  prescalers and the PWR and RAMCFG clock gates (§§11.8.29, 11.8.32).
- RM0456 §7.3.3 Table 54 and §7.9.1 require **four Flash wait states**
  at 160 MHz with LPM clear. AN5652 Rev. 3 §2.3 Figure 4 gives
  three for its power-optimization example. Use the reference-manual
  table. RM0456 §6.3.4 Table 47 and §6.6.1 permit SRAM1 at zero wait
  states in Range 1. RM0456 §10.5.4 requires **5 µs** at the
  intermediate rate. AN5766's power section gives 3 µs.
- Local **DS13543 Rev. 3** §§5.3.9–5.3.10 Tables 74 and 79 cover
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

HSI16 is internal and uses factory calibration with default user trim.
PLL1 M=3 gives 16/3 MHz, inside the selected 4–8 MHz reference band
and the DS13543 4–16 MHz input limit. Integer N=60 gives a 320 MHz
VCO (Range 1 limit 128–544 MHz). Enabled R=2 gives nominal 160 MHz.
P and Q are disabled. The independent EPOD prescaler divides the
source by two, giving 8 MHz within the RM0456 4–16 MHz requirement.
HCLK and CPU clock follow SYSCLK with HPRE=/2 at the intermediate
step and /1 at completion. The APB dividers and peripheral muxes
retain their reset configuration. Enabled buses follow HCLK.

**Before authorizing deployment, resolve the HSI16 frequency margin.**
DS13543 Table 74 characterizes HSI16 up to 16.16 MHz at −10 to 100 °C
and up to 16.25 MHz over the wider junction-temperature range. A fixed
×10 ratio can yield 161.6 or 162.5 MHz at those endpoints. The
intermediate HCLK and frequency step are also nominal. This build
does not establish that actual frequency stays within the 160 MHz
ceiling and the actual step within 80 MHz. Obtain a vendor-confirmed
tolerance interpretation or qualify a clock source/configuration with
sufficient margin before deploying.

## Reset sequence and expected register values

Every ready poll is bounded to 100,000 iterations. A failed stage
terminates without running the benchmark. Masks omit unrelated bits.

| Step | Action and readback |
| --- | --- |
| 1 | Verify die, reset-default MSIS, prescalers, HSI trim and PLL1 disabled. Enable RCC_AHB3ENR.PWREN and RCC_AHB1ENR.RAMCFGEN, read back and issue DSB. Verify PWR_CR3.REGSEL=0 and SVMSR.REGS=0 for reset main LDO. |
| 2 | Enable HSI16 and confirm RCC_CR & 0x500 = 0x500. While PLL1 and EPOD are off, select HSI16 and set PLL1CFGR=0x00041202, including the booster divider and integer mode. |
| 3 | Request VOS=3. Wait for VOSRDY and active Range 1 with ACTVOSRDY. Enable EPOD and wait for BOOSTRDY. VOSR & 0x7c000 = 0x7c000, SVMSR & 0x38002 = 0x38000. |
| 4 | Check LPM=0. Set and read back FLASH_ACR.LATENCY=4. Verify zero SRAM1 WSC in RAMCFG_M1CR with read access only. DSB/ISB before the transition. |
| 5 | Set HPRE=/2 and read back 8. Set and verify PLL1DIVR=0x0100003b. Enable PLL1 and wait for RCC_CR & 0x03000500 = 0x03000500. Recheck power, memory and dividers. |
| 6 | Select PLL1R and wait for CFGR1 & 0xf = 0xf. Execute DSB/ISB and check the intermediate configuration. The bounded decrement-and-branch dwell executes at least 1,024 core cycles, over 6 µs even at 162.5 MHz. Recheck the intermediate state before HPRE=/1. |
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

ABI v2 keeps GCB1 magic and the 76-byte record format. Its 344-byte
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
captures remain decodable. The 446 cases and nine samples per case are
preserved. The guard and decoder reject any of the 4,014 samples outside
1 through 2²⁴−1 cycles. Target measurements are needed to confirm that
all windows pass. Compare raw medians by case first, then separately
compare inferred elapsed time with --use-nominal-hz.

## Host build and independent ELF inspection

Build from a separate checkout if the baseline's ignored build files
are still in this directory. Run `python3 build.py` with the pinned
1.98.1 toolchain and thumbv8m.main-none-eabi target. Keep the ELF,
link map and target/benchmark-build.json together.

| Reviewed Linux release | Value |
| --- | --- |
| Build ID | bb67336a25fd36e77b2b9f295ca4752dd95566e43f20383379e1606a9797ae33 |
| ELF SHA-256 | 1eb1c6dd4c8aa5a0229cfce7ce93e3c159e320f7a9567d4246abce017af35b77 |
| Flash load starts | 0x08000000, 0x08000258, 0x08009828 |
| Entry and initial MSP | 0x08000259, 0x200c0000 |
| Flash image | 39,692 bytes through 0x08009b0b |
| Padded image | 39,696 bytes through 0x08009b0f. Bank 1 pages 0–4, each 8 KiB |
| Padded image SHA-256 | 3bd1c4d14719832c5306734beda064be28958b21940575f8bc3a1db99d91174c |
| BENCH_RESULTS | 0x20000000, 34,240 bytes (0x85c0) |
| Zeroed SRAM span | 0x20000000 up to 0x200145cc, exclusive |

GNU readelf, nm and objdump independently checked load segments,
entry, SRAM symbols and the linked divider/switch/dwell sequence.
The dwell lowers to a 1,025-iteration decrement/branch loop. The
image has no file-backed SRAM data. GNU ARM objcopy and Python
produced and checked the contiguous/padded image. The seven decoder
and static tests cover version compatibility, provenance, inconsistent
clock evidence, stage reporting and setup ordering. Rust checks
include format, 80-column scanning, embedded Clippy and release build.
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
  -j .vector_table -j .text -j .rodata "$elf" aes-gcm-160.raw.bin
python3 - aes-gcm-160.raw.bin aes-gcm-160.bin <<'PY'
from pathlib import Path
import sys
data = Path(sys.argv[1]).read_bytes()
with Path(sys.argv[2]).open("xb") as out:
    out.write(data + b"\xff" * (-len(data) % 16))
PY
wc -c aes-gcm-160.bin
shasum -a 256 aes-gcm-160.bin
```

## Human-only programming and two-run procedure

Follow the [board programming and recovery procedure](../FIRMWARE.md).
Resolve the frequency margin and obtain deployment approval first.
Verify device identity, existing option bytes read-only and the
backup of the currently installed image. Review the page-limited
erase plan before programming. Keep full-chip erase, option-byte
operations, ST-LINK firmware updates and autorun disabled.
Use the [UM2237 MCU CLI](https://dev.st.com/stm32cube-docs/prog/2.23.0/en/docs/markup/CubeProg_Command_Lines.html)
to connect under reset and program/verify the contiguous image:

```sh
STM32_Programmer_CLI -c port=SWD mode=UR \
  -d aes-gcm-160.bin 0x08000000 -v
```

1. Disconnect the debugger and reset the board. Let the run finish
   without polling or halts. Reconnect using SWD Hot Plug for readback.
   Use a fresh directory for each run and copy the exact build JSON
   into it alongside the capture and programmer transcript.
2. Execute the following read/decoding commands in each run directory.
   Keep the raw capture even if the decoder reports a failure.

```sh
STM32_Programmer_CLI -c port=SWD mode=HOTPLUG \
  --upload 0x20000000 34240 results.bin
shasum -a 256 results.bin
python3 /path/to/aes-gcm-benchmark/decode.py \
  results.bin benchmark-build.json results.csv --use-nominal-hz
```

3. Repeat from a separate hardware reset. Retain each raw capture,
   CSV and build metadata. Review DONE, status, checks, clock snapshots,
   all 446 records and raw sample limits before comparing cycles and
   inferred elapsed time. The two target runs are pending.
4. Use Connect Under Reset with NRST connected if Hot Plug fails or
   boot stalls. Hardware reset restores the reset clock; if the same
   image boots again it will attempt the transition again. Restore the
   backed-up 4 MHz image with the reviewed page-limited recovery
   procedure to return to baseline operation across resets.
