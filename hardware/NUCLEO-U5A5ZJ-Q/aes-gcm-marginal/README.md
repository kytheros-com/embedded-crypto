# AES-256-GCM marginal timing on NUCLEO-U5A5ZJ-Q

These experimental builds characterize how AES-256-GCM cost varies with
payload length at nominal 152 MHz. The primary comparison is the
SUPERCOP-style 128-to-2048-byte slope for complete operations including
key setup. Inspect the slopes across multiple intervals and both directions
before drawing conclusions about steady-state performance. The default
[software](../aes-gcm-benchmark/README.md) and
[fast AES](../fast-aes-gcm-benchmark/README.md) builds retain their original
suites, including fragmented and non-block-aligned workloads.

## Matrix and timing

The builds use the existing public deterministic AES-256 key, 96-bit IV and
plaintext fixture, with a 128-bit tag and zero-length AAD. Repeated fixed
key/IV pairs are suitable only for this isolated public-fixture experiment
and are unsuitable for operational AES-GCM encryption. See NIST SP 800-38D
§§7.1–7.2 for authenticated encryption and decryption and §8 for the IV
uniqueness requirement. The existing implementation references describe
byte order and hardware register packing.

The base lengths in bytes are
`0, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16352, 16368, 16384`.
The sorted union of the base lengths and their +16, +32 and doubled
endpoints through 16,384 bytes is:

```text
0, 16, 32, 48, 64, 80, 96, 128, 144, 160, 256, 272, 288,
512, 528, 544, 1024, 1040, 1056, 2048, 2064, 2080, 4096,
4112, 4128, 8192, 8208, 8224, 16352, 16368, 16384
```

Each image has 31 lengths × two directions × three windows plus one empty
window, for 187 descriptors and 1,683 timing samples in a successful run.
Contiguous processing lets the software AES use its paired-block path.
A single-block increment can cross a pair boundary, so also inspect
double-block and wide-interval slopes.

| Window | Software categories | Hardware category | Timed work |
| --- | --- | --- | --- |
| Payload | 10, 11 | 4 | Contiguous payload update. Software encrypts in place and decrypts into quarantine. Fast AES uses separate input and output buffers and includes phase selection when applicable, packing, input, completion polling, output, acknowledgement and error checks. |
| Resident key | 14, 15 | 6 | Existing preexpanded or resident key, per-message initialization, payload and finalization. |
| Including key setup | 16, 17 | 7 | Software key expansion or hardware peripheral reset and key setup, followed by the complete operation. |

Complete encryption produces ciphertext and the tag. Complete decryption
recovers the plaintext and verifies the tag inside the window. Payload
measurements perform initialization and finalization outside the window.
Fixture preparation, untimed reference work, output checks, evidence
writes, and host communication take place outside the timed windows.
Both images retain the NIST known-answer and altered-tag preflight gates.
Software checks against its contiguous reference and hardware uses the
untimed software AES-GCM implementation as its oracle. The timing harness
uses an opaque callback and barriers, with output checks consuming the
measured results.

Both builds reuse the DWT CYCCNT, interrupt masking, independent core-clock
SysTick guard, modular subtraction, rejection of deltas at or above
2²⁴ cycles, and the before/after clock checks. A timing rejection or other
failed gate prevents CSV export. Preserve the raw capture for diagnostics.
The experiment uses the existing clock transition and fast AES CPU polling
path with DMA disabled.

## ST reference

The locally retained STMicroelectronics RM0456 Rev. 7, §49.6, Table 476
(p. 1957) gives **75 clock cycles per 128-bit AES-256-GCM payload block**
for modes 1 and 3. Its footnote gives AES-forced AHB wait states on data
insertion as typical one cycle and maximum three. RM0456 §11.4 and
Figure 39 (pp. 485–487) describe the peripheral bus clocks and Cortex
clock. The fast AES gate is on AHB2 via `RCC_AHB2ENR1.AESEN`
(§11.8.30). Figure 459 in §49.4.1 and Table 468 in §49.4.2 identify the
AES clock as `aes_hclk`. At the benchmark's final
`RCC_CFGR2.HPRE=0` (divide by one, §11.8.7, pp. 522–524),
the CPU and AES clocks have a 1:1 relationship. The reference is
therefore **75 / 16 = 4.6875 CPU cycles per payload byte**. The local
manual's SHA-256 matches the [reference inventory](../references.md).

Table 476 describes block processing latency. CPU-driven throughput
also depends on software preparation, bus wait states, peripheral
accesses, polling, error checks, output handling and possible overlap.
The arithmetic excess over 75 cycles is a comparison with the published
latency. Individual overheads would require separate instrumentation.
Proximity to the reference has no role in correctness or acceptance.

## Evidence and build

Each directory supports the `marginal` feature. The pinned build scripts
put its artifacts in `target/marginal` under the respective benchmark
directory, including a linker map and a manifest with input hashes,
embedded build ID and ELF digest. The existing linker regions are used.

| Configuration | ABI | Byte layout | Evidence capacity |
| --- | --- | --- | --- |
| Software | `GCB1` v4 | 344-byte header, 76-byte records, 516-byte diagnostic trailer | 187 records, 15,072 bytes total |
| Fast AES | `FAG1` v3 | 304-byte header, 52-byte records | 187 records, 10,028 bytes total |

Fields retain their previous layouts, with a new version to identify each
smaller matrix. Software retains bounded timing rejection details with
zero-based record and sample indices, and fast AES retains the failure
stage, sample word index, reset flags, sequence and journal checksum.
`DONE` indicates terminal evidence publication. Accepting a run also
requires the successful status, exact matrix, correctness, timing and
clock checks. The original software ABI versions 1–3 and hardware
versions 1–2 remain decodable. See [static verification](static-verification.md)
for SRAM and Flash footprints.

## Mac build, capture and analysis

From the repository root, with the pinned Rust toolchain and Python 3.9
or newer:

```sh
rustup target add --toolchain 1.98.1 thumbv8m.main-none-eabi
cd hardware/NUCLEO-U5A5ZJ-Q
python3 aes-gcm-benchmark/build.py --marginal
python3 fast-aes-gcm-benchmark/build.py --marginal
```

Follow the [board programming and recovery guardrails](../FIRMWARE.md)
and the appropriate benchmark's deployment procedure before any
separately authorized board run. The commands below assume that approved
firmware has finished executing undisturbed. They read only the result
symbol through SWD Hot Plug. Keep one UUID per observed capture, with the
board ID, reset action, terminal indication and SWD transcript. Run this
block from `hardware/NUCLEO-U5A5ZJ-Q` once per capture. Set
`impl=hardware` to capture the fast AES build.

```sh
impl=software
case "$impl" in
  software) suite=aes-gcm-benchmark; symbol=BENCH_RESULTS; bytes=15072 ;;
  hardware) suite=fast-aes-gcm-benchmark; symbol=FAST_AES_RESULTS; bytes=10028 ;;
esac
artifacts="$suite/target/marginal"
elf="$artifacts/thumbv8m.main-none-eabi/release/stm32u5-$suite"
manifest="$artifacts/benchmark-build.json"
capture_id=$(uuidgen)
out=$(mktemp -d "${TMPDIR:-/tmp}/aes-gcm-marginal.XXXXXX")
shasum -a 256 "$elf"
read -r address size_hex < <(
  arm-none-eabi-nm -S --defined-only "$elf" |
    awk -v symbol="$symbol" '$4 ~ symbol {print $1, $2}'
)
# Check that the symbol matches the full evidence span for this ABI.
if [ -n "$address" ] && [ "$((0x$size_hex))" -eq "$bytes" ]; then
  STM32_Programmer_CLI -c port=SWD mode=HOTPLUG \
    --upload "0x$address" "$bytes" "$out/raw.bin" 2>&1 | tee "$out/swd.log"
  shasum -a 256 "$out/raw.bin"
  python3 -B aes-gcm-marginal/analyze.py "$impl" "$out/raw.bin" "$manifest" \
    "$elf" "$out/raw.csv" "$out/metrics.csv" --capture-id "$capture_id"
fi
printf '%s %s\n' "$capture_id" "$out"
```

Use the Mac installation's CubeProgrammer CLI path if needed. Compare the
ELF digest with the manifest, and retain the ELF, manifest, raw capture,
UUID and transcript together. The analysis command checks manifest/ELF
linkage, decodes one capture and writes separate CSVs. Both files include
build ID, capture UUID and capture SHA-256. The raw CSV includes the empty
window, all nine samples in measurement order and minimum, median and
maximum. Fast AES supplies one-based sample columns and hardware
execution-sequence fields. The metrics CSV groups rows by implementation,
direction, timing window and anchor payload length. The console prints
the long-message metric for each direction and window.

## Interpretation

Use median raw cycles T(n), without subtracting the empty window. For
each measured nonzero length, actual cost is T(n)/n. For each base
length with available endpoints, report (T(n+16)−T(n))/16,
(T(n+32)−T(n))/32 and (T(2n)−T(n))/n. Actual cost at zero is
blank, and the zero-width doubling interval is omitted. The SUPERCOP
estimate is (T(2048)−T(128))/1920. Each slope includes its two endpoints,
both medians and the interval width. The endpoint minima and maxima show
sample variability. Zero and negative slopes remain visible and are
ineligible for positive-throughput conversion.

For a positive hardware slope C, the output includes 16C−75 excess
cycles per block, 4.6875/C reference throughput fraction, 1216/C
nominal-152 MHz Mbit/s and 1280/C projected-160 MHz Mbit/s. A positive
slope below the reference produces a signed negative excess. The 160 MHz
column is a mathematical projection. Both images operate at nominal
152 MHz. A slope near 4.6875 by itself establishes neither steady-state
performance nor operating frequency.
