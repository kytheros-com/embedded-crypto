# Benchmark run evidence

Create one subdirectory per authorized run, named by UTC date and run
identifier. Retain the operator notes, programmer transcript,
read-only option-byte comparison, reviewed ELF/build metadata and
SHA-256, raw `results.bin` and its SHA-256, and derived `results.csv`.
Identify hardware reset method, board/silicon ID, tool version, SWD
settings, whether a debugger attached during sampling, and any observed
faults or retries. Keep any partial or failed capture separate and
label it. Keep factory backups and full SRAM captures outside these
records. The expected SRAM read interval is the results symbol only.

No board runs are recorded here.
