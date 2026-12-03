#!/usr/bin/env python3
"""Validate a SHA-2 SRAM capture and export raw and derived timing data."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import runpy
from statistics import median
import struct
import uuid

HERE = Path(__file__).resolve().parent
SHARED = runpy.run_path(str(HERE.parent / "fast-aes-gcm-benchmark/decode.py"))
CLOCKS = SHARED["CLOCKS"]
HEADER = 76
STRIDE = 13
SIZES = (0, 1, 16, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129,
         256, 512, 1024, 1500, 4096, 16384)
FINAL = (0, 55, 56, 64, 111, 112, 128, 1500)
NAMES = ("init", "one_shot", "incremental", "finalize")
NOMINAL_HZ = 152_000_000
THROUGHPUT_SIZES = (1024, 1500, 4096, 16384)


def cases():
    for alg in (256, 512):
        yield alg, 0, 0, 0
        for size in SIZES:
            yield alg, 1, size, 0
            for chunk in (7, 64, 128):
                yield alg, 2, size, chunk
            if size in FINAL:
                yield alg, 3, size, 0


CASES = tuple(cases())
WORDS = struct.Struct(f"<{HEADER + len(CASES) * STRIDE}I")


def decode(data, build_id, capture_id):
    if len(data) != WORDS.size:
        raise ValueError(f"capture size must be {WORDS.size} bytes")
    words = WORDS.unpack(data)
    word = SHARED["word"]
    if words[:4] != (word(b"SHB1"), 1, HEADER * 4, STRIDE * 4):
        raise ValueError("unknown SHA-2 evidence ABI")
    if words[4] != word(b"DONE"):
        raise ValueError("incomplete capture")
    if words[6] or any(words[13:16]) or words[18]:
        raise ValueError(f"benchmark status {words[6]:#x}, "
                         f"diagnostic words {words[13:16]}, detail {words[18]}")
    if words[5] != len(CASES) or words[7] != 0xff:
        raise ValueError("incomplete matrix or failed preflight")
    if words[16] != 1 or words[17] & (1 << 31):
        raise ValueError("unexpected PRIMASK or TrustZone configuration")
    if not words[10] & 0xfe000000:
        raise ValueError("missing reset cause")
    sequence, state = SHARED["execution"](words, 2)
    if not words[11] & (1 << 24) or words[12] & ((1 << 25) | 1) != 1:
        raise ValueError("invalid DWT configuration")
    if data[57 * 4:73 * 4] != build_id.encode("ascii"):
        raise ValueError("capture build ID mismatch")

    before, after = (dict(zip(CLOCKS, words[start:start + 19]))
                     for start in (19, 38))
    for clock in (before, after):
        if (SHARED["SOFTWARE"]["inferred_152"](clock) != NOMINAL_HZ
                or clock["nominal_hz"] != NOMINAL_HZ
                or clock["dbg_idcode"] & 0xffff0fff != 0x30010481
                or clock["cpuid"] != 0x410fd214
                or clock["icache_cr"] & 1 or clock["flash_acr"] & 0x100):
            raise ValueError("invalid nominal 152 MHz clock evidence")
    if any(before[key] != after[key] for key in ("dbg_idcode", "icache_cr")):
        raise ValueError("changed clock or device evidence")

    verified = {}
    for index, descriptor in enumerate(CASES):
        start = HEADER + index * STRIDE
        record = words[start:start + STRIDE]
        if record[:4] != descriptor:
            raise ValueError(f"invalid descriptor for record {index}")
        samples = record[4:]
        if not all(0 < value < 1 << 24 for value in samples):
            raise ValueError(f"invalid timing sample in record {index}")
        verified[descriptor] = samples

    capture_sha = hashlib.sha256(data).hexdigest()
    rows = []
    for (alg, op, size, chunk), samples in verified.items():
        mid = median(samples)
        throughput = size in THROUGHPUT_SIZES and op in (1, 2)
        ratio = (median(verified[256, op, size, chunk])
                 / median(verified[512, op, size, chunk]) if throughput else "")
        rows.append({
            "capture_id": str(capture_id), "capture_sha256": capture_sha,
            "build_id": build_id, "execution_sequence": sequence,
            "counter_state": state, "reset_csr": f"{words[10]:08x}",
            "algorithm": f"SHA-{alg}", "operation": NAMES[op],
            "message_bytes": size, "update_bytes": chunk,
            "minimum": min(samples), "median": mid, "maximum": max(samples),
            "cycles_per_byte": mid / size if throughput else "",
            "nominal_MB_per_s": size * NOMINAL_HZ / mid / 1_000_000
            if throughput else "",
            "sha512_to_sha256_throughput_ratio": ratio,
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
    args = parser.parse_args()
    try:
        build = SHARED["build_identity"](json.loads(args.manifest.read_text()),
                                         args.elf.read_bytes())
        rows = decode(args.capture.read_bytes(), build, args.capture_id)
        with args.csv.open("x", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=list(rows[0]))
            writer.writeheader()
            writer.writerows(rows)
    except (OSError, ValueError, TypeError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
