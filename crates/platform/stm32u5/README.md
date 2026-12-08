# STM32U5A5 accelerator drivers

`kytheros_stm32u5` is an allocation-free, `no_std` workspace library.
It contains experimental processor-specific AES-256-GCM and SHA-256.
The source drivers were exercised on STM32U5A5ZJ revision X in the
historical benchmark configuration. The extracted library has a linked
[board correctness harness](../../../hardware/NUCLEO-U5A5ZJ-Q/accelerator-check/README.md)
awaiting physical execution. The peripheral configuration and register
assumptions are specific to this target.

| Source at the benchmark tip | Extracted path | Function |
|---|---|---|
| `fast-aes-gcm-benchmark/src/accelerator.rs` | `src/aes_gcm.rs` | Reset, key loading, GCM phases, data transfers and tag calculation |
| `fast-aes-gcm-benchmark/src/payload.rs` | `src/aes_payload.rs` | Outlined full-block and tail handling |
| `hash-sha256-benchmark/src/accelerator.rs` | `src/hash_sha256.rs` | HASH initialization, CPU feed, idle wait, final command and digest extraction |
| `hash-sha256-benchmark/src/packing.rs` | `src/hash_packing.rs` | Fragment packing and testable FIFO credit accounting |

The library uses the existing PACs and Cortex-M synchronization. The
portable crates have no dependency on it. Timing, LEDs, workload
scheduling, benchmarking clock policy, evidence and execution numbering
remain outside the library.

## AES-256-GCM

After taking exclusive control of the peripheral, load the key, call
`start` with a 96-bit IV and the complete AAD, pass the entire payload
once to `payload` using the same direction, then call `finish` with
the exact unpadded AAD and payload byte lengths. Zero lengths are
allowed. Input and output lengths must agree. Both domains are limited
to `u32::MAX / 8` bytes to keep the historical zero high words in
the final length block. Overlarge lengths now return stage `0x303`
instead of truncating. GCM limits, nonce uniqueness and key lifecycle
remain caller responsibilities.

RM0456 Rev. 7 §§49.4.4, 49.4.10–11, 49.4.14–16, 49.5 and 49.7
describe the register and phase protocol. Keys, IV, transfer words,
tags and final length words follow big-endian message order. The
driver uses the selected normal key and software byte conversion.
A short encryption payload sets NPBLB. A short decryption payload
uses zero padding on the ciphertext side. In both cases only the
valid bytes reach the destination. Each block transfer completes,
acknowledges CCF, and checks both status registers before publishing
its bytes. Earlier blocks may already be present when a later transfer
fails. Recovery requires abandoning the affected message and following
the platform's reset and key reload policy.

For decryption, `payload` writes unauthenticated candidate plaintext.
`finish` returns the calculated tag. The caller must verify the full
tag and keep all candidates in protected quarantine until the MCL
authorizes release. The interface performs neither that release gate
nor zeroization. The XOR-accumulating tag comparison is retained for
caller use, with no added side-channel claim.

## SHA-256

Call `Engine::start(true)` to enable the HASH clock and reset before
initialization, or `start(false)` to begin a new digest with a clock
already enabled. Call `Message::update` for successive byte fragments
and consume the message with `finish`. `Engine::stop` resets and gates
the clock. An update or finalization failure invalidates the message.
Apply the platform's recovery policy before reuse.

RM0456 Rev. 7 §§51.4.4–8 and 51.6 describe the FIFO and finalization
protocol. Fragment packing uses little-endian numeric transfer words
with the peripheral byte swap enabled. Reset initialization grants 17
writes, including the look-ahead word. The bounded DINIS/BUSY wait
grants 16 new writes when credits are exhausted. Finalization encodes
valid bits in the last partial word before a separate DCAL access,
then waits for completion and returns the digest in big-endian byte
order. The HASH protocol is independent of the AES transfer loop.

## Platform and integration requirements

The caller controls RCC and reset authority, uses the correct
STM32U5A5 register mapping and enables accessible privileged execution.
The historical board profile uses TZEN clear. The library has no
clock-tree setup policy. Both drivers require uninterrupted peripheral
ownership across each operation and exclusion of competing DMA, IRQ,
or other software access. Shared Rust references do not implement
peripheral serialization. Poll limits are iteration limits. Bus faults
or a stalled access require platform-level handling.

Byte buffers may be unaligned. Linked builds may use single-word
unaligned accesses on normal RAM. Review processor alignment trapping,
memory attributes, register access widths and placement for each
application. The linked harness uses normal SRAM1 under the existing
reset profile.

The MCL/PIL integration still needs decisions on ownership, privilege
and security attribution, fault handoff and reset/clock authority, SSP
and context lifecycle, output inhibition, authenticated-decryption
quarantine and zeroization. This library implements peripheral
operations and does not establish module isolation, secure erasure or
validation status.
