# Keccak-f[1600] verification

## Baseline and scope

The normative reference is [FIPS 202, August 2015](https://csrc.nist.gov/pubs/fips/202/final),
§§3.1–3.4. The [Keccak Team specification summary](https://keccak.team/keccak_specs_summary.html)
supplies supplementary tables. The permutation API uses caller-owned
internal working storage, following the [architecture](../assurance/architecture.md),
[project scope](../assurance/project-scope.md), [MCL FSM](../design/mcl-fsm.md)
and [module interfaces](../design/module-interfaces.md). This record
covers algorithm-level engineering evidence. The CMVP workbook remains
the planning baseline for module requirements.

## Rho and pi coordinate orbit

The forward pi matrix over F₅ is `M = [[0,1],[2,3]]`. Its trace and
determinant modulo five are 3 and 3, giving characteristic polynomial
`X² + 2X + 3`. Evaluating at every element of F₅ yields no root, so the
quadratic is irreducible. Applying powers to both standard basis vectors
verifies `M^24 = I`, `M^12 ≠ I` and `M^8 ≠ I`. Every proper divisor of
24 divides 12 or 8, so the order is 24.

The orbit from `(1,0)` contains all 24 nonzero vectors once and returns
after 24 steps. On step `t` the generator assigns `(t+1)(t+2)/2 mod 64`
to the visited coordinate. The origin gets zero. The generator compares
all 25 offsets against the unreduced FIPS 202 §3.2.2 Table 2 values reduced
modulo 64. Rust separately compares its fixed array to the fixture.

## Iota polynomial and round constants

The generator performs binary polynomial long division with
`p = X⁸ + X⁶ + X⁵ + X⁴ + 1` (bit encoding `0x171`). The residues
for exponents 15, 51, 85 and 255 are respectively `0xc1`, `0x4d`,
`0xdb` and `0x01`. Since 255 factors as 3 × 5 × 17, excluding
exponents 85, 51 and 15 establishes that the residue class of `X` has
order 255. Its 255 distinct powers are units and exhaust the nonzero
elements of the 256-element quotient ring. Thus the quotient is a field,
`p` is irreducible, and `X` generates the multiplicative group, proving
primitivity.

A separate shift-and-feedback enumeration from 1 visits each nonzero
register once, then returns to 1. For all 255 exponents the generator
compares the constant coefficient of the polynomial remainder with
this register's low bit and with the explicit bit-sequence recurrence of
FIPS 202 §3.2.5 Algorithm 5. It packs each round constant as
`sum(rc(7*i+j) << ((1<<j)-1) for j=0..6)` per Algorithm 6. Checks cover
nonzero values, allowed bit positions and the two expected repetitions.
RC[5] and RC[22] equal `0x0000000080000001`. RC[6] and RC[20] equal
`0x8000000080008081`. There are 22 distinct values. The generator also
checks all 24 against XKCP when supplied its source artifact. Rust checks
every production constant against the generated fixture.

## Linear model and inverse

Use column vectors over F₂ indexed by `64*(x+5*y)+z`. For each source
coordinate `(x,y,z)`, the generator constructs the row for output
`(y,2*x+3*y,z+r(x,y))`, with the appropriate coordinate reductions.
That row XORs the source bit, all five entries of column `x-1` at `z`,
and all five entries of column `x+1` at `z-1`. This is the composed
definition from FIPS 202 §§3.2.1–3.2.3. The generator uses integer bitsets
and does not execute the lane implementation.

H is 1600 × 1600, with every row and column of weight 11 and 17,600
nonzero entries. Exact Gauss–Jordan elimination on `[H | I]` finds
1,600 pivots and returns `[I | G]`. Independently of row reduction,
matrix multiplication forms each output row by XORing the right-hand
matrix rows selected by the corresponding left-hand row. Both `G*H`
and `H*G` equal the identity.

On all 1,600 basis vectors, Rust checks `G(h_impl(A)) = A` and
`h_impl(G(A)) = A`. Agreement on a spanning basis establishes equality
conditional on linearity. In the source, theta uses XOR and a fixed
rotation, rho uses fixed lane rotations, and pi swaps positions using
coordinates determined entirely by the fixed cycle. These operations each
preserve XOR and zero. In-place writes consume original input where the
step requires it. No mask, rotation amount, address or branch in these
three steps is derived from state contents. The zero, all-ones, whole-lane
and pseudorandom checks extend exercise of the actual data flow.

## Chi and iota properties

The independent local oracle uses scalar integer arithmetic modulo two
on five input bits with weight `2^x`. For inputs 0 through 31 in ascending
order its outputs, in hex, are

```text
00 09 12 0b 05 0c 16 0f 0a 03 18 01 0d 04 1e 07
14 15 06 17 11 10 02 13 1a 1b 08 19 1d 1c 0e 1f
```

The tested cycle decomposition in decimal is

```text
(0) (31)
(7 15) (14 30) (19 23) (25 27) (28 29)
(1 9 3 11) (2 18 6 22) (4 5 12 13) (8 10 24 26) (16 20 17 21)
```

This is `1^2 2^5 4^5`, with fixed-point counts of 2, 12, 2 and 32 for
powers one through four. The order is exactly four and the inverse is
the cube. The state mapping is the direct product of 320 local mappings.
It also has exact order four.

Every row packs the 32 patterns in increasing order in its lower half
and decreasing order in its upper half. Applying the same bit permutation
to all five lanes reorders independent local evaluations, hence chi
commutes with the permutation. Each seeded trial generates five separate
64-position Fisher–Yates permutations and verifies each bijection. Order
and equivariance tests supplement direct comparison with the scalar
table.

Iota translates the state by a nonzero mask in lane zero. In characteristic
two the translation is an involution, has no fixed point and cancels
from the XOR of two translated states. Tests compare both states with
the generated mask for each round.

## Rust verification coverage

All sampled tests use xorshift64 with shifts 13 left, 7 right and 17
left and seed `0xd1b54a32d192ed03`. Each sample lane takes one full output
word. The permutation trials use the next word modulo the range of each
Fisher–Yates draw. The sampling is deterministic and intended for
repeatable, full-width exercise. It provides no statistical coverage claim.

| Objective | Executed cases when the suite passes |
| --- | --- |
| Fixed production parameters | 25 rotation offsets and 24 round constants |
| Linear inverse | 2,651 states, each checked in both directions. Zero, all 1,600 basis vectors, all ones, 25 full lanes, 1,024 samples |
| Separate theta, rho and pi | 40 independent bit-array comparisons per step |
| Chi local oracle | All 32 inputs, bijectivity, 12 exact cycles, and all four fixed-point counts |
| Chi exhaustive state | 10 packed tables across five rows, four successive oracle comparisons and an explicit nonidentity check for the square |
| Chi equivariance | 1,024 states with 5,120 checked row permutations |
| Chi general states | 1,024 full states checked against the truth table and against the fourth-power identity |
| Iota | 24 zero cases and 24 × 1,032 pairs, including 1,024 random pairs per round |
| Complete round | 8 structured and 32 random states at every round index, 960 independent oracle comparisons |
| Full permutation | 8 structured and 16 random states, 24 independent oracle comparisons |
| Published XKCP examples | 2 full permutations and 240 intermediate checkpoints, plus 2 final comparisons of the step-by-step path |

The round and full-permutation oracle uses Boolean arrays indexed directly
by coordinates, with separate input/output arrays per mapping and fixture
parameters. The pi oracle uses the inverse coordinate lookup from Algorithm
3. The conversion to and from lane integers is localized. These tests
sample software behavior. The local chi enumeration and matrix products
are exhaustive within their mathematical models. Basis equivalence is
conditional on the reviewed implementation's linearity.

## Retained fixtures

Fixtures live in
[`kytheros_sha3/tests/fixtures`](../../crates/cryptographic_primitives/kytheros_sha3/tests/fixtures),
following the SHA-2 fixture and documentary utility convention.

| Fixture | Bytes | SHA-256 |
| --- | ---: | --- |
| `linear_inverse.bin` | 320,000 | `fbd65c23c7027ecacc4dd547acf3ca84140b2c6d68dae6d6611f13fc1753bcfc` |
| `constants.bin` | 217 | `ba807f55a2d79947e48578ecf695464183b76144cbc4ed7c90ae09eb5367eff4` |
| `xkcp_intermediate.bin` | 48,800 | `b10f0cde6469509a855c3d69ed66d61d7f65177bc7a0df861451c81581e72610` |

G has 1,600 rows of 200 little-endian bytes each in ascending row order.
Bit j of a row represents column j. The constants fixture stores 25
one-byte rho offsets in lane order, then 24 little-endian 64-bit round
constants. XKCP's fixture stores two consecutive examples, each with
one input state, five states per round in theta through iota order, and
a separately encoded final output state. Each state is 200 bytes in
canonical little-endian lane order.

From the repository root, compare the independently generated fixtures
with disk using Python 3.10 or newer and its standard library.

```sh
python3 crates/cryptographic_primitives/kytheros_sha3/tests/fixtures/generate.py
```

For all three fixtures, add `--xkcp /path/to/KeccakF-1600-IntermediateValues.txt`.
Use `--write` to write the verified results. Cargo and CI only read the
retained bytes in hosted tests. Production libraries and bare-metal builds
exclude the test module, including its reference implementation and all
three fixtures.

## Published example provenance

XKCP's `tests/TestVectors/KeccakF-1600-IntermediateValues.txt` contains
an all-zero input and a second input equal to the first output. The
artifact was retrieved on 2026-12-08 through GitHub's hosted contents
interface. Its Git blob ID is `5d2b1bc0b68c15548e8993959ba947f051d67f9f`
and its 110,491 bytes have SHA-256
`db0947545a5d91c20b2105aac75fac430deafe0ccaecb660af60044244df30d4`.
[Original XKCP artifact](https://raw.githubusercontent.com/XKCP/XKCP/master/tests/TestVectors/KeccakF-1600-IntermediateValues.txt)

Each intermediate state is printed as five rows of five hexadecimal
64-bit integers, with x varying across a row and y increasing downward.
Extraction encodes each word with eight little-endian bytes and preserves
lane order. The original boundary states already appear as canonical
byte strings. The parser checks that the final intermediate lane words
encode the same bytes as the independently parsed final state and that the
output of the first example equals the input of the second. The retained
fixture contains numerical test data with attribution. XKCP's repository
license describes per-file terms. The vector text has no file-specific
license notice. The retained data includes no XKCP source code. [XKCP licensing terms](https://github.com/XKCP/XKCP/blob/master/LICENSE)

### Redistribution assessment

The retained binary fixture contains only numerical inputs, intermediate states, and outputs of the publicly specified Keccak-f[1600] permutation. No XKCP implementation code, explanatory prose, or original textual formatting is incorporated.

The XKCP repository LICENSE file identifies CC0 as the prevailing license for its source and header files and enumerates exceptions for particular software components. None of the enumerated exceptions applies to the source test-vector file.

The retained numerical values are deterministic mathematical results rather than copyrightable expression. Their retention and redistribution are consistent with the principles established by 17 U.S.C. § 102(b) and *Feist Publications, Inc. v. Rural Telephone Service Co.*, 499 U.S. 340 (1991).

Attribution to XKCP, the original artifact's identity, and its cryptographic digest are retained for scientific provenance and independent reproducibility.

## Assurance limits

The source review addresses algorithmic data flow and fixed addressing.
Generated-code inspection is target- and compiler-specific. Functional
verification supplies no timing, physical leakage, fault resistance,
zeroization or module-validation evidence.

## Cortex-M33 release inspection

With Rust 1.98.1 (LLVM 22.1.8), build the workspace for the embedded
target and emit assembly with the CPU explicitly selected.

```sh
cargo build --workspace --release --locked --target thumbv8m.main-none-eabi
cargo rustc -p kytheros_sha3 --release --locked --target thumbv8m.main-none-eabi -- -C target-cpu=cortex-m33 --emit=asm
arm-none-eabi-objdump -dr target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
arm-none-eabi-nm -u target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
arm-none-eabi-size -A target/thumbv8m.main-none-eabi/release/libkytheros_sha3.rlib
```

The inspected Cortex-M33 object has one 2,296-byte permutation text
section and 292 bytes of read-only parameter tables. Disassembly shows
paired 32-bit operations for the 64-bit lanes. There are no calls or
undefined symbols, including arithmetic, copy and allocation helpers.
The optimized object has no bounds-check failure or panic path. Pi is
lowered to fixed offsets. The two back edges use public rotation and
round loop counters. Conditional instructions for rotation use a bit
of the public offset. The inspected load and store addresses use the
caller pointer, fixed stack locations and public indices.

There is no bulk state-copy call, but the initial loads and spills
materialize many lane words on the stack. The function reserves 232
local bytes and saves nine registers (36 bytes), for 268 bytes of stack
use in this build, in addition to the caller's own 200-byte state
storage. A first code-generation pass copied the 100-byte rho table per
round with `__aeabi_memcpy4`. Borrowing the immutable table removed that
copy in the retained implementation. Review actual call-chain and
interrupt budgets in any integrating firmware. No device execution or
hardware stack measurement was performed.

## Verification run

The locked workspace run on the x86_64 host passed 134 unit and
integration tests in 56.12 seconds of wall time. The Keccak test harness
reported 6.28 seconds for 11 tests in that run. In a separate serial run
the same 11 tests took 12.18 seconds of harness time (12.34 seconds wall).
An isolated run of the test with 24 full-permutation oracle comparisons
reported 0.53 seconds of harness time. These are host test durations.

Formatting, the CI 80-character Rust line limit, the locked workspace
check, Clippy with warnings denied, 18 workspace doctests, and rustdoc
with broken links denied passed. The locked bare-metal workspace check
for `thumbv6m-none-eabi` and the locked release workspace build for
`thumbv8m.main-none-eabi` passed. Fixture regeneration matched all
retained bytes. Inspection of the Cortex-M33 archive found no fixture
payloads or reference implementation symbols. `git diff --check` passed.
