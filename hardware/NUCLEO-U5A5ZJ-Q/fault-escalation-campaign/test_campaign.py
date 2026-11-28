"""Host-only negative checks for the FLT-04 acceptance predicates."""

import unittest

from runner import accept_fault, parse_words


SYMBOLS = {
    "flt_results": 0x20002000,
    "mpu_work": 0x20001000,
    "protected_sentinel": 0x200020F4,
    "positive_operation": 0x0800031A,
    "faulting_instruction": 0x0800032E,
    "unexpected_continuation": 0x08000330,
}


def capture(name="001-enabled"):
    mem = name.startswith("002")
    enabled = name.endswith("enabled")
    handler = (4 if mem else 6) if enabled else 3
    base = (0x50000 if enabled else 0x40000) if mem else (
        0x50000 if enabled else 0x10000)
    active = {3: 4, 4: 1, 6: 8}[handler]
    cfsr = 0x82 if mem else 0x10000
    hfsr = 0 if enabled else 0x40000000
    symbols = dict(SYMBOLS)
    if mem:
        symbols["unexpected_continuation"] += 2
    record = [0] * 61
    record[0:8] = [1, 4, {"001-enabled": 1, "001-disabled": 2,
                         "002-enabled": 3, "002-disabled": 4}[name],
                   0, 0, 0x20003000, 0x800, 0]
    record[8:18] = [5, 0x44, 0, 0x08000006, 0x08001FE1,
                    0x20001003, 0x20001FE1, 0x20002001,
                    0x20002FE1, 0]
    record[18:20] = [0, base]
    record[24:30] = [symbols["faulting_instruction"],
                     0xF8DC if mem else 0xDE42,
                     0x6000 if mem else 0,
                     symbols["positive_operation"],
                     symbols["unexpected_continuation"], 0xA5C35A3C]
    record[30:40] = [0xA5C35A3C, handler, 1, 0x20003000,
                     0x20003000, 0x20001FE0, 0xFFFFFFBC,
                     0, 0, 0]
    record[40:47] = [handler, base | active, cfsr, hfsr,
                     symbols["protected_sentinel"] if mem else 0,
                     0, 1]
    frame = [3, 0, 0x20002000, 0, 0, 0,
             symbols["faulting_instruction"], 0x01000000]
    record[47:55] = frame
    record[55:61] = [1, 0, 0xA6074B19, 0xA55A5AA5, 0, 0]
    return [name, symbols, record,
            [0xA6074B19, 1, 0, 0xA55A5AA5, 0], frame,
            0xA5C35A3C, handler, [base | active, cfsr, hfsr],
            [symbols["protected_sentinel"] if mem else 0, 0],
            0x410FD214]


class AcceptanceTests(unittest.TestCase):
    def test_all_four_baselines(self):
        for name in ("001-enabled", "001-disabled",
                     "002-enabled", "002-disabled"):
            with self.subTest(name=name):
                accept_fault(*capture(name))

    def reject(self, name, mutate):
        args = capture(name)
        mutate(args)
        with self.assertRaises(RuntimeError):
            accept_fault(*args)

    def test_wrong_handler(self):
        self.reject("001-disabled", lambda x: x[2].__setitem__(31, 6))

    def test_missing_forced(self):
        self.reject("001-disabled", lambda x: x[7].__setitem__(2, 0))

    def test_unexpected_forced(self):
        self.reject("001-enabled",
                    lambda x: x[2].__setitem__(43, 0x40000000))

    def test_wrong_underlying_syndrome(self):
        self.reject("002-disabled", lambda x: x[7].__setitem__(1, 0))

    def test_wrong_valid_mmfar(self):
        self.reject("002-enabled",
                    lambda x: x[8].__setitem__(0, 0x200020F8))

    def test_invalid_frame_metadata(self):
        self.reject("001-enabled",
                    lambda x: x[2].__setitem__(36, 0xFFFFFFB8))

    def test_incomplete_raw_diagnostic_read(self):
        raw = "20002000 : 00000001 00000004\n"
        with self.assertRaises(RuntimeError):
            parse_words(raw, 0x20002000, 3)

    def test_invalid_far_is_incidental(self):
        args = capture("001-enabled")
        args[2][44:46] = [0xDEADBEEF, 0x12345678]
        args[8][:] = [0x87654321, 0xABCDEF01]
        accept_fault(*args)


if __name__ == "__main__":
    unittest.main()
