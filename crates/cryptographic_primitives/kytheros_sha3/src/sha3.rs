//! Fixed-output SHA-3 contexts (FIPS 202 §6.1).
//!
//! A context owns its state. Finalization consumes it, and storage
//! retirement and erasure belong to the caller's integration layer.

//! ```
//! use kytheros_sha3::{BitSpan, Sha3_256Context};
//!
//! let mut hash = Sha3_256Context::new();
//! // Published NIST sequence 1, 1, 0, 0, 1 in absorption order.
//! hash.update(BitSpan::new(&[0x13], 0, 5).unwrap());
//! let digest = hash.finalize();
//! assert_eq!(&digest[..4], &[0x7b, 0x00, 0x47, 0xcf]);
//! ```

use crate::sponge::{Domain, Sponge};
use crate::{BitSpan, BitSpanError};

macro_rules! sha3_context {
    ($name:ident, $label:literal, $rate:literal, $digest:literal) => {
        #[doc = concat!(
            "Incremental ", $label, " with consuming finalization."
        )]
        pub struct $name {
            sponge: Sponge<$rate>,
        }

        impl $name {
            /// Initializes an empty message with an all-zero working state.
            pub const fn new() -> Self {
                Self {
                    sponge: Sponge::new(),
                }
            }

            /// Appends exactly the validated LSb-first input bits.
            ///
            /// The context owns its state and retains no borrow of the input.
            pub fn update(&mut self, input: BitSpan<'_>) {
                self.sponge.absorb(input);
            }

            /// Appends eight bits per byte at the current bit cursor.
            ///
            /// # Errors
            ///
            /// Returns [`BitSpanError::ArithmeticOverflow`] before changing
            /// the context if the slice capacity in bits exceeds `usize`.
            pub fn update_bytes(
                &mut self,
                input: &[u8],
            ) -> Result<(), BitSpanError> {
                self.update(BitSpan::from_bytes(input)?);
                Ok(())
            }

            /// Consumes the context and returns its canonical digest bytes.
            ///
            /// Context consumption can move physical state and supplies no
            /// secure-erasure guarantee.
            #[doc = concat!(
                        "\n```compile_fail,E0382\n",
                        "use kytheros_sha3::", stringify!($name), ";\n",
                        "let mut context = ", stringify!($name), "::new();\n",
                        "let _ = context.finalize();\n",
                        "context.update_bytes(b\"reused\").unwrap();\n",
                        "```"
                    )]
            #[must_use]
            pub fn finalize(mut self) -> [u8; $digest] {
                self.sponge.finish(Domain::Hash);
                self.sponge.digest()
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

sha3_context!(Sha3_224Context, "SHA3-224", 18, 28);
sha3_context!(Sha3_256Context, "SHA3-256", 17, 32);
sha3_context!(Sha3_384Context, "SHA3-384", 13, 48);
sha3_context!(Sha3_512Context, "SHA3-512", 9, 64);

#[cfg(all(test, not(target_os = "none")))]
mod tests {
    use super::*;

    #[test]
    fn fixed_context_defaults_match_zero_initialized_working_contexts() {
        macro_rules! check {
            ($context:ty) => {{
                let fresh = <$context>::new();
                let default = <$context>::default();
                assert_eq!(fresh.sponge.snapshot(), (&[0; 25], 0, 0));
                assert_eq!(fresh.sponge.snapshot(), default.sponge.snapshot());
                assert_eq!(fresh.finalize(), default.finalize());
            }};
        }
        check!(Sha3_224Context);
        check!(Sha3_256Context);
        check!(Sha3_384Context);
        check!(Sha3_512Context);
    }
}
