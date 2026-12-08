# CCR bit 9: manual discrepancy and measured STM32U5A5ZJ behavior

**Status:** Source discrepancy confirmed; behavior measured in FLT-05-001–002.

**Hardware execution:** 2026-11-28 EST (2026-11-29 UTC).

## Published descriptions

The local [reference catalogue](references.md) identifies the exact
editions. ARM-ARM DDI0553B.z §D1.2.9, printed p. 1473, defines CCR
bit 9 as **reserved, RES1**, so it architecturally reads as one. The
neighboring bit 10 is STKOFHFNMIGN, which controls whether stack-limit
faults are ignored
at requested priorities below zero. ST PM0264 Rev. 8 §4.3.9,
printed p. 198, instead describes bit 9 as **reserved, RES0**. The
two descriptions conflict. Bit 9 is not a software-configurable
STKALIGN bit in the cited Armv8-M register definition.

| Reference | CCR bit 9 | CCR bit 10 |
|---|---|---|
| ARM-ARM DDI0553B.z §D1.2.9, p. 1473 | Reserved, RES1 | STKOFHFNMIGN |
| PM0264 Rev. 8 §4.3.9, p. 198 | Reserved, RES0 | STKOFHFNMIGN |

## Physical resolution for this target

In each of eight independently confirmed physical RESET executions,
the external SWD CCR read was `0x00000201`. The protected startup
capture and its postconfiguration CCR readback agreed with that
external value each time. Bit 9 was therefore observed as one;
STKOFHFNMIGN bit 10 was zero. The measured value agrees with the Arm
description and disagrees with PM0264 Rev. 8's bit-9 RES0 description.
See the complete [PSP](records/2026-11-28-cortex-m33-stack-limit-psp.md)
and [MSP](records/2026-11-28-cortex-m33-stack-limit-msp.md) physical
records, including raw diagnostic words, evidence identities, and
repeat comparisons.

This result applies to the tested STM32U5A5ZJ silicon revision X,
Cortex-M33 r0p4 (CPUID `0x410FD214`), TZEN=0 configuration and
recorded reset conditions. It does not establish behavior for every
Cortex-M33 implementation or STM32 revision. No vendor correction or
acknowledgment is known from this campaign. The experiment did not
write CCR bit 9 and provides no reason to recommend writing it.

The prospective FLT-05 procedures described RES1 alongside required
eight-byte exception-frame alignment. That wording refers to the
fixed architectural alignment behavior; it does not make bit 9 a
software setting. Their acceptance criteria and the historical
static-verification report remain unchanged.

For future Platform Integration Layer (PIL) implementation work,
prefer architecturally named register definitions and explicit
readback checks over an assumption drawn from inconsistent manuals.
This is an engineering design consideration, not authorization to
change production code or the existing operational fault policy.
