"""Test the evidence parser with synthetic ABI fixtures, never board data."""

import struct
import unittest
from pathlib import Path

from decode import (
    BOARD, CASES, CAPTURE_SIZE, DONE, HEADER, HEADER_V2, MAGIC, RECORD, SOURCE, decode,
)

BUILD = "a" * 64


def fixture():
    clock = [4_000_000, 4, 0, 0, 0, 4 << 12, 0, 0, 0x30010481, 0x410fd214,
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


def fixture_152(status=0):
    baseline = fixture()
    clock = [
        152_000_000, 0x03000504, 0, 0xf, 0, 4 << 12, 4, 0x7c000,
        0x30010481, 0x410fd214, 0, 0x100631, 0x41202, 0x01000038,
        0, 0x38000, 0, 2, 0,
    ]
    after = clock.copy()
    after[1] ^= 4  # MSISRDY is no longer relevant after the switch.
    after[15] ^= 1 << 4  # PVD status is not a regulator setting.
    fields = [
        MAGIC, 2, HEADER_V2.size, RECORD.size, DONE,
        0 if status else len(CASES), status, 0 if status else 0xff,
        *clock, 1, 14, 1 << 24, 1,
        SOURCE.encode(), BOARD.encode(), BUILD.encode(), *after,
    ]
    return bytearray(HEADER_V2.pack(*fields) + baseline[HEADER.size:])


def diagnostic_fixture(reason, before, after, countflag, enabled):
    from decode import DIAGNOSTIC, TRAILER_IN_BYTES

    data = fixture_152() + bytes(TRAILER_IN_BYTES)
    struct.pack_into("<I", data, 4, 3)
    struct.pack_into("<I", data, 24, 4)
    offset = HEADER_V2.size + 443 * RECORD.size
    raw = [15_900_372] * 9
    raw[7] = 0
    RECORD.pack_into(data, offset, *CASES[443], 9, 0, 15_900_372,
                     15_900_372, 2, *raw)
    trailer = len(data) - TRAILER_IN_BYTES
    struct.pack_into("<I", data, trailer, 1)
    DIAGNOSTIC.pack_into(data, trailer + 4, 443, 7, reason, before, after,
                         (after - before) % (1 << 32), countflag, enabled)
    return data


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

    def test_152_evidence_and_time(self):
        rows = decode(fixture_152(), BUILD, use_nominal=True)
        self.assertEqual(len(rows), 446)
        self.assertEqual(rows[2]["nominal_hz"], 152_000_000)
        self.assertEqual(rows[2]["raw_median"], 24)
        self.assertEqual(rows[2]["raw_median_seconds_inferred"],
                         24 / 152_000_000)

    def test_152_rejects_bad_clock_or_provenance(self):
        changes = {
            0: 1, 1: 1 << 25, 3: 1 << 2, 4: 8, 6: 1,
            7: 1 << 14, 11: 1 << 16, 12: 1 << 4, 13: 1,
            14: 2, 15: 1 << 15, 16: 1 << 16, 17: 1, 18: 8,
        }
        after_offset = HEADER_V2.size - 19 * 4
        for word, mask in changes.items():
            with self.subTest(word=word):
                data = fixture_152()
                offset = after_offset + word * 4
                value, = struct.unpack_from("<I", data, offset)
                struct.pack_into("<I", data, offset, value ^ mask)
                with self.assertRaisesRegex(ValueError, "clock evidence"):
                    decode(data, BUILD)
        with self.assertRaisesRegex(ValueError, "provenance"):
            decode(fixture_152(), "b" * 64)

    def test_clock_failure_retains_evidence_and_never_exports(self):
        data = fixture_152(0x10a)
        with self.assertRaisesRegex(ValueError, r"0x10a, PLL lock.*rcc_cr="):
            decode(data, BUILD)
        with self.assertRaisesRegex(ValueError, "provenance"):
            decode(data, "b" * 64)

    def test_transition_order_in_source(self):
        # Static ordering check, independent of hardware readiness/timing.
        src = Path(__file__).with_name("src")
        clock = "".join((src / "clock.rs").read_text().split())
        sequence = (
            "pll1mboost().div2()", ".pll1fracen().clear_bit()",
            "w.vos().range1()", ".boosten().set_bit()",
            "set_latency(4)", "w.hpre().div2()",
            "write_value(meta::rcc::regs::Plldivr", "w.pll1on().set_bit()",
            "asm::delay(DWELL_CYCLES)",
            "w.sw().pll()", "asm::delay(DWELL_CYCLES)", "w.hpre().div1()",
        )
        offsets = []
        for token in sequence:
            offsets.append(clock.index(token, offsets[-1] + 1 if offsets else 0))
        self.assertNotIn("set_pllfracn", clock)
        self.assertNotIn("pll1fracen().set_bit()", clock)
        main = (src / "main.rs").read_text()
        self.assertLess(main.index("if let Err(stage)"),
                        main.index("platform::Timer::start"))
        self.assertLess(main.index("platform::Timer::start"),
                        main.index("vectors::verify"))

    def test_integer_pll_envelope(self):
        from fractions import Fraction

        ratio = Fraction(57, 3 * 2)
        self.assertEqual(ratio * 16_000_000, 152_000_000)
        low, high = (ratio * source for source in (15_650_000, 16_250_000))
        self.assertEqual((low, high), (148_675_000, 154_375_000))
        ready_high = high * Fraction(102, 100)
        self.assertEqual(ready_high, 157_462_500)
        self.assertLess(ready_high, 160_000_000)
        self.assertEqual(ready_high / 2, 78_731_250)
        self.assertLess(ready_high / 2, 80_000_000)

    def test_v3_clean_capture_matches_v2_rows(self):
        from decode import TRAILER_IN_BYTES

        old = fixture_152()
        data = old + bytes(TRAILER_IN_BYTES)
        struct.pack_into("<I", data, 4, 3)
        rows = decode(data, BUILD)
        self.assertEqual(len(rows), 446)
        for row, original in zip(rows, decode(old, BUILD)):
            del row["capture_sha256"], row["results_version"]
            del original["capture_sha256"], original["results_version"]
            self.assertEqual(row, original)

    def test_v3_shows_every_rejection_without_exporting_rows(self):
        states = (
            (1, 0xfffffff0, 10, 1, 0, "SysTick timeout"),
            (2, 0xfffffff0, 10, 0, 0, "DWT counter disabled"),
            (3, 0xfffffff0, 10, 0, 1, "consistent with rollover"),
            (4, 10, 10, 0, 1, "made no progress"),
            (5, 1, 1 + (1 << 24), 0, 1, "reached the cycle limit"),
            (5, 0xfffffff0, (1 << 24) - 16, 0, 1, "reached the cycle limit"),
        )
        for reason, before, after, flag, enabled, label in states:
            with self.subTest(reason=reason):
                data = diagnostic_fixture(reason, before, after, flag, enabled)
                with self.assertRaisesRegex(
                    ValueError,
                    rf"record 443 .*sample 7: .*{label}.*COUNTFLAG={flag}",
                ):
                    decode(data, BUILD)

    def test_v3_bounded_trailer_counts_omitted_failures(self):
        from decode import DIAGNOSTIC

        data = diagnostic_fixture(3, 0xfffffff0, 10, 0, 1)
        trailer = len(fixture_152())
        struct.pack_into("<I", data, trailer, 18)
        for case in (442, 443):
            RECORD.pack_into(data, HEADER_V2.size + case * RECORD.size,
                             *CASES[case], 9, 0, 0, 0, 2, *([0] * 9))
        for slot in range(16):
            case, sample = 442 + slot // 9, slot % 9
            DIAGNOSTIC.pack_into(data, trailer + 4 + slot * DIAGNOSTIC.size,
                                 case, sample, 4, 1, 1, 0, 0, 1)
        with self.assertRaisesRegex(ValueError, "2 further zero samples"):
            decode(data, BUILD)

    def test_v3_rejects_inconsistent_diagnostics(self):
        trailer = len(fixture_152())
        data = diagnostic_fixture(3, 0xfffffff0, 10, 0, 1)
        with self.assertRaisesRegex(ValueError, "provenance"):
            decode(data, "b" * 64)
        for offset, reason in (
            (trailer, "diagnostic count"),
            (trailer + 4, "diagnostic index"),
            (trailer + 12, "diagnostic reason"),
            (trailer + 24, "diagnostic state"),
            (trailer + 36, "unused timing diagnostic slot"),
            (HEADER_V2.size - 19 * 4, "clock evidence"),
        ):
            with self.subTest(offset=offset):
                altered = data.copy()
                altered[offset] ^= 1
                with self.assertRaisesRegex(ValueError, reason):
                    decode(altered, BUILD)

    def test_independent_ghash_product(self):
        # SP 800-38D Algorithm 1, using a big-endian 128-bit register.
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
