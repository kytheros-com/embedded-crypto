# SHA-3 and SHAKE sponge verification

## Baseline and design

FIPS 202 (August 2015) is normative. This work uses §3.1 and Appendix
A.2 for canonical bit/byte mapping, §4 Algorithm 8 for the sponge,
§5.1 Algorithm 9 for padding, and §§5.2 and 6.1–6.2 for the six supported
instances. NIST’s published erratum is confined to non-normative
Appendix B, Algorithm 10, step 1. The iteration bound is `0 ≤ i < 2m`.
The production sponge uses the normative definitions and does not use
Algorithm 10. [FIPS 202 and erratum](https://csrc.nist.gov/pubs/fips/202/final)

The public interfaces, rate/capacity parameters, bit spans and ownership
rules are summarized in the [crate README](../../crates/cryptographic_primitives/kytheros_sha3/README.md).
The permutation and its independent evidence are retained as reviewed.
The MCL owns authoritative contexts, service lifecycle and result
publication. The PIL supplies isolation and erasure with MCL coordination.
The primitive owns computation over one authorized working context.
The architecture, project scope, FSM and interfaces informed this design.
The CMVP workbook remains the assurance planning baseline. [Permutation
evidence](keccak-f1600-verification.md) · [Architecture](../assurance/architecture.md)
· [Project scope](../assurance/project-scope.md) · [MCL FSM](../design/mcl-fsm.md)
· [Module interfaces](../design/module-interfaces.md)

The private sponge specializes on the rate in lanes. Only the named
algorithm types select rate and domain. It owns the permutation state and
one cursor in bits. Finalization absorbs `0x06` (three valid bits) or
`0x1f` (five valid bits), then toggles the highest bit of the last rate lane
and permutes. Absorption supplies the extra permutation when the combined
suffix fills or crosses a block. Fixed SHA-3 outputs serialize the first
digest-length bytes after padding. SHAKE finalizes its existing context
and then uses lazy block renewal. A span’s lifetime is limited to its call.

While absorbing, the cursor identifies the next rate bit. It is always
less than the rate, including after a full-block transfer. While squeezing,
the cursor may equal the rate. Renewing only on a nonempty request keeps
the exact-block and empty-squeeze behaviors independent of fragmentation.
No cumulative input or output counter is needed. Input padding length is
a function of the cursor, and no message length is encoded.

Transfer selection first establishes the shared byte-alignment precondition.
At cursor zero a whole available rate uses all rate lanes directly.
At a lane boundary with at least 64 bits left, the lane path uses explicit
little-endian conversion. Otherwise an aligned complete byte uses its
shift in the lane. The bit path XORs an input bit or masks in one output
bit. Narrow writes preserve the rest of a destination byte. Rate sized
transfers use slices of the state and of the caller’s buffers directly.
Two advancing cursors with different residues modulo eight stay
misaligned relative to each other. Algorithm identity, phase, validated
lengths, cursor values and alignment are treated as public control data.

## Independent model and coverage

The hosted model represents logical bit strings explicitly as Boolean
vectors. For message and domain length `m` and rate `r`, it materializes
`1 || 0^j || 1`, with `j = (-m-2) mod r`. It partitions the complete
padded string into rate blocks, independently XORs logical bits at the
canonical positions, calls the reviewed permutation for each block,
and extracts individual bits between subsequent permutation calls.
The model shares the production permutation and the normative bit-index
convention. Shared misinterpretation of those dependencies could escape
differential verification. Published cases and the existing permutation
evidence give independent comparisons for that risk.

Tests use xorshift64 with shifts 13 left, 7 right and 17 left and seed
`0x854ac47b19d260ef`. State words consume full generator outputs. Byte
samples use the low eight bits. Seeded fragmentation derives lengths
from the generator output modulo 233 plus one. This is reproducible
sample selection with no statistical coverage claim.

| Objective | Coverage and checked results |
| --- | --- |
| Padding | All 6,080 positions across the six algorithm rate/domain pairs. Each compares the complete finalized state and initial output bits with the model and checks zero cursor. Counts are 6,058 one-permutation and 22 two-permutation finalizations. |
| Rate-block mapping | All 4,992 basis bits across five distinct rates, in both directions. Absorption checks the complete XOR state before permutation, including capacity. Serialization checks the output and guard bytes with nonzero capacity. Each rate also tests 35 zero, ones, structured and seeded blocks. |
| Direct transfer equivalence | 480 cases per direction across the five rates, 32 starting states per rate, and forced byte, lane and block paths. Compares every state lane, cursor and permutation count to forced bit transfers at common boundaries. Squeezing compares the entire destination. |
| Runtime dispatch | 11,520 cases across five rates, three cursor regions, all 64 source/destination versus state bit residues, and 12 transfer lengths. Checks absorption, an absorption variant with every out-of-span bit flipped, and squeezing. Compares mathematical state, cursor, permutation count and the full output buffer. |
| Physical unalignment | An explicitly eight-byte aligned backing array with source and destination moved by one byte. Compares a complete rate block followed by a lane to the independent model in both directions. |
| Fragmentation | 126 input/output plan combinations. The seven input plans use whole, bit, byte, lane, rate, irregular and seeded fragments for every algorithm. SHAKE crosses all seven output plans with all seven input plans. Messages and XOF streams exceed two rate blocks. Checks include arbitrary offsets, interspersed empty operations and complete final states. |
| All two-fragment cuts | 6,188 input splits across six multiblock messages and 2,468 output splits across two multiblock SHAKE streams. Includes both endpoints, exact rate exhaustion, and empty then nonempty requests. |
| Span validation | 324 offset/length pairs for each span type on a 16-bit backing slice, empty slice checks, endpoint overflow, capacity arithmetic at the `usize` threshold and preservation of backing bytes. Capacity overflow tests use numeric lengths without constructing oversized slices. |
| Lifecycle and API | Both SHAKE contexts check phase, full state, cursor, permutation count and output preservation on rejection and on empty calls at exhaustion. Both continue with valid operations. Four consuming finalizers have compile-fail examples. Compile-time trait probes cover all six contexts and mutable span non-copyability. All six `Default` initializations are checked. |
| Known answers | 14,034 retained NIST outputs, one NIST full-state example with two checkpoints, and 84 supplementary local `hashlib` outputs through the public APIs. |

The padding checks exercise each supported parameter pair via the same
internal finalization used by the public contexts. The per-context
permutation counter and raw state setup exist only in hosted tests.
Before permutation, block absorption is an XOR placement map on the
input block for a fixed starting state. The basis verification addresses
this placement and serialization. The complete block operation also
contains the nonlinear permutation. Exhaustive padding positions and
basis coverage are claims about the enumerated domains. Fragmentation,
transfer and general state comparisons provide sampled software evidence.

## NIST numerical provenance

Four CAVS 19.0 response archives contain records generated on
2016-01-28. They and two NIST examples were downloaded from NIST on
2026-12-09. The NIST CAVP testing page identifies the archives. The
NIST examples page lists the two PDFs. The retained artifacts contain
only attributed numerical data. NIST CSRC permits copying public
information, subject to marked copyright exceptions. The inspected
sources contain no separate copyright marking for these numerical
records. [NIST CAVP secure
hashing](https://csrc.nist.gov/Projects/Cryptographic-Algorithm-Validation-Program/Secure-Hashing)
· [NIST example values](https://csrc.nist.gov/projects/cryptographic-standards-and-guidelines/example-values)
· [NIST CSRC use-of-information notice](https://csrc.nist.gov/disclaimer)

| Original artifact | SHA-256 of downloaded bytes |
| --- | --- |
| [sha-3bittestvectors.zip](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/sha3/sha-3bittestvectors.zip) | `339454bb4b96e299fefcad403797523f1952462a28d2418c108aea30263643ae` |
| [sha-3bytetestvectors.zip](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/sha3/sha-3bytetestvectors.zip) | `cd07701af2e47f5cc889d642528b4bf11f8b6eb55797c7307a96828ed8d8fc8c` |
| [shakebittestvectors.zip](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/sha3/shakebittestvectors.zip) | `69338cb9cfb1e39b91f54f34bbb82a5d3b0403eb5d77213a669fafed87efebb4` |
| [shakebytetestvectors.zip](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/sha3/shakebytetestvectors.zip) | `debfebc3157b3ceea002b84ca38476420389a3bf7e97dc5f53ea4689a16de4c7` |
| [ShakeTruncation.pdf](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Standards-and-Guidelines/documents/examples/ShakeTruncation.pdf) | `f9a906d5942892990e1ea39e2f8ef589cf8d7d1e27b4d74af807f2f8a75db93a` |
| [SHA3-256_Msg5.pdf](https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Standards-and-Guidelines/documents/examples/SHA3-256_Msg5.pdf) | `06a1166ce3a0a77ebb7a0d360160daecc879a1a556eb020ebfde1ad9404d0829` |

Retained response vectors use conventional order for full bytes and the
valid low bits for a partial final byte, with unused high bits zero.
The generator verifies both encoded lengths and unused bits. A zero-bit
message encoded as `00` in the response file becomes an empty payload.
NIST's five-bit SHA3-256 PDF explicitly lists bits `1,1,0,0,1`, which
encode as `13` in the low five bits. The published padded state begins with
`d3`, and its last rate byte is `80`. The SHAKE128 PDF verifies low-bit
truncation with the same empty input. For example, the final byte is
`6f` at 4096 output bits and `2f` at 4094. All published examples with
byte-aligned input are also checked with Python `hashlib`, truncating
the last expected output byte as applicable.

| Algorithm | Bit short | Byte short | Bit/byte long | Bit/byte variable output | PDF outputs | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| SHA3-224 | 1153 | 145 | 11 / 11 | — | — | 1320 |
| SHA3-256 | 1089 | 137 | 11 / 11 | — | 1 | 1249 |
| SHA3-384 | 833 | 105 | 11 / 11 | — | — | 960 |
| SHA3-512 | 577 | 73 | 11 / 11 | — | — | 672 |
| SHAKE128 | 2689 | 337 | 11 / 11 | 937 / 1126 | 9 | 5120 |
| SHAKE256 | 2177 | 273 | 11 / 11 | 995 / 1246 | — | 4713 |

The extraction retains all short and variable-output records. Each long
file contributes zero-based cases 0, 1, 11, 22, 33, 44, 55, 66, 77, 88
and 99. The Monte Carlo suites and remaining long records are outside
this fixture selection. The resulting published coverage includes
empty through near-boundary inputs and multiblock inputs for each
function. There are 830 and 869 partial-output vectors for SHAKE128 and
SHAKE256 respectively. Maximum published outputs are 4096 and 2000
bits respectively. SHAKE128 crosses multiple output boundaries in the
PDF. SHAKE256 crosses one in its CAVP fixture and multiple in the local
oracle and `hashlib` tests. The retained published XOF records have
positive output lengths. The local fixture also covers zero output.

## Fixture encoding and reproduction

Files are stored under
[`kytheros_sha3/tests/fixtures/sponge`](../../crates/cryptographic_primitives/kytheros_sha3/tests/fixtures/sponge).

| Retained fixture | Bytes | SHA-256 |
| --- | ---: | --- |
| `nist.bin` | 2,849,492 | `8635059352de003060c993c548ad0bc9b8539cfc80cb12ef6521db8b5c0b1223` |
| `nist_sha3_256_5bit_states.bin` | 400 | `6b48c979d4a9a9028d89faf95e871b8ffec993b51416df3eecbdfda9dad021c6` |
| `hashlib.bin` | 23,076 | `c359da36651fbb07960ff6a0b564729664aa0842e0f2e73de917f1be794d1655` |

The KAT record format is category `u8`, algorithm `u8`, input bit length
and output bit length as little-endian `u32`, then packed input and
output bytes of their ceiling lengths. Records are concatenated without
padding. Algorithm IDs 0–5 follow the order in the table. Category ID
is three times the archive index in the provenance table plus 0, 1
or 2 for short, long or variable output. Categories 12 and 13 are
the NIST PDFs and 14 is local. The state fixture contains two 200-byte
canonical states from the SHA3-256 PDF, immediately before and after
permutation of the padded input from zero state.

Run the documentary utility from the repository root. It validates
original source hashes, encoded lengths, selected record counts and
byte-input answers, regenerates the fixtures, then compares against the
retained data. Add `--write` to update the retained bytes. Without
`--nist-dir` the utility regenerates only the local `hashlib` evidence.
Extraction of the compressed archives and the `hashlib` generation use
the Python standard library. PDF extraction uses `pypdf` (observed
version 4.0.2), with both PDFs hash-pinned. Python and `pypdf` are
documentary tools. Cargo and CI have no dependency on either.

```sh
python3 crates/cryptographic_primitives/kytheros_sha3/tests/fixtures/sponge/generate.py --nist-dir /path/to/downloads
```

## Cortex-M33 release observations

Rust 1.98.1 (`48a229cea`, LLVM 22.1.8), Cargo release optimization
(level 3) and explicit Cortex-M33 selection. The workspace was also
built with the standard target defaults. No firmware or board changes
were needed.

```sh
cargo check --workspace --locked --target thumbv6m-none-eabi
cargo build --workspace --release --locked --target thumbv8m.main-none-eabi
cargo rustc -p kytheros_sha3 --release --locked --target thumbv8m.main-none-eabi -- -C target-cpu=cortex-m33 --emit=asm
arm-none-eabi-objdump -dr target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
arm-none-eabi-nm -S target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
arm-none-eabi-size -A target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
arm-none-eabi-readelf -A target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
```

A temporary `no_std` size probe defined public byte-array symbols with
lengths from `core::mem::size_of` and `align_of`. It was compiled with
`rustc --edition=2024 --crate-type=lib --emit=obj -C opt-level=3 --extern kytheros_sha3=…`
for x86_64 and with `--target thumbv8m.main-none-eabi -C target-cpu=cortex-m33`
for Cortex-M33. Symbol sizes from `nm -S --radix=d` show 208 bytes
for each SHA-3 context and 216 bytes for each SHAKE context on both
targets. All six have alignment eight bytes. These values include
Rust layout padding and exclude the hosted test counter. Layout is
compiler- and target-specific and is unsuitable for serialization.

The Cortex-M33 object contains 8,328 bytes of text and 679 bytes of
read-only data before final linking. The 2,296-byte permutation is
shared, and there are five absorb bodies for the distinct rates.
SHA3-256 and SHAKE256 share their absorb body. The two SHAKE squeeze
bodies are separate. Fixed digest finalizers specialize to copying the
initial output prefix directly. The observed sizes are object totals,
and firmware link-time reachability and LTO can change them.

- Absorb uses a 48-byte function frame including saves. The bit path
  loads one byte and uses shifts and XOR. Complete block absorption
  uses unrolled word loads and XORs directly into rate lanes. Byte
  and lane code use the selected public byte or lane position.
- SHAKE squeeze uses a 32-byte frame. The bit path extracts a bit and
  masks it into the destination byte. Byte and lane paths write the
  indicated slice. On this little-endian target the compiler lowers
  full rate serialization to `__aeabi_memcpy` of 168 or 136 bytes from
  the rate state directly to the caller destination. The examined
  code uses no intermediate rate buffer.
- Both in-place SHAKE finalizers have 40-byte frames on the successful
  path. Each applies the suffix and padding to the existing context
  and stores the cursor and phase. No whole-state copy call occurs
  in those finalizers. Fixed consuming finalizers have 32-byte frames
  and use `__aeabi_memcpy` for digest publication, with a separate
  four-byte tail for SHA3-224.
- The same temporary probe included a function that initializes, updates
  and consumes a local SHA3-256 context across the crate boundary.
  Its static frame is 448 bytes, including saved registers. The compiler
  emitted `__aeabi_memclr8` for initial state zeroing and
  `__aeabi_memcpy8` of **208 bytes** into the consuming call slot.
  This is separate from digest publication and demonstrates physical
  context movement from the consuming API in this build.
- The permutation has a 268-byte frame with saved registers and lane
  spills. An absorb-to-permutation chain therefore adds these frames.
  At a suffix crossing, the observed SHAKE finalizer, absorber and
  permutation frames sum to 356 bytes before caller frames and interrupt
  use. The temporary fixed-output caller adds its own larger frame.
  These are static observations, with no on-device measurement.
- The object has bounds-check, slice-index and lane-chunk unwrap failure
  relocations in general transfers. Their guards use slice metadata
  and the validated cursor/length invariant. No arithmetic runtime
  helper or heap allocation dependency was observed. Branch and
  address review traced the transfer decisions to public metadata, not
  cryptographic data values. This review covers the inspected build.

The embedded archive contained none of the six retained binary
fixture payloads (including the three prior Keccak fixtures).
The executable object contained no reference or verification symbols.
Rust metadata may retain source identifiers such as the test module
name. The test modules, counter and reference code are host-only.

Functional evidence, static code generation observations and public
metadata analysis do not establish physical timing or leakage behavior,
fault resistance, secure erasure, hardware isolation, or CAVP/CMVP
validation. Review physical context movement and stack budgets in the
actual integration build. Module self-tests and validation scope remain
separate engineering activities.

## Verification run

The final locked workspace run passed 148 unit and integration tests
in 52.37 seconds wall time. The SHA-3 crate ran 25 tests, including
11 pre-existing Keccak tests and 14 new tests, in 9.13 seconds of
harness time in that run. A dedicated locked crate run passed the same
25 tests in 10.57 seconds of harness time and 10.73 seconds wall time.
An isolated run selecting only the 14 new tests took 4.41 seconds of
harness time. Workspace doctests passed 24 cases, including four compile-fail
examples of consuming SHA-3 finalization.

```sh
cargo fmt --all --check
cargo build --workspace --locked
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test -p kytheros_sha3 --lib --locked
cargo test --doc --workspace --locked
RUSTDOCFLAGS="-D rustdoc::broken_intra_doc_links" cargo doc --workspace --no-deps --locked
git diff --check
```

All commands above passed, along with the repository's Rust
80-character CI policy check, the embedded checks listed above and
byte-for-byte fixture reproduction. The pre-existing Keccak source
tests, fixtures, generator and engineering record were compared to
the branch baseline and are unchanged.
