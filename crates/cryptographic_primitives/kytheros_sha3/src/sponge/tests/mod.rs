//! Host-only sponge model and direct transfer evidence.

use std::{vec, vec::Vec};

use super::*;

mod oracle;

const HASH_DOMAIN: &[bool] = &[false, true];
const XOF_DOMAIN: &[bool] = &[true, true, true, true];

struct Samples(u64);

impl Samples {
    fn new() -> Self {
        Self(0x854a_c47b_19d2_60ef)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, len_in_bytes: usize) -> Vec<u8> {
        (0..len_in_bytes).map(|_| self.next() as u8).collect()
    }

    fn state(&mut self) -> State {
        core::array::from_fn(|_| self.next())
    }
}

fn at<const RATE: usize>(
    state: State,
    position_in_bits: usize,
) -> Sponge<RATE> {
    Sponge {
        state,
        position_in_bits,
        permutations: 0,
    }
}

fn verify_padding<const RATE: usize>(
    domain: &[bool],
    production_domain: Domain,
    output_len_in_bits: usize,
) -> usize {
    let rate_in_bits = RATE * 64;
    let mut samples = Samples::new();
    let mut two_permutations = 0;
    for cursor in 0..rate_in_bits {
        let initial = samples.state();
        let bytes = samples.bytes(cursor.div_ceil(8));
        let input = BitSpan::new(&bytes, 0, cursor).unwrap();
        let logical = oracle::bits(&bytes, 0, cursor);
        let padded = oracle::padded(&logical, domain, rate_in_bits);
        let mut expected = initial;
        oracle::absorb(&mut expected, &padded, rate_in_bits);

        let mut sponge = at::<RATE>(initial, 0);
        sponge.absorb(input);
        assert_eq!(sponge.permutations, 0);
        assert_eq!(sponge.position_in_bits, cursor);
        sponge.finish(production_domain);

        let expected_count =
            1 + usize::from(rate_in_bits - cursor <= domain.len() + 1);
        two_permutations += expected_count - 1;
        assert_eq!(sponge.permutations, expected_count, "cursor {cursor}");
        assert_eq!(sponge.permutations, padded.len() / rate_in_bits);
        assert_eq!(sponge.position_in_bits, 0);
        assert_eq!(sponge.state, expected, "cursor {cursor}");

        let expected_bits =
            oracle::squeeze(&mut expected, rate_in_bits, output_len_in_bits);
        let mut output = vec![0xc7; output_len_in_bits.div_ceil(8) + 2];
        let mut expected_output = output.clone();
        oracle::write_bits(&mut expected_output, 5, &expected_bits);
        sponge.squeeze(
            BitSpanMut::new(&mut output, 5, output_len_in_bits).unwrap(),
        );
        assert_eq!(output, expected_output);
        assert_eq!(sponge.state, expected);
    }
    assert_eq!(two_permutations, domain.len() + 1);
    rate_in_bits
}

#[test]
fn every_algorithm_padding_cursor_matches_complete_logical_padding() {
    let checked = verify_padding::<18>(HASH_DOMAIN, Domain::Hash, 224)
        + verify_padding::<17>(HASH_DOMAIN, Domain::Hash, 256)
        + verify_padding::<13>(HASH_DOMAIN, Domain::Hash, 384)
        + verify_padding::<9>(HASH_DOMAIN, Domain::Hash, 512)
        + verify_padding::<21>(XOF_DOMAIN, Domain::Extendable, 273)
        + verify_padding::<17>(XOF_DOMAIN, Domain::Extendable, 273);
    assert_eq!(checked, 6080);
}

fn basis_blocks<const RATE: usize>() -> usize {
    let rate_in_bits = RATE * 64;
    let rate_in_bytes = RATE * 8;
    let mut samples = Samples::new();
    let structured = (0..rate_in_bytes)
        .map(|index| (index as u8).wrapping_mul(163))
        .collect();
    let inputs = (0..rate_in_bits)
        .map(|index| {
            let mut input = vec![0; rate_in_bytes];
            input[index / 8] = 1 << (index % 8);
            input
        })
        .chain([vec![0; rate_in_bytes], vec![255; rate_in_bytes], structured])
        .chain((0..32).map(|_| samples.bytes(rate_in_bytes)));

    for (index, block) in inputs.enumerate() {
        // A nonzero input state exposes replacement in place of XOR.
        let initial = core::array::from_fn(|lane| {
            0x385f_24a6_8069_7c5b_u64.rotate_left((lane * 3) as u32)
        });
        let logical = oracle::bits(&block, 0, rate_in_bits);
        let mut expected = initial;
        oracle::xor_bits(&mut expected, 0, &logical);
        let mut actual = initial;
        transfer::absorb_block(&mut actual[..RATE], block.as_chunks::<8>().0);
        assert_eq!(actual, expected, "rate {rate_in_bits}, case {index}");

        // Serialize a basis (or structured) rate with nonzero capacity.
        let mut state = initial;
        state[..RATE].fill(0);
        oracle::xor_bits(&mut state, 0, &logical);
        let mut output = vec![0xa5; rate_in_bytes + 2];
        transfer::squeeze_block(
            &state[..RATE],
            output[1..1 + rate_in_bytes].as_chunks_mut::<8>().0,
        );
        assert_eq!(&output[1..1 + rate_in_bytes], &block);
        assert_eq!([output[0], output[rate_in_bytes + 1]], [0xa5; 2]);
    }
    rate_in_bits
}

#[test]
fn complete_rate_basis_xor_and_serialization_cover_every_rate_bit() {
    let checked = basis_blocks::<9>()
        + basis_blocks::<13>()
        + basis_blocks::<17>()
        + basis_blocks::<18>()
        + basis_blocks::<21>();
    assert_eq!(checked, 4992);
}

fn compare_paths<const RATE: usize>() {
    let mut samples = Samples::new();
    let rate_in_bits = RATE * 64;
    for case in 0..32 {
        let state = samples.state();
        let output_seed = samples.bytes(2 * RATE * 8 + 2);
        let source = samples.bytes(2 * RATE * 8 + 2);
        for path in [Transfer::Byte, Transfer::Lane, Transfer::Block] {
            let unit = path.len_in_bits(rate_in_bits);
            // Common domains include exact and crossed block boundaries.
            let cursor = if matches!(path, Transfer::Block) {
                0
            } else if case % 2 == 0 {
                rate_in_bits - unit
            } else {
                (case * unit) % rate_in_bits
            };
            let len_in_bits = if matches!(path, Transfer::Block) {
                2 * rate_in_bits
            } else {
                rate_in_bits + unit
            };
            let mut specialized = at::<RATE>(state, cursor);
            let mut general = at::<RATE>(state, cursor);
            let mut specialized_output = output_seed.clone();
            let mut general_output = output_seed.clone();
            // Start at byte one to exercise address-independent conversion.
            for offset in (8..8 + len_in_bits).step_by(unit) {
                specialized.absorb_transfer(&source, offset, path);
                for bit in offset..offset + unit {
                    general.absorb_transfer(&source, bit, Transfer::Bit);
                }
                compare(&specialized, &general);
            }
            specialized = at(state, cursor);
            general = at(state, cursor);
            for offset in (8..8 + len_in_bits).step_by(unit) {
                if specialized.position_in_bits == rate_in_bits {
                    specialized.permute();
                }
                specialized.squeeze_transfer(
                    &mut specialized_output,
                    offset,
                    path,
                );
                for bit in offset..offset + unit {
                    if general.position_in_bits == rate_in_bits {
                        general.permute();
                    }
                    general.squeeze_transfer(
                        &mut general_output,
                        bit,
                        Transfer::Bit,
                    );
                }
                compare(&specialized, &general);
            }
            assert_eq!(specialized_output, general_output);
        }
    }
}

fn compare<const RATE: usize>(left: &Sponge<RATE>, right: &Sponge<RATE>) {
    assert_eq!(left.state, right.state);
    assert_eq!(left.position_in_bits, right.position_in_bits);
    assert_eq!(left.permutations, right.permutations);
}

#[test]
fn forced_transfers_match_bit_path_on_shared_alignment_domains() {
    compare_paths::<9>();
    compare_paths::<13>();
    compare_paths::<17>();
    compare_paths::<18>();
    compare_paths::<21>();
}

fn check_dispatch<const RATE: usize>() {
    let mut samples = Samples::new();
    let rate_in_bits = RATE * 64;
    // All pairs of residues, and positions near the start, first lane
    // boundary and rate boundary. The remaining lengths force mixed paths.
    for anchor in [0, 56, rate_in_bits - 8] {
        for state_residue in 0..8 {
            let cursor = anchor + state_residue;
            for offset in 0..8 {
                let state = samples.state();
                for len_in_bits in [
                    0,
                    1,
                    7,
                    8,
                    9,
                    63,
                    64,
                    65,
                    rate_in_bits - 1,
                    rate_in_bits,
                    rate_in_bits + 1,
                    2 * rate_in_bits + 67,
                ] {
                    let source =
                        samples.bytes((offset + len_in_bits).div_ceil(8) + 3);
                    let mut actual = at::<RATE>(state, cursor);
                    let mut expected = at::<RATE>(state, cursor);
                    let span = BitSpan::new(&source[1..], offset, len_in_bits)
                        .unwrap();
                    actual.absorb(span);
                    for bit in offset..offset + len_in_bits {
                        expected.absorb_transfer(
                            &source[1..],
                            bit,
                            Transfer::Bit,
                        );
                    }
                    compare(&actual, &expected);
                    // Change every out-of-span input bit and check that the
                    // dispatcher produces the same mathematical context.
                    let mut modified = source.clone();
                    for bit in 0..(modified.len() - 1) * 8 {
                        if !(offset..offset + len_in_bits).contains(&bit) {
                            modified[1 + bit / 8] ^= 1 << (bit % 8);
                        }
                    }
                    let mut ignored_bits = at::<RATE>(state, cursor);
                    ignored_bits.absorb(
                        BitSpan::new(&modified[1..], offset, len_in_bits)
                            .unwrap(),
                    );
                    compare(&ignored_bits, &actual);

                    let mut output = samples.bytes(source.len());
                    let mut reference = output.clone();
                    actual = at(state, cursor);
                    expected = at(state, cursor);
                    actual.squeeze(
                        BitSpanMut::new(&mut output[1..], offset, len_in_bits)
                            .unwrap(),
                    );
                    for bit in offset..offset + len_in_bits {
                        if expected.position_in_bits == rate_in_bits {
                            expected.permute();
                        }
                        expected.squeeze_transfer(
                            &mut reference[1..],
                            bit,
                            Transfer::Bit,
                        );
                    }
                    compare(&actual, &expected);
                    assert_eq!(output, reference);
                }
            }
        }
    }
}

#[test]
fn dispatch_respects_all_bit_residues_and_transfer_boundaries() {
    check_dispatch::<9>();
    check_dispatch::<13>();
    check_dispatch::<17>();
    check_dispatch::<18>();
    check_dispatch::<21>();
}

mod fragmentation;

#[test]
fn nist_five_bit_sha3_example_matches_both_full_state_checkpoints() {
    let states: &[u8; 400] = include_bytes!(
        "../../../tests/fixtures/sponge/nist_sha3_256_5bit_states.bin"
    );
    let decode = |bytes: &[u8]| {
        core::array::from_fn(|index| {
            u64::from_le_bytes(bytes[index * 8..][..8].try_into().unwrap())
        })
    };
    let published_padded = decode(&states[..200]);
    let published_final = decode(&states[200..]);
    let message = [0x13]; // Published logical bits 1, 1, 0, 0, 1.
    let logical = oracle::bits(&message, 0, 5);
    let padded = oracle::padded(&logical, HASH_DOMAIN, 1088);
    let mut expected = [0; 25];
    oracle::xor_bits(&mut expected, 0, &padded);
    assert_eq!(expected, published_padded);

    let mut actual = Sponge::<17>::new();
    actual.absorb(BitSpan::new(&message, 0, 5).unwrap());
    actual.finish(Domain::Hash);
    assert_eq!(actual.state, published_final);
    assert_eq!(actual.permutations, 1);
    assert_eq!(actual.position_in_bits, 0);
}

#[test]
fn block_and_lane_paths_accept_physically_unaligned_addresses() {
    #[repr(align(8))]
    struct Aligned([u8; 154]);

    // A complete SHA3-224 block followed by one complete lane.
    let mut input = Aligned([0; 154]);
    let mut output = Aligned([0x9d; 154]);
    for (index, byte) in input.0.iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(173);
    }
    let source = &input.0[1..153];
    let destination = &mut output.0[1..153];
    assert_eq!(source.as_ptr().addr() % 8, 1);
    assert_eq!(destination.as_ptr().addr() % 8, 1);

    let state = Samples::new().state();
    let mut absorb = at::<18>(state, 0);
    let mut expected_absorb = state;
    let logical = oracle::bits(source, 0, 1216);
    oracle::absorb(&mut expected_absorb, &logical[..1152], 1152);
    oracle::xor_bits(&mut expected_absorb, 0, &logical[1152..]);
    absorb.absorb(BitSpan::from_bytes(source).unwrap());
    assert_eq!(absorb.state, expected_absorb);
    assert_eq!((absorb.position_in_bits, absorb.permutations), (64, 1));

    let mut squeeze = at::<18>(state, 0);
    let mut expected_squeeze = state;
    let logical = oracle::squeeze(&mut expected_squeeze, 1152, 1216);
    let mut expected = [0x9d; 154];
    oracle::write_bits(&mut expected[1..153], 0, &logical);
    squeeze.squeeze(BitSpanMut::from_bytes(destination).unwrap());
    assert_eq!(squeeze.state, expected_squeeze);
    assert_eq!((squeeze.position_in_bits, squeeze.permutations), (64, 1));
    assert_eq!(output.0, expected);
}
