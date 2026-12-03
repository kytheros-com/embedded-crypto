"""Synthetic ABI tests. These do not simulate the AES peripheral."""

import unittest
import uuid

import decode


class Evidence(unittest.TestCase):
    def setUp(self):
        self.build = "c" * 64
        self.id = uuid.UUID(int=1)
        self.words = [0] * (decode.WORDS.size // 4)
        self.words[:19] = [
            decode.word(b"FAG1"), 1, 292, 52, decode.word(b"DONE"),
            len(decode.CASES), 0, 63, 1, 0, 1 << 26, 1 << 24, 1,
            0, 0, 0, 1, 0, 0,
        ]
        clock = [
            152_000_000, 0x03000500, 0, 15, 0, 0, 4, 0x7c000,
            0x30010481, 0x410fd214, 0, 0x100000, 0x41202, 0x01000038,
            0, 0x38000, 0, 0, 0,
        ]
        self.words[19:57] = clock * 2
        self.words[57:73] = [decode.word(b"cccc")] * 16
        for i, case in enumerate(decode.CASES):
            offset = decode.HEADER + decode.RECORD * i
            self.words[offset:offset + 13] = [*case, *range(1, 10)]

    def parse(self):
        return decode.decode(decode.WORDS.pack(*self.words),
                             self.build, self.id)

    def test_complete_capture(self):
        rows = self.parse()
        self.assertEqual(len(rows), 203)
        self.assertEqual(rows[-1]["payload_bytes"], 16384)
        self.assertEqual(rows[-1]["median"], 5)

    def test_rejects_incomplete_failed_or_inconsistent_evidence(self):
        for i, value in [(4, 0), (5, 202), (6, 2), (7, 62), (9, 1),
                         (17, 1 << 31), (38, 4_000_000), (57, 0),
                         (73, 3), (77, 0), (77, 1 << 24)]:
            with self.subTest(index=i, value=value):
                saved = self.words[i]
                self.words[i] = value
                with self.assertRaises(ValueError):
                    self.parse()
                self.words[i] = saved

    def test_rejects_wrong_size(self):
        with self.assertRaises(ValueError):
            decode.decode(b"", self.build, self.id)
