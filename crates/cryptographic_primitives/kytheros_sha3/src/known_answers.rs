//! Published numerical fixtures and supplementary hashlib reference cases.

use std::vec;

use crate::{
    BitSpan, BitSpanMut, Sha3_224Context, Sha3_256Context, Sha3_384Context,
    Sha3_512Context, Shake128Context, Shake256Context,
};

const NIST: &[u8; 2_849_492] =
    include_bytes!("../tests/fixtures/sponge/nist.bin");
const HASHLIB: &[u8; 23_076] =
    include_bytes!("../tests/fixtures/sponge/hashlib.bin");

fn take<'a>(input: &mut &'a [u8], len_in_bytes: usize) -> &'a [u8] {
    let (prefix, rest) = input.split_at(len_in_bytes);
    *input = rest;
    prefix
}

fn read_len_in_bits(input: &mut &[u8]) -> usize {
    let bytes = take(input, 4).try_into().unwrap();
    u32::from_le_bytes(bytes).try_into().unwrap()
}

fn check_alignment(bytes: &[u8], len_in_bits: usize) {
    if !len_in_bits.is_multiple_of(8) {
        assert_eq!(bytes.last().unwrap() >> (len_in_bits % 8), 0);
    }
}

fn compare_records(mut records: &[u8]) -> [[usize; 6]; 15] {
    let mut counts = [[0; 6]; 15];
    while !records.is_empty() {
        let category = usize::from(take(&mut records, 1)[0]);
        let algorithm = usize::from(take(&mut records, 1)[0]);
        let input_len_in_bits = read_len_in_bits(&mut records);
        let output_len_in_bits = read_len_in_bits(&mut records);
        let message = take(&mut records, input_len_in_bits.div_ceil(8));
        let expected = take(&mut records, output_len_in_bits.div_ceil(8));
        check_alignment(message, input_len_in_bits);
        check_alignment(expected, output_len_in_bits);
        let input = BitSpan::new(message, 0, input_len_in_bits).unwrap();
        let mut output = vec![0; expected.len()];

        macro_rules! hash {
            ($context:ty) => {{
                let mut context = <$context>::default();
                if input_len_in_bits.is_multiple_of(8) {
                    context.update_bytes(message).unwrap();
                } else {
                    context.update(input);
                }
                output.copy_from_slice(&context.finalize());
            }};
        }
        macro_rules! squeeze {
            ($context:ty) => {{
                let mut context = <$context>::default();
                if input_len_in_bits.is_multiple_of(8) {
                    context.update_bytes(message).unwrap();
                } else {
                    context.update(input).unwrap();
                }
                context.finalize().unwrap();
                if output_len_in_bits.is_multiple_of(8) {
                    context.squeeze_bytes(&mut output).unwrap();
                } else {
                    context
                        .squeeze(
                            BitSpanMut::new(&mut output, 0, output_len_in_bits)
                                .unwrap(),
                        )
                        .unwrap();
                }
            }};
        }

        match algorithm {
            0 => hash!(Sha3_224Context),
            1 => hash!(Sha3_256Context),
            2 => hash!(Sha3_384Context),
            3 => hash!(Sha3_512Context),
            4 => squeeze!(Shake128Context),
            5 => squeeze!(Shake256Context),
            _ => panic!("unsupported algorithm in fixture"),
        }
        assert_eq!(
            output, expected,
            "algorithm {algorithm}, category {category}, record {}",
            counts[category][algorithm],
        );
        counts[category][algorithm] += 1;
    }
    counts
}

#[test]
fn public_algorithms_match_all_retained_nist_vectors() {
    assert_eq!(
        compare_records(NIST),
        [
            [1153, 1089, 833, 577, 0, 0],
            [11, 11, 11, 11, 0, 0],
            [0; 6],
            [145, 137, 105, 73, 0, 0],
            [11, 11, 11, 11, 0, 0],
            [0; 6],
            [0, 0, 0, 0, 2689, 2177],
            [0, 0, 0, 0, 11, 11],
            [0, 0, 0, 0, 937, 995],
            [0, 0, 0, 0, 337, 273],
            [0, 0, 0, 0, 11, 11],
            [0, 0, 0, 0, 1126, 1246],
            [0, 0, 0, 0, 9, 0],
            [0, 1, 0, 0, 0, 0],
            [0; 6],
        ]
    );
}

#[test]
fn public_byte_wrappers_match_hashlib() {
    let mut expected = [[0; 6]; 15];
    expected[14] = [6, 6, 6, 6, 30, 30];
    assert_eq!(compare_records(HASHLIB), expected);
}

// Each probe can infer its marker only when the type lacks the named
// trait. A newly added trait implementation makes the two impls ambiguous.
macro_rules! require_missing_trait {
    ($trait:path; $($checked:ty),+ $(,)?) => {
        {
            trait Probe<Marker> {
                fn verify() {}
            }
            impl<T> Probe<()> for T {}
            impl<T: $trait> Probe<u8> for T {}
            $(let _ = <$checked as Probe<_>>::verify;)+
        }
    };
}

#[test]
fn working_contexts_expose_no_copy_clone_or_debug_implementations() {
    macro_rules! for_contexts {
        ($trait:path) => {
            require_missing_trait!($trait;
                Sha3_224Context, Sha3_256Context, Sha3_384Context,
                Sha3_512Context, Shake128Context, Shake256Context,
            );
        };
    }
    for_contexts!(Copy);
    for_contexts!(Clone);
    for_contexts!(core::fmt::Debug);
    require_missing_trait!(Copy; BitSpanMut<'static>);
    require_missing_trait!(Clone; BitSpanMut<'static>);
}
