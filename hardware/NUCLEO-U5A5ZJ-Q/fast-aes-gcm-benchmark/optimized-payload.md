# Fast AES full-block payload experiment

This build isolates CPU-side packing and output handling in the
CPU-driven AES-256-GCM benchmark. The reviewed baseline is
`7056a1d0542e99ab43a5bda8a6c71dd493950046`. Its board results were
313 cycles per encryption block and 311 per decryption block
(19.5625 and 19.4375 cycles/byte), with identical marginal costs across
the three windows. The 75-cycle figure in RM0456 Rev. 7 §49.6 Table 476
is the accelerator's block-processing reference. A comparison against
it includes CPU service overhead and can depend on the polling and
memory-system behavior.

## Source and timing controls

Use `--marginal --icache --optimized-payload` to select the new driver.
The pinned Rust 1.98.1 release profile, lockfile, target, CPU and AHB
clocks, two-way ICACHE, Flash settings, SRAM settings, interrupt mask,
timing windows, 31 lengths, 187 descriptors, and nine ordered raw
samples per descriptor are preserved. The original software primitive,
peripheral register abstractions and retained journal are unchanged.
Both driver selections use no DMA.

Both driver selections now return diagnostic stage `0x302` for unequal
input and output lengths, before touching payload phase registers or
output bytes. The two detail words record public input and output lengths
in bytes. Equal empty slices succeed without entering payload. The
baseline retains its slice-and-copy path for valid inputs.

The optimized path uses `as_chunks::<16>()` and
`as_chunks_mut::<16>()` after checking equal lengths. Their full-block
counts and remainder lengths are equal. The full-block helper advances
typed block slices together, with one transfer per pair. Each block is
converted as four big-endian numeric words in message order. The checked
transfer writes DINR four times, polls SR then ISR with the existing
budget and masks, reads DOUTR four times in order, acknowledges CCF,
then reads SR and ISR again. The destination is updated only after these
checks. The same write/poll and acknowledgement/error functions serve
the original path and the new one.

The separate tail helper allocates a zero-padded block, copies in the
tail, and copies out only the original length after a successful transfer.
Short encryption sets NPBLB to the padding byte count. Short decryption
uses zero-padded ciphertext with the existing NPBLB setting. Key and IV
loading, GCM phase and length encoding, the tag comparison, and
authenticated-decryption output verification are unchanged. A transfer
failure may follow previously completed blocks. The failing block is
left untouched and the existing matrix cleanup clears its staging slice.

There are no unsafe casts or new alignment requirements. Byte-array
references retain byte alignment. The pinned compiler emits ordinary
single-word Cortex-M33 LDR/STR for normal SRAM, which support unaligned
addresses in the reset configuration with `CCR.UNALIGN_TRP=0`. See Cortex-M33 TRM 100230 issue 0004,
Memory system, p. 38. It uses CPU REV for the endian conversions. The peripheral remains in
its original `DATATYPE` mode. The optimized build adds an untimed
33-byte preflight with nonempty AAD and byte offsets 1, 2 and 3 modulo
four. It checks ciphertext, tag and authenticated plaintext against the
existing software oracle. The NIST preflight and altered-tag test still
run. The added work can affect ICACHE residency even though it precedes
the monitor and measurement matrix. Local host tests exercise lengths
0–33 and longer cases through 16,384 bytes, all permitted word
alignments, padding, truncation and simulated transfer failures. The
physical preflight remains to be run.

## Linked code comparison

The reviewed build reproduced the 418-byte `Accelerator::payload` at
`0x08003548`. On its successful full-block path, code at
`0x080035b2–0x080036a8` computes both remaining lengths, selects chunk
widths, conditionally handles NPBLB, calculates buffer offsets, clears a
16-byte input temporary, and calls `__aeabi_memcpy` into it. It loads four
temporary words using LDM, reverses them, writes DINR, and polls for
completion. After four DOUTR reads, acknowledgement and the second
error check, it reverses and stages the result, tests the copy lengths,
and calls `__aeabi_memcpy` to publish it. Both wrappers tail-branch to
the general-purpose `compiler_builtins::mem::memcpy`. The copy path
has its own alignment decisions and register save/restore.

The optimized artifact has a 226-byte `payload::full_blocks` at
`0x0800047e` and a separate 244-byte tail helper. The sampled
payload-only and both complete-operation paths reach the same full-block
helper. Its steady-state loop loads four words straight from the source
with LDR, reverses and writes them to DINR, checks both status registers
on each poll, then reads four words from DOUTR. Output stores follow
the acknowledgement and post-transfer status checks. The loop uses
pointer increments and two remaining-block checks. It contains no other
slice bounds checks, partial-length tests, spills, reloads, or calls.
The full-block helper is called once per nonempty payload. Its entry and
return preserve registers once. The tail branch, diagnostic
failure returns, timeout and panic paths lie outside the successful
steady-state path. The tail helper still contains one clear and two
variable-length copies.

Representative optimized instructions with the four transfer operations
abridged. LR holds the DINR base and R3 the output pointer.

```asm
080004a0  ldr    r4, [r1, #0]       @ source word
080004ac  rev    r4, r4
          str.w  r4, [lr]           @ DINR, first word
          ...
080004ca  ldr.w  r1, [lr, #-4]      @ SR
          subs   r4, #1             @ bounded poll counter
          ldr.w  r6, [lr, #764]     @ ISR
          ...
080004e4  ldr.w  sl, [lr, #4]       @ DOUTR, first word
          ...
080004f4  str.w  r8, [lr, #768]     @ acknowledge CCF via ICR
          ldr.w  r1, [lr, #-4]      @ SR
          ldr.w  r6, [lr, #764]     @ ISR
          orr.w  r8, r1, r6
          tst.w  r8, #6
          bne.n  0x0800055c         @ fail before destination stores
0800050a  rev    r1, r5
          str    r1, [r3, #12]      @ direct store of fourth output word
          ...
0800052e  bne.n  0x0800049a         @ next full block
```

| Comparable successful full-block path | Reviewed baseline | Optimized |
| --- | ---: | ---: |
| Thumb instructions along the continuing iteration, one successful poll, excluding memcpy bodies | 77 encrypt / 75 decrypt | 51 both |
| Additional instructions per additional error-free poll | 9 | 9 |
| Copy or clear calls in the full-block loop | 2 | 0 |
| Payload routine / full-block helper stack allocation including register saves | 128 bytes | 36 bytes |
| Payload-only callback and payload/helper stack, excluding timer | 168 bytes before memcpy, up to 240 including memcpy | 108 bytes |

Counts include branches and the two IT instructions where present.
One baseline conditional move is predicated off for a full block.
The optimized 36 bytes are exclusively callee-save registers, with no
local frame. Its payload-only callback uses a 72-byte frame outside the
loop. The baseline callback uses 40 bytes. Its payload routine uses
92 local bytes and 36 saved-register bytes, and the generic memcpy
body uses 72 bytes while active. The numbers describe the inspected
paths. Variable polling, branch decisions, multi-register transfers,
peripheral latency, cache residency and pipeline effects all affect
elapsed cycles.

A first formulation used zipped typed blocks with the tail inlined.
It eliminated full-block copy calls but retained per-block spills and a
64-byte payload frame. Outlining just the tail cut that frame to 48 bytes
and still left spills. Isolating the zipped full-block loop in a separate
callee left a single spill/reload pair. The selected paired
`split_first` traversal introduces a second loop-bound check and
eliminates the remaining per-block stack traffic. Both helpers are
outlined for these measured code-generation effects. The byte/word
helpers inline without an always-inline attribute.

## Evidence and build artifacts

The optimized firmware uses the unchanged `FAG1` v4 format and
10,092-byte capture. Its embedded build ID binds the feature-bearing
command, source digests and compiler metadata. The decoder verifies
the manifest against both the ELF and capture before labeling the
driver. The separate source comparison accepts the reviewed
pre-optimization build or a baseline selection from the same source,
with identical common build inputs, clock evidence and compiler.
It checks the reviewed source digest differences explicitly. The ICACHE
comparison retains its baseline-only compatibility rules.

| Linked artifact | Reviewed ICACHE baseline | Optimized ICACHE |
| --- | ---: | ---: |
| File-backed Flash extent | 25,340 bytes | 27,504 bytes |
| Padded Flash binary | 25,344 bytes | 27,504 bytes |
| Flash erase pages | 0–3 | 0–3 |
| Static SRAM, including journal and excluding stack | 59,324 bytes | 59,324 bytes |
| Result symbol `FAST_AES_RESULTS` | `0x2000c00c`, 10,092 bytes | `0x2000c00c`, 10,092 bytes |
| Journal | `0x200bffc0`, 64 bytes | `0x200bffc0`, 64 bytes |
| Initial MSP / Thumb reset vector | `0x200bffc0` / `0x08000259` | `0x200bffc0` / `0x08000259` |

The checked baseline ELF SHA-256 is
`6ddc070f37f99c83966e7e3459cbf7de67093a96943224a4859f58d130f14eab`.
Its binary SHA-256 is
`8a7de0a9d484086341f59286c6e95227c5f19314e9d10778332cd08e13a635a8`.
The checked optimized ELF SHA-256 is
`a5cc4c45f52d2617f1015fb8ef4a335358e0dfcceaade1f042828987fd25a3bd`.
Its binary SHA-256 is
`f50eb1b276caef3d8bae0862ba7f7f8551f872df76fa36271c17741d317dbfa6`.
An ELF with debug information can have a different digest after a
build from a different checkout path. Use the matching reports.

## Reproduce

From the repository root, archive the reviewed source to an independent
build directory. This preserves the installed branch and existing cache
artifacts. Use GNU Arm binutils for inspection.

```sh
board=hardware/NUCLEO-U5A5ZJ-Q
suite=fast-aes-gcm-benchmark
reviewed=$(mktemp -d "${TMPDIR:-/tmp}/fast-aes-reviewed.XXXXXX")
git archive 7056a1d0542e99ab43a5bda8a6c71dd493950046 \
  Cargo.toml rust-toolchain.toml rustfmt.toml crates "$board/.cargo" \
  "$board/aes-gcm-benchmark" "$board/$suite" "$board/aes-gcm-marginal" |
  tar -x -C "$reviewed"
(cd "$reviewed/$board/$suite" && python3 build.py --marginal --icache)
python3 "$board/$suite/build.py" --marginal --icache --optimized-payload
baseline="$reviewed/$board/$suite/target/marginal-icache"
optimized="$board/$suite/target/marginal-icache-optimized-payload"
for artifacts in "$baseline" "$optimized"; do
  elf="$artifacts/thumbv8m.main-none-eabi/release/stm32u5-$suite"
  python3 -B "$board/aes-gcm-marginal/firmware.py" hardware "$elf" "$artifacts" --check
  arm-none-eabi-objdump -dSC "$elf" > "$artifacts/disassembly.txt"
  arm-none-eabi-nm -nCS "$elf" > "$artifacts/symbols.txt"
  arm-none-eabi-readelf -W -l -S "$elf" > "$artifacts/elf-layout.txt"
done
```

For future operator-authorized captures, use the
[ICACHE evidence procedure](../aes-gcm-marginal/icache.md) and set
`impl=hardware`, `profile=marginal-icache-optimized-payload`, and
`bytes=10092`. Retain the original reviewed capture and its exact
artifacts when available. From the board directory, compare archived
capture directories:

```sh
python3 -B aes-gcm-marginal/compare_payload.py \
  "$baseline_capture" "$optimized_capture" "$optimized_capture/comparison.csv"
```

The comparison exports all 402 matching metric rows. The nominal
throughput is `1216 / C` Mbit/s. The projected 160 MHz throughput
is `1280 / C` Mbit/s and uses frequency scaling alone. The signed
distance from 75 cycles per block is a reference comparison. The
fraction of the original excess removed does not isolate a CPU or
peripheral phase. Physical timing and the unaligned board preflight
remain pending.

## Verification record

The workspace passed formatting, locked all-target check and Clippy,
114 all-target tests, 17 doctests, the strict Rustdoc link check, the
CI Rust line-length check, and the `thumbv6m-none-eabi` check. The
standalone hardware crate passed formatting, 11 host library tests,
host library Clippy, and strict release target Clippy for all four
feature selections. The reviewed baseline, the three current baseline
selections, and the optimized target image built and passed
`firmware.py --check`. Source interleaved disassembly, address-ordered
symbols, ELF layout, linker maps and checksum reports were examined.
The 77 Python unit tests passed. Synthetic CLI captures with the real
ELFs and manifests preserved 187 raw rows and 402 metric rows and
passed source comparison with both accepted baselines. Incorrect
profile pairings were rejected.

A separate host `cargo clippy --lib --tests` attempt also selected the
bare-metal entry binary as a hosted Rust test. That invocation failed
because its panic handler conflicts with the standard host test
harness and it lacked the firmware build ID. The applicable host
library tests and Clippy, and bare-metal binary Clippy, are listed
above. No diagnostic suppressions were added.
