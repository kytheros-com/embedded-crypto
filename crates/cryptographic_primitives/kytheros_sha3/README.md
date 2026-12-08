# Kytheros SHA-3 primitive

This crate implements the portable Keccak-f[1600] permutation. The current
scope ends at that permutation. Sponge construction, padding, domain
separation, SHA-3, SHAKE and PQC integration are future work.

[FIPS 202](https://csrc.nist.gov/pubs/fips/202/final), August 2015,
§§3.1–3.4 defines the permutation as Keccak-p[1600,24]. Algorithms 1–7
specify theta, rho, pi, chi, iota and round scheduling. Each round applies
theta, rho, pi, chi and iota in that order. Round indices ascend from 0
through 23. The source separates the steps and calls the linear prefix
`h` from the internal round function.

## Interface and working storage

`State = [u64; 25]` stores lane `(x,y)` at `x + 5*y`. Bit `z` has weight
`2^z` and state bit index `64*(x + 5*y) + z`. Canonical serialization
encodes the lanes in ascending index order with eight little-endian bytes
per lane. This follows FIPS 202 §3.1.2 and Appendix A.2. The API operates
on lane integers and does no serialization.

`keccak_f1600(&mut State)` accepts every state value. It exclusively
borrows the caller's 200-byte working state and overwrites it in place,
with no result or error value. The caller supplies authorized internal
storage. Per the repository architecture, the MCL retains authoritative
state and delegates isolation and zeroization mechanisms to the PIL.

Theta computes five column parity words and five delta words. Rho rotates
each lane in place. Pi walks the 24-lane cycle with a carried and displaced
word, leaving the origin fixed. Chi reads all five original row words
before writing that row. Iota XORs lane zero with the round constant.
Source-level storage excludes compiler spills and saved registers, whose
size depends on the generated code. Scope exit supplies no erasure
guarantee. The crate uses safe Rust, `no_std`, and fixed-size storage,
with no heap allocation, dependencies, or platform services.

## Independent functional verification

See the [engineering record](../../../docs/engineering/keccak-f1600-verification.md)
for derivations, test coverage, fixtures, reproducibility and XKCP
provenance. Rust consumes pre-generated fixtures in hosted unit tests.
Python is a documentary and reproducibility tool. It is independent of
Cargo and CI execution.

Functional evidence and a preliminary CPU code review have separate
objectives. Side-channel assurance and cryptographic module validation
remain outside the claims of this work. The implementation and evidence
are pending human review.
