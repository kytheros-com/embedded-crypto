"""Synthetic evidence and same-boundary comparison tests."""

import csv
import io
import struct
import unittest
import uuid
import zlib

import decode


class Capture(unittest.TestCase):
    def setUp(self):
        word = decode.BASE["word"]
        self.build = "c" * 64
        self.uuid = uuid.UUID(int=1)
        self.words = [
            word(b"HSB1"), 1, 320, 52, word(b"DONE"),
            116, 0, 0x7fffff, 1, 3, 1 << 26, 1 << 24, 1,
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
        self.words += [0xC0000046, 0] * 2
        for case in decode.CASES:
            self.words.extend(case)
            self.words.extend([120 if case[1] == 5 else 100] * 9)

    def parse(self, software=None):
        return decode.decode(decode.WORDS.pack(*self.words), self.build,
                             self.uuid, software)

    def software_csv(self, invalid=False):
        rows = []
        for _, operation, size, chunk in decode.CASES:
            if operation not in (1, 5):
                continue
            cycles = decode.REFERENCE_16_KIB if size == 16384 and chunk == 0 else 500
            rows.append({
                "algorithm": "SHA-256",
                "operation": "one_shot" if chunk == 0 else "incremental",
                "message_bytes": size, "update_bytes": chunk,
                "median": 0 if invalid else cycles, "capture_id": self.uuid,
                "build_id": "1" * 64, "capture_sha256": "2" * 64,
                **{f"cycles_{i}": cycles for i in range(1, 10)},
            })
        output = io.StringIO()
        writer = csv.DictWriter(output, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
        return output.getvalue().encode()

    def test_comparison_and_incremental_costs(self):
        plain = self.parse()
        self.assertEqual(len(plain), 116)
        self.assertTrue(all(row["hardware_speedup"] == "" for row in plain))
        rows = self.parse(decode.software_baseline(self.software_csv()))
        for row in rows:
            if row["operation"] not in ("complete", "incremental"):
                self.assertEqual(row["hardware_speedup"], "")
            elif row["operation"] == "incremental":
                self.assertEqual(row["incremental_extra_cycles"], 20)
                self.assertEqual(row["hardware_speedup"], 500 / 120)
        large = next(row for row in rows if row["operation"] == "complete"
                     and row["message_bytes"] == 16384)
        self.assertTrue(large["reported_16k_matches_csv"])
        self.assertEqual(large["hardware_speedup"], 7172958 / 100)
        self.assertEqual(large["nominal_MB_per_s"], 16384 * 152 / 100)

    def test_rejects_invalid_software_median(self):
        with self.assertRaises(ValueError):
            decode.software_baseline(self.software_csv(invalid=True))

    def test_rejects_corrupted_or_failed_evidence(self):
        for index, value in [(0, 0), (4, 0), (5, 115), (6, 3), (7, 0),
                             (10, 0), (13, 2), (38, 0), (57, 0), (73, 3),
                             (78, 1 << 17), (80, 512), (84, 0), (84, 1 << 24)]:
            with self.subTest(index=index):
                previous = self.words[index]
                self.words[index] = value
                with self.assertRaises(ValueError):
                    self.parse()
                self.words[index] = previous

    def test_rejects_truncated_capture(self):
        with self.assertRaises(ValueError):
            decode.decode(b"", self.build, self.uuid)
