//! Payload lengths shared by the two AES-256-GCM firmware configurations.

pub const MAX_IN_BYTES: usize = 16_384;
pub const BASE_IN_BYTES: [usize; 14] = [
    0, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16352, 16368, 16384,
];

pub const LENGTHS_IN_BYTES: [usize; 31] = {
    let mut present = [false; MAX_IN_BYTES / 16 + 1];
    let mut i = 0;
    while i < BASE_IN_BYTES.len() {
        let n = BASE_IN_BYTES[i];
        let candidates = [n, n + 16, n + 32, 2 * n];
        let mut j = 0;
        while j < candidates.len() {
            let length_in_bytes = candidates[j];
            if length_in_bytes <= MAX_IN_BYTES {
                assert!(length_in_bytes.is_multiple_of(16));
                present[length_in_bytes / 16] = true;
            }
            j += 1;
        }
        i += 1;
    }
    let mut lengths = [0; 31];
    let mut count = 0;
    let mut block = 0;
    while block < present.len() {
        if present[block] {
            lengths[count] = block * 16;
            count += 1;
        }
        block += 1;
    }
    assert!(count == lengths.len());
    lengths
};

pub const ENABLED: bool = cfg!(feature = "marginal");
pub const RECORDS: usize = 1 + 6 * LENGTHS_IN_BYTES.len();

#[test]
fn generated_lengths_match_the_evidence_contract() {
    assert_eq!(
        LENGTHS_IN_BYTES,
        [
            0, 16, 32, 48, 64, 80, 96, 128, 144, 160, 256, 272, 288, 512, 528,
            544, 1024, 1040, 1056, 2048, 2064, 2080, 4096, 4112, 4128, 8192,
            8208, 8224, 16352, 16368, 16384,
        ]
    );
    assert_eq!(RECORDS, 187);
}
