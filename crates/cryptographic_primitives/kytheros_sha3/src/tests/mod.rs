//! Host-only functional evidence for the portable permutation.

use super::*;

mod reference;

const FIXED_PARAMETERS: &[u8; 217] =
    include_bytes!("../../tests/fixtures/constants.bin");
const LINEAR_INVERSE: &[u8; 320_000] =
    include_bytes!("../../tests/fixtures/linear_inverse.bin");
const PUBLISHED_STATES: &[u8; 48_800] =
    include_bytes!("../../tests/fixtures/xkcp_intermediate.bin");

const STATE_LEN_IN_BYTES: usize = 200;
const SAMPLES: usize = 1024;

/// xorshift64 (Marsaglia shifts 13, 7, 17) with a fixed nonzero seed.
struct Samples(u64);

impl Samples {
    fn new() -> Self {
        Self(0xd1b5_4a32_d192_ed03)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn state(&mut self) -> State {
        core::array::from_fn(|_| self.next())
    }

    fn bit_permutation(&mut self) -> [usize; 64] {
        // Fisher–Yates with deterministic modulo reduction. The sample
        // need not be uniformly distributed over permutations.
        let mut permutation = core::array::from_fn(|z| z);
        for j in (1..64).rev() {
            permutation.swap(j, (self.next() % (j as u64 + 1)) as usize);
        }
        let mut seen = [false; 64];
        for z in permutation {
            assert!(!seen[z], "repeated bit position {z}");
            seen[z] = true;
        }
        assert!(seen.into_iter().all(|present| present));
        permutation
    }
}

fn offsets() -> &'static [u8; 25] {
    FIXED_PARAMETERS[..25].try_into().unwrap()
}

fn constant(index: usize) -> u64 {
    let offset_in_bytes = 25 + index * 8;
    u64::from_le_bytes(
        FIXED_PARAMETERS[offset_in_bytes..offset_in_bytes + 8]
            .try_into()
            .unwrap(),
    )
}

#[test]
fn production_parameters_match_independent_fixtures() {
    assert_eq!(RHO_OFFSETS_IN_BITS, offsets().map(u32::from));
    assert_eq!(ROUND_CONSTANTS, core::array::from_fn(constant));
}

fn apply_inverse(input: &State) -> State {
    // GF(2) row/column products. Each lane is one consecutive block of
    // vector bits, so popcount parity gives that block's contribution.
    let mut output = [0; 25];
    for (bit_index, row) in LINEAR_INVERSE
        .as_chunks::<STATE_LEN_IN_BYTES>()
        .0
        .iter()
        .enumerate()
    {
        let parity = row.as_chunks::<8>().0.iter().zip(input).fold(
            0,
            |parity, (&coefficient, &lane)| {
                parity ^ (u64::from_le_bytes(coefficient) & lane).count_ones()
            },
        ) & 1;
        output[bit_index / 64] |= u64::from(parity) << (bit_index % 64);
    }
    output
}

fn one_full_lane(lane_index: usize) -> State {
    let mut state = [0; 25];
    state[lane_index] = u64::MAX;
    state
}

fn basis(bit_index: usize) -> State {
    let mut state = [0; 25];
    state[bit_index / 64] = 1 << (bit_index % 64);
    state
}

#[test]
fn linear_prefix_and_inverse_compose_both_ways() {
    let mut samples = Samples::new();
    let inputs = [[0; 25], [u64::MAX; 25]]
        .into_iter()
        .chain((0..1600).map(basis))
        .chain((0..25).map(one_full_lane))
        .chain((0..SAMPLES).map(|_| samples.state()));

    for (case, input) in inputs.enumerate() {
        let mut forward = input;
        h(&mut forward);
        assert_eq!(apply_inverse(&forward), input, "G*h, case {case}");
        let mut backward = apply_inverse(&input);
        h(&mut backward);
        assert_eq!(backward, input, "h*G, case {case}");
    }
}

fn chi5(input: u8) -> u8 {
    let bit = |x: usize| (input >> (x % 5)) & 1u8;
    (0..5).fold(0, |output, x| {
        // Integer arithmetic on scalar bits, reduced modulo two.
        let result = (bit(x) + (1 - bit(x + 1)) * bit(x + 2)) % 2;
        output | (result << x)
    })
}

fn chi_table() -> [u8; 32] {
    core::array::from_fn(|a| chi5(a as u8))
}

#[test]
fn scalar_chi5_is_bijective_with_expected_cycles_and_fixed_points() {
    let table = chi_table();
    let mut image = [false; 32];
    for output in table {
        assert!(!image[usize::from(output)]);
        image[usize::from(output)] = true;
    }

    let expected: &[&[u8]] = &[
        &[0],
        &[31],
        &[7, 15],
        &[14, 30],
        &[19, 23],
        &[25, 27],
        &[28, 29],
        &[1, 9, 3, 11],
        &[2, 18, 6, 22],
        &[4, 5, 12, 13],
        &[8, 10, 24, 26],
        &[16, 20, 17, 21],
    ];
    let mut visited = [false; 32];
    let mut counts_by_length = [0; 5];
    for cycle in expected {
        counts_by_length[cycle.len()] += 1;
        for (i, &pattern) in cycle.iter().enumerate() {
            let index = usize::from(pattern);
            assert!(!visited[index]);
            visited[index] = true;
            assert_eq!(table[index], cycle[(i + 1) % cycle.len()]);
        }
    }
    assert!(visited.into_iter().all(|present| present));
    assert_eq!(counts_by_length, [0, 2, 5, 0, 5]);

    let mut fixed = [0; 4];
    for start in 0..32 {
        let mut current = start;
        for count in &mut fixed {
            current = usize::from(table[current]);
            *count += usize::from(start == current);
        }
    }
    assert_eq!(fixed, [2, 12, 2, 32]);
}

fn pack_pattern(state: &mut State, y: usize, z: usize, pattern: u8) {
    for x in 0..5 {
        state[5 * y + x] |= u64::from((pattern >> x) & 1) << z;
    }
}

fn exhaustive_chi_state() -> State {
    let mut state = [0; 25];
    for y in 0..5 {
        for pattern in 0..32 {
            pack_pattern(&mut state, y, usize::from(pattern), pattern);
            pack_pattern(&mut state, y, 63 - usize::from(pattern), pattern);
        }
    }
    state
}

fn chi_by_table(input: &State, table: &[u8; 32]) -> State {
    let mut output = [0; 25];
    for y in 0..5 {
        for z in 0..64 {
            let pattern = (0..5).fold(0, |pattern, x| {
                pattern | (((input[5 * y + x] >> z) & 1) as usize) << x
            });
            pack_pattern(&mut output, y, z, table[pattern]);
        }
    }
    output
}

#[test]
fn exhaustive_bit_sliced_chi_powers_match_scalar_oracle() {
    let input = exhaustive_chi_state();
    let table = chi_table();
    let [mut actual, mut expected] = [input; 2];
    for power in 1..=4 {
        chi(&mut actual);
        expected = chi_by_table(&expected, &table);
        assert_eq!(actual, expected, "chi^{power}");
        if power == 2 {
            assert_ne!(actual, input);
        }
    }
    assert_eq!(actual, input);
}

fn permute_bits(lane: u64, permutation: &[usize; 64]) -> u64 {
    permutation
        .iter()
        .enumerate()
        .fold(0, |word, (z, &to)| word | ((lane >> z) & 1) << to)
}

#[test]
fn chi_agrees_with_permuted_exhaustive_tables() {
    let input = exhaustive_chi_state();
    let output = chi_by_table(&input, &chi_table());
    let mut samples = Samples::new();
    for case in 0..SAMPLES {
        let mut actual = input;
        let mut expected = output;
        for y in 0..5 {
            let permutation = samples.bit_permutation();
            for x in 0..5 {
                let lane_index = x + 5 * y;
                actual[lane_index] =
                    permute_bits(actual[lane_index], &permutation);
                expected[lane_index] =
                    permute_bits(expected[lane_index], &permutation);
            }
        }
        chi(&mut actual);
        assert_eq!(actual, expected, "permuted chi case {case}");
    }
}

#[test]
fn chi_matches_scalar_oracle_and_has_order_four_on_general_states() {
    let table = chi_table();
    let mut samples = Samples::new();
    for case in 0..SAMPLES {
        let input = samples.state();
        let mut actual = input;
        chi(&mut actual);
        assert_eq!(actual, chi_by_table(&input, &table), "chi case {case}");
        for _ in 0..3 {
            chi(&mut actual);
        }
        assert_eq!(actual, input, "chi^4 case {case}");
    }
}

fn structured_states() -> [State; 8] {
    [
        [0; 25],
        [u64::MAX; 25],
        [0xaaaa_aaaa_5555_5555; 25],
        core::array::from_fn(|lane| 1 << (lane * 63 % 64)),
        basis(63),
        basis(64),
        basis(1599),
        one_full_lane(0),
    ]
}

fn xor(a: &State, b: &State) -> State {
    core::array::from_fn(|lane| a[lane] ^ b[lane])
}

#[test]
fn iota_is_nontrivial_translation_for_every_round() {
    let mut samples = Samples::new();
    for (index, round_constant) in ROUND_CONSTANTS.into_iter().enumerate() {
        let mut delta = [0; 25];
        delta[0] = constant(index);
        let mut zero = [0; 25];
        iota(&mut zero, round_constant);
        assert_eq!(zero, delta, "iota(0), round {index}");
        let structured_pairs = structured_states()
            .into_iter()
            .zip(structured_states().into_iter().rev());
        let random_pairs =
            (0..SAMPLES).map(|_| (samples.state(), samples.state()));
        for (case, (a, b)) in structured_pairs.chain(random_pairs).enumerate() {
            let (mut transformed_a, mut transformed_b) = (a, b);
            iota(&mut transformed_a, round_constant);
            iota(&mut transformed_b, round_constant);
            assert_eq!(transformed_a, xor(&a, &delta), "{index}, {case}, A");
            assert_eq!(transformed_b, xor(&b, &delta), "{index}, {case}, B");
            assert_ne!(transformed_a, a);
            assert_eq!(xor(&transformed_a, &transformed_b), xor(&a, &b));
            iota(&mut transformed_a, round_constant);
            assert_eq!(transformed_a, a);
        }
    }
}

#[test]
fn linear_steps_match_independent_bit_oracles() {
    let mut samples = Samples::new();
    let inputs = structured_states()
        .into_iter()
        .chain((0..32).map(|_| samples.state()));
    for (case, input) in inputs.enumerate() {
        let bits = reference::decode(&input);
        let stages = [
            (theta as fn(&mut State), reference::theta(&bits)),
            (rho, reference::rho(&bits, offsets())),
            (pi, reference::pi(&bits)),
        ];
        for (step, (transform, expected)) in stages.into_iter().enumerate() {
            let mut actual = input;
            transform(&mut actual);
            assert_eq!(actual, reference::encode(&expected), "{case}, {step}");
        }
    }
}

#[test]
fn rounds_match_independent_bit_oracle_at_every_round_index() {
    let mut samples = Samples::new();
    let inputs = structured_states()
        .into_iter()
        .chain((0..32).map(|_| samples.state()));
    for (case, input) in inputs.enumerate() {
        let bits = reference::decode(&input);
        for (index, round_constant) in ROUND_CONSTANTS.into_iter().enumerate() {
            let expected = reference::round(&bits, offsets(), constant(index));
            let mut actual = input;
            round(&mut actual, round_constant);
            assert_eq!(actual, reference::encode(&expected), "{case}, {index}");
        }
    }
}

#[test]
fn permutation_matches_independent_bit_oracle() {
    let mut samples = Samples::new();
    let inputs = structured_states()
        .into_iter()
        .chain((0..16).map(|_| samples.state()));
    for (case, mut actual) in inputs.enumerate() {
        let mut expected = reference::decode(&actual);
        for index in 0..24 {
            expected = reference::round(&expected, offsets(), constant(index));
        }
        keccak_f1600(&mut actual);
        assert_eq!(actual, reference::encode(&expected), "case {case}");
    }
}

fn decode_published_state(bytes: &[u8; STATE_LEN_IN_BYTES]) -> State {
    core::array::from_fn(|i| u64::from_le_bytes(bytes.as_chunks::<8>().0[i]))
}

#[test]
fn permutation_and_constituents_match_published_xkcp_examples() {
    let mut published =
        PUBLISHED_STATES.as_chunks::<STATE_LEN_IN_BYTES>().0.iter();
    for example in 0..2 {
        let input = decode_published_state(published.next().unwrap());
        let mut actual = input;
        for (index, round_constant) in ROUND_CONSTANTS.into_iter().enumerate() {
            let stages = [theta, rho, pi, chi];
            for (step, transform) in stages.into_iter().enumerate() {
                transform(&mut actual);
                let expected =
                    decode_published_state(published.next().unwrap());
                assert_eq!(actual, expected, "{example}, {index}, {step}");
            }
            iota(&mut actual, round_constant);
            let expected = decode_published_state(published.next().unwrap());
            assert_eq!(actual, expected, "{example}, {index}, iota");
        }
        let expected = decode_published_state(published.next().unwrap());
        assert_eq!(actual, expected, "{example}, composed steps");
        let mut complete = input;
        keccak_f1600(&mut complete);
        assert_eq!(complete, expected, "{example}, public permutation");
    }
    assert!(published.next().is_none());
}
