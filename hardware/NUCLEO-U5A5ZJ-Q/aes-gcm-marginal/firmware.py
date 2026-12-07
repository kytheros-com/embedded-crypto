#!/usr/bin/env python3
"""Validate a board ELF and emit its padded, Flash-only programming image."""

import argparse
import hashlib
import json
from pathlib import Path
import struct

FLASH = 0x08000000
FLASH_BYTES = 4 * 1024 * 1024
PAGE_BYTES = 8192
SRAM = 0x20000000
SRAM_END = 0x200C0000
RETAIN = SRAM_END - 64
ELF_HEADER = struct.Struct("<16sHHIIIIIHHHHHH")
PROGRAM = struct.Struct("<8I")
SECTION = struct.Struct("<10I")


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def span(data, offset, length):
    require(offset <= len(data) and length <= len(data) - offset,
            "truncated ELF file range")
    return data[offset:offset + length]


def inside(start, size, low, high):
    return low <= start < high and size <= high - start


def flash_image(data, hardware=False):
    """Return the validated image and its programming metadata."""
    fields = ELF_HEADER.unpack(span(data, 0, ELF_HEADER.size))
    ident, kind, machine, version, entry, phoff, shoff = fields[:7]
    ehsize, phsize, phnum, shsize, shnum, names_index = fields[8:]
    require(ident[:7] == b"\x7fELF\x01\x01\x01"
            and (kind, machine, version) == (2, 40, 1)
            and (ehsize, phsize, shsize) ==
            (ELF_HEADER.size, PROGRAM.size, SECTION.size)
            and phnum and 0 < names_index < shnum,
            "expected a linked little-endian ARM ELF32 with section headers")
    programs = PROGRAM.iter_unpack(span(data, phoff, phnum * phsize))
    sections = list(SECTION.iter_unpack(span(data, shoff, shnum * shsize)))
    name_table = sections[names_index]
    require(name_table[1] == 3, "invalid section name table")
    names = span(data, name_table[4], name_table[5])
    flash_end = FLASH + FLASH_BYTES
    stack = RETAIN if hardware else SRAM_END
    flash = []
    ram = []
    for kind, offset, vaddr, paddr, filesz, memsz, flags, _ in programs:
        if kind != 1:
            continue
        require(vaddr == paddr and filesz <= memsz,
                "unsupported load addresses or initialized-data layout")
        if not memsz:
            continue
        if inside(paddr, memsz, FLASH, flash_end):
            require(filesz == memsz and not flags & 2,
                    "Flash load must be fully file-backed and read-only")
            flash.append((paddr, offset, span(data, offset, filesz), flags))
        else:
            normal = inside(paddr, memsz, SRAM, stack)
            retained = hardware and (paddr, memsz) == (RETAIN, 64)
            require(not filesz and (normal or retained) and not flags & 1,
                    "unexpected load region or initialized SRAM")
            ram.append((paddr, paddr + memsz))
    flash.sort()
    ram.sort()
    require(flash and flash[0][0] == FLASH, "missing Flash at image base")
    require(all(a[0] + len(a[2]) <= b[0] for a, b in zip(flash, flash[1:]))
            and all(a[1] <= b[0] for a, b in zip(ram, ram[1:])),
            "overlapping load segments")

    vector = None
    executable = []
    contents = []
    mapped = set()
    for name_index, kind, flags, address, offset, size, *_ in sections:
        if not size or not flags & 2:  # SHF_ALLOC
            continue
        name_end = names.find(b"\0", name_index)
        require(name_end != -1, "invalid allocated section name")
        name = names[name_index:name_end]
        if kind == 8:  # SHT_NOBITS
            require(any(inside(address, size, low, high) for low, high in ram),
                    "unmapped zero-fill section")
            continue
        payload = span(data, offset, size)
        matches = [i for i, (start, pos, chunk, segment_flags) in enumerate(flash)
                   if inside(address, size, start, start + len(chunk))
                   and address - start == offset - pos
                   and (not flags & 4 or segment_flags & 1)]
        require(len(matches) == 1 and not flags & 1,
                "allocated section missing from compatible Flash load")
        mapped.add(matches[0])
        contents.append((address, payload))
        if flags & 4:  # SHF_EXECINSTR
            executable.append((address, address + size))
        if name == b".vector_table":
            require(vector is None and address == FLASH and size >= 8,
                    "invalid vector table location or size")
            vector = payload
    require(len(mapped) == len(flash) and vector is not None,
            "Flash load lacks allocated contents or vector table")

    msp, reset = struct.unpack_from("<II", vector)
    require(msp == stack and msp % 8 == 0, "invalid initial MSP")
    require(reset == entry and reset & 1
            and any(inside(reset & ~1, 2, low, high) for low, high in executable),
            "invalid Thumb reset vector")

    require(not hardware or (RETAIN, SRAM_END) in ram,
            "missing retained execution journal load range")

    end = flash[-1][0] + len(flash[-1][2])
    extent = end - FLASH
    padded = (extent + 15) & ~15
    require(0 < extent <= padded <= FLASH_BYTES, "invalid Flash extent")
    image = bytearray(b"\xff" * padded)
    for address, _, payload, _ in flash:
        index = address - FLASH
        image[index:index + len(payload)] = payload
    for address, payload in contents:
        require(image[address - FLASH:address - FLASH + len(payload)] == payload,
                "generated image differs from ELF")
    erase_end = FLASH + ((padded + PAGE_BYTES - 1) // PAGE_BYTES) * PAGE_BYTES
    return bytes(image), {
        "flash_base": f"{FLASH:#010x}", "file_backed_extent_bytes": extent,
        "binary_bytes": padded, "initial_msp": f"{msp:#010x}",
        "reset_vector": f"{reset:#010x}", "first_page": 0,
        "last_page": (padded - 1) // PAGE_BYTES,
        "erase_end_exclusive": f"{erase_end:#010x}",
        "elf_sha256": hashlib.sha256(data).hexdigest(),
        "binary_sha256": hashlib.sha256(image).hexdigest(),
    }


def emit_firmware(elf, directory, hardware=False):
    image, metadata = flash_image(elf.read_bytes(), hardware)
    binary = directory / "firmware.bin"
    binary.write_bytes(image)
    require(binary.read_bytes() == image, "binary write verification failed")
    (directory / "firmware-image.json").write_text(
        json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    return metadata


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("implementation", choices=("software", "hardware"))
    parser.add_argument("elf", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--check", action="store_true",
                        help="validate existing firmware.bin and report")
    args = parser.parse_args()
    hardware = args.implementation == "hardware"
    try:
        if args.check:
            image, metadata = flash_image(args.elf.read_bytes(), hardware)
            require((args.directory / "firmware.bin").read_bytes() == image,
                    "existing binary differs from validated ELF image")
            report = args.directory / "firmware-image.json"
            require(json.loads(report.read_text()) == metadata,
                    "existing programming report differs from validated ELF")
        else:
            metadata = emit_firmware(args.elf, args.directory, hardware)
        print(json.dumps(metadata, indent=2, sort_keys=True))
    except (OSError, ValueError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
