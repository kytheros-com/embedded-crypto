"""Host-only negative checks for FLT-05 prospective acceptance."""

import unittest

from runner import accept_run, expected_user, parse_words


NAMES = ("001-permissive", "001-restrictive",
         "002-permissive", "002-restrictive")


def capture(name):
    msp = name.startswith("002")
    strict = name.endswith("restrictive")
    top = 0x20003000 if msp else 0x20002000
    msp_lim = 0x20002E00 if msp and not strict else 0x20002F00
    psp_lim = 0x20001F00 if not msp and strict else 0x20001E00
    base = 0x08000300
    positive, restore, second = ((base + 0x10, base + 0x20,
                                  base + 0x3A) if msp else
                                 (base + 0x1E, base + 0x2E,
                                  base + 0x48))
    symbols = {"positive_sub": positive, "positive_restore": restore,
               "second_sub": second,
               "unexpected_continuation": second + 2}
    record = [0] * 70
    record[0:12] = [1 if strict else 0, 4 if strict else 3,
                    NAMES.index(name) + 1, 0, 0, 0x20003000,
                    0, 0, 0x201, 0x201, msp_lim, psp_lim]
    record[12:26] = [0x800, 0, 5, 0x44, 0, 0x08000006,
                     0x08001FE1, 0x20001003, 0x20001FE1,
                     0x20002001, 0x20002FE1, 0, 0, 0x50000]
    record[30:39] = [positive, restore, second, second + 2,
                     0xB0C0 if strict else 0,
                     0xB040 if strict else 0,
                     0xB0C2 if strict else 0,
                     0xA5C35A3C,
                     0xA5C35A3C if strict else 0]
    syndrome = 0x00100000 if strict else 0
    shcsr = 0x50008 if strict else 0x50000
    if strict:
        record[50:54] = [6, shcsr, syndrome, 0]
    if strict:
        record[65:69] = [0x13579BDF] * 4
    frame = None
    if strict:
        frame_base = top - 32
        entry_msp = frame_base if msp else 0x20003000
        record[39:50] = [6, 0 if msp else 1,
                         entry_msp, entry_msp,
                         0x20002000 if msp else frame_base,
                         msp_lim, psp_lim,
                         0xFFFFFFB8 if msp else 0xFFFFFFBC,
                         0, 0, 0]
        frame = [0 if msp else 3, 0, top, 0, 0, 0,
                 second, 0x01000000]
        record[56] = 1
        record[57:65] = frame
    return [name, symbols, record, expected_user(name), frame,
            0xA5C35A3C, [0x13579BDF] * 4, 0x201,
            6 if strict else 0, [shcsr, syndrome, 0],
            [0x12345678, 0x87654321], 0x410FD214]


class AcceptanceTests(unittest.TestCase):
    def test_four_valid_modes(self):
        for name in NAMES:
            with self.subTest(name=name):
                accept_run(*capture(name))

    def reject(self, name, mutate):
        args = capture(name)
        mutate(args)
        with self.assertRaises(RuntimeError):
            accept_run(*args)

    def test_wrong_configured_limit(self):
        self.reject("002-restrictive",
                    lambda a: a[2].__setitem__(10, 0x20002E00))

    def test_wrong_positive_sp(self):
        self.reject("001-restrictive",
                    lambda a: a[3].__setitem__(2, 0x20001EF8))

    def test_wrong_probe_control(self):
        self.reject("001-permissive",
                    lambda a: a[3].__setitem__(14, 0))

    def test_wrong_probe_ipsr(self):
        self.reject("002-permissive",
                    lambda a: a[3].__setitem__(15, 6))

    def test_failed_restoration(self):
        self.reject("002-permissive",
                    lambda a: a[3].__setitem__(3, 0x20002FF8))

    def test_missing_stkof(self):
        self.reject("001-restrictive",
                    lambda a: a[9].__setitem__(1, 0))

    def test_unexpected_stkof(self):
        self.reject("001-permissive",
                    lambda a: a[9].__setitem__(1, 0x00100000))

    def test_wrong_handler(self):
        self.reject("002-restrictive",
                    lambda a: a[2].__setitem__(39, 3))

    def test_wrong_frame_location(self):
        self.reject("002-restrictive",
                    lambda a: a[2].__setitem__(41, 0x20002FC0))

    def test_wrong_exc_return(self):
        self.reject("001-restrictive",
                    lambda a: a[2].__setitem__(46, 0xFFFFFFB8))

    def test_unexpected_continuation(self):
        self.reject("001-restrictive",
                    lambda a: a[3].__setitem__(11, 1))

    def test_incomplete_raw_read(self):
        with self.assertRaises(RuntimeError):
            parse_words("20002004 : 00000001\n", 0x20002004, 2)

    def test_invalid_far_is_incidental(self):
        args = capture("002-restrictive")
        args[2][54:56] = [0xDEADBEEF, 0x12345678]
        args[10][:] = [0x87654321, 0xABCDEF01]
        accept_run(*args)


if __name__ == "__main__":
    unittest.main()
