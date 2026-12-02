"""Test the evidence parser with synthetic ABI fixtures, never board data."""

import unittest

from decode import (
    BOARD, CASES, CAPTURE_SIZE, DONE, HEADER, MAGIC, RECORD, SOURCE, decode,
)

BUILD = "a" * 64


def fixture():
    clock = [4_000_000, *([0] * 7), 0x30010481, 0x410fd214,
             *([0] * 4), 1, 14, 1 << 24, 1]
    header = HEADER.pack(
        MAGIC, 1, HEADER.size, RECORD.size, DONE, len(CASES), 0, 0xff,
        *clock, SOURCE.encode(), BOARD.encode(), BUILD.encode(),
    )
    records = []
    for i, case in enumerate(CASES):
        lo = 11 if i < 2 else 21
        raw = (lo + 3, lo, lo + 5, lo + 6, lo + 1, lo + 3,
               lo + 4, lo + 2, lo + 7)
        records.append(RECORD.pack(*case, 9, lo, lo + 3, lo + 7, 0, *raw))
    return bytearray(header + b"".join(records))


class DecoderTests(unittest.TestCase):
    def test_matrix_and_raw_samples(self):
        data = fixture()
        self.assertEqual(len(data), CAPTURE_SIZE)
        rows = decode(data, BUILD)
        self.assertEqual(len(rows), 446)
        self.assertEqual(rows[1]["adjustment"], "below_baseline")
        self.assertIsNone(rows[1]["adjusted_median_estimate"])
        self.assertEqual(rows[2]["adjusted_median_estimate"], 10)
        self.assertEqual(rows[2]["raw_median_cycles_per_byte"], 24 / 16)
        self.assertIsNone(rows[2]["raw_median_bytes_per_second_inferred"])
        rows = decode(data, BUILD, use_nominal=True)
        self.assertEqual(rows[2]["frequency_basis"], "inferred")
        self.assertEqual(rows[2]["raw_median_bytes_per_second_inferred"],
                         16 * 4_000_000 / 24)

    def test_rejects_invalid_capture(self):
        checks = (
            (0, "magic"), (4, "version"), (12, "dimensions"),
            (16, "incomplete"), (20, "count"), (24, "status"),
            (28, "checks"), (64, "die"), (88, "interrupt"), (92, "harness"),
            (99, "DWT"), (100, "DWT"), (104, "provenance"),
            (HEADER.size + 24, "record 0"),
            (HEADER.size + 36, "record 0"),
            (HEADER.size + 40, "record 0"),
            (HEADER.size + RECORD.size, "record 1"),
        )
        for offset, message in checks:
            with self.subTest(offset=offset):
                data = fixture()
                data[offset] ^= 1
                with self.assertRaisesRegex(ValueError, message):
                    decode(data, BUILD)
        with self.assertRaisesRegex(ValueError, "bytes"):
            decode(fixture()[:-1], BUILD)
        with self.assertRaisesRegex(ValueError, "provenance"):
            decode(fixture(), "b" * 64)

    def test_independent_ghash_product(self):
        # SP 800-38D Algorithm 1, using a big-endian 128-bit register.
        from pathlib import Path
        import re

        vectors = Path(__file__).with_name("src").joinpath("vectors.rs")
        source = vectors.read_text()

        def constant(name):
            array = source.split(f"const {name}:", 1)[1].split("];", 1)[0]
            return int("".join(re.findall(r"0x([a-f0-9]{2})", array)), 16)

        x, v = constant("AES_PT"), constant("AES_CT")
        z = 0
        for bit in range(127, -1, -1):
            if x >> bit & 1:
                z ^= v
            v = (v >> 1) ^ ((0xe1 << 120) if v & 1 else 0)
        self.assertEqual(z, constant("PRODUCT"))


if __name__ == "__main__":
    unittest.main()
