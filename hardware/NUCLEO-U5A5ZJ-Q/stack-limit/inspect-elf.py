#!/usr/bin/env python3
"""Inspect FLT-05 stack-limit geometry, probes, and Flash images."""

import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import shutil
import re

def find_binutils_tool(name):
    """Locate a GNU binutils tool, preferring the ARM cross-toolchain."""
    candidates = (f"arm-none-eabi-{name}", name)

    for candidate in candidates:
        executable = shutil.which(candidate)
        if executable is not None:
            return executable

    raise SystemExit(
        f"Cannot find {name}. Tried: {', '.join(candidates)}"
    )

def require(condition, message):
    if not condition:
        raise SystemExit(message)


def inspect(path, mode):
    elf = path.read_bytes()
    require(elf[:7] == b"\x7fELF\x01\x01\x01", "Expected LE ELF32")
    header = struct.unpack_from("<16sHHIIIIIHHHHHH", elf)
    require(header[1:3] == (2, 40), "Expected an executable Arm ELF")
    entry, phoff, phentsize, phnum = header[4], header[5], header[9], header[10]
    require(phentsize == 32, "Unexpected program-header format")
    flash_start, flash_end = 0x08000000, 0x08002000
    image = bytearray()
    previous_end = flash_start
    headers = [
        struct.unpack_from("<8I", elf, phoff + index * phentsize)
        for index in range(phnum)
    ]
    for kind, _, virtual, physical, size, memory_size, _, _ in headers:
        if kind != 1:
            continue
        require(virtual == physical and size <= memory_size,
                "Unexpected load mapping or memory size")
        if memory_size:
            require(
                (flash_start <= physical < physical + memory_size
                 <= flash_end)
                or (0x20001000 <= physical < physical + memory_size
                    <= 0x20002000)
                or (0x20002000 <= physical < physical + memory_size
                    <= 0x20002800),
                "Unexpected loadable segment",
            )
    loads = sorted(
        (physical, offset, size)
        for kind, offset, _, physical, size, *_ in headers
        if kind == 1 and size
    )
    require(bool(loads), "No file-backed load segments")
    for start, offset, size in loads:
        require(
            previous_end <= start and start + size <= flash_end,
            "Overlapping or non-Flash file-backed load segment",
        )
        require(offset + size <= len(elf), "Truncated load segment")
        image.extend(b"\xff" * (start - previous_end))
        image.extend(elf[offset:offset + size])
        previous_end = start + size
    require(loads[0][0] == flash_start, "Missing payload at Flash origin")

    sections = subprocess.check_output(
        [find_binutils_tool("readelf"), "-SW", str(path)], text=True
    )
    allocated = []
    for line in sections.splitlines():
        match = re.match(
            r"\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+"
            r"([0-9a-fA-F]+)\s+[0-9a-fA-F]+\s+"
            r"([0-9a-fA-F]+)\s+\S+\s+(\S+)", line
        )
        if match and "A" in match[5] and int(match[4], 16):
            allocated.append((match[1], match[2], int(match[3], 16),
                              int(match[4], 16)))
    require(
        {item[0] for item in allocated}
        == {".vector_table", ".text", ".bss", ".mpu_user"},
        f"Unexpected allocated sections: {allocated}",
    )
    for name, kind, start, size in allocated:
        if name in (".vector_table", ".text", ".rodata"):
            require(kind == "PROGBITS" and
                    flash_start <= start < start + size <= flash_end,
                    f"{name}: unexpected Flash placement")
        else:
            region_start, region_end = (
                (0x20001000, 0x20002000) if name == ".mpu_user"
                else (0x20002000, 0x20002800)
            )
            require(kind == "NOBITS" and
                    region_start <= start < start + size <= region_end,
                    f"{name}: unexpected SRAM placement")

    symbols = {}
    for line in subprocess.check_output(
        [find_binutils_tool("readelf"), "-sW", str(path)], text=True
    ).splitlines():
        fields = line.split()
        if len(fields) == 8 and fields[0].rstrip(":").isdigit():
            symbols[fields[7]] = int(fields[1], 16), int(fields[2])

    def address(name):
        return symbols[name][0]

    expected_regions = (
        ("flash", flash_start, flash_end, 3, 0, 0x08000006, 0x08001FE1),
        ("user", 0x20001000, 0x20002000, 1, 1, 0x20001003, 0x20001FE1),
        ("supervisor", 0x20002000, 0x20003000, 0, 1, 0x20002001, 0x20002FE1),
    )
    previous_end = 0
    for name, start, end, ap, xn, rbar, rlar in expected_regions:
        require(
            (address(f"_mpu_{name}_start"), address(f"_mpu_{name}_end"))
            == (start, end),
            f"{name}: unexpected linker window",
        )
        require(previous_end <= start < end, f"{name}: overlapping window")
        require((start | end) & 31 == 0, f"{name}: alignment failure")
        require(
            (rbar & ~31, (rlar | 31) + 1) == (start, end)
            and (rbar >> 1) & 3 == ap
            and rbar & 1 == xn
            and (rbar >> 3) & 3 == 0
            and rlar & 31 == 1,
            f"{name}: incorrect RBAR/RLAR decode",
        )
        print(f"{name}: [{start:#010x}, {end:#010x}) "
              f"RBAR={rbar:#010x} RLAR={rlar:#010x}")
        previous_end = end

    require(address("_psp_bottom") == 0x20001040,
            "Unexpected PSP bottom")
    require(address("_psp_top") == 0x20002000,
            "Unexpected PSP top")
    require(address("_stack_end") == 0x20002800 and
            address("_stack_start") == 0x20003000,
            "Unexpected MSP reserve")
    require(symbols["mpu_work"] == (0x20001000, 64),
            "Wrong 16-word user record")
    require(symbols["stack_results"] == (0x20002004, 280),
            "Wrong 70-word supervisor record")
    require(symbols["protected_sentinel"] == (0x20002000, 4),
            "Wrong protected sentinel")
    require(address("__euninit") < address("_stack_end"),
            "Diagnostics overlap MSP reserve")
    require(address("__vector_table") == flash_start,
            "Wrong vector base")
    msp, reset = struct.unpack_from("<II", image)
    hardfault, memmanage, busfault, usagefault = struct.unpack_from(
        "<4I", image, 0x0c)
    require(msp == 0x20003000, "Wrong reset MSP")
    require(entry == reset == address("Reset") and entry & 1,
            "Wrong reset vector")
    for name, vector in (("HardFault", hardfault),
                         ("MemoryManagement", memmanage),
                         ("BusFault", busfault),
                         ("UsageFault", usagefault)):
        require(vector == address(name) and vector & 1,
                f"Wrong {name} vector")
    positive = address("positive_sub")
    restore = address("positive_restore")
    second = address("second_sub")
    continuation = address("unexpected_continuation")
    probe_thumb, length = symbols["stack_probe"]
    probe = probe_thumb & ~1
    require(probe < positive < restore < second < continuation
            < probe + length, "Probe sites outside assembly function")
    require(continuation == second + 2,
            "Wrong continuation displacement")
    for site, opcode in ((positive, bytes.fromhex("c0 b0")),
                         (restore, bytes.fromhex("40 b0")),
                         (second, bytes.fromhex("c2 b0"))):
        require(image[site-flash_start:site-flash_start+2] == opcode,
                f"Wrong checked SP opcode at {site:#010x}")
    msp_mode = mode.startswith("msp-")
    require(0x20001e00 <= 0x20001ef8 < 0x20001f00
            < 0x20001fe0 < 0x20002000,
            "PSP geometry invalid")
    require(0x20002e00 <= 0x20002ef8 < 0x20002f00
            < 0x20002fe0 < 0x20003000,
            "MSP geometry invalid")
    disasm = subprocess.check_output(
        [find_binutils_tool("objdump"), "-d", str(path)], text=True
    )
    lines = disasm.splitlines()
    def region_text(start, end):
        return "\n".join(line for line in lines if
            (match := re.match(r"^\s*([0-9a-fA-F]+):", line))
            and start <= int(match[1], 16) < end)
    probe_text = region_text(probe, probe + length)
    require("push" not in probe_text and "stmdb" not in probe_text,
            "Probe pushes an unverified stack")
    for fragment in ("sub\tsp, #256", "add\tsp, #256",
                     "sub\tsp, #264", "add\tsp, #264",
                     "mrs\tr0, CONTROL", "mrs\tr1, IPSR",
                     "mov\tr2, sp", "dsb\tsy", "isb\tsy"):
        require(fragment in probe_text, f"Missing probe: {fragment}")
    main_addr, main_len = symbols["main"]
    main_text = region_text(main_addr & ~1,
                            (main_addr & ~1) + main_len)
    require("msr\tPSP, r0" in main_text,
            "Inactive or selected PSP not initialized")
    require(("msr\tCONTROL, r0" in main_text) != msp_mode,
            "Wrong Thread stack/privilege selection")
    for name in ("HardFault", "MemoryManagement", "UsageFault"):
        wrapper, wrapper_len = symbols[name]
        wrapper_text = region_text(wrapper & ~1,
                                   (wrapper & ~1) + wrapper_len)
        for fragment in (("mrs\tr0, MSP" if msp_mode else
                          "mrs\tr0, PSP"),
                         "mov\tr1, lr", "mov\tr2, sp",
                         "mrs\tr3, MSP", "cmp\tr0, ip",
                         "cmp\tr2, ip", "cmp\tr3, ip",
                         "cmp\tr1, ip"):
            require(fragment in wrapper_text,
                    f"Missing {name} entry check: {fragment}")
        require("push" not in wrapper_text and
                "sub\tsp" not in wrapper_text,
                "Entry wrapper adjusts stack before metadata capture")
    require("0x20002fe0" in disasm if msp_mode else
            "0x20001fe0" in disasm,
            "Missing exact frame address")
    print(f"mode={mode} reset={reset:#010x} "
          f"HardFault={hardfault:#010x} "
          f"MemManage={memmanage:#010x} "
          f"UsageFault={usagefault:#010x} "
          f"positive={positive:#010x} restore={restore:#010x} "
          f"second={second:#010x} continuation={continuation:#010x} "
          f"sentinel={address('protected_sentinel'):#010x}")
    print("SUB/ADD encodings: B0C0 B040 B0C2")
    return elf, image, image[probe-flash_start:probe-flash_start+length]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", type=Path)
    parser.add_argument("--mode", required=True,
                        choices=("psp-permissive", "psp-restrictive",
                                 "msp-permissive", "msp-restrictive"))
    parser.add_argument("--peer", type=Path)
    parser.add_argument("--payload", type=Path)
    parser.add_argument("--program-image", type=Path)
    args = parser.parse_args()
    elf, image, probe = inspect(args.elf, args.mode)
    if args.peer:
        other = args.mode.replace("restrictive", "permissive")
        _, _, peer_probe = inspect(args.peer, other)
        require(probe == peer_probe,
                "Probe machine code differs between configurations")
        print("Identical probe machine code: PASS")
    padded = image + b"\xff" * (-len(image) % 16)
    for label, data in (("ELF", elf), ("Flash payload", image),
                        ("16-byte-aligned programming image", padded)):
        print(f"{label}: {len(data)} bytes, SHA-256 "
              f"{hashlib.sha256(data).hexdigest()}")
    if args.payload:
        args.payload.write_bytes(image)
    if args.program_image:
        args.program_image.write_bytes(padded)


if __name__ == "__main__":
    main()
