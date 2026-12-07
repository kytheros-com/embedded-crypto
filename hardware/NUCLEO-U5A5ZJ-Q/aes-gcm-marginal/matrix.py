"""Descriptor and endpoint definitions for both marginal evidence ABIs."""

MAX_BYTES = 16384
BASE = (0, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192,
        16352, 16368, 16384)
LENGTHS = tuple(sorted({
    endpoint for n in BASE for endpoint in (n, n + 16, n + 32, 2 * n)
    if endpoint <= MAX_BYTES
}))

SOFTWARE_CASES = ((0, 0, 0, 0, 1),) + tuple(
    (category, n, 0, 0, 1)
    for n in LENGTHS for category in (10, 11, 14, 15, 16, 17)
)
HARDWARE_CASES = ((0, 0, 0, 0),) + tuple(
    (category, n, 0, decrypt)
    for n in LENGTHS for decrypt in (0, 1) for category in (4, 6, 7)
)

SUPERCOP = (128, 2048)


def intervals():
    """Yield metric name and lower/upper payload endpoints in bytes."""
    for n in BASE:
        for name, endpoint in (("D16", n + 16), ("D32", n + 32),
                               ("B", 2 * n)):
            if n < endpoint <= MAX_BYTES:
                yield name, n, endpoint
    yield "C_supercop", *SUPERCOP
