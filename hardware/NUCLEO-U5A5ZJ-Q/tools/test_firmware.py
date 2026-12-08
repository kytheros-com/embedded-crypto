"""Construct small ELF32 images to test Flash image validation."""

import struct
import unittest

from firmware import (ELF_HEADER, FLASH, FLASH_BYTES, PROGRAM, SECTION, SRAM,
                      SRAM_END, flash_image)


def fixture():
    elf = bytearray(0x300)
    names = b"\0.vector_table\0.text\0.bss\0.names\0"
    elf[0x150:0x150 + len(names)] = names
    reset = FLASH + 0x21
    ELF_HEADER.pack_into(
        elf, 0, b"\x7fELF\x01\x01\x01".ljust(16, b"\0"), 2, 40, 1,
        reset, 52, 0x180, 0, 52, 32, 3, 40, 5, 4)
    programs = [
        (1, 0x100, FLASH, FLASH, 8, 8, 4, 4),
        (1, 0x120, FLASH + 0x20, FLASH + 0x20, 6, 6, 5, 4),
        (1, 0x130, SRAM, SRAM, 0, 8, 6, 4),
    ]
    sections = [
        (0,) * 10, (1, 1, 2, FLASH, 0x100, 8, 0, 0, 4, 0),
        (15, 1, 6, FLASH + 0x20, 0x120, 6, 0, 0, 4, 0),
        (21, 8, 3, SRAM, 0x130, 8, 0, 0, 4, 0),
        (26, 3, 0, 0, 0x150, len(names), 0, 0, 1, 0),
    ]
    for i, program in enumerate(programs):
        PROGRAM.pack_into(elf, 52 + i * 32, *program)
    for i, section in enumerate(sections):
        SECTION.pack_into(elf, 0x180 + i * 40, *section)
    struct.pack_into("<II", elf, 0x100, SRAM_END, reset)
    elf[0x120:0x126] = b"\x01\x02\x03\x04\x05\x06"
    return elf


class FlashTests(unittest.TestCase):
    def test_gaps_padding_and_checksums(self):
        data = fixture()
        image, report = flash_image(data)
        self.assertEqual(image, data[0x100:0x108] + b"\xff" * 24
                         + data[0x120:0x126] + b"\xff" * 10)
        self.assertEqual(report["binary_bytes"], 48)
        self.assertEqual(report["last_page"], 0)
        self.assertEqual(report["erase_end_exclusive"], "0x08002000")
        self.assertNotEqual(report["binary_sha256"], report["elf_sha256"])

    def test_rejects_oversized_or_missing_flash(self):
        for offset, words in (
            (52 + 32 + 8, (FLASH + FLASH_BYTES - 2,) * 2),
            (52 + 32 + 16, (FLASH_BYTES + 1,) * 2),
            (52, (0,)),
            (0x180 + 40 + 20, (0,)),
            (52 + 32, (0,)),
        ):
            with self.subTest(offset=offset):
                data = fixture()
                struct.pack_into("<" + "I" * len(words), data, offset, *words)
                with self.assertRaises(ValueError):
                    flash_image(data)

    def test_rejects_init_data_and_unexpected_sram_loads(self):
        for offset, words in (
            (52 + 64 + 8, (SRAM_END,) * 2), (52 + 64 + 12, (FLASH + 0x40,)),
            (52 + 64 + 16, (4,)),
        ):
            data = fixture()
            struct.pack_into("<" + "I" * len(words), data, offset, *words)
            with self.assertRaises(ValueError):
                flash_image(data)

    def test_vector_range_entry_and_thumb_checks(self):
        for offset, value in (
            (0x100, SRAM_END - 4), (0x104, FLASH + 0x20),
            (0x104, FLASH + 1), (24, FLASH + 3),
        ):
            with self.subTest(offset=offset):
                data = fixture()
                struct.pack_into("<I", data, offset, value)
                with self.assertRaisesRegex(ValueError, "MSP|reset vector"):
                    flash_image(data)
        with self.assertRaisesRegex(ValueError, "MSP"):
            flash_image(fixture(), hardware=True)

    def test_rejects_truncated_section_table(self):
        with self.assertRaisesRegex(ValueError, "truncated"):
            flash_image(fixture()[:0x1a0])
