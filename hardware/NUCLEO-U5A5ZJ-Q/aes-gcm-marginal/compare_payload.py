#!/usr/bin/env python3
"""Compare the reviewed and optimized ICACHE-enabled fast AES captures."""

import argparse
import json
from pathlib import Path
from uuid import UUID

from analyze import BLOCK_BYTES, derive, load_capture, write_csv
from compare import build_command, compare_metrics, selected_inputs, validate_clocks

PROFILES = (("icache_two_way", "baseline"),
            ("icache_two_way", "optimized_full_blocks"))
SOURCE_DIGESTS = Path(__file__).with_name("payload-source-digests.json")


def validate_pair(baseline, optimized):
    old, old_rows, _, old_manifest = baseline
    new, new_rows, _, new_manifest = optimized
    if (old.implementation != "hardware" or new.implementation != "hardware"
            or tuple((r.cache_configuration, r.payload_implementation)
                     for r in (old, new)) != PROFILES
            or old.capture_id == new.capture_id
            or old.capture_sha256 == new.capture_sha256
            or old.build_id == new.build_id):
        raise ValueError("expected distinct baseline and optimized fast AES captures")
    if (old_manifest["compiler"] != new_manifest["compiler"]
            or build_command(old_manifest) != build_command(new_manifest)
            or old_manifest["command"][8:] !=
            ["target/marginal-icache", "--features", "marginal,icache"]):
        raise ValueError("incompatible compiler or build command")

    selected_inputs(old_manifest, "hardware")
    selected_inputs(new_manifest, "hardware")
    old_inputs = old_manifest["inputs"]
    new_inputs = new_manifest["inputs"]
    reviewed = json.loads(SOURCE_DIGESTS.read_text())
    before = reviewed["baseline"]
    after = reviewed["optimized"]
    if any(new_inputs.get(path) != value for path, value in after.items()):
        raise ValueError("optimized sources do not match reviewed implementation")
    current_baseline = old_inputs == new_inputs
    reviewed_baseline = (
        old_inputs.keys() & after.keys() == before.keys()
        and all(old_inputs[path] == value for path, value in before.items())
        and {k: v for k, v in old_inputs.items() if k not in after} ==
        {k: v for k, v in new_inputs.items() if k not in after}
    )
    if not (current_baseline or reviewed_baseline):
        raise ValueError("incompatible payload source digests")
    validate_clocks(old_rows[0], new_rows[0])


def compare(baseline, optimized):
    rows = compare_metrics(baseline, optimized, ("baseline", "optimized"),
                           "source_speedup", PROFILES)
    for row in rows:
        reduction = row["absolute_reduction"]
        row["absolute_reduction_cycles_per_block"] = (
            BLOCK_BYTES * reduction if reduction is not None else None)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("optimized", type=Path)
    parser.add_argument("csv", type=Path)
    args = parser.parse_args()
    try:
        pair = [load_capture(
            "hardware", directory / "raw.bin", directory / "benchmark-build.json",
            directory / "firmware.elf",
            UUID((directory / "capture-id.txt").read_text().strip()))
            for directory in (args.baseline, args.optimized)]
        validate_pair(*pair)
        write_csv(args.csv, compare(*(derive(run, measurements)
                                     for run, _, measurements, _ in pair)))
    except (OSError, KeyError, ValueError, TypeError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
