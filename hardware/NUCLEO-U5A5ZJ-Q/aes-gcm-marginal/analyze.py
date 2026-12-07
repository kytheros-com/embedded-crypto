#!/usr/bin/env python3
"""Decode one AES-GCM marginal capture and export raw and derived CSVs."""

import argparse
import csv
from dataclasses import dataclass
import json
from pathlib import Path
import runpy
from statistics import median
import uuid

from matrix import LENGTHS, intervals

BOARD = Path(__file__).resolve().parent.parent
SOFTWARE = runpy.run_path(str(BOARD / "aes-gcm-benchmark/decode.py"))
HARDWARE = runpy.run_path(str(BOARD / "fast-aes-gcm-benchmark/decode.py"))

WINDOWS = ("payload", "resident_key", "including_key_setup")
DIRECTIONS = ("encrypt", "decrypt")
ST_BLOCK_CYCLES = 75
BLOCK_BYTES = 16
NOMINAL_MHZ = 152
PROJECTED_MHZ = 160


@dataclass(frozen=True)
class Run:
    implementation: str
    capture_id: str
    capture_sha256: str
    build_id: str


@dataclass(frozen=True)
class Measurement:
    run: Run
    direction: str
    window: str
    payload_bytes: int
    raw: tuple[int, ...]


def decode_capture(implementation, data, build_id, capture_id):
    """Adapt the validated experiment ABI to analysis descriptors."""
    if implementation == "software":
        rows = SOFTWARE["decode"](data, build_id)
        if rows[0]["results_version"] != 4:
            raise ValueError("expected software marginal ABI v4")
        categories = (10, 11, 14, 15, 16, 17)
        mapping = {
            SOFTWARE["NAMES"][category]: (DIRECTIONS[i % 2], WINDOWS[i // 2])
            for i, category in enumerate(categories)
        }
    elif implementation == "hardware":
        rows = HARDWARE["decode"](data, build_id, capture_id)
        if rows[0]["abi_version"] != 3:
            raise ValueError("expected hardware marginal ABI v3")
        mapping = {HARDWARE["NAMES"][category]: window
                   for category, window in zip((4, 6, 7), WINDOWS)}
    else:
        raise ValueError("unknown implementation")

    run = Run(implementation, str(capture_id), rows[0]["capture_sha256"],
              build_id)
    measurements = []
    for row in rows[1:]:
        if implementation == "software":
            direction, window = mapping[row["category"]]
            raw = tuple(map(int, row["raw_samples"].split()))
        else:
            direction = DIRECTIONS[row["decrypt"]]
            window = mapping[row["operation"]]
            raw = tuple(row[f"cycles_{i}"] for i in range(1, 10))
        measurements.append(Measurement(run, direction, window,
                                        row["payload_bytes"], raw))
    if implementation == "software":
        rows = [{"capture_id": run.capture_id, **row} for row in rows]
    return run, rows, measurements


def derive(run, measurements):
    """Use complete matching series from one capture, with signed deltas."""
    expected = {(direction, window, n) for direction in DIRECTIONS
                for window in WINDOWS for n in LENGTHS}
    ranked = {}
    for measurement in measurements:
        key = (measurement.direction, measurement.window,
               measurement.payload_bytes)
        raw = measurement.raw
        if measurement.run != run or key not in expected or key in ranked:
            raise ValueError("mismatched run or unexpected/duplicate descriptor")
        if len(raw) != 9 or not all(type(x) is int and 0 < x < 1 << 24
                                    for x in raw):
            raise ValueError(f"invalid samples for {key}")
        ranked[key] = min(raw), median(raw), max(raw)
    if ranked.keys() != expected:
        raise ValueError(f"missing measurements: {sorted(expected - ranked.keys())}")

    output = []
    for direction in DIRECTIONS:
        for window in WINDOWS:
            timings = {n: ranked[direction, window, n] for n in LENGTHS}
            metrics = [("C_actual", None, n) for n in LENGTHS]
            metrics.extend(intervals())
            metrics.sort(key=lambda item: item[2] if item[1] is None else item[1])
            for name, lower, upper in metrics:
                output.append(metric_row(run, direction, window, timings,
                                         name, lower, upper))
    return output


def metric_row(run, direction, window, timings, name, lower, upper):
    lo = timings[lower] if lower is not None else (None, None, None)
    hi = timings[upper]
    width = upper if lower is None else upper - lower
    delta = hi[1] if lower is None else hi[1] - lo[1]
    cost = delta / width if width else None
    compare = (run.implementation == "hardware" and lower is not None
               and cost > 0)
    return {
        **vars(run), "direction": direction, "timing_window": window,
        "metric": name, "payload_bytes": upper if lower is None else lower,
        "lower_payload_bytes": lower, "upper_payload_bytes": upper,
        "interval_bytes": width,
        "lower_min": lo[0], "lower_median": lo[1], "lower_max": lo[2],
        "upper_min": hi[0], "upper_median": hi[1], "upper_max": hi[2],
        "delta_cycles": delta if width else None, "cycles_per_byte": cost,
        "positive_throughput_eligible": "" if cost is None else cost > 0,
        "excess_cycles_per_block": BLOCK_BYTES * cost - ST_BLOCK_CYCLES
        if compare else None,
        "reference_throughput_fraction": ST_BLOCK_CYCLES / BLOCK_BYTES / cost
        if compare else None,
        "nominal_152_mbit_s": 8 * NOMINAL_MHZ / cost if compare else None,
        "projected_160_mbit_s": 8 * PROJECTED_MHZ / cost if compare else None,
    }


def write_csv(path, rows):
    with path.open("x", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("implementation", choices=("software", "hardware"))
    parser.add_argument("capture", type=Path)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("elf", type=Path)
    parser.add_argument("raw_csv", type=Path)
    parser.add_argument("metrics_csv", type=Path)
    parser.add_argument("--capture-id", type=uuid.UUID, required=True)
    args = parser.parse_args()
    try:
        build_id = HARDWARE["build_identity"](
            json.loads(args.manifest.read_text()), args.elf.read_bytes())
        run, raw, measurements = decode_capture(
            args.implementation, args.capture.read_bytes(), build_id,
            args.capture_id)
        metrics = derive(run, measurements)
        if (args.raw_csv.resolve() == args.metrics_csv.resolve()
                or args.raw_csv.exists() or args.metrics_csv.exists()):
            raise ValueError("CSV outputs must be distinct new files")
        write_csv(args.raw_csv, raw)
        write_csv(args.metrics_csv, metrics)
        for row in metrics:
            if row["metric"] == "C_supercop":
                print(f'{run.implementation} {row["direction"]} '
                      f'{row["timing_window"]} C_supercop='
                      f'{row["cycles_per_byte"]:.12g} cycles/byte')
    except (KeyError, OSError, TypeError, ValueError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
