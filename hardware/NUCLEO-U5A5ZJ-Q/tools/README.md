# Board image validation

`firmware.py` inspects an ELF32 ARM executable for the documented
STM32U5A5ZJ Flash and SRAM regions before emitting a 16-byte padded
Flash image and a SHA-256 report. It verifies the vector table, stack
pointer, reset vector, and agreement between Flash sections and load
segments. Unexpected load ranges and initialized SRAM are rejected.
Use `--check` to validate existing output against the exact ELF.

The historical `software` selector checks the ordinary SRAM1
layout. The historical `hardware` selector checks the layout with a
64-byte retained journal. Select by linked memory layout. This utility
does not access a board. Follow the [board guardrails](../FIRMWARE.md)
for any separately authorized deployment.

Run `python3 -B -m unittest -q` in this directory to exercise the
validator's ELF fixtures.
