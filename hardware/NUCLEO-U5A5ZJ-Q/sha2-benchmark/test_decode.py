"""Synthetic capture checks. No target execution is implied."""

import struct
import unittest
import uuid
import zlib

import decode


class Capture(unittest.TestCase):
    def setUp(self):
        word = decode.SHARED["word"]
        self.build_id = "c" * 64
        self.words = [
            word(b"SHB1"), 1, 304, 52, word(b"DONE"),
            170, 0, 255, 1, 3, 1 << 26, 1 << 24, 1,
            0, 0, 0, 1, 1 << 15, 0,
        ]
        clock = [
            152_000_000, 0x03000500, 0, 15, 0, 0, 4, 0x7c000,
            0x30010481, 0x410fd214, 0, 0x100000, 0x41202, 0x01000038,
            0, 0x38000, 0, 0, 0,
        ]
        self.words += clock * 2 + [word(b"cccc")] * 16 + [2, 0]
        self.words.append(zlib.crc32(struct.pack("<5I", *self.words[8:11],
                                                *self.words[73:75])))
        for case in decode.CASES:
            self.words.extend(case)
            self.words.extend([100 if case[0] == 256 else 200] * 9)

    def parse(self):
        return decode.decode(decode.WORDS.pack(*self.words), self.build_id,
                             uuid.UUID(int=1))

    def test_full_matrix_and_derived_metrics(self):
        rows = self.parse()
        self.assertEqual(len(rows), 170)
        row = next(row for row in rows if row["algorithm"] == "SHA-512"
                   and row["operation"] == "one_shot"
                   and row["message_bytes"] == 16384)
        self.assertEqual(row["execution_sequence"], 2)
        self.assertEqual(row["counter_state"], "recovered")
        self.assertEqual(row["cycles_per_byte"], 200 / 16384)
        self.assertEqual(row["nominal_MB_per_s"], 16384 * 152 / 200)
        self.assertEqual(row["sha512_to_sha256_throughput_ratio"], 0.5)
        self.assertEqual(rows[0]["nominal_MB_per_s"], "")

    def test_rejects_corruption_and_rejected_samples(self):
        for index, value in [(0, 0), (4, 0), (5, 169), (6, 3), (7, 254),
                             (10, 0), (13, 2), (38, 0), (57, 0),
                             (73, 3), (76, 512), (80, 0), (80, 1 << 24)]:
            with self.subTest(index=index):
                previous = self.words[index]
                self.words[index] = value
                with self.assertRaises(ValueError):
                    self.parse()
                self.words[index] = previous

    def test_rejects_truncated_capture(self):
        with self.assertRaises(ValueError):
            decode.decode(b"", self.build_id, uuid.UUID(int=1))
