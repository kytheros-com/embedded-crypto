"""Reproduce numerical FIPS 202 fixtures and independent hashlib cases.

Supply --nist-dir with the official archives and PDFs listed in the
engineering record. Archives and hashlib use only the standard library.
PDF text extraction uses pypdf for this optional documentary utility.
Without --nist-dir, verify or regenerate the hashlib-only fixture.
"""

import argparse
from collections import Counter
import hashlib
from pathlib import Path
import re
import struct
import zipfile

ALGORITHMS = (
    ("SHA3_224", 1152, 224), ("SHA3_256", 1088, 256),
    ("SHA3_384", 832, 384), ("SHA3_512", 576, 512),
    ("SHAKE128", 1344, 0), ("SHAKE256", 1088, 0),
)
ARCHIVES = {
    "sha-3bittestvectors.zip":
        "339454bb4b96e299fefcad403797523f1952462a28d2418c108aea30263643ae",
    "sha-3bytetestvectors.zip":
        "cd07701af2e47f5cc889d642528b4bf11f8b6eb55797c7307a96828ed8d8fc8c",
    "shakebittestvectors.zip":
        "69338cb9cfb1e39b91f54f34bbb82a5d3b0403eb5d77213a669fafed87efebb4",
    "shakebytetestvectors.zip":
        "debfebc3157b3ceea002b84ca38476420389a3bf7e97dc5f53ea4689a16de4c7",
}
PDFS = {
    "ShakeTruncation.pdf":
        "f9a906d5942892990e1ea39e2f8ef589cf8d7d1e27b4d74af807f2f8a75db93a",
    "SHA3-256_Msg5.pdf":
        "06a1166ce3a0a77ebb7a0d360160daecc879a1a556eb020ebfde1ad9404d0829",
}


def require(condition, reason):
    if not condition:
        raise SystemExit(f"verification failed: {reason}")


def sha256(payload):
    return hashlib.sha256(payload).hexdigest()


def verify_source(path, digest):
    require(sha256(path.read_bytes()) == digest, f"source digest for {path.name}")


def checked_bits(value, length):
    """CAVS 19.0 represents partial bytes with the valid low bits."""
    if length == 0:
        require(value in (b"", b"\0"), "unexpected zero-bit placeholder")
        return b""
    require(len(value) == (length + 7) // 8, "inconsistent vector byte count")
    if length % 8:
        require(value[-1] >> (length % 8) == 0, "unused high bits set")
    return value


def records(text):
    require(text.startswith("#  CAVS 19.0"), "unexpected CAVS version")
    sections, cases, current = {}, [], {}
    for line in text.splitlines() + [""]:
        if not line and current:
            cases.append(current)
            current = {}
        elif line.startswith("[") and " = " in line:
            key, value = line[1:-1].split(" = ", 1)
            require(key not in sections, f"duplicate parameter {key}")
            sections[key] = int(value)
        elif line and line[0].isalpha():
            key, value = line.split(" = ", 1)
            require(key not in current, f"duplicate field {key}")
            current[key] = value
    return sections, cases


def truncate_byte_output(output, length):
    result = bytearray(output[:(length + 7) // 8])
    if length % 8:
        result[-1] &= (1 << (length % 8)) - 1
    return bytes(result)


def byte_reference(algorithm, message, output_length):
    name, _, digest_length = ALGORITHMS[algorithm]
    if digest_length:
        return hashlib.new(name.lower(), message).digest()
    stream = hashlib.new(name.replace("SHAKE", "shake_"), message)
    return truncate_byte_output(stream.digest((output_length + 7) // 8),
                                output_length)


def validate_case(case):
    category, algorithm, input_length, output_length, message, output = case
    require(checked_bits(message, input_length) == message, "message encoding")
    require(checked_bits(output, output_length) == output, "output encoding")
    if input_length % 8 == 0:
        require(output == byte_reference(algorithm, message, output_length),
                f"hashlib disagreement in {ALGORITHMS[algorithm][0]}, "
                f"category {category}, input {input_length}, output {output_length}")


def extract_archive(path, source_index):
    shake = path.name.startswith("shake")
    bit_suite = "bittest" in path.name
    cases = []
    with zipfile.ZipFile(path) as archive:
        for algorithm, (name, rate, digest) in enumerate(ALGORITHMS):
            if shake == bool(digest):
                continue
            categories = ("ShortMsg", "LongMsg", "VariableOut") if shake else (
                "ShortMsg", "LongMsg"
            )
            for file_index, kind in enumerate(categories):
                file = name + kind + ".rsp"
                parameters, entries = records(archive.read(file).decode("ascii"))
                if kind == "ShortMsg":
                    stride = 1 if bit_suite else 8
                    stop = (2 if shake else 1) * rate
                    require([int(e["Len"]) for e in entries]
                            == list(range(0, stop + 1, stride)),
                            f"noncontiguous short vectors in {file}")
                if kind == "LongMsg":
                    require(len(entries) == 100, f"long-vector count in {file}")
                    # Straddle the initial jump and sample to the maximum.
                    entries = [entries[i] for i in (0, 1, *range(11, 100, 11))]
                for index, entry in enumerate(entries):
                    if kind == "VariableOut":
                        require(int(entry["COUNT"]) == index,
                                f"discontinuous variable output cases in {file}")
                        input_length = parameters["Input Length"]
                        output_length = int(entry["Outputlen"])
                        require(
                            parameters["Minimum Output Length (bits)"]
                            <= output_length
                            <= parameters["Maximum Output Length (bits)"],
                            f"out-of-range output length in {file}",
                        )
                    else:
                        input_length = int(entry["Len"])
                        output_length = parameters["Outputlen"] if shake else digest
                        if not shake:
                            require(parameters["L"] == digest, f"digest length in {file}")
                    if not bit_suite:
                        require(input_length % 8 == output_length % 8 == 0,
                                f"nonbyte length in {file}")
                    category = source_index * 3 + file_index
                    message = checked_bits(bytes.fromhex(entry["Msg"]), input_length)
                    value = checked_bits(
                        bytes.fromhex(entry["Output" if shake else "MD"]), output_length
                    )
                    case = (category, algorithm, input_length, output_length, message, value)
                    validate_case(case)
                    cases.append(case)
    return cases


def pdf_text(path):
    try:
        from pypdf import PdfReader
    except ImportError as error:
        raise SystemExit("Extracting NIST PDFs requires pypdf") from error
    return "\n".join(page.extract_text() for page in PdfReader(path).pages)


def pdf_hex(text):
    """The PDF page separators are runs of dashes between hexadecimal lines."""
    return bytes.fromhex(re.sub(r"-{10,}", "", text))


def extract_examples(directory):
    truncation = re.sub(r"-{10,}", "", pdf_text(directory / "ShakeTruncation.pdf"))
    pieces = re.split(r"Output length = (\d+)\s+Output val is\s+", truncation)
    lengths = list(map(int, pieces[1::2]))
    require(lengths == list(range(4096, 4087, -1)), "SHAKE truncation PDF lengths")
    cases = []
    for length, payload in zip(lengths, pieces[2::2], strict=True):
        output = checked_bits(pdf_hex(payload), length)
        case = (12, 4, 0, length, b"", output)
        validate_case(case)
        cases.append(case)
    require(cases[0][5][-1] == 0x6f and cases[2][5][-1] == 0x2f,
            "SHAKE PDF low-bit truncation examples")

    sha3 = pdf_text(directory / "SHA3-256_Msg5.pdf")
    message_bits = sha3.split("Msg as bit string")[1].split("About to Absorb")[0]
    bit_values = list(map(int, message_bits.split()))
    require(bit_values == [1, 1, 0, 0, 1], "unexpected SHA3-256 PDF bit order")
    message = bytes([sum(bit << pos for pos, bit in enumerate(bit_values))])
    padded = pdf_hex(sha3.split("Xor'd state (in bytes)")[1].split("Xor'd state (as lanes")[0])
    final_part = sha3.rsplit("After Permutation", 1)[1]
    final = pdf_hex(final_part.split("State (as lanes of integers)")[0])
    digest = pdf_hex(final_part.split("Hash val is")[1])
    require(len(padded) == len(final) == 200 and len(digest) == 32,
            "SHA3-256 PDF state or digest length")
    require(padded[0] == message[0] | (6 << 5) and padded[135] == 128
            and sum(padded[1:]) == 128 and final[:32] == digest,
            "SHA3-256 PDF padding or serialization")
    cases.append((13, 1, 5, 256, message, digest))
    return cases, padded + final


def extract_nist(directory):
    cases = []
    for index, (name, digest) in enumerate(ARCHIVES.items()):
        path = directory / name
        verify_source(path, digest)
        cases.extend(extract_archive(path, index))
    for name, digest in PDFS.items():
        verify_source(directory / name, digest)
    examples, intermediate = extract_examples(directory)
    cases.extend(examples)
    counts = Counter((case[0], case[1]) for case in cases)
    for (category, algorithm), count in sorted(counts.items()):
        print(f"NIST category {category:2} {ALGORITHMS[algorithm][0]:8} {count:4}")
    return encode(cases), intermediate


def local_cases():
    for algorithm, (_, rate, digest) in enumerate(ALGORITHMS):
        rate_bytes = rate // 8
        for input_bytes in (0, 3, rate_bytes - 1, rate_bytes, rate_bytes + 1,
                            3 * rate_bytes + 9):
            message = bytes((index * 151 + (index >> 2) + 37) % 256
                            for index in range(input_bytes))
            lengths = [digest] if digest else [
                0, 8, rate, rate + 8, 3 * rate + 24,
            ]
            for output_length in lengths:
                output = byte_reference(algorithm, message, output_length)
                yield 14, algorithm, 8 * len(message), output_length, message, output


def encode(cases):
    """One u8 category, one u8 algorithm, two LE u32 bit lengths, then bytes."""
    result = bytearray()
    for category, algorithm, input_length, output_length, message, output in cases:
        result.extend(struct.pack("<BBII", category, algorithm, input_length, output_length))
        result.extend(message)
        result.extend(output)
    return bytes(result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nist-dir", type=Path)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()

    local = list(local_cases())
    for case in local:
        validate_case(case)
    require(len(local) == 84, "hashlib case count")
    fixtures = {"hashlib.bin": encode(local)}
    if args.nist_dir:
        vectors, intermediate = extract_nist(args.nist_dir)
        fixtures["nist.bin"] = vectors
        fixtures["nist_sha3_256_5bit_states.bin"] = intermediate
    for name, contents in fixtures.items():
        path = Path(__file__).with_name(name)
        if args.write:
            path.write_bytes(contents)
        require(path.read_bytes() == contents, f"{name} differs from regeneration")
        print(f"{name}: {len(contents)} bytes, SHA-256 {sha256(contents)}")


if __name__ == "__main__":
    main()
