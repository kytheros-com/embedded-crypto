#!/usr/bin/env python3
"""Package only the compact FLT-05 macOS review artifacts."""

import argparse
from pathlib import Path
import tarfile

CONFIGS = ("001-permissive", "001-restrictive",
           "002-permissive", "002-restrictive")
FILES = ("firmware.elf", "payload.bin", "image.bin", "objcopy.bin",
         "readelf.txt", "disassembly.txt", "inspection.txt", "build.log")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    source = args.input.resolve()
    selected = [Path("manifest.json"), Path("root-checks.log")]
    selected += [Path(name) / file for name in CONFIGS for file in FILES]
    if args.output.exists():
        raise SystemExit(f"Refusing to overwrite {args.output}")
    for relative in selected:
        if not (source / relative).is_file():
            raise SystemExit(f"Missing review artifact: {relative}")
    with tarfile.open(args.output, "w:gz") as archive:
        for relative in selected:
            archive.add(source / relative, arcname=str(relative),
                        recursive=False)
    print(args.output)


if __name__ == "__main__":
    main()
