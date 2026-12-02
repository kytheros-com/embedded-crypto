#!/usr/bin/env python3
"""Validate an entire SRAM capture and export benchmark records as CSV."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import struct

HEADER = struct.Struct("<26I40s40s64s")
RECORD = struct.Struct("<19I")
MAGIC = int.from_bytes(b"GCB1", "little")
DONE = int.from_bytes(b"DONE", "little")
LIMIT = 1 << 24
LENGTHS = (0, 16, 64, 128, 256, 512, 1024, 1500, 4096, 16384)
SOURCE = "4d3f7f6575b41dd79a25a0b831521879c5334772"
BOARD = "b7dc167dcdc4b100e77e036ff3228a0a29f194eb"
NAMES = (
    "empty", "aes_expand", "aes_one", "aes_two", "aes_two_repeated",
    "ghash_multiply", "ghash_update", "ghash_finalize", "gcm_init",
    "gcm_aad", "gcm_encrypt_payload", "gcm_decrypt_payload",
    "gcm_generate_tag", "gcm_verify_tag", "gcm_encrypt_expanded",
    "gcm_decrypt_expanded", "gcm_encrypt_with_expansion",
    "gcm_decrypt_with_expansion",
)


def matrix():
    yield from [(0, 0, 0, 0, 1), (1, 0, 0, 0, 1), (2, 16, 0, 0, 1),
                (3, 32, 0, 0, 1), (4, 1024, 0, 0, 32), (5, 16, 0, 0, 1)]
    for length in LENGTHS:
        for update in (0, 7):
            for category in (6, 7):
                yield category, length, 0, update, 1
        for aad in (0, 20):
            for update in (0, 7):
                for category in range(8, 18):
                    yield category, length, aad, update, 1


CASES = tuple(matrix())
CAPTURE_SIZE = HEADER.size + RECORD.size * len(CASES)


def decode(data, build_id, use_nominal=False):
    if len(data) != CAPTURE_SIZE:
        raise ValueError(f"expected {CAPTURE_SIZE} bytes, got {len(data)}")
    header = HEADER.unpack_from(data)
    if header[:4] != (MAGIC, 1, HEADER.size, RECORD.size):
        raise ValueError("unexpected magic, version or dimensions")
    _, _, _, _, complete, count, status, checks = header[:8]
    if complete != DONE:
        raise ValueError("benchmark is incomplete")
    if status or checks != 0xff or count != len(CASES):
        raise ValueError(f"invalid run: status={status:#x} checks={checks:#x} "
                         f"count={count}")
    source, board, build = (s.decode("ascii") for s in header[-3:])
    if (source, board, build) != (SOURCE, BOARD, build_id):
        raise ValueError("capture and build provenance differ")
    if not re.fullmatch(r"[0-9a-f]{64}", build):
        raise ValueError("malformed build identifier")

    clock_names = (
        "nominal_hz", "rcc_cr", "rcc_icscr1", "rcc_cfgr1", "rcc_cfgr2",
        "rcc_csr", "flash_acr", "pwr_vosr", "dbg_idcode", "cpuid",
        "rcc_icscr2", "rcc_icscr3", "rcc_pll1cfgr", "rcc_pll1divr",
        "primask", "overhead_median", "demcr", "dwt_ctrl",
    )
    clock = dict(zip(clock_names, header[8:26]))
    if (clock["primask"] != 1 or not clock["demcr"] & (1 << 24)
            or clock["dwt_ctrl"] & ((1 << 25) | 1) != 1):
        raise ValueError("unexpected interrupt mask or DWT controls")
    if (clock["dbg_idcode"] & 0xffff0fff != 0x30010481
            or clock["cpuid"] != 0x410fd214):
        raise ValueError("unexpected die or Cortex-M33 revision")
    if clock["nominal_hz"] not in (0, 4_000_000):
        raise ValueError("unexpected nominal frequency")
    if use_nominal and not clock["nominal_hz"]:
        raise ValueError("capture has no recognized nominal frequency")

    digest = hashlib.sha256(data).hexdigest()
    rows = []
    for i, (case, words) in enumerate(zip(
        CASES, struct.iter_unpack(RECORD.format, data[HEADER.size:])
    )):
        category, n, aad, update, iterations, samples, lo, mid, hi, flags = (
            words[:10]
        )
        raw = words[10:]
        ranked = sorted(raw)
        if (words[:5] != case or samples != 9 or flags or not 0 < lo <= hi < LIMIT
                or (lo, mid, hi) != (ranked[0], ranked[4], ranked[-1])):
            raise ValueError(f"invalid measurement record {i}")
        overhead = clock["overhead_median"]
        if not i and overhead != mid:
            raise ValueError("header and empty-harness record disagree")
        # Keep raw statistics. Flag inconsistent subtraction explicitly.
        adjusted = mid - overhead if i and lo >= overhead else None
        adjustment = ("empty" if i == 0 else
                      "below_baseline" if adjusted is None else "estimate")
        per_byte = category in (2, 3, 4, 6, 10, 11, 14, 15, 16, 17) and n
        rows.append({
            "category": NAMES[category], "payload_bytes": n, "aad_bytes": aad,
            "update_bytes": update, "iterations": iterations,
            "samples": samples, "raw_min": lo, "raw_median": mid,
            "raw_max": hi, "raw_samples": " ".join(map(str, raw)),
            "adjustment": adjustment, "adjusted_median_estimate": adjusted,
            "raw_median_cycles_per_byte": mid / n if per_byte else None,
            "raw_median_bytes_per_second_inferred":
                n * clock["nominal_hz"] / mid if use_nominal and per_byte
                else None,
            "frequency_basis": "inferred" if use_nominal else "",
            "correctness_bits": f"{checks:#x}", "record_flags": flags,
            "aes_source": source, "board_source": board, "build_id": build,
            "capture_sha256": digest, **clock,
        })
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("build_metadata", type=Path)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--use-nominal-hz", action="store_true")
    args = parser.parse_args()
    try:
        metadata = json.loads(args.build_metadata.read_text())
        rows = decode(args.capture.read_bytes(), metadata["build_id"],
                      args.use_nominal_hz)
        with args.csv.open("x", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=rows[0])
            writer.writeheader()
            writer.writerows(rows)
    except (KeyError, ValueError, OSError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
