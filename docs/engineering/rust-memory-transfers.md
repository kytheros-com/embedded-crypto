# Rust memory transfers in embedded cryptographic implementations

**Engineering guidance — 2026-12-07**

## Scope

These recommendations derive from the STM32U5A5 CPU-driven AES-256-GCM experiments. They are review guidance, not unconditional coding rules or guarantees about compiler output. Correctness, isolation, fault detection, and maintainability take precedence over performance.

## Experimental evidence

The NUCLEO-U5A5ZJ-Q (revision X) operated at nominal 152 MHz, with a 1:1 CPU/AHB clock ratio, four Flash wait states, no DMA, and Flash prefetch disabled. The pinned Rust 1.98.1 release configuration used optimization level 3, fat LTO, and one code-generation unit, targeting `thumbv8m.main-none-eabi`. The marginal workload used block-aligned payloads through 16 KiB, no AAD, a 256-bit key, a 96-bit IV, and a 128-bit tag.

| Driver configuration | Encryption cycles/block | Decryption cycles/block |
|---|---:|---:|
| Original, ICACHE disabled | 491 | 486 |
| Original, two-way ICACHE enabled | 313 | 311 |
| Fixed-block restructuring, two-way ICACHE enabled | 142 | 142 |

The board operator reported that the last configuration achieved 8.875 cycles/byte in all three marginal timing windows, corresponding to 137.01 Mbit/s at nominal 152 MHz. The 160 MHz value of 144.23 Mbit/s is a projection, not a measurement. ST's 75-cycle payload processing reference (RM0456 Rev. 7, §49.6, Table 476) is not an end-to-end throughput guarantee. Differences in linker placement and untimed preflight also limit strict causal attribution.

In the linked Cortex-M33 images for this compiler, target and memory profile, the original loop invoked a generic memory-copy routine twice per complete 16-byte block, zeroed an input temporary, and staged output in stack memory. The optimized loop had no copy or clear calls, temporary-buffer initialization, or per-block spills/reloads. It used direct word loads and stores and eight REV instructions while preserving peripheral transfer order and error checks. The successful continuing iteration comprised 51 Thumb instructions with one poll, plus nine per additional poll; instruction counts are not cycle counts. The outlined full-block helper saved 36 bytes of registers, compared with the original payload routine's 128-byte frame, excluding nested copy calls.

## Recommended practices

### 1. Encode real dimensions in types

Use fixed-size references and arrays for naturally fixed-dimensional objects: AES blocks, SHA message blocks, keys, IVs, digests, and field elements. A byte slice remains suitable at variable-length interfaces. Validate its length before establishing an internal typed invariant. Do not remove deliberate fault-detection redundancy.

### 2. Separate full-block and residual processing

After validating compatible lengths, partition slices with `as_chunks::<N>()` and `as_chunks_mut::<N>()`. Keep padding, truncation, and partial-block decisions outside the regular loop where semantics permit. Validate the required lengths before paired traversal. Once equal lengths are established, `zip` is appropriate. Test empty, partial, exact-block, multi-block, and maximum-size cases.

### 3. Express conversion directly

For a complete AES block, a safe formulation that generated efficient code in the experiment was:

```rust
fn input_words(block: &[u8; 16]) -> [u32; 4] {
    let (words, _) = block.as_chunks::<4>();
    core::array::from_fn(|i| u32::from_be_bytes(words[i]))
}

fn output_words(block: &mut [u8; 16], words: [u32; 4]) {
    for (chunk, word) in block.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *chunk = word.to_be_bytes();
    }
}
```

Avoid staging memory solely for conversion when direct conversion suffices. Do not assume that fixed-size copies always inline or that every slice copy is inefficient. Inspect the executable. Retain any staging required for authentication, isolation, integrity verification, fault recovery, output inhibition, or zeroization.

### 4. Treat alignment independently from size

`[u8; N]` has byte alignment. Use explicit aligned storage or word-oriented types only where the interface actually guarantees that alignment. The tested Cortex-M33 code used ordinary unaligned-capable word loads and stores to normal SRAM with alignment trapping disabled. This is not permission to assume unaligned accesses are legal for arbitrary platforms, memory attributes, instruction forms, or PIL configurations. Test permitted alignments and reconcile target compiler assumptions with platform fault policy. Do not add unsafe pointer casts to circumvent alignment constraints.

### 5. Use function boundaries deliberately

Inlining may eliminate calls but increase live ranges, register pressure, and spills. In the AES experiment, outlining the tail and then the full-block loop helped; paired `split_first` traversal eliminated the remaining spills. The full-block helper was called once per message, not once per block. Select `inline` or `inline(never)` based on inspected code and measured behavior, not blanket policy.

### 6. Prefer safe Rust and appropriate peripheral abstractions

The peripheral access abstraction compiled to direct volatile register operations. Retain safe Rust, explicit endian conversions, bounded completion polling, and checked output publication. Do not replace volatile peripheral access with ordinary memory operations, relax acknowledgement ordering, or remove error checks merely for speed. Target-specific unsafe mechanisms require separate justification and review.

### 7. Verify the linked executable and benchmark representative workloads

Inspect hot paths for unexpected memcpy/memclr calls, temporary storage, spills, bounds checks, and instruction scheduling. Inspect assurance-critical paths for secret-dependent control flow and memory accesses, required zeroization, volatile ordering, and fault transitions. Disassembly inspection is evidence, not a complete constant-time or fault-resistance proof. Repeat relevant inspections when source, toolchain, target, or build configuration changes. Preserve both finite-message costs and marginal slopes; do not present marginal rates as complete module throughput.

## Application to module architecture

- **Portable primitives:** establish mathematical dimensions at internal interfaces; review existing kernels without speculative rewrites.
- **Platform-specific primitives/PIL:** preserve controlled alignment, memory attributes, access widths, peripheral ownership, and fault behavior. Keep device-specific register code out of portable software crates.
- **MCL and mailboxes:** retain required copies across trust boundaries, synchronization, integrity validation, quarantine of unauthenticated plaintext, output inhibition, and zeroization. Optimize only copies that are redundant under the approved security model. Avoid treating per-block peripheral success as message authentication.

## Provenance and reproducibility

- Original marginal benchmark: commit `495c85549873d9a9e2b9a917beac07e16fd39d5d`.
- [ICACHE experiment](https://github.com/kytheros-com/embedded-crypto/blob/7056a1d0542e99ab43a5bda8a6c71dd493950046/hardware/NUCLEO-U5A5ZJ-Q/aes-gcm-marginal/icache.md).
- [Optimized source and static verification](https://github.com/kytheros-com/embedded-crypto/blob/1b41a770c912df71d1f7f98f11793652462d9c74/hardware/NUCLEO-U5A5ZJ-Q/fast-aes-gcm-benchmark/optimized-payload.md).
- [Optimized payload implementation](https://github.com/kytheros-com/embedded-crypto/blob/1b41a770c912df71d1f7f98f11793652462d9c74/hardware/NUCLEO-U5A5ZJ-Q/fast-aes-gcm-benchmark/src/payload.rs).
- Optimized physical capture UUID: `1ebafca6-af07-4bd3-842b-8d2f5209a425`.
- Capture SHA-256 reported in decoded evidence: `95d7a370473def7ddf6528fd1c2c8384649ed5728042f2759d013994c6436b2e`.
- Build ID: `f9e763c566fe632e659c2cf3ec4696a385302d3569471cdf3f7eeb670ad80ac4`.
- Operator-reported ELF SHA-256: `7199fa03c5067b008b2f0ab584beb01e6e1c059b093eaed59a27e8a24721837b`.

Preserve the exact historical source revisions and capture provenance. The original binary evidence was not independently replayed for this consolidation. The numerical evidence above describes benchmark executables, not an independently measured integrated module. Further optimization is deferred pending a demonstrated need.
