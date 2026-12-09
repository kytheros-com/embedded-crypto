# ML-KEM supplementary investigation of overflow-check code generation

Draft engineering record for branch `primitive/ml-kem`. This investigation
reproduces the [phase 1 field-arithmetic record](ml-kem-field-arithmetic.md)
using the same [array probes](../../crates/cryptographic_primitives/kytheros_mlkem/dev/probe.rs).

**Historical baseline.** The production source examined here predates
adoption of the folded canonical normalizer. Use revision
`742e344106bfa5bae2c876bf01132aa7c7df3f63` for the historical
builds. The [adoption record](ml-kem-field-arithmetic.md#canonical-normalization-refinement)
documents the selected expression and subsequent comparison.

## Result

All reported loop counts reproduced. The checked build retains arithmetic
function calls in Rust MIR. LLVM simplifies their overflow checks and
narrows the returned arithmetic in separate callees before inlining them.
After inlining, InstCombine cancels the bias and rebias in the returned
value. The unchecked build inlines the arithmetic earlier in MIR. Its
first LLVM InstCombine forms a sign-extension idiom that leaves the
biased value in the output expression too. These different optimized
expressions give the ARM backend different multiply-accumulate patterns.

The checked Barrett loop uses one `SMLABB` to compute the final
`remainder - quotient * 3329`, saving two instructions per element.
The unsigned quotient estimate and initial remainder use the same
instruction families in both builds. The decisive cancellation is
a low-halfword identity and does not require stronger no-wrap facts.
Expressing it directly in safe Rust obtains the shorter loop with
overflow checks off.

## Reproduction

Rust 1.98.1 (`48a229ceaefd4985c50990b14116b6d856af0985`), LLVM
22.1.8 and GNU Arm binutils 2.42 (`2.42-1ubuntu1+23`) match the
original record. The host is x86-64 Linux. Both objects use
`thumbv8m.main-none-eabi`, `cortex-m33`, CPU-default features,
optimization level 3, fat LTO, one codegen unit, and aborting panic.
ELF attributes confirm Thumb, Armv8-M Mainline and DSP in both.
Only `overflow-checks` differs between the primary builds.

Run the commands from the workspace root.

```bash
rustc -vV
arm-none-eabi-objdump --version
mlkem_dev=crates/cryptographic_primitives/kytheros_mlkem/dev
mlkem_flags=(--edition 2024 --crate-type lib --target thumbv8m.main-none-eabi
  -C target-cpu=cortex-m33 -C opt-level=3 -C lto=fat -C codegen-units=1
  -C panic=abort -D warnings)
for checks in no yes; do
  out="/tmp/mlkem-overflow-$checks"
  rustc "${mlkem_flags[@]}" --crate-name mlkem_probe \
    -C overflow-checks="$checks" \
    --emit=obj="$out.o",llvm-ir="$out.ll",mir="$out.mir" \
    "$mlkem_dev/probe.rs"
  arm-none-eabi-objdump -drC "$out.o" > "$out.dis"
  arm-none-eabi-nm -uC "$out.o"
  arm-none-eabi-readelf -A "$out.o"
done
```

Loop counts include the first instruction at the backedge target and
the branch itself. Static counts include entry, exit and padding.

| Probe | Loop, unchecked / checked | Static, unchecked / checked |
| --- | ---: | ---: |
| `remainder_array` | 13 / 13 | 23 / 23 |
| `barrett_array` | 16 / 14 | 30 / 27 |
| `montgomery_array` | 11 / 11 | 21 / 21 |
| `mixed_canonical_array` | 16 / 15 | 29 / 27 |
| `radix256_mixed_array` | 20 / 18 | 34 / 32 |
| `normalize_array` | 7 / 7 | 16 / 16 |
| `add_array`, `subtract_array` | 12 / 12 | 22 / 22 |
| `scheduled_products` | 129 / 137 per block | 146 / 154 |

## Barrett loop disassembly

Let `T = a*b`, `j = (T*1290167) >> 32`, and `r = T - j*3329`.
Let `s = r - 1664` and `k = (20159*s + 33554432) >> 26` with
arithmetic right shift. Instructions below are paired by role.

| Unchecked | Checked | Meaning |
| --- | --- | --- |
| `28 mov r6,r4` | `24 mov r6,r3` | Save public index for second load and store |
| `2a ldrh.w r4,[r0,r4,lsl #1]` | `26 ldrh.w r3,[r0,r3,lsl #1]` | Load unsigned left coefficient |
| `2e ldrh.w r5,[r1,r6,lsl #1]` | `2a ldrh.w r4,[r1,r6,lsl #1]` | Load unsigned right coefficient |
| `32 mul.w r4,r5,r4` | `2e mul.w r3,r4,r3` | Form T |
| `36 umull r5,r3,r4,ip` | `32 umull r4,r5,r3,ip` | High word is j |
| `3a mla r3,r3,sl,r4` | `36 mla r4,r5,lr,r3` | Compute T + j·62207, with low halfword r |
| `3e adds r4,r6,#1` | `3a adds r3,r6,#1` | Advance public index |
| `40 add.w r3,lr,r3,lsl #16` | `3c sub.w r5,r4,#1664` | Put s in the high or low halfword, respectively |
| `44 smlabt r5,r9,r3,r8` | `40 smlabb r5,r9,r5,r8` | Reciprocal numerator from signed high or low halfword |
| `48 asrs r5,r5,#26` | `44 asrs r5,r5,#26` | Compute k |
| `4a mul.w r5,r5,sl` | `46 smlabb r4,r5,sl,r4` | Unchecked multiplies by 62207. Checked multiplies by signed −3329 and adds the saved remainder |
| `4e add.w r3,r5,r3,asr #16` | | Unchecked adds s |
| `52 add.w r3,r3,#1664` | | Unchecked rebiases |
| `56 cmp.w r4,#256` | `4a cmp.w r3,#256` | Compare public next index |
| `5a strh.w r3,[r2,r6,lsl #1]` | `4e strh.w r4,[r2,r6,lsl #1]` | Store canonical low halfword |
| `5e bne.n 28` | `52 bne.n 24` | Public loop backedge |

Both preheaders load `ip=1290167`, `r8=33554432`, and `r9=20159`.
Unchecked loads `sl=62207` for both products and `lr=0xf9800000`
for the bias in the high halfword. Checked loads `lr=62207` for
the first remainder and `sl=-3329` with one `MVN.W` for the final
signed MAC. Replacing the two-instruction high-halfword bias setup
with the single `MVN.W` saves one preheader instruction. Both save
the same eight registers and use two halfword input loads and one
halfword store per coefficient. The checked induction register
changes from `r4` to `r3`. The checked result can consume the saved
remainder directly after k is ready, whereas the unchecked result
depends on a multiply, shifted add, and rebias add.

### Equivalence and safety

For canonical inputs, `T <= 11075584`. The estimate bound also holds
across the full `u32` reduction domain. The estimate is exact or one
low, so r is in `[0, 6657]`. Since 62207 is −3329 modulo 65536,
both first MLAs have low halfword r. Both bias paths extract the
same signed s in `[-1664, 4993]`. The centered reciprocal gives the
nearest integer to s/3329, which is 0 or 1 here. The first path
stores the low halfword of `k*62207 + s + 1664`, the second that of
`r - k*3329`. They are equal modulo 65536, and the residue is the
canonical integer in `[0, 3328]`. The source integer safety and
signed-reducer bounds are those of the phase 1 record. The machine's
high bits need not equal those of an intermediate if only the low
halfword is consumed.

For inputs outside the original contracts, neither compilation is
required to yield the canonical field result. Narrowing conversions
are explicit truncations, and the checked mode does not validate the
field bounds. Rust's checked and unchecked semantics for an overflowing
operation outside a routine's contract remain distinct even when an
optimized implementation erases a check by proving it unnecessary.

## LLVM dataflow and pass evidence

The following excerpts rename SSA values and omit pointer and loop
machinery. Both versions zero-extend two `i16` coefficient loads,
multiply at `i32` with `nuw`, zero-extend the product to `i64`,
multiply by the reciprocal with `nuw nsw`, then logically shift
right 32. Widths alone suffice for those flags. The loads have
definedness and alignment attributes without field-value range
metadata imposing `a,b <= 3328`. Both loops have an `i32` induction
phi with a `nuw nsw` increment and a public equality test against
256. Neither optimized arithmetic body contains a coefficient
comparison, selection or overflow intrinsic.

```llvm
; Unchecked. %j64 is the unsigned Barrett estimate.
%j = trunc nuw nsw i64 %j64 to i32
%jq = mul i32 %j, 62207
%r32 = add i32 %jq, %T32
%high = shl i32 %r32, 16
%biased_high = add i32 %high, -109051904
%s32 = ashr exact i32 %biased_high, 16
%weighted = mul nsw i32 %s32, 20159
%rounded = add nsw i32 %weighted, 33554432
%k = ashr i32 %rounded, 26
%correction = mul nsw i32 %k, 62207
%centered = add nsw i32 %correction, %s32
%low = trunc i32 %centered to i16
%result = add i16 %low, 1664
```

```llvm
; Checked. T64 is the zero-extended unsigned product.
%jq64 = mul nuw nsw i64 %j64, 62207
%r64 = add nuw nsw i64 %jq64, %T64
%r = trunc i64 %r64 to i16
%biased = add i16 %r, -1664
%s32 = sext i16 %biased to i32
%weighted = mul nsw i32 %s32, 20159
%rounded = add nsw i32 %weighted, 33554432
%k = ashr i32 %rounded, 26
%k16 = trunc nsw i32 %k to i16
%correction = mul i16 %k16, -3329
%result = add i16 %correction, %r
```

The remainder precursors differ in width and flags but are equivalent
in the observed low halfword. The unchecked `ashr exact` sign-extends
the top halfword. Its `exact` flag records that the bits shifted out
are zero. The checked `sext` expresses the same signed value from
the low halfword. The use of that value in the final sum is different,
independently of SSA names or register allocation.

1. **MIR.** The unchecked `--emit=mir` Barrett loop shows
   `center_i16` and `normalize_canonical` already inlined, with
   plain `Mul`, `Add` and `Sub`. In the checked MIR the loop calls
   `multiply_barrett`, and `normalize_canonical` still calls
   `center_i16`. Widened arithmetic uses operations such as
   `SubWithOverflow` and successor assertions. LLVM IR emitted with
   `-C no-prepopulate-passes` confirms the call-boundary difference
   precedes the LLVM pass pipeline. The checked input IR has
   `llvm.*.with.overflow` intrinsics, tests of the overflow bits,
   and corresponding panic blocks.
2. **Local InstCombine.** Checked `center_i16` enters LLVM
   separately with a sign-extended halfword as its input.
   InstCombine drops the overflow checks and forms the returned
   subtraction as an `i16` multiply by −3329 and an `add i16`
   with the original halfword. SimplifyCFG removes the now-empty
   blocks. CorrelatedValuePropagation marks the reciprocal
   numerator addition `nsw`. The separate canonical helper's
   widened bias and rebias also fit from halfword width alone
   and become two modular halfword additions.
3. **InlinerPass then InstCombine.** After LLVM inlines the checked
   `center_i16` into the canonical helper, the result becomes
   `(correction + (r - 1664)) + 1664` in `i16`. InstCombine replaces
   this with `correction + r`. The biased value remains live for
   quotient calculation. The simplified helper is subsequently
   inlined into Barrett. The cancellation is an identity in
   arithmetic modulo 65536, with no no-wrap flags on either add.
4. **Unchecked InstCombine.** The first InstCombine dump for
   unchecked Barrett already shows the high-halfword bias and
   sign-extension form. The widened centered sum uses the result
   of that extension, then truncates before adding 1664. The
   checked path simplifies the output while the original
   `i16` input is still apparent in the separate helper. In the
   unchecked path the later observed InstCombine and Reassociate
   runs leave the sign extension and final add in place.
5. **Instruction selection.** In checked Barrett, the first MAC
   consumes the signed bottom halfword after the bias, and the
   second MAC consumes k and the preserved remainder. The
   unchecked numerator takes its signed operand from the top
   halfword, and the output uses three separate operations.
   Allocation and scheduling account for register choices and
   instruction order, with the arithmetic difference visible
   already before instruction selection.

This is the checked normalizer immediately after InlinerPass and after
the subsequent InstCombinePass, with names simplified and the quotient
calculation omitted.

```llvm
; After InlinerPass
%shifted = add i16 %value, -1664
; %k16 uses the sign-extended %shifted.
%correction = mul i16 %k16, -3329
%centered = add i16 %correction, %shifted
%result = add i16 %centered, 1664

; After InstCombinePass, with the quotient calculation preserved
%result = add i16 %correction, %value
```

There are genuine flag differences, including `nuw nsw` on the
checked widened first remainder precursor and `nsw` on the
checked mixed-Montgomery halfword correction product. Both modes
carry `nsw` on the centered reciprocal numerator in final IR.
The crucial return-expression simplification neither learns the
field interval from those flags nor relies on them. The controls
below reproduce it with checks disabled.

To inspect intermediate evidence, continue in the same shell.
These mangled names are from the pinned build and can also be
read from the initial LLVM IR. The filter retains only changed
dumps of the relevant functions from the listed passes.

```bash
prefix=_RNvCsfPDSjFkYLMf_11mlkem_probe
field_prefix=_RNvNtCsfPDSjFkYLMf_11mlkem_probe5field
symbols="${prefix}13barrett_array,${field_prefix}10center_i16"
symbols="$symbols,${field_prefix}19normalize_canonical"
for checks in no yes; do
  out="/tmp/mlkem-overflow-$checks"
  rustc "${mlkem_flags[@]}" --crate-name mlkem_probe \
    -C overflow-checks="$checks" -C no-prepopulate-passes \
    --emit=llvm-ir="$out.initial.ll" "$mlkem_dev/probe.rs"
  rustc "${mlkem_flags[@]}" --crate-name mlkem_probe \
    -C overflow-checks="$checks" \
    -C "llvm-args=-print-changed -filter-print-funcs=$symbols" \
    --emit=llvm-ir="$out.traced.ll" "$mlkem_dev/probe.rs" 2>&1 |
    awk '
      /^\*\*\* / {
        keep = /IR Dump After (InstCombinePass|SimplifyCFGPass|InlinerPass|CorrelatedValuePropagationPass)/ &&
               /barrett_array|field10center_i16|field19normalize_canonical/ &&
               !/omitted|filtered/
      }
      keep
    ' > "$out.trace"
done
```

The observed snapshots identify where the two expression paths
separate. They leave open the exact compiler matcher worklist
ordering and numerical MIR inlining heuristic.

## Scalar reproducer and causal controls

[`overflow_codegen.rs`](../../crates/cryptographic_primitives/kytheros_mlkem/dev/overflow_codegen.rs)
takes a runtime `u32` whose low halfword is a signed representative
in `[-4993, 6657]`. The high halfword is arbitrary. This replaces only
the producer of the halfword and drops the array context and unsigned
quotient calculation. A scalar that took the bounded value directly
as an `i16` in a single function emitted nine instructions in both
builds. A wide input and the two original local helper boundaries
suffice to reproduce the difference.

```bash
for checks in no yes; do
  out="/tmp/mlkem-overflow-mini-$checks"
  rustc "${mlkem_flags[@]}" --crate-name mlkem_overflow \
    -C overflow-checks="$checks" \
    --emit=obj="$out.o",llvm-ir="$out.ll",mir="$out.mir" \
    "$mlkem_dev/overflow_codegen.rs"
  arm-none-eabi-objdump -drC "$out.o"
done
```

| Scalar variant | Unchecked / checked | Observed result |
| --- | ---: | --- |
| `normalize_wide` | 14 / 12 | Checked retains the original halfword in the output IR. Both builds form the high-halfword bias for the reciprocal. |
| `normalize_wrapping_center` | 14 / 14 | Defining the four center operations as wrapping restores early MIR inlining even with overflow checks enabled, and restores the unchecked output shape. |
| `normalize_folded` | 12 / 12 | Spelling out the canceled bias gives one final `MLA` in both builds. |

In the first variant the unchecked output ends in `MUL.W`,
`ADD.W ... ASR #16`, and `ADD.W ... #1664`, whereas the checked
output uses `SMLABB` with the incoming halfword. The second variant's
wrapping arithmetic leaves behavior identical on the full signed
halfword domain of the centered helper, where the original
32-bit intermediates already fit. The third computes the same shifted
halfword via `wrapping_sub`, the low-halfword equivalent of the
widened subtraction and cast. It returns `value - k*3329` directly.
The folded unchecked IR has ordinary `add i32` before a truncation
and uses `62207` for the correction product. Its full-word MLA
is legal because the result observes only the low halfword. The
checked build does not need to prove new algebraic facts about
any secret field values.

In a scratch copy of `dev/probe.rs` and its two included `src/` files,
the original array builds first reproduced the primary counts.
Replacing the four operations of `center_i16` with the explicit
wrapping operations used in `center_wrapping` restored checked
Barrett to 16 instructions, with its unchecked count still 16.
The same variation kept checked mixed and radix-256 at 15 and 18.
Replacing only `normalize_canonical` with the folded expression
below gave 14, 15 and 18 respectively **in both modes**. This
cancellation suffices for all three short loops. Wrapping the centered
helper alone is a causal control for Barrett, with different
inlining boundaries still available in the mixed kernels.

```rust
let shifted = i32::from(value.wrapping_sub(CENTER as i16));
let quotient = (20_159 * shifted + (1 << 25)) >> 26;
(i32::from(value) - quotient * MODULUS) as u16
```

Those experiments touched scratch files only. A temporary hosted
Rust harness tested the three retained scalar variants in both
overflow modes against `x.rem_euclid(3329)` for all 11,651 accepted
halfwords and four high-halfword patterns (`0`, `1`, `0x8000`,
and `0xffff`), totaling 46,604 inputs per variant and mode.

## Other kernels

- **Radix-256 mixed.** The two radix steps have the same arithmetic
  instruction sequence in both loop bodies. Checked IR uses the
  reduced low halfword in the output while still biasing into the
  top halfword for the quotient. It saves the unshifted result
  in `r3` and emits `smlabb r3,r6,fp,r3` at offset 0x56,
  with `fp=-3329`. This replaces unchecked `mul.w`, the
  add of the shifted biased remainder, and the rebias add.
  The reciprocal still uses `SMLABT`. Loop count drops by two.
- **Signed Montgomery mixed.** The checked IR likewise adds the
  halfword correction to the unbiased REDC quotient. It
  retains separate values for the unmodified 32-bit REDC numerator
  and the numerator with 1664 subtracted in the high halfword. The
  reciprocal MAC consumes this biased high halfword in both modes.
  The checked output uses `mul.w r4,r4,r9` with `r9=-3329` and
  `add.w r3,r4,r3,lsr #16` at 0x42 and 0x46. The shifted add
  extracts the original REDC halfword, so there is no third
  rebias instruction. For the stored halfword the logical shift
  has the same effect as the arithmetic shift followed by
  narrowing. The preheader can share the −3329 constant with
  REDC and eliminates the separate 62207 load. This saves one
  instruction in the loop and one at entry.
- **Unchanged cases.** `normalize_array` applies the centered
  normalizer directly. There is no canonical bias or rebias to
  cancel, and both versions use the same centered multiply,
  shift, and correction pattern. Raw `montgomery_array` has
  no final canonical normalization. Its signed-halfword
  correction, multiply-accumulate, and shift have the same
  instruction count. Remainder, canonical add and canonical
  subtract also reproduce their prior counts. In particular, the
  add and subtract input values come directly from halfword
  arithmetic and both modes already lower to the compact
  normalized expression.
- **Fixed schedule.** Both versions unroll 39 products and execute
  two public blocks with one REDC per block and a final
  normalization. The emitted block has 78 coefficient loads,
  one product multiply and 38 `SMLABB` product accumulations in
  both versions. Optimized IR already differs in the order of
  unrolled products. The unchecked sequence begins with low
  indices and the checked sequence with the high end, giving
  different live values for instruction selection and allocation.
  Checked code saves both input bases with `STRD` at entry,
  reloads them four times per block at fixed offsets (two loads
  each from `[sp,#0]` and `[sp,#4]`), and materializes constants
  and moves loop state differently. The four reloads, one
  extra `MOVS`, one additional `MVN.W` for the modulus, and
  two additional register or immediate moves account for the
  eight added instructions per block. No overflow test executes
  in either kernel. The allocator's exact spill-choice heuristic
  and the reason for the compiler's particular product ordering
  were outside the bounded investigation.

The signed Montgomery and radix-256 paths thus share the Barrett
return-expression cancellation, but the upstream value available
to a final MAC differs. Signed Montgomery still needs to extract a
halfword from the REDC numerator, and LLVM selected a multiply
with a shifted add in that case.

## Execution review and implications

The three improved loops, the unchanged comparisons and the
fixed schedule have no coefficient-dependent branch, predicated
instruction, division, arithmetic helper call or coefficient-derived
address in either object. Loop branches depend on public counters.
Input, output and spill addresses are public indices or fixed offsets.
Both accumulators perform two reductions at the specified points,
regardless of data or the order of products within a block.
Variable-latency divide is absent. Operand timing of the actual
arithmetic instruction mix remains an assumption requiring separate
evidence. Instruction counts do not measure timing.

The unchecked object has no undefined helper symbols. The checked
object only references `panic_const_add_overflow`, in the existing
development-only `mask_correct` probe. It emits `ADDS; IT VC; BXVC`
before the panic path. Under its input contract `[-3329, 3328]`,
adding zero or 3329 as selected by sign yields `[0, 3328]` and
cannot overflow. That is a retained, provably unreachable failure
path. The unchecked probe's `CMP; IT MI; ADDWMI` instead predicates
the correction on the actual input sign. Timing of predication
remains deferred to physical characterization.

For future safe Rust kernels, an algebraically simpler output form
can make a MAC visible under both overflow policies. Inspect the
inlined caller as well as isolated helpers, since placement of a
narrowing cast or a call boundary can shift which pass first sees
the expression. Carry the mathematical bounds independently of
LLVM's ability to infer them. Recheck the actual linked caller
when the compiler, target, or configuration changes. The observed
results do not call for a workspace overflow-policy change or an
arithmetic refactor in this phase.

## Verification and review

The primary and scalar probe objects were generated successfully
with overflow checks both off and on. Applicable checks passed
locally, including `cargo fmt --all --check`, direct `rustfmt --check`
for the standalone reproducer, the CI Rust line-length rule, locked
workspace check, Clippy with `-D warnings`, locked workspace all-targets
tests, locked doctests, Rustdoc with broken intra-doc links denied,
the `thumbv6m-none-eabi` check, the locked `thumbv8m.main-none-eabi`
release build, and `git diff --check`. The workspace test command
passed all 155 tests in 69.29 s wall time. The seven existing field
tests took 17.21 s. The supplementary reproducer adds no lint
exceptions. Review concerns are the toolchain-specific explanation
and the interpretation of counts under the documented timing limits.
