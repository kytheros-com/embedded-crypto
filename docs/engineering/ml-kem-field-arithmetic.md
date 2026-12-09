# ML-KEM phase 1 field arithmetic

- **Status** Draft verification record for engineering review
- **Branch** `primitive/ml-kem`
- **Scope** Scalar arithmetic in the field of order 3329, hosted
  verification, and Cortex-M33 compiler probes

## Authority and boundaries

FIPS 203 (August 2024) §2.4 fixes $q=3329$ for all three parameter
sets, and §4.3 gives $q=13\cdot 2^8+1$. Section 3.3 permits
mathematically equivalent implementations. ML-KEM-1024 is the initial
integration target. The choice of integer width, representative, scaling,
reduction algorithm, and schedule is an implementation decision. NIST's
potential-updates workbook lists the index-zero entry in Appendix A and
the Algorithm 15 line 7 comment in §5.3. Both concern later phases and
leave the field arithmetic unchanged.
[FIPS 203](https://nvlpubs.nist.gov/nistpubs/fips/NIST.FIPS.203.pdf) ·
[NIST potential updates](https://csrc.nist.gov/files/pubs/fips/203/final/docs/fips-203-potential-updates.xlsx)

The crate provides private candidate building blocks. The MCL owns
authoritative state and service policy. The PIL supplies isolation and
erasure mechanisms. The portable arithmetic operates on integer values
supplied by a caller and has no mailbox, entropy, platform, or allocation
dependency. The CMVP workbook remains the assurance planning baseline.
[Architecture](../assurance/architecture.md) ·
[Project scope](../assurance/project-scope.md) ·
[MCL FSM](../design/mcl-fsm.md) ·
[Module interfaces](../design/module-interfaces.md) ·
[Documentation standard](../documentation-standard.md)

## Field, representations, and oracle

Since $57^2=3249<3329<3364=58^2$, any composite 3329 would have
a divisor between 2 and 57. The hosted test divides by every integer in
that interval. For an independent hand check, the prime divisors to try
are (2,3,5,7,11,13,17,19,23,29,31,37,41,43,47,53), with
respective remainders (1,2,4,4,7,1,14,4,17,23,12,36,8,18,39,43).
All are nonzero, so the residue ring is a field.

| Representation | Integer interval and storage |
| --- | --- |
| Canonical, C | `[0, 3328]` in `u16` |
| Centered, S | `[-1664, 1664]` in `i16` |
| Lazy | A proved operation-specific interval, with `i16` for the provisional butterfly and `i32` for product accumulation |
| Montgomery-scaled | Integer congruent to $aR^k$ with an explicitly tracked exponent (k), independent of the interval |

Only the listed subsets of `u16` and `i16` are normalized.
Ordinary values have $k=0$. A Montgomery representative normally has
$k=1$, and its integer can be canonical, centered or lazy. Inputs to
addition and subtraction must have the same exponent. Decisions on
polynomial coefficients, NTT coefficients, twiddles, quadratic products
and matrix-vector accumulation remain open.

Integers use least-significant-bit numbering and signed values use
two's-complement. The low halfword or byte is a numerical residue modulo
$2^{16}$ or $2^8$. No byte encoding or native byte-order interpretation
is used by the field implementation. The ARM object is little-endian.

The hosted `oracle.rs` uses independently specified modulus 3329,
widened ordinary integers and Euclidean remainder. Its extended Euclidean
algorithm maintains the coefficient of the input, reducing it modulo the
modulus when the gcd is one. Modular exponentiation by repeated squaring
provides a second inversion check via $a^{q-2}$. It shares no reduction
or conversion code with the arithmetic under test. Its integer operations
cover widened `i32` operands and its normalization accepts any `i64`.
The oracle is reusable from future hosted tests.

## Normalization and elementary arithmetic

All operations preserve congruence with the indicated integer operation
and preserve the scaling exponent. Each narrowing below preserves its
integer value. Callers must establish the stated C, S, or lazy intervals
before use.

| Operation | Input and result | Widened input to normalization or negation result |
| --- | --- | --- |
| `to_centered` | C to S | `[0, 3328]` fits `i16` |
| `to_canonical` | S to C | `[-1664, 1664]` |
| `add` | C plus C to C | `[0, 6656]` |
| `subtract` | C minus C to C | `[-3328, 3328]` |
| `negate` | C to C | `[-3328, 0]` |
| `add_centered`, `subtract_centered` | S with S to S | `[-3328, 3328]` |
| `negate_centered` | S to S | `[-1664, 1664]` directly |

For canonical normalization the internal contract is
`x in [-4993, 6657]`. The algorithm centers `x - 1664`
(which fits in `i16`), then adds 1664. This maps the centered interval
onto `[0, 3328]` with unchanged congruence. The original mask
`q & $x >> 31$` produced a secret-conditioned instruction in the probe
and remains a development comparison.

### Centered Barrett

For any `i16` value (x), use reciprocal
$v=\operatorname{round}(2^{26}/q)=20159$, since
$vq-2^{26}=447<q/2$. The signed arithmetic shift computes
$k=\lfloor(vx+2^{25})/2^{26}\rfloor$. Its deviation before rounding
from $x/q$ is bounded by
$447/(2048q)<1/(2q)$, using $|x|\le32768$.
As $q$ is odd, the distance from $x/q$ to any half-integer
is at least (1/(2q)). Thus (k) is the exact nearest
integer, and $x-kq\in[-1664,1664]$. The numerator has magnitude
at most 694,124,544, $|k|\le10$, and $|kq|\le33,290$.
The subtraction fits `i32` and the final result fits `i16`.

### Unsigned Barrett and constant remainder

Let $B=2^{32}=q\mu+1353$, with $\mu=1290167$. For
$0\le T<B$, the difference $T/q-T\mu/B=1353T/(qB)$
is nonnegative and strictly less than one. Flooring gives
$\hat{k}\in\{\lfloor T/q\rfloor-1,\lfloor T/q\rfloor\}$
with $0\le\hat{k}\le1290167$. Thus $T-\hat{k}q$ is
in `[0, 6657]`. The product $T\mu <2^{53}$ fits `u64`
and a logical shift by 32 extracts the estimate. The estimated
multiple is at most (T), and both operands of the `i64`
difference are at most `u32::MAX`. The remainder fits `i16`.

The shifted centered normalization is algebraically a single
correction on this interval. For the shifted input `[-1664, 4993]`,
the nearest quotient is zero below the $q$ boundary in the original
input and one at or above it. At $T=0$ the estimate is exact.
At $T=q$ it is zero and the correction subtracts $q$.
This reduction and the development-only `% 3329` baseline preserve
ordinary scaling. Canonical multiplication first widens to `u32` and
has maximum product $3328^2=11075584$.

## Signed Montgomery

Take $R=65536$. From $q=1+13\cdot256$,
$q(1-13\cdot256)=1-169R$, so the signed inverse is
$-3327$, the canonical inverse modulo $R$ is 62209, and
its negative modulo $R$ is 3327. Squaring $13\cdot256\equiv-1\pmod q$
gives $169R\equiv1\pmod q$.
Division gives $R=19q+2285$, whose centered residue is $-1044$.
Squaring the residue gives $R^2\bmod q=1353$.
The implementation derives the signed inverse from (2-q)
and the squared radix residue by compile-time widened arithmetic.
The oracle checks both inverses by extended Euclid and independently
reduces $R$ and $R^2$.

For $-qR/2\le T<qR/2$, or `[-109084672, 109084672)`,
take the low 16 bits of (T) and multiply by the signed inverse
with wrapping multiplication. This is the one intentional modular
wrap in the portable field code. Before wrap the signed product has
magnitude at most $32768\cdot3327=109019136$.
The signed interpretation gives `m in [-32768, 32767]`
and `m*q in [-109084672, 109081343]`.
Because $m\equiv Tq^{-1}\pmod R$, (T-mq) is divisible by
$R$ and is in `[-218166015, 218169343]`, strictly within
$(-qR,qR)$. At $T=-qR/2$, $T\equiv R/2\pmod R$
and the inverse is odd, so $m=-R/2$ and the quotient is zero.
Widening the subtraction to `i64` makes it safe even before the
narrowing proof is applied. The bounded numerator fits `i32` and
shifting arithmetically by 16 divides it exactly. The quotient fits
`i16` in `[-3328, 3328]`, with residue $TR^{-1}\bmod q$.
This is a lazy interval.

Multiplication widens its `i16` inputs to `i32`.
Two S inputs have product magnitude at most $1664^2=2768896$.
One S input and one lazy input with magnitude at most 24960 give
product magnitude at most (41533440). Both contracts fit the
accumulator and the REDC input range. The output exponent is
$k_{left}+k_{right}-1$. Consequently, ordinary times
ordinary gives $abR^{-1}$, ordinary times Montgomery gives (ab),
and Montgomery times Montgomery gives (abR). These rules apply
equally to the lazy operand when its scaling is tracked.

To encode an ordinary S representative, multiply by 1353 with
product magnitude at most 2,251,392, reduce, then center.
To decode a Montgomery S representative, widen, reduce directly,
then center. The multiplier identity in this representation is
the centered residue of $R$, (-1044).

## Experimental radix-256 Montgomery

For the same input range as signed REDC, each step decomposes
$T=256h+l$ with $h=\lfloor T/256\rfloor$ and
$l=T\mathbin{\&}255\in[0,255]$. This decomposition works
for negative integers because the shift is arithmetic and the
mask extracts the unsigned residue modulo 256.
The correction $13l\in[0,3315]$ gives
$h-13l=(T-lq)/256\equiv T256^{-1}\pmod q$.
The first high part is in `[-426112, 426111]) and the first
step in `[-429427, 426111]`. In the second step the high
part is in `[-1678, 1664]`, so the output is in
`[-4993, 1664]`. Both intermediate differences fit `i32`;
the final cast fits `i16`. The extrema occur at
$T=-109084672+29439$ and $T=1664R$, respectively.

Two steps give the correct $R^{-1}$ scaling. Signed Montgomery
and radix-256 can emit different representatives of the same
residue. For an S output the full-domain centered normalizer
covers both ranges. For a C output the same shifted centered
normalizer covers both. The comparison below includes normalization
for the latter contract.

## Lazy arithmetic and preliminary growth

If $|S_0|\le L_0$, $|a_i|\le A$, and $|b_i|\le B$,
the triangle inequality gives each prefix
$|S_n|\le L_0+nAB$.
For positive (AB), choose the public interval by flooring
((L_{limit}-L_0)/(AB)), where (L_{limit}) is the smaller of
the storage bound and the symmetric bound of the next reducer.
For signed Montgomery, the latter is $qR/2-1$.
With a zero initial accumulator and centered operands,
775 products give 2,145,894,400 and 776 give 2,148,663,296,
which exceeds the positive `i32` limit.
For REDC, 39 products give 107,986,944 and 40 give
110,755,840, which exceeds the positive REDC endpoint.
Both signs are attainable by the signs of the two operands.
The symmetric bound covers every prefix and the stricter positive endpoint.

When continuing from a reduced result, include its representative
bound in (L_0) and ensure subsequent addends have the same scaling.
For example, if summing mixed-scale products at exponent one, each
zero-based block can be reduced to exponent zero. Accumulate those
ordinary results separately, or re-encode the previous ordinary
result before using it as a starting summand at exponent one.
Use the bound of the actual re-encoded representative for the
next interval. The public schedule runs even when the values are
zero, sparse, or already normalized.

The development example groups 78 mixed-scale products in two
blocks of 39. Each block produces an ordinary representative
in `[-3328, 3328]`. Their sum in `[-6656, 6656]` fits
`i16` and is centered once. The product and each exact
prefix fit `i32`. Prefix addition is widened to `i64`
before narrowing back to `i32`. The blocks use `i32`
addition before narrowing back to `i16`. Tests count the two
REDC invocations and check the entire sum against the independent
oracle for eight input patterns.

For the prospective FIPS 203 §4.3, Algorithm 9 butterfly,
`a + t` and `a - t` have magnitude at most $L+3328$
given $|a|,|b|\le L$ and a twiddle product with
$|t|\le3328$. Centered starting coefficients give
$L_j=1664+j\cdot3328$ and $L_7=24960<32768$.
A centered Montgomery twiddle of magnitude at most 1664
gives a conservative product bound of 41,533,440, admissible
for REDC. This derivation assumes ordinary coefficients with
Montgomery twiddles or another scale convention satisfying
the butterfly's equal-scale additions. Inverse growth and
products of two lazy coefficients require separate bounds.
No butterfly, polynomial arithmetic, or NTT is implemented.

## Hosted verification coverage

Tests use locally derived expectations, separate from NIST vector testing.
Equality with the independently normalized integer checks both the value
and the output interval for normalized results. Lazy output intervals
are asserted before oracle reduction.

| Coverage | Cases |
| --- | ---: |
| C to S, S to C, canonical negation, centered negation | 3,329 each |
| Centered Barrett over the complete `i16` domain | 65,536 |
| Shifted canonical normalizer and original sign-mask contract | 11,651 and 6,658 respectively |
| Canonical and centered addition and subtraction | 11,082,241 per operation |
| Canonical Barrett multiplication and compiler remainder multiplication | 11,082,241 per candidate |
| Montgomery encode, decode, and round trip | 3,329 each |
| Signed Montgomery and radix-256 multiplication | 11,082,241 per candidate per scale pair, for ordinary/ordinary, ordinary/Montgomery, and Montgomery/Montgomery |
| Canonical normalization after both bounded multiplication results | 11,082,241 per candidate per scale pair |
| Nonzero inverses against Euclid, multiplication and Fermat | 3,328 |
| Algebraic consistency | Identity and inverse checks per applicable value, exhaustive canonical and centered addition and Barrett and Montgomery commutativity, 65,536 sampled triples for associativity and distributivity |

Signed reduction cases verify the independent signed correction
by integer Euclidean remainder, divisibility of the numerator by
$R$, equality to the exact integer quotient, interval, and
congruence. Radix-256 is checked separately against the same
field residue, its own output interval, and centered normalization.
Systematic inputs include both ends of the input domain, neighbors
of zero, neighborhoods of multiples of $q$ and $R$, offsets
covering low-byte extremes and their transitions, signed-correction
values near both ends and both radix-256 output extrema. All
49,921 lazy values are multiplied by seven centered constants
(the endpoints, `±1044`, `±1` and zero), giving 349,447
domain checks per signed reducer.

Unsigned coverage includes both endpoints, neighbors around $2^j$
for $0\le j\le32$, and each representable boundary and its immediate
neighbors for exact quotient (j q) and estimated quotient
`ceil(j * 2^32 / 1290167)`, for $1\le j\le1290167$.
Values outside `u32` are discarded by the hosted harness.
This exercises both final-correction cases and does not enumerate all
$2^{32}$ inputs.

Each large reduction domain also has 65,536 deterministic samples.
The generator is xorshift32, applying XOR with shifts left 13,
right 17 and left 5 in sequence, with discarded bits truncated to
32 and the updated state returned. Unsigned tests use
`0x12ab34cd` directly. Signed Montgomery and radix-256 use
`0x789abcde` scaled by the high word of `sample * $2 * LIMIT$`
then shifted by `-LIMIT`. Triples use `0x31415926` reduced
modulo $q$. The fixed-schedule example uses `0x13579bdf`
for its pseudorandom pattern, with seven further patterns
covering zero, sparse, positive and negative extrema, both
signs of the extremal product, alternating signs and structured data.

## Cortex-M33 generated-code examination

### Processor and build

The target is the STM32U5A5ZJ on the NUCLEO-U5A5ZJ-Q at the board's
nominal 152 MHz. ST confirms the DSP extension on this device.
PM0264 Rev. 8 §§3.4–3.5 describes scalar arithmetic, shifts, extension,
packed halfword add/subtract, ordinary and long multiplies,
multiply-accumulate/subtract, high-word DSP multiplies, signed halfword
multiplies and dual-halfword accumulate. Section 3.5.2 gives a
2–11 cycle integer-divide latency. Arm documents operand-dependent
early termination for divide, a single-cycle 32×32 multiplier and
limited pairing of common 16-bit instructions. The multiplier
description alone does not establish the latency, throughput or
operand independence of each multiply variant or its dependent use.
[ST device datasheet](https://www.st.com/resource/en/datasheet/stm32u5a5zj.pdf) ·
[ST PM0264](https://www.st.com/resource/en/programming_manual/pm0264-stm32-cortexm33-mcus-and-mpus-programming-manual-stmicroelectronics.pdf) ·
[Arm Cortex-M33 processor datasheet, Processor Core](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Processor%20Datasheets/Arm-Cortex-M33-Processor-Datasheet.pdf) ·
[Board clock record](primitive-performance.md)

Rust 1.98.1 (48a229cea, LLVM 22.1.8), Cargo 1.98.1 and GNU Arm
binutils 2.42 were used on x86-64 Linux. The standalone Rust object
targets soft-float ABI **thumbv8m.main-none-eabi**, CPU **cortex-m33**,
with the compiler's CPU-default features and no feature override.
ELF attributes confirm Armv8-M Mainline, Thumb, DSP and FPv5
capability. The probes issue no floating-point instructions.
The build matches the board's `opt-level=3`, fat LTO, one codegen
unit and aborting panic configuration. The primary object uses policy
equivalent to release's overflow checks off. A second build changes
only overflow checks to on. The standalone object captures LLVM's
inlining inside each probe and has no firmware link context.
The array kernels use runtime operands and return or write their
results. Probe symbols live outside every Cargo target in this crate.

Run these commands from the workspace root.

```sh
rustc -vV
cargo -V
arm-none-eabi-objdump --version
probe=crates/cryptographic_primitives/kytheros_mlkem/dev/probe.rs
for checks in no yes; do
  output="/tmp/mlkem-${checks}"
  rustc --edition 2024 --crate-name mlkem_probe --crate-type lib \
    --target thumbv8m.main-none-eabi -C target-cpu=cortex-m33 \
    -C opt-level=3 -C lto=fat -C codegen-units=1 -C panic=abort \
    -C overflow-checks="$checks" -D warnings \
    --emit=obj="$output.o",llvm-ir="$output.ll" "$probe"
  arm-none-eabi-objdump -drC "$output.o" > "$output.dis"
  arm-none-eabi-nm -SC --defined-only "$output.o"
  arm-none-eabi-nm -uC "$output.o"
  arm-none-eabi-readelf -A "$output.o"
done
```

### Observed scalar instructions

The following mnemonics are in emitted order in the normal release
probe. Counts include the prologue and return. The sequences omit
operands for compactness. The disassembly command above recovers
registers, immediates, widths and offsets.

| Rust probe | Instructions | Emitted mnemonics |
| --- | ---: | --- |
| `center_i16` | 9 | `push mov mov.w movw smlabb asrs mvn.w smlabb pop` |
| `reduce_u32` | 18 | `push mov movw movt umull movw mla movs movt add.w mov.w movw smlabt asrs mul.w add.w add.w pop` |
| `to_centered` | 9 | `push mov mov.w movw smlabb asrs mvn.w smlabb pop` |
| `add_centered` | 10 | `push mov add mov.w movw smlabb asrs mvn.w smlabb pop` |
| `mask_correct` | 6 | `push mov cmp it addwmi pop` |
| `to_canonical` | 10 | `push mov sub.w mov.w movw smlabb asrs mvn.w smlabb pop` |
| `to_montgomery` | 18 | `push mov movw sxth smulbb movs movt mul.w mvn.w smlabt mov.w movw smlabt asrs movw mul.w add.w pop` |
| `from_montgomery` | 16 | `push mov movw movt mul.w sxth mvn.w smlabb mov.w movw smlabt asrs movw mul.w add.w pop` |
| `negate_centered` | 4 | `push mov negs pop` |
| `radix256_reduce` | 11 | `push mov uxtb mvn.w mul.w add.w uxtb movw mul.w add.w pop` |
| `multiply_barrett` | 21 | `push mov uxth uxth mul.w movw movt umull movw mla movs movt add.w mov.w movw smlabt asrs mul.w add.w add.w pop` |
| `sum_two_products` | 7 | `push mov ldr ldr movs smlad pop` |
| `montgomery_reduce` | 9 | `push mov movs movt mul.w mvn.w smlabt lsrs pop` |
| `multiply_radix256` | 12 | `push mov smulbb uxtb mvn.w mul.w add.w uxtb movw mul.w add.w pop` |
| `subtract_centered` | 10 | `push mov subs mov.w movw smlabb asrs mvn.w smlabb pop` |
| `multiply_remainder` | 14 | `push mov uxth uxth mul.w movw movt umull subs add.w lsrs movw mls pop` |
| `montgomery_multiply` | 10 | `push mov smulbb movs movt mul.w mvn.w smlabt lsrs pop` |
| `multiply_mixed_canonical` | 18 | `push mov smulbb movs movt mul.w mvn.w smlatb sub.w mov.w movw smlabt asrs movw mul.w add.w add.w pop` |
| `multiply_ordinary_via_montgomery` | 35 | `push add mov.w movw smlabb asrs mvn.w smlabb smlabb asrs smlabb movw sxth smulbb movs movt mul.w smlabt smlabt asrs movw mul.w add.w smulbb movs movt mul.w smlatb sub.w smlabt asrs mul.w add.w add.w pop` |
| `multiply_radix256_mixed_canonical` | 23 | `push mov smulbb uxtb mvn.w mul.w add.w uxtb movw mul.w add.w movs movt add.w mov.w movw smlabt asrs movw mul.w add.w add.w pop` |
| `add` | 11 | `push mov add sub.w mov.w movw smlabb asrs mvn.w smlabb pop` |
| `negate` | 13 | `push mov movw movt subs mov.w movw smlabb asrs mvn.w mul.w subs pop` |
| `subtract` | 11 | `push mov subs sub.w mov.w movw smlabb asrs mvn.w smlabb pop` |

The constant remainder uses LLVM's reciprocal 0x3afb7681 and `UMULL`
for the high word, followed by subtraction, shifts and `MLS`. There
is no `UDIV` or helper. Explicit unsigned Barrett also uses native
`UMULL`, and LLVM combines the quotient product and subtraction with
`MLA` and a negative constant. It then normalizes the remainder with
the centered reciprocal and rebiasing. The build with overflow checks
on uses fewer instructions for this normalization.

Signed Montgomery forms the high-half correction by multiplying
with 0xf3010000, then uses `SMLABT` to combine the signed correction
with the input. The isolated product uses `SMULBB`. LLVM emits a
logical final shift in raw REDC because returning just the low
16 bits preserves the bit pattern of the source arithmetic shift
followed by narrowing. Radix-256 extracts each unsigned low byte
with `UXTB`, uses explicit multiplies by the low bits of $-13$
and folds shifts into adds. The last shift can be logical because the
result is narrowed to 16 bits. Centered Barrett emits halfword
multiply-accumulate instructions for the reciprocal and modulus.
The disassembly shows halfword sign and zero extensions where
required by consumers. No packed halfword add/subtract instruction
was selected for the elementwise array probes.

The two-product probe emits two `LDR` instructions from four-byte
aligned pairs, `MOVS r2,#0` and `SMLAD r0,r1,r0,r2`.
With centered inputs the sum has magnitude at most 5,537,792.
For general operand bounds a sufficient condition is
$A_0B_0+A_1B_1\le 2147483647$. Arbitrary `i16` pairs can
exceed that limit by one when both products are
$(-32768)^2$. `SMLAD` returns a sum of two signed halfword
products plus the accumulator. It provides no independent second
result for an elementwise multiplication.

### Array and fixed-schedule instructions

Loop counts include address arithmetic and the loop branch. Static
counts include setup, cleanup and any alignment `NOP`. An array loop
executes exactly 256 times. The final row executes its body twice.

| Probe | Loop offsets, release | Static / loop, release | Static / loop, checked | Contract |
| --- | --- | ---: | ---: | --- |
| `remainder_array` | 0x18–0x42 | 23 / 13 | 23 / 13 | C ordinary × C ordinary → C ordinary |
| `barrett_array` | 0x28–0x5e | 30 / 16 | 27 / 14 | Same |
| `montgomery_array` | 0x18–0x3a | 21 / 11 | 21 / 11 | S × S → signed REDC interval |
| `mixed_canonical_array` | 0x24–0x5a | 29 / 16 | 27 / 15 | Ordinary S × Montgomery S → ordinary C |
| `radix256_mixed_array` | 0x28–0x6a | 34 / 20 | 32 / 18 | Same |
| `public_constant_array` | 0x20–0x3a | 19 / 8 | 19 / 8 | Ordinary S × encoded public 17 → ordinary signed REDC interval |
| `normalize_array` | 0x18–0x2e | 16 / 7 | 16 / 7 | Full signed halfword → S |
| `add_array`, `subtract_array` | 0x18–0x3c | 22 / 12 | 22 / 12 | Equal-scale C, result C |
| `scheduled_products` | 0x1c–0x216 | 146 / 129 | 154 / 137 | Two blocks of 39 mixed-scale products → ordinary S |

The release loop bodies contain the following instruction sequences.

```text
remainder_array
  mov ldrh.w ldrh.w mul.w umull sub.w add.w lsrs adds mls cmp.w strh.w bne.n
barrett_array
  mov ldrh.w ldrh.w mul.w umull mla adds add.w smlabt asrs mul.w
  add.w add.w cmp.w strh.w bne.n
mixed_canonical_array
  ldrsh.w ldrsh.w mov mul.w mul.w smlatb sub.w smlabt asrs mul.w
  adds add.w add.w cmp.w strh.w bne.n
radix256_mixed_array
  ldrsh.w ldrsh.w mov mul.w uxtb mul.w add.w uxtb mul.w add.w
  add.w smlabt asrs mul.w adds add.w add.w cmp.w strh.w bne.n
montgomery_array
  ldrsh.w ldrsh.w mov mul.w mul.w adds smlabt lsrs cmp.w strh.w bne.n
public_constant_array
  ldrsh.w subs mul.w mul.w smlabt mov.w strh.w bne.n
normalize_array
  ldrsh.w subs smlabb mov.w smlabb strh.w bne.n
add_array
  ldrh.w ldrh.w mov add sub.w smlabb adds asrs smlabb cmp.w strh.w bne.n
subtract_array
  ldrh.w ldrh.w mov subs sub.w smlabb adds asrs smlabb cmp.w strh.w bne.n
```

The release fixed schedule emits 78 signed halfword loads per
block, one coefficient `MUL`, 38 `SMLABB` instructions, and
one correction sequence ending in `SMLABT` and shifted add.
The other `MUL` and `MLA` instructions form the public block
addresses or the Montgomery correction. The inner product loop is
fully unrolled, and the outer backedge executes on a register
initialized to one and cleared for the second block. The final
centered normalization follows the loop. The checked variant adds
fixed-offset register spills and reloads. The two-product probe
recognizes `SMLAD`, while the long accumulation uses halfword MACs
along a dependent accumulator chain.

### Execution review and cost

In both optimized objects the retained arithmetic and development
probes other than the original mask have no secret-conditioned
instructions, division, or arithmetic helper calls. The array
backedges consume a public index or remaining element count. The
other memory operations are indexed by that public index, use
fixed offsets in the unrolled blocks, or access fixed stack slots.
Scalar return addresses and stack locations come from the calling
convention. The multiplications and shifts consume field data.
The interpretation as secret-independent execution is conditional
on operand-independent timing of the emitted arithmetic instructions
and on memory timing based on public addresses. The documentation
consulted does not establish that assumption for the full instruction mix.

The original sign mask is unsuitable for production in the examined
release configuration. The `CMP` tests the field value and
`IT MI; ADDWMI` predicates the correction on its sign.
The checked comparison lowers to a predicated return and retains
a panic helper for its overflow check. The check is provably
non-failing under the documented input interval.
The shifted centered replacement produces straight-line code.
Initial narrower subtractions in Barrett and Montgomery emitted
overflow paths in the checked probe. Widening them and proving the
result casts removed those paths in the examined checked object.
The checked field and schedule use the ordinary overflow
policy and no compiler or lint override to hide those paths.

Every coefficient candidate uses two bytes. A 256-element array
uses 512 bytes. A typical two-input array probe transfers two
halfword loads and one halfword store per coefficient, plus
public ABI saves and restores. The 32-bit product or accumulator
and the Barrett 64-bit intermediate are register intermediates here.
Barrett's long product occupies a register pair. Release
remainder and raw Montgomery loops save six registers, Barrett
and mixed signed Montgomery save eight, and mixed radix-256 saves
nine. Constants move into registers once at entry in these loops.
The inlined counts therefore differ from the per-call scalar counts.

For canonical ordinary inputs and a canonical ordinary result,
the isolated remainder takes 14 instructions versus 21 for
Barrett in release, with 13 versus 16 per inlined element.
The checked array comparison is 13 versus 14. The remainder's
reciprocal dependency ends in `MLS`; Barrett's dependency ends
in the separate normalization. Signed Montgomery takes 10
instructions for a bounded raw product versus 12 for radix-256,
and the raw result intervals differ. With the same ordinary and pre-encoded
inputs and canonical output, the release isolated counts rise to
18 and 23 respectively, and the array loop counts to 16 and 20.
With two canonical ordinary inputs and no amortized encoding,
the signed Montgomery probe centers both, encodes one, reduces
the product and normalizes to C in 35 instructions. This
comparison includes the costs of the conversion and normalization.
Fully scaled arithmetic can amortize conversions across multiple
operations, depending on the eventual pipeline.

In a serial issue model that charges one cycle per loop instruction
and assumes ready operands, no pairing and zero stalls, the cost
estimates are 13 and 16 cycles per coefficient for the remainder and
Barrett loops, or 16 and 20 for the two mixed-to-canonical loops.
These are instruction-count-based estimates under stated assumptions.
At 152 MHz, one modeled cycle is about 6.58 ns. The model omits the
effects of branch refill, load-use stalls, flash and cache behavior,
multiply-result dependencies and limited instruction pairing.
The divider's documented timing is irrelevant to these emitted loops.
There is insufficient instruction-specific timing evidence to rank
close candidates by actual cycles or give cycle bounds. No measurements
were performed.

The remainder and radix-256 probes stay development-only. The
remainder is a competitive ordinary baseline for this compiler and
target, and needs review on any configuration where its lowering
changes. Radix-256 is mathematically correct over its contract and
has no observed data-dependent scheduling. Its wider negative
range and normalization cost affect comparisons. Signed Montgomery,
centered normalization and the ordinary building blocks are
portable candidates awaiting review and integration.

## Verification results and review status

The following local commands and CI policy equivalents passed.

```sh
cargo fmt --all --check
rustfmt --check --edition 2024 crates/cryptographic_primitives/kytheros_mlkem/dev/probe.rs
find crates -type f -name '*.rs' -exec awk '
  length($0) > 80 {
    printf "%s:%d: %d characters (limit 80)\n", FILENAME, FNR, length($0)
    failed = 1
  }
  END { exit failed }
' {} +
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
/usr/bin/time -p cargo test --workspace --all-targets --locked
cargo test --doc --workspace --locked
RUSTDOCFLAGS="-D rustdoc::broken_intra_doc_links" cargo doc --workspace --no-deps --locked
cargo check --workspace --locked --target thumbv6m-none-eabi
cargo build --workspace --release --locked --target thumbv8m.main-none-eabi
git diff --check
```

The 155-test host workspace run took 73.48 s wall time, with
18.18 s reported for the seven field tests. All existing SHA-2,
SHA-3, SHAKE, AES and platform tests passed. All 24 doctests passed,
including six expected compile failures. The Cortex-M33 archive
inspection with `arm-none-eabi-ar t` and `arm-none-eabi-nm -aC`
showed metadata and an object with only a file symbol. The private
building blocks have no production callers yet. The hosted oracle,
tests and development probes are outside the embedded library build.

The non-hosted-test module has a temporary `expect(dead_code)`
with removal required when the arithmetic gains production callers.
This is the sole lint exception. The investigative choices were
the private interval and scaling contracts, shifted centered
canonical normalization after inspecting the mask lowering, and
an explicit checked-code probe alongside the release probe.
The signed Euclidean-remainder baseline was optional and omitted.
The code-generation study used stand-alone objects. Final linked
code, including the eventual caller and build configuration, remains
subject to renewed review.

Source review and mathematical verification leave secret-independent
physical execution, physical side-channel resistance, fault resistance,
secure zeroization, independent security audit, CAVP algorithm validation,
CMVP module validation, and production readiness unestablished. The
maintainer retains approval of the arithmetic proofs, emitted code and
future representation and integration decisions. The investigation stops
at scalar field arithmetic.
