//! Fragmentation comparisons across arbitrary logical bit intervals.

use super::*;

#[derive(Clone, Copy)]
enum Fragments {
    Whole,
    Units(usize),
    Irregular,
    Seeded,
}

fn patterns(rate_in_bits: usize) -> [Fragments; 7] {
    [
        Fragments::Whole,
        Fragments::Units(1),
        Fragments::Units(8),
        Fragments::Units(64),
        Fragments::Units(rate_in_bits),
        Fragments::Irregular,
        Fragments::Seeded,
    ]
}

fn fragment_lengths(
    pattern: Fragments,
    total_in_bits: usize,
) -> impl Iterator<Item = usize> {
    let mut remaining_in_bits = total_in_bits;
    let mut samples = Samples::new();
    (0..).map_while(move |index| {
        if remaining_in_bits == 0 {
            return None;
        }
        let requested_in_bits = match pattern {
            Fragments::Whole => total_in_bits,
            Fragments::Units(len_in_bits) => len_in_bits,
            Fragments::Irregular => [7, 1, 65, 64, 3, 137, 11][index % 7],
            Fragments::Seeded => 1 + (samples.next() % 233) as usize,
        };
        let len_in_bits = requested_in_bits.min(remaining_in_bits);
        remaining_in_bits -= len_in_bits;
        Some(len_in_bits)
    })
}

fn absorb_fragments<const RATE: usize>(
    sponge: &mut Sponge<RATE>,
    logical: &[bool],
    lengths: impl IntoIterator<Item = usize>,
) {
    let mut position_in_bits = 0;
    for (index, len_in_bits) in lengths.into_iter().enumerate() {
        let offset_in_bits = index * 3 % 8;
        let mut backing =
            vec![0xa5; (offset_in_bits + len_in_bits).div_ceil(8) + 2];
        let end_in_bits = position_in_bits + len_in_bits;
        oracle::write_bits(
            &mut backing[1..],
            offset_in_bits,
            &logical[position_in_bits..end_in_bits],
        );
        sponge.absorb(BitSpan::new(&backing, 5, 0).unwrap());
        sponge.absorb(
            BitSpan::new(&backing[1..], offset_in_bits, len_in_bits).unwrap(),
        );
        position_in_bits = end_in_bits;
    }
    assert_eq!(position_in_bits, logical.len());
}

fn squeeze_fragments<const RATE: usize>(
    sponge: &mut Sponge<RATE>,
    destination: &mut [u8],
    offset_in_bits: usize,
    lengths: impl IntoIterator<Item = usize>,
) {
    let mut position_in_bits = offset_in_bits;
    for len_in_bits in lengths {
        let state = sponge.state;
        let cursor = sponge.position_in_bits;
        let permutations = sponge.permutations;
        sponge.squeeze(
            BitSpanMut::new(destination, position_in_bits, 0).unwrap(),
        );
        assert_eq!(sponge.state, state);
        assert_eq!(sponge.position_in_bits, cursor);
        assert_eq!(sponge.permutations, permutations);

        sponge.squeeze(
            BitSpanMut::new(destination, position_in_bits, len_in_bits)
                .unwrap(),
        );
        position_in_bits += len_in_bits;
    }
}

fn verify<const RATE: usize>(
    domain: Domain,
    domain_bits: &[bool],
    fixed_output_in_bits: Option<usize>,
) -> (usize, usize) {
    let rate_in_bits = RATE * 64;
    let mut samples = Samples::new();

    let input_len_in_bits = 2 * rate_in_bits + 73;
    let input = samples.bytes(input_len_in_bits.div_ceil(8) + 1);
    let logical = oracle::bits(&input, 0, input_len_in_bits);
    let output_len_in_bits =
        fixed_output_in_bits.unwrap_or(2 * rate_in_bits + 9);
    let padded = oracle::padded(&logical, domain_bits, rate_in_bits);
    let mut oracle_state = [0; 25];
    oracle::absorb(&mut oracle_state, &padded, rate_in_bits);
    let oracle_output =
        oracle::squeeze(&mut oracle_state, rate_in_bits, output_len_in_bits);

    let mut whole = Sponge::<RATE>::new();
    whole.absorb(BitSpan::new(&input, 0, input_len_in_bits).unwrap());
    let output_patterns = patterns(rate_in_bits);
    for input_pattern in patterns(rate_in_bits) {
        let mut fragmented = Sponge::<RATE>::new();
        absorb_fragments(
            &mut fragmented,
            &logical,
            fragment_lengths(input_pattern, input_len_in_bits),
        );
        compare(&fragmented, &whole);
        fragmented.finish(domain);
        let output_plans = if fixed_output_in_bits.is_some() {
            &output_patterns[..1]
        } else {
            &output_patterns[..]
        };
        for (index, &output_pattern) in output_plans.iter().enumerate() {
            // Both aligned and skewed destinations are tested in the cross
            // product; each request writes directly into the common buffer.
            let offset_in_bits = index % 2 * 5;
            let mut output = vec![0xa5; output_len_in_bits.div_ceil(8) + 2];
            let mut expected = output.clone();
            oracle::write_bits(&mut expected, offset_in_bits, &oracle_output);
            let mut reader = at::<RATE>(fragmented.state, 0);
            let mut whole_reader = at::<RATE>(fragmented.state, 0);
            let mut whole_output = output.clone();
            whole_reader.squeeze(
                BitSpanMut::new(
                    &mut whole_output,
                    offset_in_bits,
                    output_len_in_bits,
                )
                .unwrap(),
            );
            squeeze_fragments(
                &mut reader,
                &mut output,
                offset_in_bits,
                fragment_lengths(output_pattern, output_len_in_bits),
            );
            assert_eq!(output, expected);
            assert_eq!(output, whole_output);
            assert_eq!(reader.state, oracle_state);
            compare(&reader, &whole_reader);
        }
    }

    // All two-fragment input splits of a representative multiblock
    // message. Whole-state equality before and after padding also
    // establishes equality of future output from the two contexts.
    let split_len_in_bits = rate_in_bits + 17;
    let message = &logical[..split_len_in_bits];
    let mut baseline = Sponge::<RATE>::new();
    baseline.absorb(BitSpan::new(&input, 0, split_len_in_bits).unwrap());
    let mut finalized = at::<RATE>(baseline.state, baseline.position_in_bits);
    finalized.permutations = baseline.permutations;
    finalized.finish(domain);
    for split in 0..=split_len_in_bits {
        let mut fragmented = Sponge::<RATE>::new();
        absorb_fragments(
            &mut fragmented,
            message,
            [split, split_len_in_bits - split],
        );
        compare(&fragmented, &baseline);
        fragmented.finish(domain);
        compare(&fragmented, &finalized);
    }

    let mut output_splits = 0;
    if fixed_output_in_bits.is_none() {
        let output_len_in_bits = rate_in_bits + 17;
        let mut whole_reader = at::<RATE>(finalized.state, 0);
        let mut expected = vec![0xa5; output_len_in_bits.div_ceil(8) + 2];
        whole_reader.squeeze(
            BitSpanMut::new(&mut expected, 3, output_len_in_bits).unwrap(),
        );
        for split in 0..=output_len_in_bits {
            let mut reader = at::<RATE>(finalized.state, 0);
            let mut output = vec![0xa5; expected.len()];
            squeeze_fragments(
                &mut reader,
                &mut output,
                3,
                [split, output_len_in_bits - split],
            );
            assert_eq!(output, expected);
            compare(&reader, &whole_reader);
            output_splits += 1;
        }
    }
    (split_len_in_bits + 1, output_splits)
}

#[test]
fn all_fragmentation_plans_and_every_two_fragment_split_agree() {
    let cases = [
        verify::<18>(Domain::Hash, HASH_DOMAIN, Some(224)),
        verify::<17>(Domain::Hash, HASH_DOMAIN, Some(256)),
        verify::<13>(Domain::Hash, HASH_DOMAIN, Some(384)),
        verify::<9>(Domain::Hash, HASH_DOMAIN, Some(512)),
        verify::<21>(Domain::Extendable, XOF_DOMAIN, None),
        verify::<17>(Domain::Extendable, XOF_DOMAIN, None),
    ];
    assert_eq!(cases.iter().map(|case| case.0).sum::<usize>(), 6188);
    assert_eq!(cases.iter().map(|case| case.1).sum::<usize>(), 2468);
}
