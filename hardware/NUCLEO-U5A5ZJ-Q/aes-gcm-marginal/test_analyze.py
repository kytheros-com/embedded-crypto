"""Synthetic timing and binary evidence tests. No board execution is involved."""

from dataclasses import replace
import struct
import unittest
from uuid import UUID
import zlib

from analyze import (DIRECTIONS, HARDWARE, SOFTWARE, WINDOWS, Measurement, Run,
                     decode_capture, derive)
from matrix import (BASE, HARDWARE_CASES, LENGTHS, MAX_BYTES, SOFTWARE_CASES,
                    SUPERCOP, intervals)

BUILD = "a" * 64
CAPTURE = UUID(int=1)
CLOCK = (
    152_000_000, 0x03000500, 0, 15, 0, 0, 4, 0x7c000,
    0x30010481, 0x410fd214, 0, 0x100000, 0x41202, 0x01000038,
    0, 0x38000, 0, 0, 0,
)
RAW = (14, 11, 18, 16, 12, 15, 13, 17, 10)


def software_capture():
    header = SOFTWARE["HEADER_V2"]
    record = SOFTWARE["RECORD"]
    fields = (
        SOFTWARE["MAGIC"], 4, header.size, record.size, SOFTWARE["DONE"],
        len(SOFTWARE_CASES), 0, 0xff, *CLOCK, 1, 14, 1 << 24, 1,
        SOFTWARE["SOURCE"].encode(), SOFTWARE["BOARD"].encode(),
        BUILD.encode(), *CLOCK,
    )
    return bytearray(header.pack(*fields) + b"".join(
        record.pack(*case, 9, 10, 14, 18, 0, *RAW)
        for case in SOFTWARE_CASES
    ) + bytes(SOFTWARE["TRAILER_IN_BYTES"]))


def hardware_capture():
    header = [
        HARDWARE["word"](b"FAG1"), 3, 304, 52, HARDWARE["word"](b"DONE"),
        len(HARDWARE_CASES), 0, 0x3f, 1, 2, 1 << 26, 1 << 24, 1,
        0, 0, 0, 1, 1 << 15, 0, *CLOCK, *CLOCK,
        *([HARDWARE["word"](b"aaaa")] * 16), 3, 0,
    ]
    header.append(zlib.crc32(struct.pack("<5I", *header[8:11], *header[73:75])))
    records = b"".join(struct.pack("<13I", *case, *RAW)
                       for case in HARDWARE_CASES)
    return bytearray(struct.pack("<76I", *header) + records)


class MatrixTests(unittest.TestCase):
    def test_matrix_endpoints_and_capacity(self):
        self.assertEqual(LENGTHS, (
            0, 16, 32, 48, 64, 80, 96, 128, 144, 160, 256, 272, 288,
            512, 528, 544, 1024, 1040, 1056, 2048, 2064, 2080, 4096,
            4112, 4128, 8192, 8208, 8224, 16352, 16368, 16384,
        ))
        self.assertEqual(LENGTHS, tuple(sorted(set(LENGTHS))))
        self.assertEqual(max(LENGTHS), MAX_BYTES)
        for n in BASE:
            self.assertIn(n, LENGTHS)
            for name, endpoint in (("D16", n + 16), ("D32", n + 32),
                                   ("B", 2 * n)):
                self.assertEqual((name, n, endpoint) in set(intervals()),
                                 n < endpoint <= MAX_BYTES)
        for _, a, b in intervals():
            self.assertIn(a, LENGTHS)
            self.assertIn(b, LENGTHS)
        self.assertEqual(SUPERCOP, (128, 2048))
        for cases in (SOFTWARE_CASES, HARDWARE_CASES):
            self.assertEqual(len(cases), 187)
            self.assertEqual(len(set(cases)), 187)
        self.assertEqual(len(software_capture()), 15072)
        self.assertEqual(len(hardware_capture()), 10028)


class MetricTests(unittest.TestCase):
    def setUp(self):
        self.run_id = Run("hardware", str(CAPTURE), "b" * 64, BUILD)

    def measurements(self, timing):
        return [
            Measurement(self.run_id, direction, window, n, tuple(
                timing(n) + x - 14 + 10 * (i + j) for x in RAW
            ))
            for i, direction in enumerate(DIRECTIONS)
            for j, window in enumerate(WINDOWS)
            for n in LENGTHS
        ]

    def series(self, timing, direction="encrypt", window="payload"):
        return {(r["metric"], r["payload_bytes"]): r
                for r in derive(self.run_id, self.measurements(timing))
                if r["direction"] == direction and r["timing_window"] == window}

    def test_affine_results_and_exact_supercop_interval(self):
        rows = self.series(lambda n: 100 + 65 * (n // 16))
        self.assertEqual(rows["C_actual", 16]["cycles_per_byte"], 165 / 16)
        for key in (("D16", 16), ("D32", 64), ("B", 256), ("C_supercop", 128)):
            row = rows[key]
            self.assertEqual(row["cycles_per_byte"], 65 / 16)
            self.assertEqual(row["excess_cycles_per_block"], -10)
            self.assertEqual(row["reference_throughput_fraction"], 75 / 65)
            self.assertEqual(row["nominal_152_mbit_s"], 1216 / (65 / 16))
            self.assertEqual(row["projected_160_mbit_s"], 1280 / (65 / 16))
        supercop = rows["C_supercop", 128]
        self.assertEqual(supercop["interval_bytes"], 1920)
        self.assertEqual(supercop["lower_median"], 620)
        self.assertEqual(supercop["upper_median"], 8420)
        self.assertEqual(supercop["delta_cycles"], 7800)
        self.assertEqual((supercop["upper_min"], supercop["upper_max"]),
                         (8416, 8424))
        other = self.series(lambda n: 100 + 65 * (n // 16),
                            "decrypt", "including_key_setup")
        self.assertEqual(other["C_supercop", 128]["lower_median"], 650)

    def test_pairing_preserves_single_block_parity(self):
        rows = self.series(lambda n: 100 + 160 * (n // 32) + 105 * (n // 16 % 2))
        self.assertEqual(rows["D16", 0]["cycles_per_byte"], 105 / 16)
        self.assertEqual(rows["D16", 16]["cycles_per_byte"], 55 / 16)
        for n in (0, 16):
            self.assertEqual(rows["D32", n]["cycles_per_byte"], 5)

    def test_zero_length_and_signed_differences(self):
        for one_block_cost in (-3, 0):
            rows = self.series(lambda n: 5000 + one_block_cost * (n // 16))
            self.assertIsNone(rows["C_actual", 0]["cycles_per_byte"])
            self.assertNotIn(("B", 0), rows)
            row = rows["D16", 0]
            self.assertEqual(row["cycles_per_byte"], one_block_cost / 16)
            self.assertFalse(row["positive_throughput_eligible"])
            self.assertIsNone(row["nominal_152_mbit_s"])

    def test_rejects_invalid_or_mismatched_constituents(self):
        rows = self.measurements(lambda n: 100 + n)
        with self.assertRaisesRegex(ValueError, "missing"):
            derive(self.run_id, rows[1:])
        for change in (
            {"direction": "decrypt"}, {"window": "resident_key"},
            {"payload_bytes": MAX_BYTES + 16}, {"payload_bytes": 7},
            {"raw": (1,) * 8}, {"raw": (0,) * 9}, {"raw": (1 << 24,) * 9},
            *({"run": replace(self.run_id, **{field: "different"})}
              for field in ("capture_id", "capture_sha256", "build_id",
                            "implementation")),
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                derive(self.run_id, [replace(rows[0], **change), *rows[1:]])


class CaptureTests(unittest.TestCase):
    def test_both_abis_preserve_sample_order(self):
        for implementation, data in (("software", software_capture()),
                                     ("hardware", hardware_capture())):
            with self.subTest(implementation=implementation):
                run, raw, measurements = decode_capture(
                    implementation, data, BUILD, CAPTURE)
                self.assertEqual(len(raw), 187)
                self.assertEqual(len(measurements), 186)
                self.assertEqual(measurements[0].raw, RAW)
                self.assertEqual(raw[0]["capture_id"], str(CAPTURE))
                if implementation == "hardware":
                    self.assertEqual(raw[-1]["execution_sequence"], 3)
                difference = next(r for r in derive(run, measurements)
                                  if r["metric"] == "D16"
                                  and r["payload_bytes"] == 0)
                self.assertEqual(difference["lower_median"], 14)

    def test_malformed_truncated_and_failed_capture(self):
        for implementation, fixture, header, build_offset in (
            ("software", software_capture, 344, 204),
            ("hardware", hardware_capture, 304, 228),
        ):
            for offset in (0, 4, 16, 20, 24, 28, header + 4, build_offset):
                with self.subTest(implementation=implementation, offset=offset):
                    data = fixture()
                    data[offset] ^= 1
                    with self.assertRaises(ValueError):
                        decode_capture(implementation, data, BUILD, CAPTURE)
            with self.assertRaises(ValueError):
                decode_capture(implementation, fixture()[:-1], BUILD, CAPTURE)

    def test_software_rejection_maps_sparse_category_to_record(self):
        data = software_capture()
        index = 186
        sample = 7
        struct.pack_into("<I", data, 24, 4)
        raw = [100] * 9
        raw[sample] = 0
        SOFTWARE["RECORD"].pack_into(data, 344 + 76 * index,
                                     *SOFTWARE_CASES[index], 9, 0, 100, 100,
                                     2, *raw)
        struct.pack_into("<9I", data, 344 + 76 * 187,
                         1, index, sample, 5, 7, (1 << 24) + 7, 1 << 24, 0, 1)
        with self.assertRaisesRegex(ValueError, r"record 186 .*sample 7: .*limit"):
            decode_capture("software", data, BUILD, CAPTURE)


if __name__ == "__main__":
    unittest.main()
