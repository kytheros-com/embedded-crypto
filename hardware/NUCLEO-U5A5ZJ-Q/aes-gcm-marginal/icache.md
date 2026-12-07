# STM32U5A5 marginal AES-256-GCM with ICACHE

This configuration investigates how enabling ICACHE changes the existing
software and CPU-driven fast AES marginal benchmarks. It uses the same
31 payload lengths, public fixtures, descriptor order, three timing
windows, nine samples, and nominal 152 MHz clock as the
[cache-disabled experiment](README.md). The reviewed starting commit was
`495c85549873d9a9e2b9a917beac07e16fd39d5d`. The existing cold-reset
startup, Flash latency, SRAM1 timing, clock tree, buffer interfaces, and
DWT/SysTick limit remain in use.

## Hardware basis and initialization

The table refers to the locally retained copies of RM0456 Rev. 7,
DS13543 Rev. 3, ES0553 Rev. 6 and PM0264 listed in the
[board reference inventory](../references.md).

| Item | Documented behavior |
| --- | --- |
| Clock and reset | RM0456 §8.4.2 (p. 367) places ICACHE on the Cortex-M33 C-AHB clock. §11.8.29 provides no run-mode ICACHE gate. `RCC_AHB1SMENR.ICACHESMEN` is a low-power clock control. Reset release automatically invalidates tags; `BUSYF` clears and `BSYENDF` sets on completion, with `EN=0`. |
| Enable and maintenance | RM0456 §§8.4.5, 8.4.11, 8.7.1–4 specify enabling via `EN`, checking invalidation completion first, and one-shot full invalidation using `CACHEINV`. The command clears automatically when invalidation starts. `BSYENDF` can be cleared through `FCR`. Cache disable also invalidates tags. |
| Organization | Table 81 and §8.7.1 specify 32 KiB, 16-byte lines, two ways on the U5A5, and reset `CR=0x4`. `WAYSEL=1` selects two ways; direct-mapped mode is selectable only while disabled. DS13543 §3.2.1 confirms the two-way default, critical-word-first refill, and hit-under-miss. |
| Address coverage | RM0456 §§8.4.6–7 applies the cache to cacheable C-AHB requests in `0x00000000–0x1fffffff`. Cacheability depends on the core's memory attributes. The image uses internal Flash at `0x08000000`, the default core memory map, and reset-disabled remap regions. The Cortex-M33 TRM 100230 issue 0004 §§3.2.2, 4.2 and PM0264 §2.3 describe the bus split and default memory map. |
| Synchronization | PM0264 §2.3.6 and Arm DDI0553B.z §§B7.2.10, B7.2.12 define ISB and DSB. This firmware uses a DSB before changing cache enable, DSB/ISB afterward, and a register readback. The barriers are the experiment's ordering procedure around the documented status checks. |
| Flash | RM0456 p. 296 describes the Flash prefetch buffer's effect on sequential traffic and cache refill latency, and permits prefetch only with at least one Flash wait state. §7.9.1 (pp. 329–330) identifies `FLASH_ACR.PRFTEN` as bit 8, separately from `LATENCY[3:0]` and `LPM` bit 11. The reset bit is clear. The existing clock initialization modifies only latency in ACR, setting it to four, and the cache-enabled firmware and decoders require `PRFTEN=0`. |
| Errata | ES0553 Table 2 identifies revision X as `0x3001`. §2.2.13 covers a low-power entry hang involving Flash prefetch and four or more wait states, and also concurrent Flash access by other masters. The run uses active mode with prefetch and DMA disabled. §2.2.12 concerns Flash programming sequences; programming stays outside firmware and requires verified deployment. The ICACHE references in the OCTOSPI errata concern external memory access. No additional enabled-mode ICACHE workaround was identified for internal-Flash execution in this profile. |

After the existing clock transition, each image polls at most 100,000
reads for reset-triggered invalidation to finish. It checks that
`ICACHE_SR=2`, `CR=4`, `IER=0`, all four `CRRx=0x200`, and Flash
prefetch is clear. It then sets only `EN`, executes DSB/ISB, and checks
for `CR=5` and a quiescent error-free cache. Explicit software
invalidation is unnecessary after the observed reset invalidation.
The normal organization, remap settings, and interrupt settings remain
at reset defaults. The firmware publishes failure status `0x110` for
initialization failure or `0x111` for monitor-start failure. Existing
configuration and matrix failure handling applies at the end of the run.

## Measurement and counter scope

ICACHE runs through the preflight and the whole matrix. Preflight and
untimed reference operations influence residency. There are no intervening
invalidations or extra warm-up workloads. The first sample has no
prescribed residency. Keep the first sample in all statistics and use
the subsequent-eight statistics to investigate temporal behavior.

Immediately after preflight, firmware asserts both monitor reset bits,
checks for zero, releases reset and enables both monitors. It checks
monitor enable by readback. Immediately after the matrix it observes
the active configuration, stops both monitors, and reads the latched
counts. These control actions are outside the measured callbacks.
RM0456 §§8.4.12, 8.7.1, 8.7.5–6 define separate 32-bit hits and 16-bit
misses, saturating at their maxima without wrapping. Stopping preserves
the count. Hits include tag or refill-buffer matches, and misses exclude
both. Monitoring is independent of the cache enable and maintenance
commands. The hardware documentation does not state a cycle cost for
monitoring logic.

The aggregate is for cacheable C-AHB traffic across the matrix, including
untimed fixtures, reference calculations, output verification, evidence
work, and the short monitoring boundary sequences. The 16-bit counter
can saturate after 65,535 misses; the software run's aggregate cannot be
bounded from the individual timing limit. Either maximum suppresses the
ratio, and both raw counts remain visible. An empty count pair likewise
has no ratio. Endpoint checks compare static configuration, allow
ordinary `BSYENDF` variation, and reject a busy or error state.

## Evidence and analysis

Cache-enabled software uses `GCB1` v5 and fast AES uses `FAG1` v4. Both
append 16 little-endian words to the former marginal header. The first
seven words contain matrix-start `CR, SR, IER, CRR0, CRR1, CRR2, CRR3`.
The next seven contain the same matrix-end observations, followed by
the stopped hit and miss counts. Clock snapshots bracket the run with
the monitors stopped. The existing software timing-diagnostic trailer
and hardware retained journal retain their fields and semantics.
Default and cache-disabled ABIs remain decodable with their prior
checks, including rejection of enabled ICACHE in disabled captures.

Raw CSV includes configuration, ordered samples, full minimum/median/
maximum, first sample, and minimum/median/maximum of the subsequent
eight. Derived CSV keeps the comparable endpoint statistics. The
comparison command validates each original binary capture against its
own build manifest and ELF. It pairs matching descriptors after checking
the clock and memory profile, compiler, target, dependency lock,
and timed source digests, allowing the reviewed feature and monitoring
changes against the older baseline. Keep the exact original artifacts
when comparing with a historical execution.

The signed differences and speedup use the two raw-median costs.
Undefined or nonpositive costs are labeled, and physically unsuitable
ratios are left blank. Hardware excess uses the 75-cycle block
reference from RM0456 §49.6 Table 476. A positive reference denominator
and positive cache-enabled cost are required for the fraction of original
excess removed. Negative improvements and fractions above one remain
visible. Cache effects, relocation, instruction alignment and refill
behavior can all influence the observed difference.

## Build and check the programming image

From the repository root:

```sh
rustup target add --toolchain 1.98.1 thumbv8m.main-none-eabi
cd hardware/NUCLEO-U5A5ZJ-Q
python3 aes-gcm-benchmark/build.py --marginal --icache
python3 fast-aes-gcm-benchmark/build.py --marginal --icache
# Use --marginal alone when building a new disabled image.
```

Each build emits the ELF, `benchmark-build.json`, `firmware.bin`, and
`firmware-image.json`. The last two are generated by the shared
`firmware.py` utility, which checks ELF32 ARM program and section tables
against the Flash/SRAM layout, copies all file-backed Flash load ranges,
fills gaps and final 16-byte padding with `0xff`, and verifies the
vector table, image extent, and bytes. Initialized SRAM and unexpected
load regions are errors. The report records both SHA-256 values and
the exact 8 KiB page erase range starting at Flash base. The programmer
is invoked only by a separately authorized human. See
[linked footprints and disassembly findings](static-verification.md).

## Mac evidence, programming, and capture

From the board directory, choose an implementation and profile, then
create a new persistent capture directory. A capture of already
installed firmware must use the original artifacts for that image.

```sh
impl=software                          # or hardware
profile=marginal-icache                # or marginal, or marginal-icache-optimized-payload
case "$impl" in
  software) suite=aes-gcm-benchmark; symbol=BENCH_RESULTS ;;
  hardware) suite=fast-aes-gcm-benchmark; symbol=FAST_AES_RESULTS ;;
esac
case "$impl:$profile" in
  software:marginal) bytes=15072 ;;
  hardware:marginal) bytes=10028 ;;
  software:marginal-icache) bytes=15136 ;;
  hardware:marginal-icache|hardware:marginal-icache-optimized-payload) bytes=10092 ;;
esac
artifacts="$suite/target/$profile"
elf="$artifacts/thumbv8m.main-none-eabi/release/stm32u5-$suite"
capture_id=$(uuidgen)
base="$HOME/Documents/Kytheros/benchmark-results/aes-gcm-$profile/$impl"
out="$base/$(date -u +%Y%m%dT%H%M%SZ)-$capture_id"
mkdir -p "$base" && mkdir "$out"
cp "$elf" "$out/firmware.elf"
cp "$artifacts/benchmark-build.json" "$artifacts/firmware.bin" \
   "$artifacts/firmware-image.json" "$out/"
printf '%s\n' "$capture_id" > "$out/capture-id.txt"
git rev-parse HEAD > "$out/git-commit.txt"
git status --short > "$out/git-status.txt"
printf '%s\n' 'Board ID, reset action, terminal indication, observations:' \
  > "$out/observations.txt"
arm-none-eabi-readelf -W -l -S "$out/firmware.elf" > "$out/elf-layout.txt"
python3 -B aes-gcm-marginal/firmware.py "$impl" "$out/firmware.elf" "$out" --check
(cd "$out" && shasum -a 256 firmware.elf firmware.bin benchmark-build.json \
    firmware-image.json > firmware-checksums.txt)
```

Record the original build commit and working-tree state when using
archived artifacts. If building from uncommitted source, retain the
source diff with the manifest. Verify the read-only option-byte
comparison and board identity, verify the original factory backup and
current image backup, and review the reported Flash pages before any
approved programming. Keep full-chip erase, option-byte changes,
ST-LINK updates and autorun disabled. Use the
[board programming and recovery guardrails](../FIRMWARE.md).

After authorization and inspection, verify the archive and program the
padded binary using the established Connect Under Reset wiring:

```sh
(
  set -o pipefail
  (cd "$out" && shasum -a 256 -c firmware-checksums.txt) &&
  python3 -B aes-gcm-marginal/firmware.py "$impl" "$out/firmware.elf" "$out" --check &&
  stm32cli -c port=SWD mode=UR -d "$out/firmware.bin" 0x08000000 -v \
    2>&1 | tee "$out/program.log"
)
```

Confirm programming verification, disconnect, reset with the established
board procedure, and allow the run to finish without debugger activity.
Record the board and execution observations. The Hot Plug read uses the
result symbol from the exact captured ELF:

```sh
read -r address size_hex < <(
  arm-none-eabi-nm -S --defined-only "$out/firmware.elf" |
    awk -v symbol="$symbol" '$4 ~ symbol {print $1, $2}'
)
if [ -n "$address" ] && [ "$((0x$size_hex))" -eq "$bytes" ] &&
   [ ! -e "$out/raw.bin" ]; then
  stm32cli -c port=SWD mode=HOTPLUG --upload "0x$address" "$bytes" "$out/raw.bin" \
    2>&1 | tee "$out/swd.log"
  (cd "$out" && shasum -a 256 raw.bin > evidence-checksums.txt)
  python3 -B aes-gcm-marginal/analyze.py "$impl" "$out/raw.bin" \
    "$out/benchmark-build.json" "$out/firmware.elf" "$out/raw.csv" \
    "$out/metrics.csv" --capture-id "$capture_id"
fi
```

Keep partial captures and transcripts as evidence. For comparison, set
`off` and `on` to the selected archived capture directories, each with
`raw.bin`, `firmware.elf`, `benchmark-build.json` and `capture-id.txt`:

```sh
python3 -B aes-gcm-marginal/compare.py "$impl" "$off" "$on" "$on/comparison.csv"
```

The [fast AES full-block experiment](../fast-aes-gcm-benchmark/optimized-payload.md)
uses the separate `marginal-icache-optimized-payload` profile and its
own source comparison command.
