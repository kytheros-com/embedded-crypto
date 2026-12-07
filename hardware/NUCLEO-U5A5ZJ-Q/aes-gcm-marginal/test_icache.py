"""Synthetic versioned ICACHE evidence and paired timing arithmetic."""

from dataclasses import replace
import struct
import unittest
from uuid import UUID

from analyze import decode_capture, derive
from compare import compare
from test_analyze import BUILD, CAPTURE, hardware_capture, software_capture

CONFIG = [0x30005, 2, 0, *([0x200] * 4)]


def enabled_capture(implementation, hits=900, misses=100):
    if implementation == "software":
        data = software_capture()
        version, extension, before, after = 5, 344, 25, 67 + 17
    else:
        data = hardware_capture()
        version, extension, before, after = 4, 304, 19 + 17, 38 + 17
    struct.pack_into("<2I", data, 4, version, extension + 64)
    for word in (before, after):
        struct.pack_into("<I", data, word * 4, 5)
    # BSYENDF is dynamic. Both accepted states are idle with no error.
    data[extension:extension] = struct.pack(
        "<16I", *CONFIG, CONFIG[0], 0, *CONFIG[2:], hits, misses,
    )
    return data


class EvidenceTests(unittest.TestCase):
    def test_accepts_both_abis_and_preserves_raw_sample_order(self):
        for implementation in ("software", "hardware"):
            with self.subTest(implementation=implementation):
                data = enabled_capture(implementation)
                run, rows, measurements = decode_capture(
                    implementation, data, BUILD, CAPTURE)
                self.assertEqual(run.cache_configuration, "icache_two_way")
                self.assertEqual(len(rows), 187)
                self.assertEqual(len(data), 15136 if implementation == "software"
                                 else 10092)
                self.assertEqual(rows[0]["matrix_cache_hit_ratio"], 0.9)
                self.assertEqual(rows[0]["first"], 14)
                self.assertEqual(rows[0]["subsequent_median"], 14)
                self.assertEqual(measurements[0].raw,
                                 (14, 11, 18, 16, 12, 15, 13, 17, 10))

    def test_rejects_changed_invalid_or_cross_labeled_evidence(self):
        for implementation, extension, before in (
            ("software", 344, 25), ("hardware", 304, 36),
        ):
            for word, mask in (
                (1, 1), (2, 1), (4, 1), (before, 1), (before - 11, 0x100),
                (extension // 4 + 7, 1 << 16),
                (extension // 4 + 8, 4), (extension // 4 + 9, 2),
                (extension // 4 + 10, 1 << 9),
                (extension // 4 + 15, 1 << 16),
            ):
                with self.subTest(implementation=implementation, word=word):
                    data = enabled_capture(implementation)
                    value, = struct.unpack_from("<I", data, word * 4)
                    struct.pack_into("<I", data, word * 4, value ^ mask)
                    with self.assertRaises(ValueError):
                        decode_capture(implementation, data, BUILD, CAPTURE)
            with self.assertRaises(ValueError):
                decode_capture(implementation, enabled_capture(implementation)[:-1],
                               BUILD, CAPTURE)

        for implementation, data, word in (
            ("software", software_capture(), 25),
            ("hardware", hardware_capture(), 36),
        ):
            struct.pack_into("<I", data, word * 4, 5)
            with self.assertRaises(ValueError):
                decode_capture(implementation, data, BUILD, CAPTURE)

    def test_saturation_has_no_ratio(self):
        for hits, misses, status in (
            (0xffffffff, 1, "saturated"), (1, 0xffff, "saturated"),
            (0, 0, "empty"),
        ):
            for implementation in ("software", "hardware"):
                _, rows, _ = decode_capture(
                    implementation, enabled_capture(implementation, hits, misses),
                    BUILD, CAPTURE)
                self.assertEqual(rows[0]["matrix_cache_counter_status"], status)
                self.assertIsNone(rows[0]["matrix_cache_hit_ratio"])
                self.assertEqual(rows[0]["matrix_cache_misses"], misses)
                self.assertEqual(rows[0]["matrix_cache_hits"], hits)


class ComparisonTests(unittest.TestCase):
    def series(self, per_block_off, per_block_on):
        captures = (hardware_capture(), enabled_capture("hardware"))
        metrics = []
        for i, (data, per_block) in enumerate(zip(
            captures, (per_block_off, per_block_on)
        )):
            run, _, measurements = decode_capture("hardware", data, BUILD,
                                                  UUID(int=i + 1))
            rows = derive(run, [
                replace(m, raw=tuple(x + 4000 + (m.payload_bytes // 16)
                                     * per_block for x in m.raw))
                for m in measurements
            ])
            metrics.append(rows)
        return metrics

    def test_comparison_keeps_signed_and_unclamped_results(self):
        for a, b in ((491, 80), (491, 60), (100, 120)):
            with self.subTest(a=a, b=b):
                rows = compare(*self.series(a, b))
                row = next(r for r in rows if r["metric"] == "C_supercop")
                self.assertEqual(row["absolute_reduction"], (a - b) / 16)
                self.assertEqual(row["cache_speedup"], a / b)
                self.assertEqual(row["fractional_cycle_reduction"], (a - b) / a)
                self.assertEqual(row["off_signed_excess_cycles_per_block"], a - 75)
                self.assertEqual(row["on_signed_excess_cycles_per_block"], b - 75)
                self.assertEqual(row["fraction_original_excess_eliminated"],
                                 (a - b) / (a - 75))
                self.assertEqual(row["off_lower_first"], 4014 + 8 * a)

    def test_unsuitable_denominators_and_missing_descriptors(self):
        for a, b in ((75, 50), (0, 50), (90, 0), (100, -2), (-2, 50)):
            rows = compare(*self.series(a, b))
            row = next(r for r in rows if r["metric"] == "C_supercop")
            self.assertIsNone(row["fraction_original_excess_eliminated"])
            if min(a, b) <= 0:
                self.assertIsNone(row["cache_speedup"])
        off, on = self.series(100, 80)
        for alter in (on[1:], on + on[:1],
                      [{**on[0], "direction": "other"}, *on[1:]]):
            with self.assertRaisesRegex(ValueError, "metric descriptor"):
                compare(off, alter)
