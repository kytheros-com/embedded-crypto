# NUCLEO-U5A5ZJ-Q software SHA-2 cycle benchmark

This standalone experiment invokes the repository's portable SHA-256
and SHA-512 contexts on the Cortex-M33. It reuses the board's
[nominal 152 MHz clock and timing harness](../aes-gcm-benchmark/experimental-152mhz.md)
and the fast AES benchmark's
[LED protocol](../fast-aes-gcm-benchmark/README.md#leds-and-reset-evidence)
and [SRAM1 execution journal](../fast-aes-gcm-benchmark/retained-counter.md).
Both images use the same journal layout and location. If the SRAM
survives an image transition, the counter can continue across images.
Use the build ID, device sequence, reset cause, and host capture UUID
together. The sequence is local to retained SRAM and can restart.

The benchmark writes no HASH, DMA, cache, option-byte or protection
settings. The shared clock checks enforce the expected reset profile,
revision X, voltage range, Flash four wait states and SRAM1 zero wait
states, with Flash prefetch and instruction cache disabled. The
experiment follows the repository architecture §§4–5, project scope
on variants, and module-interface §1. It operates outside the module
service and MCL state machinery.

## Correctness and workload

The primitive crate's top-level summary describes the SHA-512 word
functions. The SHA-512 module also exposes the implemented
`Sha512Context` used by this benchmark.

Published preflight vectors come from the archived NIST CAVS 11.0
byte-oriented `SHA256ShortMsg.rsp`, `SHA256LongMsg.rsp`,
`SHA512ShortMsg.rsp`, and `SHA512LongMsg.rsp`. The selected lengths
in bits are 0, 24, 448 and 1304 for SHA-256, and 0, 24, 896 and
1816 for SHA-512. The firmware checks one-shot and 7-byte
fragmentation for each vector before timing. Together these cover
empty input, one padded block, an additional padding block, multiple
blocks, cross-block updates, and final partial blocks. Padding and
digest serialization follow FIPS 180-4 §§5.1.1–5.1.2 and 6.2, 6.4.
Input bits are MSb-first in byte order and digest bytes are big-endian.
These are development checks. They establish no FIPS algorithm or
module validation.

The matrix message is a 16,384-byte SRAM buffer. Byte `i` is
`(73*i + 19) mod 256`. Each case uses the indicated prefix.
`generate_vectors.py` checks the published values with host
`hashlib` and uses that implementation to derive a separate digest
for every matrix length. These locally derived digests are compared
against every timed output outside its window. Regenerate them with
`python3 generate_vectors.py` or verify the checked-in table with
`python3 generate_vectors.py --check`.

Each algorithm has 85 records. Each record has nine samples, in
execution order. Full message lengths in bytes are 0, 1, 16, 55, 56,
63, 64, 65, 111, 112, 127, 128, 129, 256, 512, 1024, 1500, 4096 and
16,384. Finalization-only cases use 0, 55, 56, 64, 111, 112, 128 and
1500 bytes.

| Operation ID | Timed boundary |
| --- | --- |
| 0 | Create and return a fresh context. Finalize it outside timing and check the empty digest. |
| 1 | Construct the context, validate one complete byte-aligned bit span, update once, finalize, and return the digest. The public API has no standalone one-shot hashing function. |
| 2 | Construct the context, loop over consecutive 7-, 64-, or 128-byte updates, finalize, and return the digest. The last update can be shorter. Empty input makes one empty update. |
| 3 | Consume a prepared context and return the digest. Preparation uses one update outside timing and includes all compression of complete message blocks. |

The timer includes callback dispatch, return and timestamp barriers.
The public update calls include bit-span validation and packing.
Schedule allocation, fixture preparation, result checks and
publication are outside timing. The timed output is consumed after
the closing timestamp. This preserves the computation without adding
synthetic work to the window. Nine windows are taken separately
per case. There is no baseline subtraction.

The DWT uses modular subtraction with a core-clock SysTick guard.
Accepted windows are 1 through 16,777,215 cycles, just over 110 ms
at nominal 152 MHz. A rejected window records zero and its sample
index and stops the matrix. A rejected 16,384-byte operation would
require a different timing boundary and a new comparison. No
estimate or split result is substituted. Actual sample durations
and margin to the limit need board data.

## Working memory and interpretation

On this build target, SHA-256's context is 112 bytes and SHA-512's
context is 216 bytes. Their caller-owned schedule arrays are
16 words each, 64 bytes for SHA-256 and 128 bytes for SHA-512.
Compression has eight working words plus scalar temporaries.
Digests use 32 and 64 bytes respectively. Context and workspace sizes
describe source objects and exclude callback storage, spills, and
other stack use. The input buffer is common to both algorithms.
No dynamic allocation is used. The linked memory layout is recorded in
[static verification](static-verification.md).

Compare algorithms at the same operation, message length, and
chunk size. Compare chunk sizes within the same algorithm and message
length to assess update overhead. Initialization and finalization rows
have their own boundaries and should be compared in cycles. The
decoder reports cycles/byte as median cycles divided by payload
bytes for complete operations at 1024 bytes and above. Nominal
decimal MB/s is message bytes times 152,000,000 divided by median
cycles and by 1,000,000. The SHA-512/SHA-256 throughput ratio is
the SHA-256 median cycles divided by the SHA-512 median cycles for
matching rows. This captures the net cost of the SHA-512
implementation, including 64-bit operations on Cortex-M33. It
does not isolate the arithmetic cost from packing or compression
round counts. The configured clock yields inferred throughput.
No physical frequency or performance is assumed.

## Build and human-operated capture

Run `python3 build.py` from this directory. Rust 1.98.1 targets
`thumbv8m.main-none-eabi` with optimization level 3, one codegen
unit, fat LTO, abort-on-panic and line debug information.
The manifest hashes the compiler identity, command, locked dependencies
and local sources, including the reused board code, linker scripts
and fixtures. The decoder checks the build ID and ELF digest.

For a separately authorized deployment follow the board's
[firmware procedure](../FIRMWARE.md), including verified factory backup
and recovery preparation, read-only option verification, and an
image and erase-plan review. The ELF has separate segments. Use a
reviewed contiguous, appropriately aligned Flash programming image
when deploying. Keep the zero-file-size SRAM segments out of it.
After reset, wait for the terminal LED indication before reconnecting
with SWD Hot Plug. Avoid debugger halts or polling during measurements.
Use `nm -S --defined-only` on the exact ELF to locate
`SHA2_RESULTS` and capture only its full span. Preserve the raw
binary, its SHA-256, the manifest, ELF, transcript and a fresh host
capture UUID. Keep failed or incomplete captures as separate evidence.

```sh
python3 decode.py raw.bin target/benchmark-build.json \
  target/thumbv8m.main-none-eabi/release/stm32u5-sha2-benchmark \
  results.csv --capture-id <operator-recorded-uuid>
```

## SRAM ABI v1

All words are unsigned little-endian 32-bit values. The 76-word header
is followed by 170 records, each 13 words. Total capture length is
9,144 bytes. Absolute addresses are build-specific.

| Header words | Contents |
| --- | --- |
| 0–4 | ASCII `SHB1`, version 1, header bytes, record bytes, `DONE` when published |
| 5–7 | Allocated record count, status, preflight bitmap |
| 8–12 | Counter scheme and state, reset CSR before RMVF, DEMCR, DWT_CTRL |
| 13–15 | Diagnostic stage and two details |
| 16–18 | PRIMASK, FLASH_OPTR, diagnostic detail or sample word index |
| 19–37, 38–56 | Clock snapshots before and after, in the software AES benchmark order |
| 57–72 | Build ID as 64 ASCII hex bytes |
| 73–75 | Counter low and high words and CRC-32/ISO-HDLC over scheme, state, reset CSR, and both sequence words |

Records contain algorithm (256 or 512), operation, message bytes,
update bytes (zero outside incremental operation), then nine raw
cycle samples. Preflight bits 0–3 describe SHA-256 and 4–7 SHA-512
in vector order. Status 0 means success, 1 means timing-counter
probe failed, 2 means preflight failed, 3 means matrix failed,
4 means clock configuration is invalid, 5 means LED supply error,
6 means panic, 7 means unexpected TZEN, and 8 means journal failure.
Statuses 0x101–0x10d are reused clock setup stages.
For preflight failure, diagnostic stage 1 gives algorithm index
(0 for SHA-256, 1 for SHA-512), vector index, and update bytes in
word 18. For matrix failure, stage 2 is a timing rejection and
stage 3 is a digest mismatch. Both record the absolute sample word
index. On status 8, diagnostic word 13 uses the shared journal error
codes. Faults that stop software execution may prevent terminal
publication. Status and barriers precede the completion marker.
The decoder checks the full matrix, build, clocks, counter, preflight
and every sample before opening a new CSV. Input bytes stay intact.
