# Software AES-256 block encryption

See [incremental GHASH and AES-256-GCM](GCM.md) for the mode API, quarantine
contract, algorithmic bounds, and verification evidence. Measurements
below refer to the original AES block-only build.

`kytheros_aes` implements forward AES-256 on 16-byte blocks using safe Rust,
`no_std` and fixed-size storage. The crate has zero dependencies. It implements
the primitive boundary described in [module interfaces](../../../docs/design/module-interfaces.md).
This implements the forward AES primitive portion of workbook requirement
ALG-002. The assurance workbook remains the controlling planning record.

## Representation and rounds

| Operation | FIPS 197 (May 2023) |
| --- | --- |
| State bytes and polynomial coefficients | §§3.2, 3.4, Eqs. (3.1), (3.6)–(3.7) |
| Field doubling | §4.2, Eqs. (4.5)–(4.6) |
| Encryption, 14 rounds | §5.1, Algorithm 1 |
| SubBytes | §5.1.1, Eq. (5.2) |
| ShiftRows | §5.1.2, Eqs. (5.5)–(5.6) |
| MixColumns | §5.1.3, Eqs. (5.7)–(5.8) |
| AddRoundKey | §5.1.4, Eq. (5.9) |
| Key expansion | §5.2, Algorithm 2, Table 5 and Eqs. (5.10)–(5.11) |

[Normative specification](https://doi.org/10.6028/NIST.FIPS.197-upd1).

Eight 32-bit planes hold both blocks. Plane `p` contains byte bit `7 - p`.
Within each plane, bit `8*r + 7 - 2*c - lane` holds row `r`, column `c`,
and block lane 0 or 1. The transpose starts with little-endian loads of each
four-byte column and interleaves the two input blocks. The inverse transpose
restores the external FIPS column order.

Let S be ShiftRows and M be MixColumns. At even round boundaries the planes
encode the FIPS state. At odd boundaries they encode S⁻¹ of that state.
SubBytes commutes with S. The first round in each pair applies S⁻¹ M S
through a row rotation that adjusts the column by one for each row step.
The second applies S² to restore the FIPS column layout and then applies M
with a plain row rotation. Round 14 omits M. Both maps evaluate the same
field expression using their respective row rotations. Two MixColumns
variants and one S² per pair keep the representation cycle short enough
to review directly. The fully fixsliced design uses four variants and
absorbs the remaining row permutations into the representation.

The key schedule keeps a 32-byte rolling window of eight consecutive FIPS
words plus a four-byte temporary word. It packs each 16-byte round key
twice, once per lane, and applies S⁻¹ to odd round keys. The 15 round keys
are stored in consumption order, with the initial whitening key at
index 0. All four S-box output complements are applied inside the circuit.
The packed keys therefore represent the unmodified FIPS round-key values
under their respective permutations.

## API, memory and ownership

- `Aes256::new` borrows 32 bytes and returns an expanded context. Expansion uses
  a 32-byte packed SubWord buffer and ordinary temporary values. The context
  and expanded schedule each measure 480 bytes, sharing the same storage.
- `encrypt_block` and `encrypt_blocks` borrow a reusable context and overwrite
  caller-owned 16-byte block arrays. The native granularity is two independent
  blocks under one key. The one-block entry supplies a 16-byte zero dummy.
  Neither entry expands the key.
- Encryption uses a 32-byte packed state. MixColumns uses two logical
  32-byte intermediate arrays. The compiler can split them across registers
  and stack slots. The measured frames below include compiler temporaries
  and spills. The crate needs no static mutable buffer or caller scratch.
- The context is movable and shareable (`Send + Sync`) and has no derived
  formatting, serialization, cloning or copying interface. Caller storage,
  the context, temporaries and compiler-generated copies may hold secrets;
  ordinary Rust destruction provides no secure erasure guarantee. MCL/PIL
  integration must account for all these storage locations.

## Source provenance

The design follows Adomnicai and Peyrin, *Fixslicing AES-like Ciphers*,
§3 and Figure 8. The published two-block C and Cortex-M assembly serve as
the performance reference. The Rust design uses an explicit FIPS rolling key
schedule, a loop over round pairs and a common algebraic MixColumns formula.
[Paper](https://doi.org/10.46586/tches.v2021.i1.402-425).

MIT-licensed adaptations come from `opt32/fixslicing/aes_encrypt.c`,
`aes_keyschedule.c` and `internal-aes.h` at revision
`368cb107c2bda158a277cd34b77d1d5a1c4d6e4b`. They include the packing
transpose, key and state row permutations, and the Boyar–Peralta–Calik S-box.
The Rust transpose uses fixed groups and explicit endian conversion, the row
permutations use safe word operations, and the circuit restores the four
output complements that upstream folds into the keys. Upstream source-level
attribution and the MIT terms accompany these adaptations. The surrounding
crate uses the workspace Apache-2.0 license.
[Upstream revision](https://github.com/aadomn/aes/tree/368cb107c2bda158a277cd34b77d1d5a1c4d6e4b).
[MIT terms](LICENSE-MIT).

## Verification

- The independent test oracle uses polynomial long division modulo
  `x^8 + x^4 + x^3 + x + 1`, inversion by exponentiation to 254, and the
  FIPS affine map. Tests check the permutation and compare every possible byte
  in each of the 32 packed positions. Basis, complemented, alternating and
  seeded pseudorandom inputs also check packing and the Boolean network.
- The 256 single-bit state basis vectors check the documented plane mapping,
  inverse conversion, row permutations and both MixColumns maps against
  scalar matrix multiplication. The maps are linear, so agreement on the
  basis determines agreement on their full input space.
- The schedule test checks all 60 words from Appendix A.3, including Rcon
  and both nonlinear expansion positions. The cipher test checks every
  post-AddRoundKey boundary for the first block of NIST AES_Core256 and verifies
  that the 15 boundaries occur exactly once in order. Public API tests use
  all four SP 800-38A F.1.5 blocks, the original FIPS 197 C.3 cipher example,
  and two published CAVS 11.1 records with all-zero and all-ones plaintext.
  The records are `ECBVarKey256.rsp` [ENCRYPT] COUNT 0 and
  `ECBVarTxt256.rsp` [ENCRYPT] COUNT 127. The downloaded archive has SHA-256
  `a203b16c9246b2ebae31dee5de21a606be80cf78ceabaca37150236fa098eb60`.
  [NIST KAT_AES.zip](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/aes/KAT_AES.zip).
  [Appendix A.3](https://doi.org/10.6028/NIST.FIPS.197-upd1).
  [AES_Core256](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Standards-and-Guidelines/documents/examples/AES_Core256.pdf).
  [SP 800-38A F.1.5](https://nvlpubs.nist.gov/nistpubs/legacy/sp/nistspecialpublication800-38a.pdf#page=33).
  [FIPS 197 (2001) C.3](https://csrc.nist.gov/files/pubs/fips/197/final/docs/fips-197.pdf#page=46).
- Scalar encryption comparisons use 256 deterministic keys and 512
  plaintext pairs. Each pair is checked through both APIs and with the lanes
  swapped. Complementing either input independently checks that the other
  output is unchanged. The locally generated set includes all-zero blocks,
  all repeated-byte values and pseudorandom blocks.

### Cortex-M33 code generation review

Build with Rust 1.98.1 (`48a229cea`, LLVM 22.1.8), default workspace dev
(`opt-level=0`) and release (`opt-level=3`) profiles, no workspace LTO:

```sh
for profile in dev release; do
  cargo rustc -p kytheros_aes --lib --locked \
    --target thumbv8m.main-none-eabi --profile "$profile" \
    -- -C target-cpu=cortex-m33 --emit=asm
done
arm-none-eabi-objdump -dr --demangle \
  target/thumbv8m.main-none-eabi/release/deps/libkytheros_aes-*.rlib
```

The review covered the constructor, SubWord, both public encryption
functions, the packed round driver, packing and unpacking, the Boolean
circuit, the two MixColumns variants, and the key and state row permutations.
In release, the transposes and linear maps inline into their callers.
SubBytes and SubWord have straight-line instruction sequences. The
conditional branches in the optimized constructor and encryption are driven
by public round or loop state. The inspected release paths showed fixed
shifts and rotates, fixed or publicly indexed loads and stores, and no
secret-dependent branches or arithmetic helper calls. Construction emits
fixed-length `__aeabi_memclr4` and `__aeabi_memcpy4` calls for the 480-byte
schedule. Dev retains iterator, copy and bounds-check code, with branches
on loop indices, iterator state and bounds in the inspected functions.
The linked helper implementations and final firmware were outside this
object-code review.

| Function | Direct dev frame | Direct release frame |
| --- | ---: | ---: |
| `Aes256::new` | 1392 B | 624 B |
| `encrypt_block` | 32 B | 24 B |
| `encrypt_blocks` | 72 B | 168 B |
| Packed round driver | 136 B | inlined |
| `sub_word` | 416 B | 72 B |
| `sub_bytes` | 84 B | 108 B |
| Either MixColumns variant | 704 B | inlined |

The table counts saved registers and local SP allocation per function and
excludes callees. The release encryption chain uses 276 B for a pair or
300 B for a single block through SubBytes. The constructor chain reaches
804 B through SubWord and SubBytes, excluding the caller's context storage.
This build holds a temporary expanded schedule before copying it to the
return slot, and SubBytes and its callers spill secret-derived values at
fixed stack offsets. The release archive reports 3496 B in the object
`text` column and zero data and BSS. Linker settings can change those sizes.
Cortex-M33 code generation can use word loads and stores on byte arrays
with alignment of one. Firmware must support those accesses in normal
memory or rebuild and review with strict alignment for its platform policy.

These observations cover the listed builds. A final linked-image review
is needed for integration, where compiler flags, alignment policy and
stack budget are known. Timing, power, EM and fault resistance remain
unmeasured. This is an unmasked implementation and awaits independent
engineering review.

### Host benchmark

```sh
cargo run -p kytheros_aes --release --locked --example host_benchmark
```

The harness measures key expansion, one block, two blocks, and steady-state
batches of 64 blocks under one preexpanded key. It uses public synthetic
inputs and `black_box`. One x86-64 run measured 1.02 µs per expansion,
0.58 µs for either entry-point call, and 52.8 MiB/s for the 64-block
batch test. The run is a host measurement. Cortex-M33 cycles and
STM32 hardware comparisons remain separate measurement work.
