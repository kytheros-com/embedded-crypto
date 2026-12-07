# NUCLEO-U5A5ZJ-Q fast AES-256-GCM benchmark

This standalone Cortex-M33 image compares CPU-driven fast AES with the
[software experiment at nominal 152 MHz](../aes-gcm-benchmark/experimental-152mhz.md).
It uses only public fixtures and produces cycle counts in SRAM. It runs
outside the module and its service interfaces. The design follows the
repository's architecture §§4–5, project scope on implementation
variants, MCL FSM §4.1, and module interfaces §4. The software primitive
serves as an untimed matrix oracle after NIST known-answer checks.

## Hardware design basis

The local documents are under `~/Hardware_Manuals` and identified in
the [board reference catalog](../references.md).

| Reference | Applied rule |
| --- | --- |
| DS13543 Rev. 3 §§3.5, 3.43 and Table 19 | The STM32U5A5 integrates fast AES and SAES. This image uses the fast AES engine for ECB and GCM with a software-written 256-bit key. |
| RM0456 Rev. 7 §§11.8.22, 11.8.30 and 49.4.2 | Enable `RCC_AHB2ENR1.AESEN` (bit 16), read back the clock register, pulse `RCC_AHB2RSTR1.AESRST` (bit 16), and order accesses before writing AES registers. AES is an AHB-clocked peripheral. Register access requires its clock enabled. |
| RM0456 §§49.4.4, 49.4.14–16, Tables 470–473, §§49.7.1–4 | Use `AES_CR.KEYSIZE=1`, `KMOD=0` and `DATATYPE=00`. Convert each group of four bytes to a big-endian numeric word. Write the first word to `KEYR7`, through `KEYR0` in descending order while disabled. Load the 96-bit IV into `IVR3..1` and set `IVR0=2`. Write and read data in message order, first word most significant. |
| RM0456 §§49.4.4, 49.4.10–11 and §49.7.1 | Configure GCM direction at init. Wait for the hash-subkey computation, after which hardware clears `EN`. Feed the AAD in the header phase and then switch to payload. Skip empty domains. Keep `EN` asserted across active phase transitions to finalization. With both domains empty, select and enable final after the init auto-clear. |
| RM0456 §§49.4.4, 49.4.10, 49.4.14 and Table 470 | Zero-pad the final header and payload transfers to 16 bytes. Set `NPBLB` to the number of padding bytes before writing a short encryption payload block. Short decryption inputs contain zero padding on the ciphertext side and use `NPBLB=0`. Retain only the valid output bytes. Supply the final block as two big-endian 64-bit **unpadded bit lengths**, AAD first. Final input bypasses data swapping. |
| RM0456 §§49.4.18, 49.5 and 49.7.1–4, 49.7.17–19 | Bound polling for `KEYVALID` and `CCF`. Feed four 32-bit words per transfer. Read four output words only for ECB, payload and final. Clear completion through `AES_ICR.CCF`; record `AES_SR.RDERR/WRERR` and `AES_ISR.RWEIF/KEIF` on failure. `BUSY` is phase-specific and is not the completion gate. |
| RM0456 §§49.4.10, 49.7.1–2 and §11.8.22 | After final output and completion acknowledgement, disable the engine. Ordinary disable allows key reuse. `AES_CR.IPRST` resets key-relative state with the reset bit held until software clears it. This image uses the separate RCC AES reset before each full setup and on exit, then gates the AES clock. |
| RM0456 §2.2.2 and Table 4, §7.9.13, ES0553 Rev. 6 Table 2 | AES is GTZC-securable when TrustZone is active. The image checks the recorded board profile `TZEN=0` at runtime, uses the ordinary AES mapping, and writes no GTZC or option-byte settings. The reused clock gate requires device 0x481 and revision X (0x3001). |

ES0553 Rev. 6 §2.11.1 describes an SAES backup-register key-loading
restriction. It does not apply to this fast AES software-key path.
The errata does not list a revision X fast AES GCM workaround.
ES0553 §2.2.11 describes an SRAM ECC diagnostic limitation. The benchmark
does not infer RAM integrity from the absence of an ECC flag. The existing
clock sequence and its assumptions remain documented in the software
experiment, including HSI16 tolerance, the regulator and booster, the
prescaler transition, and Flash and SRAM wait states. No DMA, caches,
interrupt-driven AES, key derivation, protected sharing, or suspend
registers are required.

## Correctness and timing boundaries

The acceptance gate checks SP 800-38A §F.1.5 ECB block 1, then NIST CAVP
`gcmEncryptExtIV256.rsp` Count 0 at IVlen 96, Taglen 128 with
(PTlen, AADlen) of (104, 160) and (0, 0), in bits. The partial vector
checks ciphertext, tag, authenticated decryption, and rejection of a
locally altered tag. The same partial vector supplies an independent
expected plaintext, ciphertext and tag for both directions. The NIST
fixtures and provenance are recorded in the [primitive GCM design](../../../crates/cryptographic_primitives/kytheros_aes/GCM.md).

AES calculates tags in both directions. Firmware compares all 16 tag
bytes for decryption before treating the candidate as authenticated.
Staging is private to the experiment and is cleared during normal
matrix processing and when a matrix operation returns failure. No
payload, tag, or key bytes appear in the evidence ABI. The check makes
no compiler-level timing or physical memory scrubbing claim. A fault
can interrupt ordinary cleanup. Only public inputs are suitable.

A failed preflight stops before the first timing window. The matrix uses
the software baseline's public AES key, IV, 0 or 20 AAD bytes, payload
sizes (including 1,500 and 16,384), deterministic payload, and nine raw
samples per descriptor. It verifies every timed result against the
untimed software oracle. The reused DWT timer and SysTick guard use
modular subtraction and rule out zero, disabled DWT, guard wrap and
out-of-range deltas. Changes to clock configuration invalidate the run.

| ID | Window | Software comparison |
| --- | --- | --- |
| 0 | Empty callback with this benchmark's adapter | Local overhead context. Use raw cycles for comparisons. |
| 1 | AES clock enable, peripheral reset, AES-256 setup and writes through `KEYVALID` | Setup cost for the hardware path. Software key expansion measures a different operation. |
| 2 | One AES-256 ECB block with resident key, including enable/disable, I/O and polling | Compare against software category 2 at the operation level. |
| 3 | IV/mode configuration, init and AAD processing | Compare with software categories 8 and 9 together for context. Their timing windows and AAD chunk sizes differ. |
| 4 | Payload phase and transfers, including CPU packing, polling and output copies | Compare with contiguous software categories 10–11 for phase-level cost. Zero bytes measure empty callback handling. This is CPU-driven accelerator service throughput. RM0456 §49.6 Table 476 gives device latency under its own boundaries. |
| 5 | Final phase, tag read and disable, plus software tag comparison for decryption | Compare with software categories 12–13. Implementation and phase-transition costs differ. |
| 6 | Complete GCM with a resident key, including fresh per-message IV/configuration, init, AAD, payload and final | Closest to contiguous software categories 14–15, which reuse an expanded software key. |
| 7 | Category 6 with peripheral reset and key loading inside the window | Closest to contiguous software categories 16–17. |

Encryption oracle tag comparisons, plaintext/ciphertext comparisons,
scratch clearing and evidence writes are outside the windows. Matrix
decrypt comparisons with the expected authentication tag are timed
where the tag is produced. Use category 4 for payload service cycles per
byte, and 6 or 7 for complete-operation cycles per byte. No measured
frequency is available to establish measured bytes per second.

A 7-byte feed can assemble successive 16-byte hardware blocks in
software, then pad once at the end of each domain. Its output appears in
block-sized increments, whereas the existing encryption API returns
ciphertext for each update. The final ciphertext/tag can be equivalent,
but immediate per-call output would require a different design, such as
separate keystream generation and authentication. This version measures
the contiguous interface. Software 7-byte payload rows and standalone
GHASH rows have no matching measurements.

## LEDs and reset evidence

UM2861 §7.5 lists active-high LD1 on PC7 (SB21 closed, SB23 open),
LD2 on PB7 and LD3 on PG2. Check those straps and VDDIO2 SB28/SB29 against
UM2861 Table 9 before a run. DS13543 §3.10 and RM0456 §§10.10.5 and
10.10.16 specify the PG[15:2] isolation and supply monitor. The firmware
sets `IO2SV` only after observing `VDDIO2RDY`; if readiness fails, the
benchmark returns diagnostic status 5 and LD3 may remain isolated.

At nominal reset MSIS 4 MHz, SysTick supplies each 300 ms on and 30 ms
off startup interval. LD2 stays on during execution. After evidence
publication, LD2 switches off. At the nominal benchmark rate, DWT times
LD1 150/850 ms on success or LD3 500/500 ms on detected failure. Early
failures use SysTick when available. The durations depend on oscillator
tolerance, and a failed clock transition or DWT probe can make the
failure cadence approximate. Panic, bus fault, lockup, lost power, or a
failed GPIO supply can prevent visible signaling or evidence publication.

The image saves the full `RCC_CSR` before writing `RMVF` and records
`FLASH_OPTR` read-only. ABI v2 carries the device execution sequence
from a journal in SRAM1. The journal runs after the startup LED
sequence and before clock initialization and all measurement windows.
The [retention report and hardware procedure](retained-counter.md)
document the reset policy, protocol, and limits. The host capture UUID
identifies a capture independently of the device-generated sequence.

## Build and capture ABI

From this directory, run `python3 build.py`. The pinned release build
emits the ELF, linker map, and `target/benchmark-build.json`. The
manifest binds the build ID to the compiler, command, and hashed inputs,
including the shared clock and timing sources. The decoder also checks
the supplied ELF against the manifest digest. Run host tests with
`python3 -m unittest -v` and
`cargo test --lib --target x86_64-unknown-linux-gnu --locked`.

Use `nm -S --defined-only <elf>` to locate the Rust symbol containing
`FAST_AES_RESULTS` in that exact artifact. Capture its entire span after
the terminal LED indication. Preserve raw bytes and the build metadata
even if decoding fails. Record one UUID per observed reset/capture pair,
the SWD transcript, reset action, board ID, LED behavior, and the raw
SHA-256. Use the existing board capture and deployment review process
when a hardware run is separately approved.

```sh
python3 decode.py raw.bin target/benchmark-build.json \
  target/thumbv8m.main-none-eabi/release/stm32u5-fast-aes-gcm-benchmark \
  results.csv --capture-id <operator-recorded-uuid>
```

The SRAM ABI uses 32-bit little-endian words. The ABI v2 header has
76 words followed by 203 records of 13 words each (10,860 bytes).
The decoder also accepts ABI v1 with its 73-word header and no device
sequence. Both formats retain the `FAG1` magic.

| Header words | Fields |
| --- | --- |
| 0–4 | ASCII `FAG1`, ABI version 2, header bytes, record bytes, final `DONE` |
| 5–10 | Allocated record count, status, correctness mask, counter scheme (1) and state, raw reset CSR |
| 11–12 | DEMCR and DWT_CTRL |
| 13–18 | Diagnostic stage, two diagnostic values, PRIMASK, FLASH_OPTR, in-progress or failed sample word index |
| 19–37, 38–56 | Before and after clock snapshots in the software experiment's 19-word order |
| 57–72 | Build ID as 64 ASCII hex bytes |
| 73–74 | Execution sequence, low word then high word |
| 75 | CRC-32/ISO-HDLC of the five little-endian words scheme, state, reset CSR, sequence low, sequence high |

Each record contains operation ID, payload bytes, AAD bytes, decryption
flag and nine raw cycle samples in execution order. Status 0 is success,
1 is timer probe failure, 2 is correctness preflight failure, 3 is matrix
failure, 4 is clock inconsistency, 5 is VDDIO2 not ready, 6 is panic, 7 is
unexpected TZEN, 8 is an invalid or indeterminate counter, and 0x101
through 0x10d are the shared clock stages.
Counter states are 1 (new), 2 (continued), 3 (recovered), and 4
(invalid, with sequence zero). With status 8, diagnostic word 13
identifies conflict (1), exhaustion (2), an unqualified reset with
valid slots (3), unsupported options (4), or missing reset flags (5).
Peripheral stages 1 through 4 include `AES_SR` and `AES_ISR`; bit 7 marks
a timeout. Diagnostic stages 0x100–0x105 identify failed known-answer
assertions. Stage 0x200 identifies a rejected timing sample and its
word index. Stages 0x300 and 0x301 indicate output and tag mismatches.
A failed run can publish DONE with partial records. The decoder verifies
the full matrix, sample range, successful status, clocks, build linkage,
and gate bits before creating a new CSV. It leaves raw input untouched.

## Marginal AES-256-GCM experiment

The optional [marginal timing configuration](../aes-gcm-marginal/README.md)
measures contiguous, block-aligned workloads with zero AAD and exports
SUPERCOP-style and per-interval costs from a separate evidence ABI.

The [ICACHE variant](../aes-gcm-marginal/icache.md) adds a separate
cache-enabled build, validated programming image, and capture comparison.

The [full-block payload optimization](optimized-payload.md) adds an
explicitly selected ICACHE-enabled driver, linked-code comparison,
and paired host analysis.
