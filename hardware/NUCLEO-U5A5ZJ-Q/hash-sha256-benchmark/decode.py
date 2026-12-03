#!/usr/bin/env python3
"""Validate HASH SRAM evidence and optionally compare software SHA-256."""

import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import runpy
from statistics import median
import struct
import uuid

HERE = Path(__file__).resolve().parent
SHA = runpy.run_path(str(HERE.parent / "sha2-benchmark/decode.py"))
BASE = SHA["SHARED"]
SIZES = SHA["SIZES"]
NOMINAL_HZ = SHA["NOMINAL_HZ"]
FINAL = (0, 1, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 1500)
HEADER = 80
STRIDE = 13
REFERENCE_16_KIB = 7_172_958
NAMES = ("initialize", "complete", "clock_enabled", "feed_blocks",
         "finalize", "incremental")


def cases():
    yield 256, 0, 0, 0
    for size in SIZES:
        yield 256, 1, size, 0
        yield 256, 2, size, 0
        for chunk in (7, 64, 128):
            yield 256, 5, size, chunk
        if size and size % 64 == 0:
            yield 256, 3, size, 0
        if size in FINAL:
            yield 256, 4, size, 0


CASES = tuple(cases())
WORDS = struct.Struct(f"<{HEADER + len(CASES) * STRIDE}I")


def valid_samples(samples):
    return len(samples) == 9 and all(0 < n < 1 << 24 for n in samples)


def software_baseline(data):
    """Check retained software CSV schema, sample medians and identity."""
    reader = csv.DictReader(io.StringIO(data.decode("utf-8")))
    wanted = {(size, chunk) for size in SIZES for chunk in (0, 7, 64, 128)}
    result = {}
    identity = None
    for row in reader:
        if row.get("algorithm") != "SHA-256":
            continue
        operation = row.get("operation")
        if operation not in ("one_shot", "incremental"):
            continue
        try:
            size, chunk = (int(row[key]) for key in ("message_bytes", "update_bytes"))
            samples = tuple(int(row[f"cycles_{i}"]) for i in range(1, 10))
            recorded = int(row["median"])
            capture = uuid.UUID(row["capture_id"])
            build = row["build_id"]
            raw_sha = row["capture_sha256"]
        except (KeyError, ValueError, TypeError) as exc:
            raise ValueError("malformed software CSV row") from exc
        key = (size, chunk)
        this_identity = (capture, build, raw_sha)
        identity = this_identity if identity is None else identity
        if (this_identity != identity
                or not all(re.fullmatch("[0-9a-f]{64}", t) for t in (build, raw_sha))
                or key not in wanted or key in result
                or (operation == "one_shot") != (chunk == 0)
                or not valid_samples(samples) or median(samples) != recorded):
            raise ValueError(f"inconsistent software measurement {key}")
        result[key] = recorded
    if set(result) != wanted:
        raise ValueError("incomplete software SHA-256 comparison matrix")
    return result, hashlib.sha256(data).hexdigest()


def decode(data, build_id, capture_id, software=None):
    if len(data) != WORDS.size:
        raise ValueError(f"capture size must be {WORDS.size} bytes")
    words = WORDS.unpack(data)
    word = BASE["word"]
    if words[:4] != (word(b"HSB1"), 1, HEADER * 4, STRIDE * 4):
        raise ValueError("unknown HASH evidence ABI")
    if words[4] != word(b"DONE"):
        raise ValueError("incomplete capture")
    if words[6] or any(words[13:16]) or words[18]:
        raise ValueError(f"benchmark status {words[6]:#x}, "
                         f"diagnostics {words[13:16]}, detail {words[18]}")
    if words[5] != len(CASES) or words[7] != 0x7fffff:
        raise ValueError("incomplete matrix or failed preflight")
    if words[16] != 1 or words[17] & (1 << 31):
        raise ValueError("unexpected PRIMASK or TrustZone setting")
    if not words[10] & 0xfe000000:
        raise ValueError("missing reset cause")
    sequence, state = BASE["execution"](words, 2)
    if not words[11] & (1 << 24) or words[12] & ((1 << 25) | 1) != 1:
        raise ValueError("invalid DWT configuration")
    if data[57 * 4:73 * 4] != build_id.encode("ascii"):
        raise ValueError("capture build ID mismatch")

    clocks = BASE["CLOCKS"]
    before, after = (dict(zip(clocks, words[start:start + 19]))
                     for start in (19, 38))
    for clock in (before, after):
        if (BASE["SOFTWARE"]["inferred_152"](clock) != NOMINAL_HZ
                or clock["nominal_hz"] != NOMINAL_HZ
                or clock["dbg_idcode"] & 0xffff0fff != 0x30010481
                or clock["cpuid"] != 0x410fd214
                or clock["icache_cr"] & 1 or clock["flash_acr"] & 0x100):
            raise ValueError("invalid nominal 152 MHz clock evidence")
    if any(before[key] != after[key] for key in ("dbg_idcode", "icache_cr")):
        raise ValueError("changed clock or device evidence")
    if words[76:78] != words[78:80] or any(w & (1 << 17) for w in words[76:80]):
        raise ValueError("inconsistent HASH gate/reset evidence")

    measurements = {}
    for index, descriptor in enumerate(CASES):
        start = HEADER + index * STRIDE
        record = words[start:start + STRIDE]
        if record[:4] != descriptor:
            raise ValueError(f"invalid descriptor for record {index}")
        samples = record[4:]
        if not valid_samples(samples):
            raise ValueError(f"invalid timing sample in record {index}")
        measurements[descriptor] = samples, median(samples)

    capture_sha = hashlib.sha256(data).hexdigest()
    baselines, software_sha = software if software is not None else ({}, "")
    rows = []
    for (alg, op, size, chunk), (samples, mid) in measurements.items():
        rate = bool(size and op in (1, 2, 3, 5))
        baseline = baselines.get((size, chunk)) if op in (1, 5) else None
        reference = REFERENCE_16_KIB if op == 1 and size == 16384 else None
        overhead = mid - measurements[256, 1, size, 0][1] if op == 5 else ""
        rows.append({
            "capture_id": str(capture_id), "capture_sha256": capture_sha,
            "build_id": build_id, "execution_sequence": sequence,
            "counter_state": state, "reset_csr": f"{words[10]:08x}",
            "algorithm": f"SHA-{alg}", "operation": NAMES[op],
            "message_bytes": size, "update_bytes": chunk,
            "minimum": min(samples), "median": mid, "maximum": max(samples),
            "cycles_per_input_byte": mid / size if rate else "",
            "nominal_MB_per_s": size * NOMINAL_HZ / mid / 1_000_000 if rate else "",
            "intermediate_blocks_processed": size // 64 - 1 if op == 3 else "",
            "feed_cycles_per_block_supplied": mid / (size // 64) if op == 3 else "",
            "incremental_extra_cycles": overhead,
            "software_csv_sha256": software_sha if baseline is not None else "",
            "software_median_cycles": baseline if baseline is not None else "",
            "hardware_speedup": baseline / mid if baseline is not None else "",
            "reported_16k_software_cycles": reference if reference else "",
            "reported_16k_matches_csv": (baseline == reference
                                         if reference and baseline is not None else ""),
            **{f"cycles_{i}": value for i, value in enumerate(samples, 1)},
        })
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("elf", type=Path)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--capture-id", type=uuid.UUID, required=True)
    parser.add_argument("--software-csv", type=Path)
    args = parser.parse_args()
    try:
        build = BASE["build_identity"](json.loads(args.manifest.read_text()),
                                        args.elf.read_bytes())
        software = (software_baseline(args.software_csv.read_bytes())
                    if args.software_csv else None)
        rows = decode(args.capture.read_bytes(), build, args.capture_id, software)
        with args.csv.open("x", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=list(rows[0]))
            writer.writeheader()
            writer.writerows(rows)
    except (OSError, ValueError, TypeError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
