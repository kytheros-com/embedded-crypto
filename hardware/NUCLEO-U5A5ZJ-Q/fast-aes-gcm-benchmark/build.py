#!/usr/bin/env python3
"""Build the pinned benchmark and record its input and ELF digests."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TARGET = "thumbv8m.main-none-eabi"
ELF = HERE / "target" / TARGET / "release" / "stm32u5-fast-aes-gcm-benchmark"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--marginal", action="store_true")
    args = parser.parse_args()
    os.chdir(HERE)
    target_dir = "target/marginal" if args.marginal else "target"
    aes = ROOT / "crates/cryptographic_primitives/kytheros_aes"
    inputs = [
        ROOT / "Cargo.toml", ROOT / "rust-toolchain.toml",
        HERE.parent / ".cargo/config.toml",
        *(HERE / p for p in ("Cargo.toml", "Cargo.lock", "memory.x",
                             "build.rs", "build.py", "retained.x")),
        HERE.parent / "aes-gcm-marginal/matrix.rs",
        aes / "Cargo.toml", *aes.joinpath("src").rglob("*.rs"),
        *HERE.joinpath("src").rglob("*.rs"),
        *(HERE.parent / "aes-gcm-benchmark/src" / name for name in
          ("clock.rs", "platform.rs", "timing.rs")),
    ]
    command = ["cargo", "+1.98.1", "build", "--release", "--locked",
               "--target", TARGET, "--target-dir", target_dir]
    if args.marginal:
        command.extend(["--features", "marginal"])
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
    metadata = HERE / target_dir / "benchmark-build.json"
    metadata.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(elf)
    print(manifest["elf_sha256"])


if __name__ == "__main__":
    main()
