#![no_std]
#![forbid(unsafe_code)]

//! Finite-field building blocks for ML-KEM (FIPS 203, August 2024, §2.4).
//!
//! This phase provides private arithmetic on integer residues modulo 3329.
//! All parameter sets share this modulus. There is no serialization or
//! external byte order. Integer bits are numbered from the least significant
//! bit. Signed shifts use two's-complement sign extension.
//!
//! Arithmetic uses caller-provided values without allocation or global
//! state. The MCL owns authoritative state and the PIL supplies isolation
//! and erasure. See the engineering record for verification and limitations.

#[cfg_attr(
    not(all(test, not(target_os = "none"))),
    expect(dead_code, reason = "Phase 1 has no callers; remove when wired")
)]
mod field;

#[cfg(all(test, not(target_os = "none")))]
mod comparison;
#[cfg(all(test, not(target_os = "none")))]
mod oracle;
#[cfg(all(test, not(target_os = "none")))]
mod tests;
