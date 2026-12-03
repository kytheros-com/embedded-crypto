# STM32U5A5 SRAM1 execution counter

## Hardware and startup basis

These references were inspected locally under `~/Hardware_Manuals`.
Use the [board inventory](../README.md), [reference catalog](../references.md),
and [firmware recovery procedure](../FIRMWARE.md) to match the board
and silicon revision before any physical validation.

| Reference | Retention or startup rule |
| --- | --- |
| RM0456 Rev. 7 §6.3.1, Tables 45–46 and Figure 22 | SRAM1 is the contiguous 768 KiB range starting at `0x20000000` on STM32U5A5. The final 64 bytes remain in SRAM1. Main SRAMs have configurable erasure on system reset. |
| DS13543 Rev. 3 §3.5 and RM0456 §§6.3.1–6.3.2 | SRAM1 consists of twelve 64 KiB blocks. System SRAM ECC applies to SRAM2, SRAM3, and backup SRAM as configured. SRAM1 has no ECC initialization requirement before its words can be sampled. |
| RM0456 §§7.9.13 and 11.3.2 | NRST and AIRCR.SYSRESETREQ are system resets. With stable power and `FLASH_OPTR.SRAM_RST=1`, system reset does not erase SRAM1, SRAM3, SRAM4 or SRAM5. A zero bit selects erasure. SRAM2 follows `SRAM2_RST` separately, and backup SRAM follows its own power and backup-domain rules. Only SRAM1 is used here. |
| RM0456 §§6.4 and 11.3.1–11.3.3, DS13543 Table 10 | Loss of power, brownout and wake from an unqualified low-power state are outside the retention contract. SRAM1 may be powered down in Stop modes and does not support Standby retention. Option reload and watchdog resets are outside this experiment's warm-reset qualification even when the hardware might preserve SRAM. |
| RM0456 §11.8.50 | `RCC_CSR` reset flags are sticky until `RMVF`. Save the full word before clearing. Continuation is qualified only for PINRSTF or SFTRSTF, without BORRSTF, OBLRSTF, LPWRRSTF, IWDGRSTF or WWDGRSTF. Flags can coexist and are not independent proof of the operator action. |
| ES0553 Rev. 6 Table 2 and §2.2.11 | Revision X is `REV_ID=0x3001`. The ECC event-reporting erratum applies to ECC-protected SRAM and does not supply SRAM1 retention assurance. No SRAM1 warm-retention workaround for revision X is listed. |

The recorded board options already show `TZEN=0` and `SRAM_RST=1`.
Firmware checks the live options without changing them. A conflicting
configuration fails before journal access or performance measurements.
The experiment uses neither backup storage nor Flash writes. Actual
retention under NRST and SYSRESETREQ remains pending board execution.

The pinned `cortex-m-rt` 0.7.7 reset handler sets VTOR, calls the
default pre-init hook, clears `[__sbss, __ebss)`, and copies initialized
data from `__sidata` into `[__sdata, __edata)`. The build uses neither
the runtime's optional whole-RAM zeroing nor stack painting. The
linker reduces ordinary RAM by 64 bytes and reserves that range with
an eight-byte-aligned `.noinit.counter (NOLOAD)` output section.
Linker location-counter allocation keeps the section independent of
input-section garbage collection. The stack starts at the reservation
boundary and grows toward ordinary RAM. The runtime's heap anchor is
below that boundary, and this allocation-free image has no heap.
See the [linked layout inspection](static-verification.md).

## Journal protocol and limits

Each slot is 32 bytes and all accesses are aligned 32-bit little-endian
words. Slot 0 precedes slot 1. The magic bytes are ASCII `FEXE`.

| Word | Contents |
| --- | --- |
| 0 | Commit marker and magic. Zero while writing. |
| 1 | Layout version, 1 |
| 2–3 | Nonzero 64-bit sequence, low word then high word |
| 4–5 | Bitwise complement of each sequence word |
| 6 | Reserved, zero |
| 7 | CRC-32/ISO-HDLC over words 0–6 in address order, with the final magic |

Both slots are checked independently. Two valid slots must have
adjacent sequences. Equality, a gap, or attempted modular ordering
is indeterminate. With one valid slot the result is `recovered`,
including the first warm reset after initialization. With neither
valid, the next value is 1 and the state is `new`. Valid retained
slots on an unqualified reset are left intact and the benchmark
publishes a failure instead of treating them as warm-reset evidence.
A missing reset cause is also a failure. After `u64::MAX`, an attempt
to continue fails with the last committed state intact.

The sole writer is the reset entry with configurable interrupts
masked. It invalidates the destination marker, executes DSB, writes
the remaining seven words, executes DSB, commits `FEXE`, and executes
DSB again before returning the execution identifier. The previous
valid slot is untouched. Each phase uses volatile SRAM word
accesses through the linker address. The small platform binding is
the only new unsafe access. It relies on aligned, accessible,
non-ECC SRAM outside Rust allocations and on the section bounds
verified in the release ELF.

The logical interruption tests apply every prefix of this write
sequence. The physical model assumes the earlier DSB-completed writes
reach retained SRAM and the previously committed slot is undisturbed.
A reset overlapping an individual word store, electrical disturbance,
or bus or SRAM failure is not a transactional operation. The
magic, complement, reserved field and CRC detect many corrupted or
incomplete states. A CRC can collide and provides no adversarial
authentication. Physical retention and the behavior of a reset
overlapping a write have not been measured.

A reset before commit can retry the same next value. A reset after
commit and before DONE can create a gap between successful captures.
An execution sequence does not identify captures globally, establish
continuity across a power transition, or prove that a prior sequence
reached DONE. The host UUID is separate. Two invalid slots can
reinitialize the device sequence even when the power supply
remained active.

## Human-operated validation

1. Use a board already running the separately reviewed ABI v2 image.
   This validation procedure performs no programming. Compare the
   build manifest and ELF digest against the reviewed copy, record
   the board and silicon identity, and read the option bytes against
   the existing baseline without altering them. If deployment is
   still pending, use the board firmware procedure as a separate
   human review and provisioning activity.
2. Keep power continuously applied through all three executions.
   Start with an observed first execution with uninitialized slots.
   Wait for the LD1 success heartbeat after the startup and LD2
   sequence. Attach SWD in Hot Plug mode after completion. Read only
   the full `FAST_AES_RESULTS` span for the exact ELF. Store the
   untouched binary, its SHA-256, the build manifest and transcript,
   and a new capture UUID in a new run directory. Decode to a new
   CSV. Expect sequence 1 and state `new`. If the image has run
   before and slots are already valid, record that first-boot
   initialization was not witnessed. Do not clear SRAM to force it.
3. Disconnect SWD. Press and release physical NRST once while keeping
   power applied. Wait for a new startup sequence and success
   heartbeat. Repeat the capture in another directory with another
   UUID. Expect PINRSTF and no excluded warm-reset flags, sequence
   2, and state `recovered` because only the first slot was valid.
4. Repeat the physical NRST and capture with a third UUID. Expect
   sequence 3 and state `continued`. Check all three have the same
   build ID, DONE, the full correctness mask, valid clock evidence
   and 203 records accepted by the decoder. Preserve every raw
   capture, including failed or incomplete runs.
5. If a later run yields `new` and sequence 1, both slots failed
   validation. Capture and record the reset flags and power history
   and treat this as a break in sequence continuity. This alone
   cannot distinguish erase, lost retention, or corruption. A
   failure terminal state also requires preserving raw evidence.

Optional SYSRESETREQ testing is separate. On an already reviewed
setup, have the operator issue an actual system reset through a
supported debugger action that explicitly asserts AIRCR.SYSRESETREQ.
A core-only restart is unsuitable. Leave the target free-running
during sampling, then use the same capture procedure. Expect SFTRSTF,
a qualified warm reset, the next sequence, and the same build ID.
Neither the NRST sequence nor the optional software-reset test
requires a deliberate power interruption.
