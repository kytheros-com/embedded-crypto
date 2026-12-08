"""Verify and reproduce Keccak-f[1600] host test fixtures using Python 3.

Run without arguments to check generated mathematical fixtures against disk.
Pass --write to replace them. Supply --xkcp with the original published
artifact to verify or extract its canonical binary fixture as well.
"""

import argparse
import hashlib
import re
from pathlib import Path

WIDTH_IN_BITS = 1600
ROW_LEN_IN_BYTES = WIDTH_IN_BITS // 8
# FIPS 202 Table 2 in ascending y, then ascending x, before reduction.
FIPS_RHO_IN_BITS = (
    0, 1, 190, 28, 91, 36, 300, 6, 55, 276, 3, 10, 171, 153, 231,
    105, 45, 15, 21, 136, 210, 66, 253, 120, 78,
)
XKCP_SHA256 = "db0947545a5d91c20b2105aac75fac430deafe0ccaecb660af60044244df30d4"


def require(condition, reason):
    """Keep verification active even when Python assertions are disabled."""
    if not condition:
        raise SystemExit(f"verification failed: {reason}")


def rho_offsets():
    """Check the order of M on a basis and generate its orbit through (1,0)."""
    def advance(x, y):
        return y, (2 * x + 3 * y) % 5

    def power_on_basis(exponent):
        basis = [(1, 0), (0, 1)]
        for _ in range(exponent):
            basis = [advance(*vector) for vector in basis]
        return basis

    identity = [(1, 0), (0, 1)]
    require(all((x*x + 2*x + 3) % 5 for x in range(5)), "q has a root")
    require(power_on_basis(24) == identity, "M^24 != I")
    for exponent in (12, 8):
        require(power_on_basis(exponent) != identity, f"M^{exponent} == I")
    offsets = [None] * 25
    offsets[0] = 0
    x, y = 1, 0
    for t in range(24):
        index = x + 5*y
        require(offsets[index] is None, f"rho repeats at {(x, y)}")
        offsets[index] = ((t + 1) * (t + 2) // 2) % 64
        x, y = advance(x, y)
    require((x, y) == (1, 0), "rho orbit does not close")
    require(offsets == [r % 64 for r in FIPS_RHO_IN_BITS], "FIPS rho offsets")
    print("rho: q irreducible, M order 24, all 24 nonzero vectors visited")
    return offsets


def polynomial_remainder(value, modulus):
    """Binary long division. The highest set bit gives the degree."""
    while value.bit_length() >= modulus.bit_length():
        value ^= modulus << (value.bit_length() - modulus.bit_length())
    return value


def fips_rc(t):
    """FIPS 202 Algorithm 5 with explicit bit sequence coordinates."""
    register = [1] + [0] * 7
    for _ in range(t % 255):
        register = [0] + register
        for tap in (0, 4, 5, 6):
            register[tap] ^= register[8]
        register.pop()
    return register[0]


def round_constants():
    """Check the powers directly, then enumerate the register recurrence."""
    p = 0x171
    for exponent, expected in ((15, 0xC1), (51, 0x4D), (85, 0xDB), (255, 1)):
        require(polynomial_remainder(1 << exponent, p) == expected,
                f"polynomial residue for X^{exponent}")
    register = 1
    orbit = []
    for _ in range(255):
        orbit.append(register)
        register = (register << 1) ^ (p if register & 0x80 else 0)
    require(set(orbit) == set(range(1, 256)) and register == 1, "LFSR period")
    rc = [polynomial_remainder(1 << t, p) & 1 for t in range(255)]
    require(rc == [word & 1 for word in orbit], "LFSR constant coefficient")
    require(rc == [fips_rc(t) for t in range(255)], "FIPS 202 Algorithm 5")
    positions = [(1 << j) - 1 for j in range(7)]
    mask = sum(1 << z for z in positions)
    constants = [
        sum(rc[7*i + j] << z for j, z in enumerate(positions))
        for i in range(24)
    ]
    require(all(c and c & mask == c for c in constants), "iota constant mask")
    require(constants[5] == constants[22] == 0x0000000080000001
            and constants[6] == constants[20] == 0x8000000080008081
            and len(set(constants)) == 22, "iota repetitions")
    print("iota: four polynomial residues, period 255, 24 constants (22 distinct)")
    return constants


def bit_index(x, y, z):
    return 64 * ((x % 5) + 5 * (y % 5)) + z % 64


def linear_matrix(offsets):
    """Each row lists the eleven input bits XORed into one output bit."""
    rows = [0] * WIDTH_IN_BITS
    column_weights = [0] * WIDTH_IN_BITS
    for y in range(5):
        for x in range(5):
            for z in range(64):
                output = bit_index(y, 2*x + 3*y, z + offsets[x + 5*y])
                inputs = [bit_index(x, y, z)]
                inputs.extend(bit_index(x - 1, t, z) for t in range(5))
                inputs.extend(bit_index(x + 1, t, z - 1) for t in range(5))
                require(rows[output] == 0, f"duplicate matrix row {output}")
                for column in inputs:
                    rows[output] ^= 1 << column
                    column_weights[column] += 1
    weights = [row.bit_count() for row in rows]
    require(weights == column_weights == [11] * WIDTH_IN_BITS,
            "matrix row and column weights")
    require(sum(weights) == 17600, "matrix total weight")
    require(all(row.bit_length() <= WIDTH_IN_BITS for row in rows),
            "matrix row width")
    return rows


def multiply(left, right):
    """Explicit GF(2) matrix product by XOR of selected rows of right."""
    product = []
    for mask in left:
        row = 0
        while mask:
            bit = mask & -mask
            row ^= right[bit.bit_length() - 1]
            mask ^= bit
        product.append(row)
    return product


def invert(rows):
    """Gauss–Jordan elimination on [H | I], with H in the low bits."""
    identity = [1 << i for i in range(WIDTH_IN_BITS)]
    augmented = [row | (unit << WIDTH_IN_BITS)
                 for row, unit in zip(rows, identity)]
    for column, unit in enumerate(identity):
        pivot = next((i for i in range(column, WIDTH_IN_BITS)
                      if augmented[i] & unit), None)
        require(pivot is not None, f"H has no pivot at column {column}")
        augmented[column], augmented[pivot] = augmented[pivot], augmented[column]
        for i, row in enumerate(augmented):
            if i != column and row & unit:
                augmented[i] ^= augmented[column]
    mask = (1 << WIDTH_IN_BITS) - 1
    require([row & mask for row in augmented] == identity, "reduced left block")
    inverse = [row >> WIDTH_IN_BITS for row in augmented]
    require(multiply(rows, inverse) == identity, "H*G != I")
    require(multiply(inverse, rows) == identity, "G*H != I")
    print("H: 1600 x 1600, rank 1600, row/column weights 11, 17600 entries;"
          " H*G = G*H = I")
    return inverse


def xkcp_fixture(path, offsets, constants):
    """Extract only numerical data, checking the two original encodings."""
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == XKCP_SHA256, "XKCP source hash")
    source = raw.decode("ascii")
    require([int(v, 16) for v in re.findall(r"^RC\[.*? = (\w+)$", source, re.M)]
            == constants, "XKCP round constants")
    require([int(v) for v in re.findall(r"^RhoOffset.*? =\s*(\d+)$", source, re.M)]
            == offsets, "XKCP rotation offsets")
    examples = source.split("+++ Example ")[1:]
    require(len(examples) == 2, "XKCP example count")
    fixture = bytearray()
    previous = bytes(ROW_LEN_IN_BYTES)
    for example in examples:
        initial = bytes.fromhex(example.split("Input of permutation:\n")[1]
                                .splitlines()[0])
        final = bytes.fromhex(example.split("State after permutation:\n")[1]
                              .splitlines()[0])
        require(len(final) == ROW_LEN_IN_BYTES and initial == previous,
                "XKCP input/output chain")
        fixture.extend(initial)
        rounds = re.split(r"--- Round (\d+) ---", example)
        require(rounds[1::2] == [str(i) for i in range(24)], "XKCP round indices")
        for stages in rounds[2::2]:
            for step in ("theta", "rho", "pi", "chi", "iota"):
                lines = stages.split(f"After {step}:\n")[1].splitlines()[:5]
                require(all(re.fullmatch(r"(?:[0-9A-F]{16} ){4}[0-9A-F]{16}", line)
                            for line in lines), f"XKCP {step} lane encoding")
                words = " ".join(lines).split()
                require(len(words) == 25, f"XKCP {step} lane count")
                fixture.extend(b"".join(int(word, 16).to_bytes(8, "little")
                                        for word in words))
        require(fixture[-ROW_LEN_IN_BYTES:] == final, "XKCP final encoding")
        fixture.extend(final)
        previous = final
    require(len(fixture) == 48800, "XKCP fixture size")
    return bytes(fixture)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--xkcp", type=Path)
    args = parser.parse_args()
    offsets = rho_offsets()
    constants = round_constants()
    inverse = invert(linear_matrix(offsets))
    inverse_bytes = b"".join(row.to_bytes(ROW_LEN_IN_BYTES, "little")
                             for row in inverse)
    require(len(inverse_bytes) == 320000, "inverse fixture size")
    constant_bytes = bytes(offsets) + b"".join(c.to_bytes(8, "little")
                                               for c in constants)
    fixtures = {"linear_inverse.bin": inverse_bytes,
                "constants.bin": constant_bytes}
    if args.xkcp:
        fixtures["xkcp_intermediate.bin"] = xkcp_fixture(args.xkcp, offsets, constants)
    for filename, data in fixtures.items():
        path = Path(__file__).with_name(filename)
        if args.write:
            path.write_bytes(data)
        require(path.read_bytes() == data, f"{filename} differs from regeneration")
        print(f"{filename}: {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
