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

Canonical normalization accepts `[-4993, 6657]` and returns
`[0, 3328]` at the input scale. The original construction centered
`x - 1664` and added 1664 to the result. The adopted construction
uses the bias for the quotient and subtracts the quotient times the
modulus directly from `x`. The proof and comparative evidence follow
below. The earlier sign mask remains a development comparison.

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

### Canonical normalization refinement

The input is an `i16` representative with `-4993 <= x <= 6657`.
With modulus `q = 3329`, bias `b = 1664`, and reciprocal
`v = 20159`, the original construction was:

```text
s = x - b
k = floor((v*s + 2^25) / 2^26)
centered = s - k*q
result = centered + b
```

The biased value lies in `[-6657, 4993]`, within the signed
halfword domain of the [centered Barrett proof](#centered-barrett).
That proof gives the exact nearest integer to `s/q`. Therefore

$$
k=\left\lfloor\frac{x-1664}{3329}+\frac12\right\rfloor
 =\left\lfloor\frac{x+1/2}{3329}\right\rfloor
 =\left\lfloor\frac{x}{3329}\right\rfloor.
$$

For the last equality, write `x = jq + r` by Euclidean division
with `0 <= r <= q-1`, including when x is negative.
Then `0 <= r + 1/2 < q`, so adding one half to the numerator
does not advance the quotient. Substituting `s = x - b` in
`s - k*q + b` gives exactly `x - k*q` in the integers.
As k is the Euclidean quotient, this is the canonical residue.
The quotient transitions inside the input interval occur at
`-3329`, `0`, and `3329`.

| Computation | Exact interval | Rust representation |
| --- | --- | --- |
| Original input after sign extension | `[-4993, 6657]` | `i32` |
| Bias subtraction `s = x - 1664` | `[-6657, 4993]` | `i32` |
| Reciprocal product `20159*s` | `[-134198463, 100653887]` | `i32` |
| Rounded numerator `20159*s + 33554432` | `[-100644031, 134208319]` | `i32` |
| Arithmetic right shift by 26 | `[-2, 1]` | `i32` |
| Quotient product `k*3329` | `[-6658, 3329]` | `i32` |
| Difference `x-k*3329` | `[0, 3328]` | `i32` |
| Canonical result | `[0, 3328]` | `u16` |

Positive multipliers make the product and numerator bounds follow
from their endpoints. The shift floors division by `2^26`,
including for negative numerators. The quotient extrema occur at
the input endpoints. The final interval uses the dependence of
k on x through Euclidean division, and both extrema occur
(for example, at `0` and `-1`). Every ordinary operation fits
its type and the final narrowing preserves the integer value.
The selected implementation uses no wrapping. In the comparison
candidate the bias used `i16::wrapping_sub`. Its result equals the
exact shifted integer here because the entire shifted interval
fits `i16`.

Separately, the output identity holds modulo `2^16`. This explains
why LLVM could sometimes cancel the biases after narrowing in the
earlier implementation. The source proof is the bounded integer
argument above. Production correctness does not depend on
compiler cancellation, narrowing of intermediates by LLVM,
or selection of any specific instruction.
[Supplementary overflow-check codegen investigation](ml-kem-overflow-check-codegen.md)

The implementation passes the widened biased input to the same private
`centered_quotient` helper as centered normalization, then computes
`x - k*q` directly. It preserves the mathematical function across its
entire original domain and removes redundant output arithmetic. The
integer bounds and the unconditional correction preserve the existing
integer-safety and scheduling contracts. The code states the identity
explicitly, avoiding dependence on the prior optimization trajectory.
The Cortex-M33 probe comparison below also favors this form.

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
| Canonical normalization against oracle, original shifted expression and interval | 11,651 per check |\n| Original sign-mask contract | 6,658 |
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

The canonical normalization equivalence test compares with the
independent Euclidean oracle first, then the original shifted expression,
and checks the interval separately. The exhaustive input sequence
includes both endpoints, zero, every in-domain multiple of the modulus
and their immediate neighbors. The original expression exists only in
the hosted test and the historical development reproducer.

## Phase 1 Cortex-M33 generated-code baseline\n\nThis section records the original shifted-centered construction.\nUse revision `742e344106bfa5bae2c876bf01132aa7c7df3f63`\nfor these historical observations. The refinement comparison follows\nin a separate section.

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

## Phase 1 verification results and review status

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

## Refinement Cortex-M33 comparison

The comparison used the documented CPU-default features and build
settings on Rust 1.98.1 (LLVM 22.1.8), GNU Arm binutils 2.42,
`thumbv8m.main-none-eabi`, `cortex-m33`, optimization level 3,
fat LTO, one codegen unit and aborting panic. Each candidate was
compiled with overflow checks off and on. The original field source
is from the historical revision specified above. The same development
probe source, including the added isolated normalizer and unary arrays,
was used for all candidates.

The wrapped and widened columns express the respective folded
computations inline in the normalizer. The adopted form also uses
widened arithmetic, with the quotient expression factored into
one shared private helper. In this context it trades neither
readability nor code generation for the reuse. A widened bias
followed by an explicit `i16` cast and sign extension was also
tried. Its counts matched the wrapped candidate for the rows below.
A cast back to a halfword is unnecessary under the contract.

### Instruction counts

Each cell gives unchecked / checked. Isolated counts include prologue
and return. Loop counts run from the backedge target to its branch,
inclusive.

| Isolated probe | Original | Folded wrapped | Folded widened | Adopted shared widened |
| --- | ---: | ---: | ---: | ---: |
| Canonical normalization | 10 / 10 | 10 / 10 | 9 / 9 | 9 / 9 |
| Canonical addition | 11 / 11 | 11 / 11 | 10 / 10 | 10 / 10 |
| Canonical subtraction | 11 / 11 | 11 / 11 | 10 / 10 | 10 / 10 |
| Canonical negation | 13 / 13 | 13 / 13 | 11 / 11 | 11 / 11 |
| Barrett multiplication | 21 / 18 | 19 / 18 | 17 / 17 | 17 / 17 |
| Mixed Montgomery to canonical | 18 / 16 | 17 / 16 | 16 / 15 | 16 / 15 |
| Mixed radix-256 to canonical | 23 / 21 | 21 / 21 | 18 / 18 | 18 / 18 |

| Array loop | Original | Folded wrapped | Folded widened | Adopted shared widened |
| --- | ---: | ---: | ---: | ---: |
| Canonical normalization | 8 / 8 | 8 / 8 | 7 / 7 | 7 / 7 |
| Canonical addition | 12 / 12 | 12 / 12 | 11 / 11 | 11 / 11 |
| Canonical subtraction | 12 / 12 | 12 / 12 | 11 / 11 | 11 / 11 |
| Canonical negation | 9 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| Barrett multiplication | 16 / 14 | 14 / 14 | 13 / 13 | 13 / 13 |
| Mixed Montgomery to canonical | 16 / 15 | 15 / 15 | 14 / 14 | 14 / 14 |
| Mixed radix-256 to canonical | 20 / 18 | 18 / 18 | 17 / 17 | 17 / 17 |

The wrapped candidate reproduces the earlier improvements. The
widened form lets LLVM combine the bias and rounding constant
as `33554432 - 1664*20159 = 9856`. For the widened source this
reassociation is within `i32` even before the final narrowing,
including with checks on. The wrapped candidate's halfword wrap
is visible to LLVM and the bias was emitted separately in the
examined arithmetic. The adopted form therefore saves one more
instruction in each of the three multiplication loops and
preserves the simple widened source. No instruction-count
regressions were observed in the other consumers examined.
The centered-only operations, raw Montgomery, constant remainder,
and fixed-schedule probes retained their prior instruction sequences
within each policy. Standalone `reduce_u32` moved from 18 / 15
to 14 / 14, and canonical ordinary multiplication via Montgomery
moved from 35 / 34 to 34 / 34.

### Emitted instructions and resource use

The adopted isolated normalizer emits the following instructions
under both policies. Signed bottom halfwords are denoted by
`SMLABB`. The last MAC returns the low halfword of the original
input minus the modulus times the quotient.

```asm
push    {r7, lr}
mov     r7, sp
mov.w   r1, #9856
movw    r2, #20159
smlabb  r1, r2, r0, r1
asrs    r1, r1, #26
mvn.w   r2, #3328
smlabb  r0, r1, r2, r0
pop     {r7, pc}
```

The adopted Barrett array body is identical under both policies.

```asm
mov     r6, r3
ldrh.w  r3, [r0, r3, lsl #1]
ldrh.w  r4, [r1, r6, lsl #1]
mul.w   r3, r4, r3
umull   r4, r5, r3, ip
mla     r4, r5, lr, r3
adds    r3, r6, #1
smlabb  r5, r9, r4, r8
asrs    r5, r5, #26
smlabb  r4, r5, sl, r4
cmp.w   r3, #256
strh.w  r4, [r2, r6, lsl #1]
bne.n   0x24
```

The first `MLA` uses `lr=62207` to form the remainder's low
halfword, with `ip=1290167` in `UMULL`. The two `SMLABB` use
the hoisted `r8=9856`, `r9=20159` and `sl=-3329`. The original
unchecked loop used `r4` for the index, `r3` for the remainder
then biased operand, and separate `MUL.W`, shifted `ADD.W`
and rebias `ADD.W` for output. The wrapped unchecked candidate
retains the first-register assignment and the high-halfword
bias with `lr=0xf9800000`, but uses a single full-word `MLA`
on the saved remainder. The selected version uses `r3` for the
index and `r4` for the remainder and result, and keeps the
same eight saved registers. All forms load two halfwords and
store one per element.

The signed mixed loop keeps the REDC numerator in a register.
`SMLABT` takes the signed top halfword of that numerator and
uses 9856 for the rounding term. The final correction uses
`MUL.W` and shifted `ADD.W`. Its checked code uses `r9=-3329`
for both corrections and logically extracts the top halfword
for the final sum, while unchecked uses `sl=62207` for the final
product and an arithmetic shift. The low halfword of the sum
is the same. The radix-256 loop uses `UXTB`, `MUL.W` and shifted
`ADD.W` for each step, then `SMLABB` with 9856 and the signed
low halfword. Its final recombination is `MLA` with 62207
unchecked and `SMLABB` with −3329 checked. Both use eight saved
registers compared with nine in the original radix-256 loop.
Both mixed loops preserve the coefficient load and store counts.

Canonical add and subtract put their widened sum or difference
directly into the reciprocal MAC with 9856. Isolated negation
uses `NEGS` for the numerator input and ends with `MUL.W`
and `SUBS` against the original input. The unary array probes
use one coefficient load and one store, and the add/subtract
loops use two coefficient loads and one store. Constants are
hoisted outside the loops. Canonical negation has the same
steady-state count and a shorter static body, 18 instructions
versus 22, in both policies.


For the remaining adopted probes, the table gives emitted mnemonic
sequences. For arrays it lists the loop body. The disassembly
commands below also show operands and each preheader.

| Probe | Unchecked | Checked when different |
| --- | --- | --- |
| `add` | `push mov add mov.w movw smlabb asrs mvn.w smlabb pop` | Same |
| `subtract` | `push mov subs mov.w movw smlabb asrs mvn.w smlabb pop` | Same |
| `negate` | `push mov negs mov.w movw smlabb asrs mvn.w mul.w subs pop` | Same |
| `multiply_barrett` | `push mov uxth uxth mul.w movw movt umull movw mla mov.w movw smlabb asrs mvn.w smlabb pop` | Same |
| `multiply_mixed_canonical` | `push mov smulbb movs movt mul.w mvn.w smlabt mov.w movw smlabt asrs movw mul.w add.w pop` | `push mov smulbb movs movt mul.w mvn.w smlabt mov.w movw smlabt asrs mul.w add.w pop` |
| `multiply_radix256_mixed_canonical` | `push mov smulbb uxtb mvn.w mul.w add.w uxtb movw mul.w add.w mov.w movw smlabb asrs movw mla pop` | `push mov smulbb uxtb mvn.w mul.w add.w uxtb movw mul.w add.w mov.w movw smlabb asrs mvn.w smlabb pop` |
| `normalize_canonical_array` | `ldrsh.w subs smlabb mov.w smlabb strh.w bne.n` | Same |
| `add_array` | `ldrh.w ldrh.w mov add smlabb adds asrs smlabb cmp.w strh.w bne.n` | Same |
| `subtract_array` | `ldrh.w ldrh.w mov subs smlabb adds asrs smlabb cmp.w strh.w bne.n` | Same |
| `negate_array` | `ldrh.w subs rsb smlabb mov.w mul.w sub.w strh.w bne.n` | Same |
| `mixed_canonical_array` | `ldrsh.w ldrsh.w mov mul.w mul.w smlabt smlabt asrs adds mul.w add.w cmp.w strh.w bne.n` | Same |
| `radix256_mixed_array` | `ldrsh.w ldrsh.w mov mul.w uxtb mul.w add.w uxtb mul.w add.w smlabb asrs adds mla cmp.w strh.w bne.n` | `ldrsh.w ldrsh.w mov mul.w uxtb mul.w add.w uxtb mul.w add.w smlabb adds asrs smlabb cmp.w strh.w bne.n` |

### Reproduction for the refinement

Run this Bash excerpt from the workspace root. It builds scratch
copies of the original and both inline folded candidates using the
current probe. The adopted source is copied directly.

```bash
mlkem=crates/cryptographic_primitives/kytheros_mlkem
baseline=742e344106bfa5bae2c876bf01132aa7c7df3f63
scratch=$(mktemp -d)
mkdir "$scratch/src" "$scratch/dev"
cp "$mlkem/dev/probe.rs" "$scratch/dev/"
cp "$mlkem/src/comparison.rs" "$scratch/src/"
git show "$baseline:$mlkem/src/field.rs" > "$scratch/original.rs"

for candidate in original wrapped widened adopted; do
  case "$candidate" in
    original) cp "$scratch/original.rs" "$scratch/src/field.rs" ;;
    adopted) cp "$mlkem/src/field.rs" "$scratch/src/field.rs" ;;
    wrapped|widened)
      awk -v candidate="$candidate" '
        /^pub\(super\) fn normalize_canonical\(/ {
          print
          if (candidate == "wrapped")
            print "    let shifted = i32::from(value.wrapping_sub(CENTER as i16));"
          else {
            print "    let value = i32::from(value);"
            print "    let shifted = value - CENTER;"
          }
          print "    let quotient = (20_159 * shifted + (1 << 25)) >> 26;"
          if (candidate == "wrapped")
            print "    (i32::from(value) - quotient * MODULUS) as u16"
          else
            print "    (value - quotient * MODULUS) as u16"
          skip = 1
          next
        }
        /^}/ { skip = 0 }
        !skip
      ' "$scratch/original.rs" > "$scratch/src/field.rs"
      ;;
  esac
  for checks in no yes; do
    out="$scratch/$candidate-$checks"
    rustc --edition 2024 --crate-name mlkem_probe --crate-type lib \
      --target thumbv8m.main-none-eabi -C target-cpu=cortex-m33 \
      -C opt-level=3 -C lto=fat -C codegen-units=1 -C panic=abort \
      -C overflow-checks="$checks" -D warnings \
      --emit=obj="$out.o",llvm-ir="$out.ll" "$scratch/dev/probe.rs"
    arm-none-eabi-objdump -drC "$out.o" > "$out.dis"
    arm-none-eabi-nm -uC "$out.o"
    arm-none-eabi-readelf -A "$out.o"
  done
done
```

### Execution review and deferred timing work

All canonical consumers examined use an unconditional reciprocal
calculation and correction. The reviewed objects have no coefficient-
dependent conditional branches or predicated instructions on these
paths. Comparisons in the array bodies test the index or remaining
element count and their flags feed public loop backedges. Flag-setting
arithmetic on field values does not feed those conditions. Operand
addresses use the public index and fixed base pointers. No division,
arithmetic helpers or overflow failure paths appeared in the
examined normalizer or its consumers, in either build. The only
panic reference in any checked probe object is the separate
development sign-mask control, whose overflow branch is unreachable
under its documented input bounds. Its unchecked sign predication
remains a separate historical observation.

The instruction counts do not establish processor-specific
operand-independent latency or physical timing. Future work
includes operand-dependent latency of the relevant Cortex-M33
instructions, timing of condition-passed and condition-failed
register-only instructions in `IT` blocks, instruction pairing
and dependencies, multiply and MAC latency and throughput,
memory-system and instruction-fetch effects, and inspection of
actual linked cryptographic callers. Physical timing characterization
on the STM32U5A5ZJ remains deferred. Execution-time independence
and physical leakage resistance require separate evidence.

### Refinement verification results

All 11,651 inputs matched the independent Euclidean oracle and
the original shifted-centered expression, and passed the separate
output-interval assertion. An independent enumeration with exact
integers also reproduced the extrema in the bounds table and
confirmed each reciprocal quotient against floor division by 3329.
Existing exhaustive tests of consumers remained in place and passed,
including all canonical ordinary Barrett pairs and canonical
normalization of the mixed and bounded multiplication results.

| Hosted run | Result | Test harness time | Command wall time |
| --- | --- | ---: | ---: |
| Locked workspace, default settings | 155 passed, including all seven field tests | 24.49 s for the field tests | 82.72 s |
| ML-KEM, explicit overflow checks off | 7 passed | 23.99 s | 25.44 s |
| ML-KEM, explicit overflow checks on | 7 passed | 26.27 s | 27.66 s |

The explicit checks used the unoptimized hosted test profile and
isolated scratch target directories. Verbose Cargo output showed
the requested `-C overflow-checks` option on the test binary in
each run. The command wall times include compilation and may
reflect parallel host work. No Cargo profile was modified.

```sh
cargo fmt --all --check
rustfmt --check --edition 2024 crates/cryptographic_primitives/kytheros_mlkem/dev/probe.rs
find crates -type f -name '*.rs' -exec awk '
  length($0) > 80 { print FILENAME, FNR, length($0); failed = 1 }
  END { exit failed }
' {} +
cargo check --workspace --all-targets --locked
cargo build --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
/usr/bin/time -p cargo test --workspace --all-targets --locked
cargo test --doc --workspace --locked
RUSTDOCFLAGS="-D rustdoc::broken_intra_doc_links" cargo doc --workspace --no-deps --locked
cargo check --workspace --locked --target thumbv6m-none-eabi
cargo build --workspace --release --locked --target thumbv8m.main-none-eabi
git diff --check
for checks in no yes; do
  /usr/bin/time -p env RUSTFLAGS="-C overflow-checks=$checks" \
    cargo test -vv --locked -p kytheros_mlkem --lib \
    --target-dir "/tmp/mlkem-adopt-tests-$checks"
done
```

All listed checks passed, including 24 doctests. The maintainer's
remaining review is the source proof and the compiler-specific
evidence. Future linked-code and physical timing review remain
separate from this refinement.
