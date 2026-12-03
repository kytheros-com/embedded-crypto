"""Synthetic ABI tests. These do not simulate the AES peripheral."""

import unittest
import uuid
import struct
import zlib

import decode


class Evidence(unittest.TestCase):
    def setUp(self):
        self.build = "c" * 64
        self.id = uuid.UUID(int=1)
        self.words = [0] * (decode.FORMATS[1][1].size // 4)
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
            offset = decode.LEGACY_HEADER + decode.RECORD * i
            self.words[offset:offset + 13] = [*case, *range(1, 10)]

    def parse(self):
        return decode.decode(decode.FORMATS[1][1].pack(*self.words),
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

    def retained(self, sequence=1, state=1, reset=1 << 26):
        words = self.words[:73] + [0] * 3 + self.words[73:]
        words[1:3] = [2, decode.HEADER * 4]
        words[9:11] = [state, reset]
        words[17] = 1 << 15
        words[73:75] = [sequence & 0xffffffff, sequence >> 32]
        words[75] = zlib.crc32(struct.pack("<5I", *words[8:11],
                                          *words[73:75]))
        return words

    def parse_retained(self, words):
        return decode.decode(decode.FORMATS[2][1].pack(*words),
                             self.build, self.id)

    def test_retained_states_and_64_bit_sequence(self):
        for seq, state, expected in [(1, 1, "new"), (2, 3, "recovered"),
                                     ((1 << 63) + 17, 2, "continued")]:
            with self.subTest(state=state):
                rows = self.parse_retained(self.retained(seq, state))
                for row in rows:
                    self.assertEqual(row["execution_sequence"], seq)
                    self.assertEqual(row["counter_state"], expected)
                    self.assertEqual(row["capture_id"], str(self.id))
        self.assertEqual(self.parse()[0]["counter_state"], "host_only")

    def test_rejects_bad_counter_evidence(self):
        for seq, state, reset in [(0, 1, 1 << 26), (2, 1, 1 << 26),
                                  (2, 2, 1 << 26), (1, 3, 1 << 26),
                                  (3, 4, 1 << 26), (3, 2, 1 << 27),
                                  (3, 2, (1 << 26) | (1 << 27))]:
            with self.subTest(sequence=seq, state=state, reset=reset):
                with self.assertRaises(ValueError):
                    self.parse_retained(self.retained(seq, state, reset))
        for index in [4, 8, 10, 17, 57, 73, 74, 75, 80]:
            with self.subTest(index=index):
                words = self.retained()
                words[index] ^= 1 if index != 17 else (1 << 15)
                if index == 80:
                    words[index] = 0
                with self.assertRaises(ValueError):
                    self.parse_retained(words)

    def test_rejects_wrong_size(self):
        with self.assertRaises(ValueError):
            decode.decode(b"", self.build, self.id)
