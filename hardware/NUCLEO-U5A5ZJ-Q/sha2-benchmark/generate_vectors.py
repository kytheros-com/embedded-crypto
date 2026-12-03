#!/usr/bin/env python3
"""Emit CAVP preflight vectors and independent hashlib matrix digests."""

import hashlib
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parents[2] / "crates/cryptographic_primitives/kytheros_sha2/tests"


def fixtures(bits):
    folder = FIXTURES / f"sha{bits}_tests/fixtures/nist/shabytetestvectors"
    for kind in ("Short", "Long"):
        text = (folder / f"SHA{bits}{kind}Msg.rsp").read_text()
        for count, message, digest in re.findall(
            r"Len = (\d+)\s+Msg = ([0-9a-f]+)\s+MD = ([0-9a-f]+)", text
        ):
            yield int(count), bytes.fromhex(message)[:int(count) // 8], digest


def bytes_literal(data):
    return "&[" + ", ".join(f"0x{byte:02x}" for byte in data) + "]"


def source():
    workload = (HERE / "src/workload.rs").read_text()
    lengths = re.search(r"const LENGTHS:.*?=\s*\[(.*?)\];", workload, re.S)[1]
    sizes = [int(n.replace("_", "")) for n in re.findall(r"[\d_]+", lengths)]
    data = bytes((73 * i + 19) % 256 for i in range(max(sizes)))
    lines = ["//! Published preflight vectors and host-derived matrix digests.",
             "", "pub type Vector = (&'static [u8], &'static [u8]);"]
    for bits, wanted in [(256, (0, 24, 448, 1304)),
                         (512, (0, 24, 896, 1816))]:
        by_length = {n: (msg, md) for n, msg, md in fixtures(bits)
                     if n in wanted}
        lines.append(f"pub const KAT{bits}: &[Vector] = &[")
        for n in wanted:
            msg, md = by_length[n]
            assert hashlib.new(f"sha{bits}", msg).hexdigest() == md
            lines.append(f"({bytes_literal(msg)}, {bytes_literal(bytes.fromhex(md))}),")
        lines.append("];")
        lines.append(f"pub const MATRIX{bits}: &[&[u8]] = &[")
        for n in sizes:
            lines.append(bytes_literal(hashlib.new(f"sha{bits}", data[:n]).digest()) + ",")
        lines.append("];")
    return "\n".join(lines) + "\n"


def main():
    formatted = subprocess.run(["rustfmt", "--config", "max_width=80",
                                "--emit", "stdout"],
                               cwd=HERE, input=source(), text=True,
                               capture_output=True, check=True).stdout
    path = HERE / "src/vectors.rs"
    if "--check" in sys.argv:
        if path.read_text() != formatted:
            sys.exit("SHA-2 vector source differs from regeneration")
    else:
        path.write_text(formatted)


if __name__ == "__main__":
    main()
