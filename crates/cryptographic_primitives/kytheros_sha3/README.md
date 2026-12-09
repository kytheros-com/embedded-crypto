# Kytheros SHA-3 and SHAKE

This crate implements the six standardized FIPS 202 functions and the
portable Keccak-f[1600] permutation they share. SHA-3 and SHAKE accept
arbitrary-bit-length messages. SHAKE supports incremental output in
arbitrary-bit-length fragments. The crate uses safe, allocation-free
`no_std` Rust without dependencies or platform services.

| Public context | Rate (bits / bytes / lanes) | Capacity (bits) | Domain bits in absorption order | Output |
| --- | --- | ---: | --- | --- |
| `Sha3_224Context` | 1152 / 144 / 18 | 448 | 0, 1 | 28 bytes |
| `Sha3_256Context` | 1088 / 136 / 17 | 512 | 0, 1 | 32 bytes |
| `Sha3_384Context` | 832 / 104 / 13 | 768 | 0, 1 | 48 bytes |
| `Sha3_512Context` | 576 / 72 / 9 | 1024 | 0, 1 | 64 bytes |
| `Shake128Context` | 1344 / 168 / 21 | 256 | 1, 1, 1, 1 | Variable |
| `Shake256Context` | 1088 / 136 / 17 | 512 | 1, 1, 1, 1 | Variable |

[FIPS 202, August 2015](https://csrc.nist.gov/pubs/fips/202/final)
defines the state and permutation in §§3.1–3.4, the sponge in §4,
`pad10*1` in §5.1, and the six function instances in §§5.2 and 6.1–6.2.
NIST’s posted correction changes the bound in non-normative Appendix B,
Algorithm 10, step 1 to `i < 2m`. The primitive uses the normative
algorithms and canonical lane encoding in Appendix A.2.

## Bit and byte interfaces

**SHA-3 spans traverse bits LSb-first within each byte. SHA-2 spans
traverse bits MSb-first.** For bit `i` at span offset `o`, the byte is
`(o+i)/8` in slice order and the bit has weight `2^((o+i)%8)`. A
whole-byte update preserves the conventional byte sequence.

`BitSpan::new(input, offset_in_bits, len_in_bits)` and
`BitSpanMut::new(output, offset_in_bits, len_in_bits)` validate the slice
capacity and endpoint with checked arithmetic. `BitSpanError` reports
`ArithmeticOverflow` or `OutOfRange`. Zero-length spans are valid through
the inclusive endpoint. Empty slices allow only the zero-length span
at offset zero. They borrow existing storage without copying its data.
A squeeze overwrites only the selected interval, including when it
starts or ends within a byte. Initialize standalone partial-byte output
storage to zero if unused bits should be zero. The MCL must authorize
and construct result publication to exclude unrelated bytes and bits.

All contexts offer `const fn new()` and equivalent `Default` initialization.
The SHA-3 contexts accept validated spans through infallible `update`.
Their byte wrappers return `Result<(), BitSpanError>` for capacity
arithmetic. `finalize(self)` consumes the context and returns a fixed
array of canonical digest bytes.

```rust
use kytheros_sha3::{BitSpan, Sha3_256Context};

let mut hash = Sha3_256Context::new();
// Five logical bits 1, 1, 0, 0, 1.
hash.update(BitSpan::new(&[0x13], 0, 5).unwrap());
let digest = hash.finalize();
assert_eq!(&digest[..4], &[0x7b, 0x00, 0x47, 0xcf]);
```

SHAKE starts absorbing. `finalize(&mut self)` applies domain and padding
in place and transitions once to squeezing. `update`, `finalize`,
`squeeze` and their applicable byte wrappers return `ShakeError`.
`SqueezeBeforeFinalization`, `UpdateAfterFinalization` and
`AlreadyFinalized` preserve the context and any output buffer. These checks
also apply to empty spans. `InvalidSpan(BitSpanError)` reports a byte-wrapper
validation failure. Byte wrappers transfer eight bits per byte while
preserving the current bit alignment.

```rust
use kytheros_sha3::{BitSpanMut, Shake128Context};

let mut xof = Shake128Context::new();
xof.update_bytes(b"").unwrap();
xof.finalize().unwrap();
let mut output = [0; 2];
xof.squeeze(BitSpanMut::new(&mut output, 0, 3).unwrap()).unwrap();
xof.squeeze(BitSpanMut::new(&mut output, 3, 10).unwrap()).unwrap();
assert_eq!(output, [0x7f, 0x1c]);
```

## State and transfer invariants

`State = [u64; 25]` puts lane `(x,y)` at `x + 5*y`. Bit `z` has
numerical weight `2^z` within its lane and state index `64*(x + 5*y)+z`.
Canonical lane serialization uses eight little-endian bytes per lane.
The public `keccak_f1600(&mut State)` retains its in-place API.

Each context owns one 200-byte state and a rate-relative bit cursor.
SHAKE also owns private phase metadata. The cursor is sufficient because
`pad10*1` depends on the message length modulo the rate and encodes no
length field. The contexts retain no buffer references and require no
separate rate buffer or caller-provided workspace. Fixed-output finalization
has a digest-sized result and can use a lane-sized encoding temporary.
The [engineering record](../../../docs/engineering/sha3-sponge-verification.md)
gives target-specific object sizes and static stack observations.

Absorption XORs directly into rate lanes. Completing a block permutes
eagerly and resets the cursor, so the absorbing cursor lies in `[0,r)`.
Shared finalization absorbs the domain bits and the first padding one
using this same logic. It then XORs the last padding one into rate bit
`r-1` and permutes. When the first one fills a block, the last one belongs
to the next block. Output starts from the finalized state at cursor zero.

A squeezing cursor lies in `[0,r]`. A cursor equal to the rate marks
an exhausted block. The next nonempty squeeze permutes before writing
further output. An empty squeeze does not permute, even at exhaustion.
Fixed digests serialize the initial rate prefix directly.

The dispatcher uses the largest applicable transfer. At cursor zero,
a byte-aligned span with at least a full rate block uses direct block
transfer. A lane-aligned cursor and byte-aligned span with at least
64 bits use a little-endian lane transfer. Byte-aligned positions with
at least eight bits use direct byte transfer. All other cases use bit
transfer, including differing relative alignments. The fixed rate is
lane-aligned, so eligible transfers stay within the rate boundary. Slice
addresses need no machine-word alignment. Algorithm, phase, lengths,
cursor and alignment metadata are public control inputs to this model.

## Ownership and evidence

The primitive borrows or consumes only its assigned internal working
context. The MCL owns authoritative contexts, service authorization,
commit, retirement and output publication. The PIL implements platform
isolation and zeroization under MCL coordination. Context consumption
and scope exit can move or leave physical state in memory. Callers must
provide appropriate storage retirement and erasure.

The private, rate-specialized sponge is a source-code foundation for
future lattice implementations using private working contexts and
statically incorporated computation. Integration and linked validation
coverage require separate evidence.

See the [sponge verification record](../../../docs/engineering/sha3-sponge-verification.md)
for the bit-oriented oracle, NIST vectors, fixture reproducibility,
coverage, and generated-code review. See the
[permutation record](../../../docs/engineering/keccak-f1600-verification.md)
for the existing Keccak mathematical evidence. Python is a documentary
tool. Cargo tests read retained fixtures directly. Functional verification
and source-level control-flow review address separate objectives from
formal CAVP/CMVP validation, module self-tests, physical side-channel
assurance, secure erasure, fault resistance, and hardware isolation.
