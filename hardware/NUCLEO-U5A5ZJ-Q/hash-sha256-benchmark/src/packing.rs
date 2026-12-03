//! Encode byte streams for HASH_DIN with DATATYPE set to byte swapping.

#[derive(Default)]
pub struct Words {
    word: [u8; 4],
    used_in_bytes: usize,
}

impl Words {
    /// Emit complete little-endian DIN words, retaining up to three bytes.
    pub fn update<E>(
        &mut self,
        mut input: &[u8],
        mut emit: impl FnMut(u32) -> Result<(), E>,
    ) -> Result<(), E> {
        if self.used_in_bytes != 0 {
            let take_in_bytes = input.len().min(4 - self.used_in_bytes);
            let end_in_bytes = self.used_in_bytes + take_in_bytes;
            self.word[self.used_in_bytes..end_in_bytes]
                .copy_from_slice(&input[..take_in_bytes]);
            self.used_in_bytes = end_in_bytes;
            if end_in_bytes < 4 {
                return Ok(());
            }
            emit(u32::from_le_bytes(self.word))?;
            input = &input[take_in_bytes..];
        }
        let (full, tail) = input.as_chunks::<4>();
        for &word in full {
            emit(u32::from_le_bytes(word))?;
        }
        self.word = [0; 4];
        self.word[..tail.len()].copy_from_slice(tail);
        self.used_in_bytes = tail.len();
        Ok(())
    }

    /// Return the sole partial word and its valid-bit count, if present.
    pub fn tail(&self) -> Option<(u32, u8)> {
        (self.used_in_bytes != 0).then_some((
            u32::from_le_bytes(self.word),
            (self.used_in_bytes * 8) as u8,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_full_word_and_every_partial_count() {
        for (n, tail) in [
            (0, None),
            (1, Some((0x61, 8))),
            (2, Some((0x6261, 16))),
            (3, Some((0x63_6261, 24))),
            (4, None),
        ] {
            let mut words = Words::default();
            let mut output = None;
            words
                .update(&b"abcd"[..n], |word| {
                    output = Some(word);
                    Ok::<(), ()>(())
                })
                .unwrap();
            assert_eq!(words.tail(), tail);
            assert_eq!(output, (n == 4).then_some(0x6463_6261));
        }
    }

    #[test]
    fn every_partition_preserves_word_and_final_bit_boundaries() {
        let message = core::array::from_fn::<_, 137, _>(|i| i as u8);
        for chunk_in_bytes in 1..=message.len() {
            let mut words = Words::default();
            let mut offset_in_bytes = 0;
            for chunk in message.chunks(chunk_in_bytes) {
                words
                    .update(chunk, |word| {
                        assert_eq!(
                            word.to_le_bytes(),
                            message[offset_in_bytes..][..4]
                        );
                        offset_in_bytes += 4;
                        Ok::<(), ()>(())
                    })
                    .unwrap();
                words.update(&[], |_| Err(())).unwrap();
            }
            assert_eq!(offset_in_bytes, 136);
            assert_eq!(words.tail(), Some((136, 8)));
        }
    }
}
