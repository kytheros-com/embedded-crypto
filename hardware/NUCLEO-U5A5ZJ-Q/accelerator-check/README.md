# STM32U5A5 board accelerator correctness harness

This image exercises the extracted `kytheros_stm32u5` library with
public fixtures at the board's reset clock. It leaves clock tree,
ICACHE, protection and option-byte configuration untouched. It checks
device 0x481, revision X (0x3001), and TZEN clear before using AES or
HASH. It masks interrupts and does not configure DMA. It uses about
48 KiB of caller-owned SRAM1 stack buffers for the maximum-size case.
Use the reset profile with normal SRAM attributes and unaligned
single-word accesses enabled.

AES checks the NIST SP 800-38A §F.1.5 AES-256 ECB example and the
historical NIST CAVP AES-256-GCM cases for empty input and for 13 bytes
of plaintext with 20 bytes of AAD. An altered tag must fail comparison.
Software AES-GCM also supplies an oracle for the byte-offset 1/2/3
buffer cases across full-block and tail boundaries, up to 16,384 bytes.
The fixed key and IV are confined to public correctness fixtures.

HASH checks SHA-256 empty, short and long cases from the historical
CAVP preflight. It compares fragmented byte streams against the
portable SHA-256 implementation through 16,384 bytes. See the
[historical fixture record](https://github.com/kytheros-com/embedded-crypto/blob/eaebc3321ae1591b44dbc998d69a00051495de67/hardware/NUCLEO-U5A5ZJ-Q/hash-sha256-benchmark/README.md)
and the [portable AES fixture provenance](../../../crates/cryptographic_primitives/kytheros_aes/GCM.md).

From this directory:

```sh
cargo build --release --locked
elf=target/thumbv8m.main-none-eabi/release/stm32u5a5-accelerator-check
arm-none-eabi-nm -nCS "$elf"
arm-none-eabi-objdump -dSC "$elf"
python3 -B ../tools/firmware.py software "$elf" target
python3 -B ../tools/firmware.py software "$elf" target --check
```

The image has no retained journal, so the Flash validator selects its
historically named `software` memory profile. The current ELF,
linker layout and result-symbol span must be reviewed before physical
execution. Follow the [board guardrails](../FIRMWARE.md) under separate
authorization. At terminal status inspect the four little-endian
words of the exact ELF symbol containing `CHECK_RESULT`. The first
word is zero before completion, one on success, two on failure, and
three on panic. The remaining words contain a check or peripheral
stage and diagnostic register values. A core fault may leave the
status incomplete. The harness does not emit timing or cryptographic
data. Physical checks of the extracted image remain pending.

## Static verification of the consolidation build

The linked Rust 1.98.1 release harness's 226-byte AES full-block
helper matched the historical optimized benchmark's helper byte for
byte. The successful loop has four input loads, four AES input
writes, bounded status polling, four AES output reads, acknowledgement
and status revalidation, and four destination stores. The helper
saves 36 bytes of registers per invocation. Its loop has no calls,
temporary-buffer initialization, stack accesses, or partial-block
handling. The tail remains outlined. This comparison applies to the
reviewed executables. Poll iterations and peripheral latency affect
cycle counts.

The linked HASH update and finish paths retain credit-gated
readiness checks before writes, the final look-ahead handshake,
partial-word handling, and bounded digest readiness polling. These
checks establish linked code shape. Peripheral correctness and
application-specific code generation require separate verification.
