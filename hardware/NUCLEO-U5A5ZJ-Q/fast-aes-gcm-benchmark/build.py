#!/usr/bin/env python3
"""Build the pinned benchmark and record its input and ELF digests."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "aes-gcm-marginal"))
from firmware import emit_firmware

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TARGET = "thumbv8m.main-none-eabi"
ELF = HERE / "target" / TARGET / "release" / "stm32u5-fast-aes-gcm-benchmark"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--marginal", action="store_true")
    parser.add_argument("--icache", action="store_true")
    parser.add_argument("--optimized-payload", action="store_true")
    args = parser.parse_args()
    if args.icache and not args.marginal:
        parser.error("--icache requires --marginal")
    if args.optimized_payload and not args.icache:
        parser.error("--optimized-payload requires --marginal --icache")
    os.chdir(HERE)
    target_dir = "target/marginal" if args.marginal else "target"
    if args.icache:
        target_dir = "target/marginal-icache"
    if args.optimized_payload:
        target_dir = "target/marginal-icache-optimized-payload"
    aes = ROOT / "crates/cryptographic_primitives/kytheros_aes"
    inputs = [
        ROOT / "Cargo.toml", ROOT / "rust-toolchain.toml",
        HERE.parent / ".cargo/config.toml",
        *(HERE / p for p in ("Cargo.toml", "Cargo.lock", "memory.x",
                             "build.rs", "build.py", "retained.x")),
        *(HERE.parent / "aes-gcm-marginal" / name for name in
          ("matrix.rs", "icache.rs", "firmware.py")),
        aes / "Cargo.toml", *aes.joinpath("src").rglob("*.rs"),
        *HERE.joinpath("src").rglob("*.rs"),
        *(HERE.parent / "aes-gcm-benchmark/src" / name for name in
          ("clock.rs", "platform.rs", "timing.rs")),
    ]
    command = ["cargo", "+1.98.1", "build", "--release", "--locked",
               "--target", TARGET, "--target-dir", target_dir]
    if args.marginal:
        features = ["marginal"]
        if args.icache:
            features.append("icache")
        if args.optimized_payload:
            features.append("optimized-payload")
        command.extend(["--features", ",".join(features)])
    elf = HERE / target_dir / TARGET / "release" / ELF.name
    compiler = subprocess.check_output(
        ["rustc", "+1.98.1", "-vV"], text=True
    ).strip()
    manifest = {
        "compiler": compiler, "command": command,
        "inputs": {str(p.relative_to(ROOT)): sha(p) for p in sorted(inputs)},
    }
    build_id = hashlib.sha256(
        json.dumps(manifest, sort_keys=True).encode()
    ).hexdigest()
    env = os.environ.copy()
    for key in env:
        if (key in {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC",
                    "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER"}
                or key.startswith(("CARGO_PROFILE_", "CARGO_TARGET_"))):
            raise SystemExit(f"unset build override {key}")
    subprocess.run(command, env=dict(env, BENCH_BUILD_ID=build_id), check=True)
    manifest.update(build_id=build_id, elf_sha256=sha(elf))
    artifacts = HERE / target_dir
    emit_firmware(elf, artifacts, hardware="fast-aes" in ELF.name)
    metadata = artifacts / "benchmark-build.json"
    metadata.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(elf)
    print(manifest["elf_sha256"])


if __name__ == "__main__":
    main()
