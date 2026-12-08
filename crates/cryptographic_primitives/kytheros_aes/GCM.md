# Incremental GHASH and AES-256-GCM

The implementation follows SP 800-38D (November 2007), §§5.2, 6 and 7, with
the existing FIPS 197 (May 2023) block primitive. This profile accepts
AES-256 keys, 96-bit IVs, 128-bit tags and byte-aligned AAD and payload. The
2007 document assigns multiplication to §6.3, GHASH to §6.4 and GCTR to
§6.5. §8 governs IV uniqueness, Appendix B discusses authentication
assurance, and Appendix C sets conditions on short tags. The NIST second
pre-draft consultation asks which tag sizes of at least 96 bits to retain
and proposes a separate wider-block mode. This implementation uses the
published 2007 baseline.
[SP 800-38D](https://doi.org/10.6028/NIST.SP.800-38D).
[FIPS 197](https://doi.org/10.6028/NIST.FIPS.197-upd1).
[NIST second pre-draft consultation](https://csrc.nist.gov/pubs/sp/800/38/d/r1/2prd).

## GHASH and counter processing

SP 800-38D §6.3 numbers field coefficients from the first serialized bit.
The most significant bit of byte 0 is the constant coefficient, so the
identity is `80 00 … 00`. Limbs are four big-endian `u32` words in wire
order. Shifting the whole value right by one multiplies by x and the
outgoing bit selects the reduction constant `e1 00 … 00`, representing
the modulus x^128 + x^7 + x^2 + x + 1 with its leading term omitted.

Multiplication evaluates 32 nibbles from highest to lowest polynomial
degree using Horner's rule. Each step shifts the accumulator by four
field degrees, reduces the outgoing nibble with four fixed XOR shifts,
and selects four multiples of H with masks. The operation always
accesses every multiple at a fixed index. The standalone multiplier
builds these four values per call. Incremental GHASH builds them once.
The accumulator update is (Y XOR block) times H (§6.4, Algorithm 2).
`update` buffers a partial block. `pad_domain` absorbs it with zero
padding, and aligned domains add no padding block. `finalize` consumes the
GHASH value and pads a remaining partial block.

For GCM initialization, one paired AES call computes H = AES(0) and
AES(J0), where J0 = IV || 00000001 (§7.1, steps 1–2). The counter
begins at 2 and increments the final 32 bits in big-endian order
(§6.2). GCTR uses two lanes for full pairs and for a full block followed
by a partial block. Remaining keystream bytes carry across calls.
Encryption hashes the resulting ciphertext. Decryption hashes the
input ciphertext before writing provisional bytes. The tag is the
final GHASH result XOR AES(J0) (§7.1, steps 5–6, §7.2, steps 6–7).

## State and ownership

| API | Ownership and result |
| --- | --- |
| `Encryptor::new` | Borrows an expanded AES key and copies the IV |
| `update_aad` | Borrows internal AAD for the duration of the call |
| `encrypt_in_place` | Overwrites internal plaintext with ciphertext |
| `decrypt_into_quarantine` | Reads ciphertext and writes provisional bytes into a same-length protected slice |
| Encryption `finalize` | Returns the complete 16-byte tag |
| Decryption `finalize` | Returns a single success or failure result |

Operations begin in AAD. The first nonempty payload update pads AAD and
enters Payload. Empty payload updates preserve the active phase. All AAD
updates after that transition are rejected, including empty updates.
Finalization closes the remaining domain and absorbs two unsigned
64-bit big-endian bit lengths, AAD first. This works for empty and
AAD-only messages. Finalized and Failed are terminal. A malformed update
on an active operation fails it before that update writes any payload
bytes. A tag mismatch produces `AuthenticationFailed` and fails the
operation. The borrowed AES context survives these errors.

Plaintext quarantine is the responsibility of the MCL. Every provisional
byte must remain externally inaccessible and unavailable for authenticated
use until successful tag verification and MCL authorization. The MCL must
discard and securely invalidate all provisional output on failure.
The primitive cannot enforce MPU permissions, control publication, or
guarantee memory erasure. Its caller supplies protected working copies,
keeps authoritative state and key/IV metadata, and performs request
validation before accepting a service operation. This design follows
workbook entries ALG-002 and S-013 and the existing commit and publication
contract.
[Module interfaces](../../../docs/design/module-interfaces.md).
[MCL state machine](../../../docs/design/mcl-fsm.md).

**The caller must enforce IV uniqueness for each encryption key** and
apply the module's message, invocation and verification-attempt limits.
The primitive enforces the §5.2.1.1 limits of 2^36 − 32 payload bytes and
floor((2^64 − 1)/8) AAD bytes for byte-aligned data. Checked additions
preflight lengths. A separate preflight subtracts any available keystream
bytes, rounds up the bytes requiring fresh blocks, and checks the last
counter plus that block count against `u32::MAX`. Payload counter values
2 through 0xffffffff are usable once each. The portable limits leave
bounded quarantine sizing to the MCL.

## Verification evidence

- GHASH compares the optimized multiplier to an independent bit-serial
  SP 800-38D Algorithm 1 oracle for all 16,384 pairs of field basis vectors
  and 256 deterministic algebraic cases. The padding tests exercise every
  two-way split of every prefix through 65 bytes, with an explicit domain
  boundary, repeated padding and empty updates.
- CAVS 14.0 records come from `gcmEncryptExtIV256.rsp` and
  `gcmDecrypt256.rsp`. The fixture retains PTlen, AADlen and Count plus the
  values for each record. It selects the first encryption, first successful
  decryption and first failed decryption for each of the 25 length pairs.
  Payload lengths are 0, 13, 16, 32 and 51 bytes. AAD lengths are 0, 16,
  20, 48 and 90 bytes. All records use 256/96/128-bit key/IV/tag sizes.
  The extraction script checks the pinned archive SHA-256 and regenerates
  the checked-in fixture.
  [NIST CAVP archive](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/mac/gcmtestvectors.zip).
- Every selected vector runs with 100 independent AAD/payload partition
  combinations drawn from empty, bytewise, and splits at 1, 15, 16, 17, 31,
  32, 33 and 64 bytes. The tests check ciphertext, provisional plaintext on
  valid cases, tags and rejection. The independent oracle constructs GCTR
  and the GHASH domains directly with scalar AES and scalar multiplication.
  It checks the 50 successful records plus 130 seeded local messages, including 17- and
  1025-byte payloads exercised at every listed split.
- Negative tests change ciphertext, AAD, IV, lengths, every tag position
  individually and every tag bit together. State tests cover terminal
  outcomes, empty updates, late AAD, malformed output lengths, and
  preflight checks at numerical limits using private test fixtures.

To reproduce the exact vector extraction, download the linked archive and run

```sh
cd crates/cryptographic_primitives/kytheros_aes
python3 tests/fixtures/extract_gcm.py /path/to/gcmtestvectors.zip |
  diff - tests/fixtures/gcm256.txt
```

Pinned archive SHA-256
`f9fc479e134cde2980b3bb7cddbcb567b2cd96fd753835243ed067699f26a023`.

## Machine-code review and memory

Rust 1.98.1 (`48a229cea`, LLVM 22.1.8), default workspace release
optimization level 3, no workspace LTO. Reviewed the bare-metal
`thumbv8m.main-none-eabi` Cortex-M33 build. Also checked the x86-64
release GHASH multiplication and tag comparison.

```sh
cargo rustc -p kytheros_aes --lib --release --locked \
  --target thumbv8m.main-none-eabi -- -C target-cpu=cortex-m33 --emit=asm
arm-none-eabi-objdump -dr --demangle \
  target/thumbv8m.main-none-eabi/release/deps/libkytheros_aes-*.rlib
cargo rustc -p kytheros_aes --lib --release --locked -- --emit=asm
```

The initial Cortex-M33 build converted GHASH masks to branches and
conditional loads. The production build uses `core::hint::black_box`
on Boolean selection masks. Inspection of `product` found fixed loads
of H multiples and stack slots, shift/XOR reduction, and only fixed loop
branches. `Ghash::new`, absorption and padding use fixed secret-data
accesses with public buffering indices. The counter path uses public
lengths, remaining bytes, phase and counter values for its branches and
addresses. `Operation::tag` branches on public phase and partial-block
length. The tag comparison reads all 16 bytes and reduces the whole
difference before the caller branches on authentication. x86-64 emitted
a full-width equality comparison and mask reduction. This evidence depends
on the selected compiler and flags. The optimization barrier supplies
no language-level constant-time guarantee.

The Cortex-M33 build includes fixed-offset spills of GHASH state and key
multiples, and runtime copy and clear helpers driven by public lengths.
Range and checked-add panic paths protect internal invariants. The
archive review excludes the linked helper implementations. Review the
final firmware with its linker and alignment settings before deployment.

| State | x86-64 | Cortex-M33 |
| --- | ---: | ---: |
| Expanded AES context, borrowed by each operation | 480 B | 480 B |
| Incremental GHASH | 104 B | 100 B |
| Either GCM operation | 192 B | 176 B |

GHASH contains 64 bytes of H multiples, a 16-byte accumulator, a
16-byte partial block, and its used length. GCM adds a shared reference
to the expanded AES key, 64-bit AAD and payload counts, a 16-byte tag
mask, 12 IV bytes, a 32-bit counter, a 16-byte keystream block with its
remaining-byte count, and a phase. Direction is expressed by the public
wrapper type. These sizes include padding and exclude the caller's
message buffers. The MCL retains those buffers separately.

The release Cortex-M33 direct frames are 164 bytes for GHASH multiplication,
56 for GHASH update, 136 for counter XOR, 104 for tag construction and
16 for comparing the tags. The longest inspected initialization and
payload chains each reach approximately 436 bytes through AES.
Decryption finalization reaches approximately 388 bytes through GHASH.
These static estimates count saved registers and local stack allocation.
They exclude caller frames, runtime memory helpers and interrupts.
Secret-derived state may persist in stack slots, registers and
compiler-generated copies. Secure erasure, physical side-channel and
fault-injection behavior await platform-specific work and review.

## Host measurements

```sh
cargo run --release --locked -p kytheros_aes --example gcm_benchmark
```

One x86-64 Intel Xeon 2.20 GHz run measured 1.09 µs for AES expansion,
0.72 µs for one AES block and 0.66 µs for a pair. The nibble multiplier
took 0.227 µs versus 0.331 µs for the straightforward 32-bit bit-serial
benchmark baseline. On long updates AES was the larger of the two direct
costs per block. Initialization was 0.71 µs, finalization of an empty
message 0.26 µs, and the complete empty operation 1.00 µs.
The timings use public synthetic inputs. The update/finalize measurements
prepare contexts outside the timed batch. Complete operations include
GCM initialization and use an existing expanded AES key. The harness
reports ns/op, B/s and decimal Mbps. Each table cell gives µs/op, decimal MB/s, and Mbps
for the same run. Complete operations with 7-byte updates use only one
AES lane for each new counter block, reducing effective throughput.

**0 bytes of AAD**

| Payload (B) | GHASH | Encrypt | Decrypt + verify | Complete | Complete, 7 B chunks |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 0.89 / 71.76 / 574.1 | 2.66 / 24.05 / 192.4 | 2.53 / 25.34 / 202.8 | 3.32 / 19.27 / 154.1 | 4.95 / 12.92 / 103.3 |
| 128 | 1.70 / 75.10 / 600.8 | 4.77 / 26.84 / 214.7 | 4.75 / 26.97 / 215.8 | 5.38 / 23.77 / 190.2 | 8.67 / 14.76 / 118.1 |
| 256 | 3.45 / 74.23 / 593.9 | 9.07 / 28.23 / 225.9 | 9.07 / 28.23 / 225.9 | 9.59 / 26.69 / 213.5 | 16.23 / 15.77 / 126.2 |
| 512 | 6.91 / 74.12 / 593.0 | 17.82 / 28.73 / 229.9 | 17.92 / 28.57 / 228.6 | 18.50 / 27.67 / 221.4 | 31.87 / 16.07 / 128.5 |
| 1024 | 13.92 / 73.58 / 588.6 | 35.60 / 28.76 / 230.1 | 35.08 / 29.19 / 233.5 | 37.01 / 27.67 / 221.3 | 61.68 / 16.60 / 132.8 |
| 1500 | 20.41 / 73.48 / 587.8 | 51.25 / 29.27 / 234.1 | 52.25 / 28.71 / 229.7 | 52.37 / 28.64 / 229.1 | 90.86 / 16.51 / 132.1 |
| 4096 | 55.86 / 73.33 / 586.6 | 141.32 / 28.98 / 231.9 | 142.97 / 28.65 / 229.2 | 145.94 / 28.07 / 224.5 | 251.58 / 16.28 / 130.2 |
| 16384 | 232.94 / 70.34 / 562.7 | 585.50 / 27.98 / 223.9 | 560.53 / 29.23 / 233.8 | 561.73 / 29.17 / 233.3 | 985.02 / 16.63 / 133.1 |

**20 bytes of AAD**

| Payload (B) | GHASH | Encrypt | Decrypt + verify | Complete | Complete, 7 B chunks |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 0.89 / 71.76 / 574.1 | 2.94 / 21.76 / 174.1 | 2.98 / 21.45 / 171.6 | 3.68 / 17.38 / 139.0 | 5.28 / 12.13 / 97.0 |
| 128 | 1.70 / 75.10 / 600.8 | 5.22 / 24.53 / 196.2 | 5.22 / 24.51 / 196.1 | 5.80 / 22.07 / 176.5 | 9.07 / 14.12 / 113.0 |
| 256 | 3.45 / 74.23 / 593.9 | 9.64 / 26.55 / 212.4 | 9.65 / 26.54 / 212.3 | 10.30 / 24.85 / 198.8 | 17.06 / 15.00 / 120.0 |
| 512 | 6.91 / 74.12 / 593.0 | 18.21 / 28.12 / 225.0 | 18.67 / 27.42 / 219.4 | 19.20 / 26.67 / 213.4 | 32.30 / 15.85 / 126.8 |
| 1024 | 13.92 / 73.58 / 588.6 | 35.77 / 28.62 / 229.0 | 36.06 / 28.39 / 227.2 | 36.87 / 27.78 / 222.2 | 62.73 / 16.32 / 130.6 |
| 1500 | 20.41 / 73.48 / 587.8 | 52.25 / 28.71 / 229.7 | 52.44 / 28.61 / 228.8 | 52.48 / 28.58 / 228.6 | 91.58 / 16.38 / 131.0 |
| 4096 | 55.86 / 73.33 / 586.6 | 142.04 / 28.84 / 230.7 | 140.91 / 29.07 / 232.6 | 141.80 / 28.89 / 231.1 | 246.04 / 16.65 / 133.2 |
| 16384 | 232.94 / 70.34 / 562.7 | 558.91 / 29.31 / 234.5 | 556.64 / 29.43 / 235.5 | 560.71 / 29.22 / 233.8 | 1070.53 / 15.30 / 122.4 |

For physical benchmarking, use the reviewed linked Cortex-M33 image on
the intended STM32U5A5ZJ. Measure cycles for key expansion, AES pairs,
GHASH, GCM initialization, streaming and finalization separately. Record
clock and memory placement, verify stack high-water marks, and use the
same AAD, payload and chunk partitions for the hardware comparison.
The host measurements do not characterize target cycles or power.

