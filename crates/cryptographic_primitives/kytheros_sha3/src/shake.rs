//! Extendable-output SHAKE contexts (FIPS 202 §6.2).
//!
//! Finalize an absorbing context once, then squeeze as many bits as needed.
//! A context retains its own state across operations and borrows each
//! caller-provided buffer only for its operation.

//! ```
//! use kytheros_sha3::{BitSpanMut, Shake128Context};
//!
//! let mut xof = Shake128Context::new();
//! xof.update_bytes(b"").unwrap();
//! xof.finalize().unwrap();
//! let mut output = [0; 2];
//! xof.squeeze(BitSpanMut::new(&mut output, 0, 3).unwrap()).unwrap();
//! xof.squeeze(BitSpanMut::new(&mut output, 3, 10).unwrap()).unwrap();
//! assert_eq!(output, [0x7f, 0x1c]);
//! ```

use crate::sponge::{Domain, Sponge};
use crate::{BitSpan, BitSpanError, BitSpanMut};

/// Rejection reasons for SHAKE operations.
///
/// These errors leave the working context and output storage unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShakeError {
    /// The caller requested output before applying domain and padding.
    SqueezeBeforeFinalization,
    /// The caller attempted to absorb input into a squeezing context.
    UpdateAfterFinalization,
    /// The context has already absorbed its domain and padding.
    AlreadyFinalized,
    /// A byte-oriented method could not construct a full-slice span.
    InvalidSpan(BitSpanError),
}

impl From<BitSpanError> for ShakeError {
    fn from(error: BitSpanError) -> Self {
        Self::InvalidSpan(error)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Phase {
    Absorbing,
    Squeezing,
}

macro_rules! shake_context {
    ($name:ident, $label:literal, $rate:literal) => {
        #[doc = concat!("Incremental ", $label, " bit-string XOF.")]
        pub struct $name {
            sponge: Sponge<$rate>,
            phase: Phase,
        }

        impl $name {
            /// Initializes a zeroed working context in the absorbing phase.
            pub const fn new() -> Self {
                Self {
                    sponge: Sponge::new(),
                    phase: Phase::Absorbing,
                }
            }

            /// Appends the validated LSb-first bits while absorbing.
            ///
            /// # Errors
            ///
            /// Returns [`ShakeError::UpdateAfterFinalization`] after
            /// finalization, even for an empty span.
            pub fn update(
                &mut self,
                input: BitSpan<'_>,
            ) -> Result<(), ShakeError> {
                if self.phase != Phase::Absorbing {
                    return Err(ShakeError::UpdateAfterFinalization);
                }
                self.sponge.absorb(input);
                Ok(())
            }

            /// Appends eight bits per byte at the current bit cursor.
            ///
            /// # Errors
            ///
            /// Returns a phase error or [`ShakeError::InvalidSpan`] if the
            /// byte slice capacity in bits exceeds `usize`.
            pub fn update_bytes(
                &mut self,
                input: &[u8],
            ) -> Result<(), ShakeError> {
                self.update(BitSpan::from_bytes(input)?)
            }

            /// Applies domain and padding in place and starts squeezing.
            ///
            /// # Errors
            ///
            /// Returns [`ShakeError::AlreadyFinalized`] if the phase has
            /// already changed to squeezing.
            pub fn finalize(&mut self) -> Result<(), ShakeError> {
                if self.phase != Phase::Absorbing {
                    return Err(ShakeError::AlreadyFinalized);
                }
                self.sponge.finish(Domain::Extendable);
                self.phase = Phase::Squeezing;
                Ok(())
            }

            /// Overwrites the selected LSb-first output bits in order.
            ///
            /// Preserves all destination bits outside the validated span.
            /// Empty calls while squeezing preserve the state and cursor,
            /// including when the current block is exhausted.
            ///
            /// # Errors
            ///
            /// Returns [`ShakeError::SqueezeBeforeFinalization`] while
            /// absorbing, even for an empty span.
            pub fn squeeze(
                &mut self,
                output: BitSpanMut<'_>,
            ) -> Result<(), ShakeError> {
                if self.phase != Phase::Squeezing {
                    return Err(ShakeError::SqueezeBeforeFinalization);
                }
                self.sponge.squeeze(output);
                Ok(())
            }

            /// Extracts eight bits per byte from the current bit cursor.
            ///
            /// # Errors
            ///
            /// Returns a phase error or [`ShakeError::InvalidSpan`] if the
            /// byte slice capacity in bits exceeds `usize`.
            pub fn squeeze_bytes(
                &mut self,
                output: &mut [u8],
            ) -> Result<(), ShakeError> {
                self.squeeze(BitSpanMut::from_bytes(output)?)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

shake_context!(Shake128Context, "SHAKE128", 21);
shake_context!(Shake256Context, "SHAKE256", 17);

#[cfg(all(test, not(target_os = "none")))]
mod tests {
    use super::*;

    macro_rules! check_lifecycle {
        ($test:ident, $context:ident, $rate_in_bytes:literal) => {
            #[test]
            fn $test() {
                let mut context = $context::default();
                let mut fresh = $context::new();
                let snapshot = |context: &$context| {
                    let (state, cursor, permutations) =
                        context.sponge.snapshot();
                    (
                        *state,
                        cursor,
                        permutations,
                        context.phase == Phase::Squeezing,
                    )
                };
                let initial = snapshot(&context);
                assert_eq!(initial, snapshot(&fresh));

                let mut output = [0x9d; $rate_in_bytes + 1];
                for len_in_bits in [0, 13] {
                    assert_eq!(
                        context.squeeze(
                            BitSpanMut::new(&mut output, 3, len_in_bits,)
                                .unwrap()
                        ),
                        Err(ShakeError::SqueezeBeforeFinalization),
                    );
                }
                assert_eq!(
                    context.squeeze_bytes(&mut output),
                    Err(ShakeError::SqueezeBeforeFinalization),
                );
                assert_eq!(output, [0x9d; $rate_in_bytes + 1]);
                assert_eq!(snapshot(&context), initial);

                let input = [0xa5, 0x7b, 0xe4];
                context.update(BitSpan::new(&input, 6, 0).unwrap()).unwrap();
                assert_eq!(snapshot(&context), initial);
                context.update(BitSpan::new(&input, 2, 6).unwrap()).unwrap();
                context.update_bytes(&input[1..]).unwrap();
                fresh.update(BitSpan::new(&input, 2, 22).unwrap()).unwrap();
                assert_eq!(snapshot(&context), snapshot(&fresh));

                context.finalize().unwrap();
                fresh.finalize().unwrap();
                let finalized = snapshot(&context);
                assert_eq!(finalized, snapshot(&fresh));
                assert_eq!(finalized.1, 0);
                assert_eq!(finalized.2, 1);
                assert!(finalized.3);
                for len_in_bits in [0, 17] {
                    assert_eq!(
                        context.update(
                            BitSpan::new(&input, 2, len_in_bits,).unwrap()
                        ),
                        Err(ShakeError::UpdateAfterFinalization),
                    );
                }
                assert_eq!(
                    context.update_bytes(&input),
                    Err(ShakeError::UpdateAfterFinalization),
                );
                assert_eq!(
                    context.finalize(),
                    Err(ShakeError::AlreadyFinalized)
                );
                assert_eq!(snapshot(&context), finalized);

                context
                    .squeeze_bytes(&mut output[..$rate_in_bytes])
                    .unwrap();
                let exhausted = snapshot(&context);
                assert_eq!(exhausted.1, $rate_in_bytes * 8);
                assert_eq!(exhausted.2, 1);
                let entire = output;
                context
                    .squeeze(
                        BitSpanMut::new(&mut output, $rate_in_bytes * 8 + 3, 0)
                            .unwrap(),
                    )
                    .unwrap();
                assert_eq!(snapshot(&context), exhausted);
                assert_eq!(output, entire);

                let mut expected = [0x9d; $rate_in_bytes + 1];
                fresh.squeeze_bytes(&mut expected).unwrap();
                context
                    .squeeze(
                        BitSpanMut::new(&mut output[$rate_in_bytes..], 0, 3)
                            .unwrap(),
                    )
                    .unwrap();
                // A byte wrapper after a nonbyte cursor still reads the
                // following eight bits. Use a third context as the oracle
                // for those exact bits and avoid writing into the guard.
                let mut next_byte = [0];
                context.squeeze_bytes(&mut next_byte).unwrap();
                let mut after = $context::new();
                after.update(BitSpan::new(&input, 2, 22).unwrap()).unwrap();
                after.finalize().unwrap();
                let mut skip = [0; $rate_in_bytes + 1];
                after
                    .squeeze(
                        BitSpanMut::new(&mut skip, 0, $rate_in_bytes * 8 + 3)
                            .unwrap(),
                    )
                    .unwrap();
                let mut bit_output = [0; 1];
                for bit in 0..8 {
                    after
                        .squeeze(
                            BitSpanMut::new(&mut bit_output, bit, 1).unwrap(),
                        )
                        .unwrap();
                }
                assert_eq!(next_byte, bit_output);
                assert_eq!(snapshot(&context), snapshot(&after));
                assert_eq!(
                    &output[..$rate_in_bytes],
                    &expected[..$rate_in_bytes]
                );
                assert_eq!(
                    output[$rate_in_bytes],
                    (0x9d & !7) | (expected[$rate_in_bytes] & 7),
                );
                assert_eq!(snapshot(&context).2, 2);
            }
        };
    }

    check_lifecycle!(
        shake128_rejects_phase_errors_before_mutation,
        Shake128Context,
        168
    );
    check_lifecycle!(
        shake256_rejects_phase_errors_before_mutation,
        Shake256Context,
        136
    );
}
