//! Validated borrowed bit intervals for the FIPS 202 byte convention.

/// A borrowed input interval, traversed **LSb-first** within each byte.
///
/// Bit `i` is bit `(offset_in_bits + i) % 8` of the byte at index
/// `(offset_in_bits + i) / 8`. Bytes are traversed in slice order. The
/// SHA-2 crate uses a different, MSb-first convention.
#[derive(Clone, Copy)]
pub struct BitSpan<'a> {
    input: &'a [u8],
    offset_in_bits: usize,
    len_in_bits: usize,
}

/// An exclusively borrowed output interval with the same LSb-first
/// convention as [`BitSpan`]. Squeezing preserves bits outside the interval.
pub struct BitSpanMut<'a> {
    output: &'a mut [u8],
    offset_in_bits: usize,
    len_in_bits: usize,
}

/// Errors validating the full bounds of an input or output span.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BitSpanError {
    /// The slice capacity in bits or the interval endpoint exceeds `usize`.
    ArithmeticOverflow,
    /// The endpoint exceeds the backing slice's capacity in bits.
    OutOfRange,
}

fn capacity_in_bits(len_in_bytes: usize) -> Result<usize, BitSpanError> {
    len_in_bytes
        .checked_mul(8)
        .ok_or(BitSpanError::ArithmeticOverflow)
}

fn validate(
    len_in_bytes: usize,
    offset_in_bits: usize,
    len_in_bits: usize,
) -> Result<(), BitSpanError> {
    let capacity_in_bits = capacity_in_bits(len_in_bytes)?;
    let end_in_bits = offset_in_bits
        .checked_add(len_in_bits)
        .ok_or(BitSpanError::ArithmeticOverflow)?;
    if end_in_bits > capacity_in_bits {
        return Err(BitSpanError::OutOfRange);
    }
    Ok(())
}

impl<'a> BitSpan<'a> {
    /// Borrows a validated interval without copying data.
    ///
    /// Capacity and endpoint arithmetic are checked before bounds validation.
    /// Empty intervals are valid at any offset through the capacity.
    ///
    /// # Errors
    ///
    /// Returns [`BitSpanError`] for an overflow or out-of-range endpoint.
    pub fn new(
        input: &'a [u8],
        offset_in_bits: usize,
        len_in_bits: usize,
    ) -> Result<Self, BitSpanError> {
        validate(input.len(), offset_in_bits, len_in_bits)?;
        Ok(Self {
            input,
            offset_in_bits,
            len_in_bits,
        })
    }

    /// Borrows the entire byte slice.
    ///
    /// # Errors
    ///
    /// Returns [`BitSpanError::ArithmeticOverflow`] if the capacity in bits
    /// cannot be represented by `usize`.
    pub fn from_bytes(input: &'a [u8]) -> Result<Self, BitSpanError> {
        Ok(Self {
            input,
            offset_in_bits: 0,
            len_in_bits: capacity_in_bits(input.len())?,
        })
    }

    pub(crate) fn parts(self) -> (&'a [u8], usize, usize) {
        (self.input, self.offset_in_bits, self.len_in_bits)
    }
}

impl<'a> BitSpanMut<'a> {
    /// Exclusively borrows a validated interval without changing any bytes.
    ///
    /// Capacity and endpoint arithmetic are checked before bounds validation.
    /// Empty intervals are valid at any offset through the capacity.
    ///
    /// # Errors
    ///
    /// Returns [`BitSpanError`] for an overflow or out-of-range endpoint.
    pub fn new(
        output: &'a mut [u8],
        offset_in_bits: usize,
        len_in_bits: usize,
    ) -> Result<Self, BitSpanError> {
        validate(output.len(), offset_in_bits, len_in_bits)?;
        Ok(Self {
            output,
            offset_in_bits,
            len_in_bits,
        })
    }

    /// Exclusively borrows the entire byte slice without changing it.
    ///
    /// # Errors
    ///
    /// Returns [`BitSpanError::ArithmeticOverflow`] if the capacity in bits
    /// cannot be represented by `usize`.
    pub fn from_bytes(output: &'a mut [u8]) -> Result<Self, BitSpanError> {
        let len_in_bits = capacity_in_bits(output.len())?;
        Ok(Self {
            output,
            offset_in_bits: 0,
            len_in_bits,
        })
    }

    pub(crate) fn parts(self) -> (&'a mut [u8], usize, usize) {
        (self.output, self.offset_in_bits, self.len_in_bits)
    }
}

#[cfg(all(test, not(target_os = "none")))]
mod tests {
    use super::*;

    #[test]
    fn spans_validate_bounds_and_checked_arithmetic_without_writes() {
        let mut bytes = [0xa5, 0xd6];
        for offset_in_bits in 0..=17 {
            for len_in_bits in 0..=17 {
                let expected = offset_in_bits + len_in_bits <= 16;
                assert_eq!(
                    BitSpan::new(&bytes, offset_in_bits, len_in_bits).is_ok(),
                    expected,
                );
                assert_eq!(
                    BitSpanMut::new(&mut bytes, offset_in_bits, len_in_bits,)
                        .is_ok(),
                    expected,
                );
            }
        }
        assert!(BitSpan::new(&[], 0, 0).is_ok());
        assert!(BitSpanMut::new(&mut [], 0, 0).is_ok());
        assert_eq!(
            BitSpan::new(&[], 1, 0).err(),
            Some(BitSpanError::OutOfRange)
        );
        assert_eq!(
            BitSpanMut::new(&mut [], 0, 1).err(),
            Some(BitSpanError::OutOfRange)
        );
        assert_eq!(
            BitSpan::new(&bytes, usize::MAX, 1).err(),
            Some(BitSpanError::ArithmeticOverflow)
        );
        assert_eq!(
            BitSpanMut::new(&mut bytes, 1, usize::MAX).err(),
            Some(BitSpanError::ArithmeticOverflow)
        );
        assert_eq!(
            capacity_in_bits(usize::MAX / 8 + 1),
            Err(BitSpanError::ArithmeticOverflow)
        );
        assert_eq!(capacity_in_bits(usize::MAX / 8), Ok(usize::MAX - 7));
        assert_eq!(bytes, [0xa5, 0xd6]);
    }
}
