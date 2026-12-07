#!/usr/bin/env python3
"""Compare two independently validated SRAM captures with matched descriptors."""

import argparse
from pathlib import Path
import uuid

from analyze import BLOCK_BYTES, ST_BLOCK_CYCLES, derive, load_capture, write_csv

# Match the clock, memory and revision fields that define the experiment.
# Sticky reset status and readiness/status bits outside these masks can vary.
CLOCK_MASKS = {
    "nominal_hz": 0xffffffff, "rcc_cr": 0x03000500,
    "rcc_cfgr1": 0xf, "rcc_cfgr2": 0x77f, "rcc_icscr3": 0x1f0000,
    "flash_acr": 0x90f, "pwr_vosr": 0x7c000, "dbg_idcode": 0xffff0fff,
    "cpuid": 0xffffffff, "rcc_pll1cfgr": 0xffffffff,
    "rcc_pll1divr": 0xffffffff, "pwr_cr3": 2, "pwr_svmsr": 0x38002,
    "ramcfg_m1cr": 0x70000, "rcc_pll1fracr": 0xfff8,
}
KEYS = ("implementation", "direction", "timing_window", "metric",
        "payload_bytes", "lower_payload_bytes", "upper_payload_bytes",
        "interval_bytes")
BOARD = "hardware/NUCLEO-U5A5ZJ-Q/"

# Reviewed baseline and this experiment differ only in feature declarations
# in the crate manifests and monitor bracketing in the hardware workload.
# Exact matches also permit pairing the two current feature builds.
REVIEWED_TRANSITIONS = {
    "aes-gcm-benchmark/Cargo.toml": (
        "e7136ec2311e666bc965004b9cf3f9f16c9f7b19b38bc5b7ae567c8fe7d4c7f6",
        "f1c876ec5fbc62d10bb6176fbee817da9ab6f8f019a26343a12fde2942ab439d",
    ),
    "fast-aes-gcm-benchmark/Cargo.toml": (
        "058886831b0c80430d97c4bcac59a7779c511a6f416f114c7d3e337ece22c109",
        "6f853b71686539542aabac09e93727fc738fe5ee7fed6353da9b9de6f1a4b5df",
    ),
    "fast-aes-gcm-benchmark/src/workload.rs": (
        "3d97782cc9d6ab11c2a8f20be4b085981682ee6a9dfa45f2c7279c58e713c539",
        "9eaaae5821a10bb8ef0fefa0a8d06a5acc2d7417071665808ab1237d280ead6f",
    ),
}


def selected_inputs(manifest, implementation):
    inputs = manifest["inputs"]
    software = BOARD + "aes-gcm-benchmark/src/"
    fast = BOARD + "fast-aes-gcm-benchmark/src/"
    required = {
        "Cargo.toml", "rust-toolchain.toml", BOARD + ".cargo/config.toml",
        BOARD + "aes-gcm-marginal/matrix.rs",
        *(software + file for file in ("clock.rs", "platform.rs", "timing.rs")),
    }
    if implementation == "software":
        required.update(software + file for file in ("cases.rs", "vectors.rs"))
        required.update(BOARD + "aes-gcm-benchmark/" + file
                        for file in ("memory.x", "Cargo.lock"))
    else:
        required.update(fast + file for file in
                        ("accelerator.rs", "vectors.rs", "empty.rs",
                         "retained.rs", "journal.rs"))
        required.update(BOARD + "fast-aes-gcm-benchmark/" + file
                        for file in ("memory.x", "retained.x", "Cargo.lock"))
    primitive = "crates/cryptographic_primitives/kytheros_aes/"
    required.update(p for p in inputs if p.startswith(primitive))
    required.update((primitive + "Cargo.toml", primitive + "src/lib.rs"))
    if not required <= inputs.keys():
        raise ValueError("missing required comparison source digests")
    return {key: inputs[key] for key in required}


def build_command(manifest):
    command = manifest["command"]
    expected = ["cargo", "+1.98.1", "build", "--release", "--locked",
                "--target", "thumbv8m.main-none-eabi", "--target-dir"]
    if len(command) != 11 or command[:8] != expected:
        raise ValueError("incompatible pinned release build command")
    return command[:8]


def validate_pair(off, on):
    old, old_rows, _, old_manifest = off
    new, new_rows, _, new_manifest = on
    if (old.implementation != new.implementation
            or old.cache_configuration != "icache_disabled"
            or new.cache_configuration != "icache_two_way"
            or old.payload_implementation != "baseline"
            or new.payload_implementation != "baseline"
            or old.capture_id == new.capture_id
            or old.capture_sha256 == new.capture_sha256):
        raise ValueError("expected distinct disabled and two-way captures of one implementation")
    if (old_manifest["compiler"] != new_manifest["compiler"]
            or build_command(old_manifest) != build_command(new_manifest)
            or selected_inputs(old_manifest, old.implementation)
            != selected_inputs(new_manifest, new.implementation)):
        raise ValueError("incompatible compiler, build, or timed inputs")
    paths = ("aes-gcm-benchmark/Cargo.toml",) if old.implementation == "software" else (
        "fast-aes-gcm-benchmark/Cargo.toml", "fast-aes-gcm-benchmark/src/workload.rs",
    )
    for path in paths:
        a, b = (m["inputs"].get(BOARD + path) for m in (old_manifest, new_manifest))
        if a is None or (a != b and (a, b) != REVIEWED_TRANSITIONS[path]):
            raise ValueError(f"incompatible profile or workload digest: {path}")
    validate_clocks(old_rows[0], new_rows[0])


def validate_clocks(a, b):
    for field, mask in CLOCK_MASKS.items():
        for prefix in ("", "after_"):
            name = prefix + field
            if a[name] & mask != b[name] & mask:
                raise ValueError(f"incompatible capture setting: {name}")
    if a.get("flash_optr") != b.get("flash_optr"):
        raise ValueError("incompatible hardware option-byte snapshots")


def indexed(rows):
    result = {tuple(row[key] for key in KEYS): row for row in rows}
    if len(result) != len(rows):
        raise ValueError("duplicate metric descriptor")
    return result


def compare(off, on):
    return compare_metrics(
        off, on, ("off", "on"), "cache_speedup",
        (("icache_disabled", "baseline"), ("icache_two_way", "baseline")),
    )


def compare_metrics(first, second, labels, speedup_field, profiles):
    disabled, enabled = indexed(first), indexed(second)
    if not disabled or disabled.keys() != enabled.keys():
        raise ValueError("missing or mismatched metric descriptors")
    output = []
    reference = ST_BLOCK_CYCLES / BLOCK_BYTES
    for key, old in disabled.items():
        new = enabled[key]
        actual = tuple((r["cache_configuration"], r["payload_implementation"])
                       for r in (old, new))
        if actual != profiles:
            raise ValueError("unexpected metric experiment configuration")
        a, b = old["cycles_per_byte"], new["cycles_per_byte"]
        defined = a is not None and b is not None
        reduction = a - b if defined else None
        hardware = (defined and old["implementation"] == "hardware"
                    and old["lower_payload_bytes"] is not None)
        output.append({
            **dict(zip(KEYS, key)),
            **{f"{label}_{name}": value
               for label, row in zip(labels, (old, new))
               for name, value in row.items()
               if name not in KEYS},
            "absolute_reduction": reduction,
            speedup_field: a / b if defined and a > 0 and b > 0 else None,
            "fractional_cycle_reduction": reduction / a
            if defined and a > 0 else None,
            "comparison_status": "undefined_cost" if not defined else
            "nonpositive_cost" if min(a, b) <= 0 else "positive_costs",
            f"{labels[0]}_signed_excess_cycles_per_block": BLOCK_BYTES * a - ST_BLOCK_CYCLES
            if hardware else None,
            f"{labels[1]}_signed_excess_cycles_per_block": BLOCK_BYTES * b - ST_BLOCK_CYCLES
            if hardware else None,
            "fraction_original_excess_eliminated": reduction / (a - reference)
            if hardware and a > reference and b > 0 else None,
            "excess_fraction_status": "not_applicable" if not hardware else
            "off_at_or_below_reference" if a <= reference else
            "nonpositive_on_cost" if b <= 0 else "defined",
        })
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("implementation", choices=("software", "hardware"))
    parser.add_argument("off", type=Path, help="disabled capture directory")
    parser.add_argument("on", type=Path, help="enabled capture directory")
    parser.add_argument("csv", type=Path)
    args = parser.parse_args()
    try:
        pair = []
        for directory in (args.off, args.on):
            pair.append(load_capture(
                args.implementation, directory / "raw.bin",
                directory / "benchmark-build.json", directory / "firmware.elf",
                uuid.UUID((directory / "capture-id.txt").read_text().strip())))
        validate_pair(*pair)
        write_csv(args.csv, compare(*(derive(run, measurements)
                                     for run, _, measurements, _ in pair)))
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
