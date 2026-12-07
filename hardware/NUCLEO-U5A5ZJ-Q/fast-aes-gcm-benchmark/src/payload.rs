//! Full-block payload traversal and byte/word conversion for fast AES.

/// Apply one checked transfer per block. The transfer must return words
/// only after completion acknowledgement and post-transfer status checks.
/// Short encryption blocks carry their padding count; all other blocks
/// carry zero. Words are big-endian numeric values in message order.
pub fn process<E>(
    input: &[u8],
    output: &mut [u8],
    decrypt: bool,
    length_error: E,
    enter_payload: impl FnOnce(),
    mut transfer: impl FnMut([u32; 4], u8) -> Result<[u32; 4], E>,
) -> Result<(), E> {
    if input.len() != output.len() {
        return Err(length_error);
    }
    if input.is_empty() {
        return Ok(());
    }
    enter_payload();
    let (input, tail) = input.as_chunks::<16>();
    let (output, remainder) = output.as_chunks_mut::<16>();
    full_blocks(input, output, &mut transfer)?;
    if tail.is_empty() {
        Ok(())
    } else {
        process_tail(tail, remainder, decrypt, transfer)
    }
}

// Isolate the loop from tail state and the phase transition so the linked
// full-block loop can keep its pointers, data, and status in registers.
#[inline(never)]
fn full_blocks<E>(
    mut input: &[[u8; 16]],
    mut output: &mut [[u8; 16]],
    mut transfer: impl FnMut([u32; 4], u8) -> Result<[u32; 4], E>,
) -> Result<(), E> {
    // The equal byte lengths checked before phase entry imply equal block
    // counts and equal remainders. The two slices are exhausted together.
    while let (Some((src, rest)), Some((dst, remaining))) =
        (input.split_first(), output.split_first_mut())
    {
        let words = transfer(input_words(src), 0)?;
        output_words(dst, words);
        input = rest;
        output = remaining;
    }
    Ok(())
}

// Keep the variable-length copy and staging buffer outside the block loop.
#[inline(never)]
fn process_tail<E>(
    input: &[u8],
    output: &mut [u8],
    decrypt: bool,
    mut transfer: impl FnMut([u32; 4], u8) -> Result<[u32; 4], E>,
) -> Result<(), E> {
    let mut block = [0; 16];
    block[..input.len()].copy_from_slice(input);
    let padding_in_bytes = if decrypt { 0 } else { 16 - input.len() };
    let words = transfer(input_words(&block), padding_in_bytes as u8)?;
    output_words(&mut block, words);
    output.copy_from_slice(&block[..input.len()]);
    Ok(())
}

fn input_words(block: &[u8; 16]) -> [u32; 4] {
    let (words, _) = block.as_chunks::<4>();
    core::array::from_fn(|i| u32::from_be_bytes(words[i]))
}

fn output_words(block: &mut [u8; 16], words: [u32; 4]) {
    for (chunk, word) in block.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *chunk = word.to_be_bytes();
    }
}

#[test]
fn full_and_partial_blocks_at_every_byte_alignment() {
    #[repr(align(4))]
    struct Buffer([u8; 16_388]);

    let mut source = Buffer([0; 16_388]);
    for (i, byte) in source.0.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(73).wrapping_add(19);
    }
    let mut dest = Buffer([0; 16_388]);
    for len_in_bytes in (0..=33).chain([47, 48, 49, 1500, 16_383, 16_384]) {
        for input_offset in 0..4 {
            for output_offset in 0..4 {
                for decrypt in [false, true] {
                    dest.0.fill(0x17);
                    let input_end = input_offset + len_in_bytes;
                    let output_end = output_offset + len_in_bytes;
                    let input = &source.0[input_offset..input_end];
                    let mut entered = false;
                    let mut transferred_in_bytes = 0;
                    let result = process(
                        input,
                        &mut dest.0[output_offset..output_end],
                        decrypt,
                        (),
                        || entered = true,
                        |words, padding| {
                            let left = &input[transferred_in_bytes..];
                            let used_in_bytes = left.len().min(16);
                            let expected_padding_in_bytes =
                                if decrypt { 0 } else { 16 - used_in_bytes };
                            assert_eq!(
                                padding as usize,
                                expected_padding_in_bytes
                            );
                            for (i, word) in words.into_iter().enumerate() {
                                let expected = (0..4).fold(0, |value, j| {
                                    let byte = left.get(i * 4 + j).copied();
                                    (value << 8) | u32::from(byte.unwrap_or(0))
                                });
                                assert_eq!(word, expected);
                            }
                            transferred_in_bytes += used_in_bytes;
                            Ok(words.map(|word| word ^ 0xa55a_6996))
                        },
                    );
                    assert_eq!(result, Ok(()));
                    assert_eq!(entered, len_in_bytes != 0);
                    assert_eq!(transferred_in_bytes, len_in_bytes);
                    for (i, &byte) in input.iter().enumerate() {
                        let expected = byte ^ [0xa5, 0x5a, 0x69, 0x96][i % 4];
                        assert_eq!(dest.0[output_offset + i], expected);
                    }
                    assert!(dest.0[..output_offset].iter().all(|&b| b == 0x17));
                    assert!(dest.0[output_end..].iter().all(|&b| b == 0x17));
                }
            }
        }
    }
}

#[test]
fn rejects_length_mismatch_before_phase_or_output() {
    for (in_len_in_bytes, out_len_in_bytes) in
        [(0, 1), (1, 0), (16, 15), (15, 16), (16, 32), (32, 16)]
    {
        let source = [0; 32];
        let mut dest = [0x17; 32];
        assert_eq!(
            process(
                &source[..in_len_in_bytes],
                &mut dest[..out_len_in_bytes],
                false,
                "length mismatch",
                || panic!("no payload phase expected"),
                |_, _| panic!("no transfer expected"),
            ),
            Err("length mismatch"),
        );
        assert_eq!(dest, [0x17; 32]);
    }
}

#[test]
fn failed_full_or_partial_transfer_does_not_publish_its_output() {
    for len_in_bytes in [32, 33, 47] {
        let mut dest = [0x17; 47];
        let mut transfers = 0;
        assert_eq!(
            process(
                &[0; 47][..len_in_bytes],
                &mut dest[..len_in_bytes],
                true,
                "length mismatch",
                || {},
                |_, _| {
                    transfers += 1;
                    if (transfers == 2 && len_in_bytes != 33) || transfers == 3
                    {
                        Err("transfer failed")
                    } else {
                        Ok([0; 4])
                    }
                },
            ),
            Err("transfer failed"),
        );
        let written_in_bytes = 16 * (transfers - 1);
        assert!(dest[..written_in_bytes].iter().all(|&b| b == 0));
        assert!(dest[written_in_bytes..].iter().all(|&b| b == 0x17));
    }
}
