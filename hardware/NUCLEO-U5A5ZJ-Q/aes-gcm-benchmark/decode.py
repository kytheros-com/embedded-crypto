#!/usr/bin/env python3
"""Validate an entire SRAM capture and export benchmark records as CSV."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

HEADER = struct.Struct("<26I40s40s64s")
HEADER_V2 = struct.Struct("<31I40s40s64s19I")
RECORD = struct.Struct("<19I")
DIAGNOSTIC = struct.Struct("<8I")
DIAGNOSTIC_CAPACITY = 16
TRAILER_IN_BYTES = 4 + DIAGNOSTIC_CAPACITY * DIAGNOSTIC.size
REJECTIONS = {
    1: "SysTick timeout",
    2: "DWT counter disabled",
    3: "DWT timestamps reversed (consistent with rollover)",
    4: "DWT counter made no progress",
    5: "DWT delta reached the cycle limit",
}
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


CACHE = runpy.run_path(str(
    Path(__file__).resolve().parents[1] / "aes-gcm-marginal/cache_evidence.py"
))
HEADER_V5 = struct.Struct(HEADER_V2.format + "16I")
CASES = tuple(matrix())
MARGINAL_CASES = runpy.run_path(str(
    Path(__file__).resolve().parents[1] / "aes-gcm-marginal/matrix.py"
))["SOFTWARE_CASES"]
CAPTURE_SIZE = HEADER.size + RECORD.size * len(CASES)


CLOCK_NAMES = (
    "nominal_hz", "rcc_cr", "rcc_icscr1", "rcc_cfgr1", "rcc_cfgr2",
    "rcc_csr", "flash_acr", "pwr_vosr", "dbg_idcode", "cpuid",
    "rcc_icscr2", "rcc_icscr3", "rcc_pll1cfgr", "rcc_pll1divr",
)
EXTRA_CLOCK_NAMES = (
    "pwr_cr3", "pwr_svmsr", "ramcfg_m1cr", "icache_cr", "rcc_pll1fracr",
)
RUN_NAMES = ("primask", "overhead_median", "demcr", "dwt_ctrl")
CLOCK_FAILURES = {
    0x101: "reset state", 0x102: "register clock", 0x103: "regulator",
    0x104: "HSI16", 0x105: "PLL configuration", 0x106: "voltage",
    0x107: "EPOD booster", 0x108: "memory latency",
    0x109: "intermediate divider", 0x10a: "PLL lock",
    0x10b: "clock source switch", 0x10c: "intermediate state",
    0x10d: "final state",
}


def inferred_152(clock):
    expected = (
        ("rcc_cr", 0x03000500, 0x03000500),
        ("rcc_cfgr1", 0xf, 0xf),
        ("rcc_cfgr2", 0x77f, 0),
        ("flash_acr", 0x80f, 4),
        ("pwr_vosr", 0x7c000, 0x7c000),
        ("rcc_icscr3", 0x1f0000, 0x100000),
        ("rcc_pll1cfgr", 0xffffffff, 0x41202),
        ("rcc_pll1divr", 0xffffffff, 0x01000038),
        ("pwr_cr3", 2, 0),
        ("pwr_svmsr", 0x38002, 0x38000),
        ("ramcfg_m1cr", 0x70000, 0),
        ("rcc_pll1fracr", 0xfff8, 0),
    )
    if not all(clock[name] & mask == value for name, mask, value in expected):
        return 0
    cfgr = clock["rcc_pll1cfgr"]
    divr = clock["rcc_pll1divr"]
    m = ((cfgr >> 8) & 0xf) + 1
    n = (divr & 0x1ff) + 1
    r = ((divr >> 24) & 0x7f) + 1
    return 16_000_000 * n // (m * r)


def describe_failures(trailer, zero_samples, cases=CASES):
    total, = struct.unpack_from("<I", trailer)
    if total != len(zero_samples):
        raise ValueError("timing diagnostic count disagrees with raw samples")
    reported = set()
    messages = []
    entries = struct.iter_unpack(DIAGNOSTIC.format, trailer[4:])
    for index, entry in enumerate(entries):
        if index >= min(total, DIAGNOSTIC_CAPACITY):
            if any(entry):
                raise ValueError("unused timing diagnostic slot is nonzero")
            continue
        case, sample, reason, before, after, delta, countflag, enabled = entry
        key = (case, sample)
        if key not in zero_samples or key in reported:
            raise ValueError("timing diagnostic index does not name a new zero")
        if (countflag not in (0, 1) or enabled not in (0, 1)
                or delta != (after - before) % (1 << 32)):
            raise ValueError("invalid timing diagnostic state")
        # Earlier ABI v3 firmware rejected reversed timestamps before
        # applying the cycle limit. Current firmware uses the modular delta.
        expected = (1 if countflag else 2 if not enabled else
                    3 if reason == 3 and after < before else 4 if delta == 0 else
                    5 if delta >= LIMIT else 0)
        if reason not in REJECTIONS or reason != expected:
            raise ValueError("timing diagnostic reason disagrees with state")
        reported.add(key)
        category = NAMES[cases[case][0]]
        messages.append(
            f"record {case} ({category}) sample {sample}: {REJECTIONS[reason]}; "
            f"before={before:#010x} after={after:#010x} "
            f"modular_delta={delta} COUNTFLAG={countflag} CYCCNTENA={enabled}"
        )
    if total > DIAGNOSTIC_CAPACITY:
        messages.append(f"{total - DIAGNOSTIC_CAPACITY} further zero samples "
                        "have no diagnostic slot")
    return messages


def decode(data, build_id, use_nominal=False):
    if len(data) < 16:
        raise ValueError("capture has too few bytes")
    magic, version, header_size, record_size = struct.unpack_from("<4I", data)
    layout = {1: HEADER, 2: HEADER_V2, 3: HEADER_V2, 4: HEADER_V2,
              5: HEADER_V5}.get(version)
    cases = MARGINAL_CASES if version in (4, 5) else CASES
    if (magic != MAGIC or layout is None or header_size != layout.size
            or record_size != RECORD.size):
        raise ValueError("unexpected magic, version or dimensions")
    records_end = layout.size + RECORD.size * len(cases)
    expected_size = records_end + (TRAILER_IN_BYTES if version >= 3 else 0)
    if len(data) != expected_size:
        raise ValueError(f"expected {expected_size} bytes, got {len(data)}")
    header = layout.unpack_from(data)
    _, _, _, _, complete, count, status, checks = header[:8]
    if complete != DONE:
        raise ValueError("benchmark is incomplete")
    names = CLOCK_NAMES + (EXTRA_CLOCK_NAMES if version >= 2 else ())
    end = 8 + len(names)
    clock = dict(zip(names + RUN_NAMES, header[8:end + 4]))
    source, board, build = (s.decode("ascii") for s in header[end + 4:end + 7])
    if (source, board, build) != (SOURCE, BOARD, build_id):
        raise ValueError("capture and build provenance differ")
    if not re.fullmatch(r"[0-9a-f]{64}", build):
        raise ValueError("malformed build identifier")
    if version >= 2 and status in CLOCK_FAILURES:
        evidence = " ".join(f"{name}={clock[name]:#010x}" for name in names)
        raise ValueError(f"clock initialization failed ({status:#x}, "
                         f"{CLOCK_FAILURES[status]}): {evidence}")
    if version == 5 and status in (0x110, 0x111):
        raise ValueError(f"ICACHE initialization/monitor start failed ({status:#x})")
    record_failure = version >= 3 and status == 4
    if (status and not record_failure) or checks != 0xff or count != len(cases):
        raise ValueError(f"invalid run: status={status:#x} checks={checks:#x} "
                         f"count={count}")
    after = {}
    if version >= 2:
        after = dict(zip(names, header[end + 7:]))
        if (inferred_152(clock) != 152_000_000
                or inferred_152(after) != 152_000_000
                or clock["nominal_hz"] != 152_000_000
                or after["nominal_hz"] != 152_000_000
                or (clock["flash_acr"] ^ after["flash_acr"]) & 0x100
                or clock["icache_cr"] != after["icache_cr"]
                or clock["dbg_idcode"] != after["dbg_idcode"]
                or clock["cpuid"] != after["cpuid"]):
            raise ValueError("inconsistent 152 MHz clock evidence")
    if version == 4 and any(
        snapshot["flash_acr"] & 0x100 or snapshot["icache_cr"] & 1
        for snapshot in (clock, after)
    ):
        raise ValueError("unexpected cache state")
    cache = CACHE["cache_fields"](data[HEADER_V2.size:layout.size], clock, after) \
        if version == 5 else {}
    if (clock["primask"] != 1 or not clock["demcr"] & (1 << 24)
            or clock["dwt_ctrl"] & ((1 << 25) | 1) != 1):
        raise ValueError("unexpected interrupt mask or DWT controls")
    if (clock["dbg_idcode"] & 0xffff0fff != 0x30010481
            or clock["cpuid"] != 0x410fd214):
        raise ValueError("unexpected die or Cortex-M33 revision")
    if version == 1:
        reset_msis = (
            clock["rcc_cr"] & 0xc == 4
            and not clock["rcc_icscr1"] & (1 << 23)
            and (clock["rcc_csr"] >> 12) & 0xf == 4
            and clock["rcc_cfgr1"] & 0xc == 0
            and clock["rcc_cfgr2"] & 8 == 0
        )
        if clock["nominal_hz"] != (4_000_000 if reset_msis else 0):
            raise ValueError("inconsistent baseline nominal frequency")
    if use_nominal and not clock["nominal_hz"]:
        raise ValueError("capture has no recognized nominal frequency")

    digest = hashlib.sha256(data).hexdigest()
    rows = []
    zero_samples = set()
    incorrect_records = []
    for i, (case, words) in enumerate(zip(
        cases, struct.iter_unpack(RECORD.format, data[layout.size:records_end])
    )):
        category, n, aad, update, iterations, samples, lo, mid, hi, flags = (
            words[:10]
        )
        raw = words[10:]
        ranked = sorted(raw)
        if (words[:5] != case or samples != 9 or hi >= LIMIT
                or (lo, mid, hi) != (ranked[0], ranked[4], ranked[-1])):
            raise ValueError(f"invalid measurement record {i}")
        if record_failure:
            if flags & ~3 or bool(flags & 2) != (lo == 0):
                raise ValueError(f"inconsistent flags in measurement record {i}")
            if flags & 1:
                incorrect_records.append(i)
            zero_samples.update((i, j) for j, value in enumerate(raw)
                                if value == 0)
        elif flags or not lo:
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
            "raw_median_seconds_inferred":
                mid / clock["nominal_hz"] if use_nominal else None,
            "frequency_basis": "inferred" if use_nominal else "",
            "correctness_bits": f"{checks:#x}", "record_flags": flags,
            "aes_source": source, "board_source": board, "build_id": build,
            "capture_sha256": digest, "results_version": version, **clock,
            **cache,
            **{f"after_{name}": value for name, value in after.items()},
        })
    if version >= 3:
        failures = describe_failures(data[records_end:], zero_samples, cases)
        if record_failure:
            if incorrect_records:
                failures.append(f"correctness failures: {incorrect_records}")
            if not failures:
                raise ValueError("invalid run: status=0x4 without record failures")
            raise ValueError("invalid run: status=0x4; " + "\n".join(failures))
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
