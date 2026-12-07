#!/usr/bin/env python3
"""Validate an untouched fast-AES SRAM capture and emit raw cycle samples."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import runpy
from statistics import median
import struct
import uuid
import zlib

HERE = Path(__file__).resolve().parent
SOFTWARE = runpy.run_path(str(HERE.parent / "aes-gcm-benchmark/decode.py"))
CLOCKS = SOFTWARE["CLOCK_NAMES"] + SOFTWARE["EXTRA_CLOCK_NAMES"]
LEGACY_HEADER = 73
HEADER = 76
RECORD = 13
SIZES = (0, 16, 64, 128, 256, 512, 1024, 1500, 4096, 16384)
CASES = [(0, 0, 0, 0), (1, 0, 0, 0), (2, 16, 0, 0)] + [
    (category, size, aad, dec)
    for size in SIZES for aad in (0, 20) for dec in (0, 1)
    for category in range(3, 8)
]
MARGINAL_CASES = runpy.run_path(str(
    HERE.parent / "aes-gcm-marginal/matrix.py"
))["HARDWARE_CASES"]
FORMATS = {
    version: (header, struct.Struct(f"<{header + RECORD * len(CASES)}I"))
    for version, header in ((1, LEGACY_HEADER), (2, HEADER))
}
FORMATS[3] = (HEADER, struct.Struct(f"<{HEADER + RECORD * len(MARGINAL_CASES)}I"))
CACHE_HEADER = HEADER + SOFTWARE["CACHE"]["EXTENSION"].size // 4
FORMATS[4] = (
    CACHE_HEADER, struct.Struct(f"<{CACHE_HEADER + RECORD * len(MARGINAL_CASES)}I")
)
NAMES = ("empty", "setup_key", "ecb", "gcm_init_aad", "gcm_payload",
         "gcm_final", "gcm_loaded_key", "gcm_full")


def word(tag):
    return int.from_bytes(tag, "little")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def build_identity(metadata, elf):
    keys = {"compiler", "command", "inputs", "build_id", "elf_sha256"}
    if set(metadata) != keys or metadata["elf_sha256"] != digest(elf):
        raise ValueError("ELF digest or build metadata mismatch")
    inputs = metadata["inputs"]
    if (not isinstance(inputs, dict) or not inputs
            or not all(isinstance(value, str)
                       and re.fullmatch("[0-9a-f]{64}", value)
                       for value in inputs.values())):
        raise ValueError("invalid input digests")
    manifest = {key: metadata[key] for key in keys - {"elf_sha256", "build_id"}}
    identity = digest(json.dumps(manifest, sort_keys=True).encode())
    if metadata["build_id"] != identity or identity.encode() not in elf:
        raise ValueError("build manifest digest mismatch")
    return identity


OPTIMIZED_FEATURES = "marginal,icache,optimized-payload"
OPTIMIZED_TARGET_DIR = "target/marginal-icache-optimized-payload"


def payload_profile(manifest, version):
    """Resolve implementation from the verified manifest and capture ABI."""
    command = manifest["command"]
    if not isinstance(command, list):
        raise ValueError("invalid build command in manifest")
    if not any(isinstance(arg, str) and "optimized-payload" in arg
               for arg in command):
        return "baseline"
    expected = ["cargo", "+1.98.1", "build", "--release", "--locked",
                "--target", "thumbv8m.main-none-eabi", "--target-dir",
                OPTIMIZED_TARGET_DIR, "--features", OPTIMIZED_FEATURES]
    if version != 4 or command != expected:
        raise ValueError("optimized payload build command or ABI mismatch")
    return "optimized_full_blocks"


def execution(values, version):
    scheme, state, reset = values[8:11]
    if version == 1:
        if (scheme, state) != (1, 0):
            raise ValueError("invalid legacy execution evidence")
        return "", "host_only"
    lo, hi, checksum = values[73:76]
    sequence = lo | (hi << 32)
    warm = bool(reset & 0x14000000) and not reset & 0xea000000
    if (scheme != 1 or not values[17] & (1 << 15)
            or checksum != zlib.crc32(struct.pack("<5I",
                                                  scheme, state, reset, lo, hi))):
        raise ValueError("invalid retained execution evidence")
    if state == 1 and sequence == 1:
        return sequence, "new"
    if state == 2 and sequence >= 3 and warm:
        return sequence, "continued"
    if state == 3 and sequence >= 2 and warm:
        return sequence, "recovered"
    raise ValueError("inconsistent retained sequence, state, or reset cause")


def decode(data, build_id, capture_id, include_configuration=False):
    if len(data) < 16:
        raise ValueError("truncated evidence header")
    _, version = struct.unpack_from("<2I", data)
    if version not in FORMATS:
        raise ValueError("unsupported evidence version")
    header, layout = FORMATS[version]
    cases = MARGINAL_CASES if version in (3, 4) else CASES
    if len(data) != layout.size:
        raise ValueError(f"capture size must be {layout.size} bytes")
    values = layout.unpack(data)
    if values[:4] != (word(b"FAG1"), version, header * 4, RECORD * 4):
        raise ValueError("invalid evidence ABI")
    if values[4] != word(b"DONE"):
        raise ValueError("incomplete capture")
    if values[6] or any(values[13:16]):
        raise ValueError(f"benchmark status {values[6]:#x}, "
                         f"diagnostics {values[13:16]}")
    if values[5] != len(cases) or values[7] != 0x3f:
        raise ValueError("incomplete matrix or failed correctness checks")
    if values[18] or not values[10] & 0xfe000000:
        raise ValueError("invalid reset or sample evidence")
    sequence, state = execution(values, version)
    if values[16] != 1 or values[17] & (1 << 31):
        raise ValueError("unexpected PRIMASK or TrustZone setting")
    if not values[11] & (1 << 24) or values[12] & ((1 << 25) | 1) != 1:
        raise ValueError("invalid DWT configuration")
    if data[57 * 4:73 * 4] != build_id.encode("ascii"):
        raise ValueError("capture build ID mismatch")

    before = dict(zip(CLOCKS, values[19:38]))
    after = dict(zip(CLOCKS, values[38:57]))
    for clock in (before, after):
        if (SOFTWARE["inferred_152"](clock) != 152_000_000
                or clock["nominal_hz"] != 152_000_000
                or clock["dbg_idcode"] & 0xffff0fff != 0x30010481
                or clock["cpuid"] != 0x410fd214
                or (version != 4 and clock["icache_cr"] & 1)
                or clock["flash_acr"] & 0x100):
            raise ValueError("invalid 152 MHz clock evidence")
    if before["dbg_idcode"] != after["dbg_idcode"]:
        raise ValueError("changed device identity")

    configuration = {}
    if include_configuration or version == 4:
        configuration = {
            **before, **{f"after_{name}": v for name, v in after.items()},
            "flash_optr": values[17],
        }
    if version == 4:
        configuration.update(SOFTWARE["CACHE"]["cache_fields"](
            data[HEADER * 4:header * 4], before, after))
    capture_sha = digest(data)
    rows = []
    for i, (category, size, aad, dec) in enumerate(cases):
        offset = header + i * RECORD
        record = values[offset:offset + RECORD]
        if record[:4] != (category, size, aad, dec):
            raise ValueError(f"invalid descriptor for record {i}")
        samples = record[4:]
        if not all(0 < sample < 1 << 24 for sample in samples):
            raise ValueError(f"invalid samples in record {i}")
        mid = median(samples)
        rows.append({
            "capture_id": str(capture_id), "capture_sha256": capture_sha,
            "build_id": build_id, "reset_csr": f"{values[10]:08x}",
            "abi_version": version, "execution_sequence": sequence,
            "counter_state": state, **configuration,
            "operation": NAMES[category], "decrypt": dec,
            "payload_bytes": size, "aad_bytes": aad,
            "minimum": min(samples), "median": mid, "maximum": max(samples),
            "cycles_per_payload_byte": mid / size
            if size and category in (4, 6, 7) else "",
            **{f"cycles_{j}": value for j, value in enumerate(samples, 1)},
        })
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("elf", type=Path)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--capture-id", type=uuid.UUID, required=True)
    args = parser.parse_args()
    try:
        metadata = json.loads(args.manifest.read_text())
        identity = build_identity(metadata, args.elf.read_bytes())
        rows = decode(args.capture.read_bytes(), identity, args.capture_id)
        profile = payload_profile(metadata, rows[0]["abi_version"])
        for row in rows:
            row["payload_implementation"] = profile
        with args.csv.open("x", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=list(rows[0]))
            writer.writeheader()
            writer.writerows(rows)
    except (OSError, ValueError, TypeError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
