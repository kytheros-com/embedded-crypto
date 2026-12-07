"""Synthetic source comparison, profile binding and rejection tests."""

from copy import deepcopy
from dataclasses import replace
import json
import unittest
from uuid import UUID

from analyze import HARDWARE, decode_capture, derive
from compare import BOARD, validate_pair as validate_cache_pair
from compare_payload import SOURCE_DIGESTS, compare, validate_pair
from test_analyze import BUILD, hardware_capture
from test_icache import enabled_capture

PREFIX = ["cargo", "+1.98.1", "build", "--release", "--locked",
          "--target", "thumbv8m.main-none-eabi", "--target-dir"]
COMMON = {
    "Cargo.toml", "rust-toolchain.toml", BOARD + ".cargo/config.toml",
    BOARD + "aes-gcm-marginal/matrix.rs",
    *(BOARD + "aes-gcm-benchmark/src/" + p
      for p in ("clock.rs", "platform.rs", "timing.rs")),
    *(BOARD + "fast-aes-gcm-benchmark/" + p
      for p in ("src/vectors.rs", "src/empty.rs", "src/retained.rs",
                "src/journal.rs", "memory.x", "retained.x", "Cargo.lock")),
    "crates/cryptographic_primitives/kytheros_aes/Cargo.toml",
    "crates/cryptographic_primitives/kytheros_aes/src/lib.rs",
}


def fixture(optimized=False):
    variant = "optimized" if optimized else "baseline"
    allowed = json.loads(SOURCE_DIGESTS.read_text())[variant]
    target = (HARDWARE["OPTIMIZED_TARGET_DIR"] if optimized
              else "target/marginal-icache")
    features = (HARDWARE["OPTIMIZED_FEATURES"] if optimized
                else "marginal,icache")
    command = PREFIX + [target, "--features", features]
    manifest = {
        "inputs": {**dict.fromkeys(COMMON, "b" * 64), **allowed},
        "compiler": "synthetic compiler", "command": command,
    }
    build = "c" * 64 if optimized else BUILD
    data = enabled_capture("hardware")
    data[228:292] = build.encode()
    run, raw, measurements = decode_capture(
        "hardware", data, build, UUID(int=1 + optimized), manifest)
    per_block = 200 if optimized else 313
    measurements = [replace(m, raw=tuple(
        n + 4000 + per_block * (m.payload_bytes // 16) for n in m.raw
    )) for m in measurements]
    return run, raw, measurements, manifest


class PayloadComparisonTests(unittest.TestCase):
    def test_profiles_and_source_comparison(self):
        old, new = fixture(), fixture(optimized=True)
        validate_pair(old, new)
        validate_pair((*old[:3], {**old[3], "inputs": new[3]["inputs"]}), new)
        rows = compare(derive(old[0], old[2]), derive(new[0], new[2]))
        self.assertEqual(len(rows), 402)
        row = next(r for r in rows if r["metric"] == "C_supercop")
        self.assertEqual(row["baseline_cycles_per_block"], 313)
        self.assertEqual(row["optimized_cycles_per_block"], 200)
        self.assertEqual(row["absolute_reduction_cycles_per_block"], 113)
        self.assertEqual(row["source_speedup"], 313 / 200)
        self.assertEqual(row["fractional_cycle_reduction"], 113 / 313)
        self.assertEqual(row["optimized_nominal_152_mbit_s"], 1216 / 12.5)
        self.assertEqual(row["optimized_projected_160_mbit_s"], 1280 / 12.5)
        self.assertEqual(row["optimized_signed_excess_cycles_per_block"], 125)
        self.assertEqual(row["fraction_original_excess_eliminated"], 113 / 238)
        actual = next(r for r in rows if r["metric"] == "C_actual"
                      and r["payload_bytes"] == 16)
        self.assertEqual(actual["optimized_nominal_152_mbit_s"],
                         1216 / actual["optimized_cycles_per_byte"])

    def test_rejects_unreviewed_inputs_and_incompatible_evidence(self):
        old, new = fixture(), fixture(optimized=True)
        for path in ("Cargo.toml", BOARD + "fast-aes-gcm-benchmark/src/payload.rs"):
            changed = deepcopy(new[3])
            changed["inputs"][path] = "e" * 64
            with self.assertRaisesRegex(ValueError, "sources|digests"):
                validate_pair(old, (*new[:3], changed))
        with self.assertRaisesRegex(ValueError, "capture setting"):
            raw = [{**new[1][0], "after_flash_acr": 5}]
            validate_pair(old, (new[0], raw, *new[2:]))
        with self.assertRaisesRegex(ValueError, "distinct"):
            validate_pair(new, new)
        with self.assertRaisesRegex(ValueError, "disabled and two-way"):
            off = replace(old[0], cache_configuration="icache_disabled")
            validate_cache_pair((off, *old[1:]), new)
        with self.assertRaisesRegex(ValueError, "metric descriptors"):
            compare(derive(old[0], old[2]), derive(new[0], new[2])[1:])

    def test_optimized_manifest_requires_exact_command_and_enabled_abi(self):
        _, _, _, manifest = fixture(optimized=True)
        with self.assertRaisesRegex(ValueError, "command or ABI"):
            decode_capture("hardware", hardware_capture(), BUILD, UUID(int=1),
                           manifest)
        command = manifest["command"].copy()
        command[8] = "target/marginal-icache"
        with self.assertRaisesRegex(ValueError, "command or ABI"):
            HARDWARE["payload_profile"]({"command": command}, 4)
