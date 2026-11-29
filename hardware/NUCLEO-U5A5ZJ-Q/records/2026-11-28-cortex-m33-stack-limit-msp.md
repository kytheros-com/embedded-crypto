# FLT-05-002 — Ordinary checked MSP stack-limit evidence

**Hardware execution date:** 2026-11-28 EST (2026-11-29 UTC)

**Result:** PASS against the unchanged prospective criteria; two independent
physical RESET executions per configuration.

**Scope:** Standalone Platform Integration Layer (PIL) characterization.

## Basis and provenance

The [prospective procedure](../2026-11-29-cortex-m33-stack-limit-msp-procedure.md) defines the criteria used before
physical execution. The [campaign protocol](../stack-limit-campaign/README.md),
[historical Linux static report](../stack-limit-campaign/static-verification.md),
and [test ledger](../test-ledger.md) remain distinct. The implementation
and campaign tooling were committed at
`e37da454712e9f77efde493741985a3c31c04043` on
`hardware/NUCLEO-U5A5ZJ-Q`. The Linux reference build was made earlier
at HEAD `14fa23c12cbd5ce7262e65cab994caf57ccc8ca8` while the new
experiment was uncommitted. Matching source and script digests reconcile
the actual build inputs; the historical report is not retroactively
attributed to the later commit.

Verified SHA-256 identities: Linux reference manifest `dc5a713c24bcf7b3e65f850d39d82ea8271b7274ee5f555cdadbbea02febce96`;
macOS manifest `b154e046dede7524ca165e33958404378b44c1028c71e6cae87edb89671978cf`; physical evidence archive
`98a05124e0875cce03d1e356a70d1cce84a542f03f16a70bed6ac9b9e6cb14e0`; physical `summary.json` `ecfa5cd9c33f6f072e167beedf675bed5939d2748cbd3877c05fea3ad48dc4e7`.
The campaign identity binds the physical evidence to both manifest
digests and all four image digests. The original archives remain with
the operator; all representative diagnostic words are transcribed below.
The campaign completed at `2026-11-29T03:01:26Z`.

Linux host: x86_64, Linux 7.0.0-1018-gcp; Rust/cargo 1.98.1;
Python 3.12.3; GNU Arm binutils 2.42 (`2.42-1ubuntu1+23`).
macOS host: arm64, macOS 27.2.1 (Darwin 27.2.0); Rust/cargo 1.98.1;
Python 3.14.7; GNU Arm binutils 2.47.20260726. The macOS manifest
reports no tracked working-tree changes at the committed revision.
Both manifests have the same campaign-script hashes: `build.py`
`88252dfa3ea190a82f2816dbc00ca7fd5ecc800fb6164d8d4aa8b375e3d075b5` and `runner.py`
`570f80779c1af6a4a08dcfd0f3613e520d0d854426cc98f4d7f2a8b8e677f412`.

The programmer identified NUCLEO-U5A5ZJ-Q, STM32U5A5ZJ device
ID `0x481`, silicon revision X, Cortex-M33 r0p4 (CPUID `410FD214`),
ST-LINK V3J10M3 serial `003800353335511835383531`,
STM32CubeProgrammer 2.24.0, and 1000 kHz campaign SWD. All 35 fields
in each of four predeployment option-byte displays matched the
[original baseline](../stm32u5a5zj-original-option-bytes.txt), including
TZEN=0 and RDP Level 0. Every one of the 120 successful programmer
transcripts reported 3.27 V and empty standard error. All four
programming transcripts report erasure of internal memory sector 0
and successful verification. No failed execution or manual retry was
reported.

### Source-file SHA-256

Every listed digest matches both manifests and the committed
[`stack-limit/`](../stack-limit/) source.

| File, relative to `stack-limit/` | SHA-256 |
|---|---|
| `Cargo.toml` | `1647017e1b92e29ee5cfb1755fac77dec540b1a334309f1a5aaa95b8e2b2b0ea` |
| `Cargo.lock` | `593402f4c23de02a86ec2f01035ad5c855b8902c0a7dfc4a595a52156f76fcc7` |
| `build.rs` | `e03c4bf416547fd9c44ee88628f3b5c8010a3e18a9930c8500f9aeac65f12804` |
| `memory.x` | `75fe1b343070b6e66883fd9f8b552a9c9af5d8e8261bdf38dee83af6cd65c63f` |
| `inspect-elf.py` | `07139a4f43e0ab41b2fa64256d8442dcadaa2e3a42c14f31f6877acf49a33c2d` |
| `src/main.rs` | `e904d650ba33f421e0f58951400924ef6ee5fe732bd0cb528169bed0f87d76f6` |
| `src/transition.s` | `9cecbe72b81b7ffdd98b70173405fc93187299a6c61055beec0f0e4ed7a3e185` |
| `src/probe-msp.s` | `639f003e4cea70ac16699e114e36886f1960d6960399d27d5cd912ac3595cbd6` |
| `src/probe-psp.s` | `5c7e5a88540274c967cdaa09fb1139dce0e8758dc06796a2f1ccd96e35bfbfdc` |

### Build and physical image identities

| Configuration / artifact | Bytes | SHA-256 |
|---|---:|---|
| `002-permissive` Linux ELF | 141,348 | `a846b47bef6d89857a508cea64de0dc830f2be7ffdb1731e29e3ad919cb4f55f` |
| `002-permissive` macOS ELF | 141,360 | `24a6e29df21c580f66b6d7816d8fc904298007cd2244ceca924dbd113183fcf5` |
| `002-permissive` Flash payload, both hosts | 2,460 | `15f2b043f4adceadc9e01f9e77048a81a71daae956ef679ef75f7b1dabe1adfe` |
| `002-permissive` programming image, both hosts | 2,464 | `033a9a7793394c9989ec5896fe783067a5b92827fd7dcda320f694be43b893d6` |
| `002-permissive` physical Flash readback | 2,464 | `033a9a7793394c9989ec5896fe783067a5b92827fd7dcda320f694be43b893d6` |
| `002-restrictive` Linux ELF | 141,548 | `d70997c1d0be6d56aeb566c92485a04ca8d49137c5f64774288c342bab33fd31` |
| `002-restrictive` macOS ELF | 141,560 | `27b9f705312bc0b2ca9a4e7eb08690e82426ccc601fb7431ce47d7e2c72d682c` |
| `002-restrictive` Flash payload, both hosts | 3,532 | `8927358311834630fc2297ac973bcdfd7626545d76ef191287ffb746a446e100` |
| `002-restrictive` programming image, both hosts | 3,536 | `6fe50d6bbbb230da73f02f73604a82c1b6839d502b71991e29715bd853dfa904` |
| `002-restrictive` physical Flash readback | 3,536 | `6fe50d6bbbb230da73f02f73604a82c1b6839d502b71991e29715bd853dfa904` |

The two hosts reproduced byte-identical Flash payloads and programming
images; their complete ELF containers differ. Recomputed macOS
artifact hashes matched the manifest. The supplied ELF load segments
reconstructed the payloads and agreed with independent GNU objcopy
outputs. Inspected vector contents, linked symbols, complete probe
machine-code identity within each pair, `B0C0`/`B040`/`B0C2`
instruction halfwords, `FF` padding, 16-byte image alignment, and
first-Flash-page containment matched the supplied artifacts. The
original Linux and macOS inspection results passed. Each physical
Flash upload was independently hashed and byte-compared to the
corresponding reviewed macOS programming image over its full image
interval.

### Physical collection times

| Event | UTC timestamp |
|---|---|
| `002-permissive` board check | `2026-11-29T02:57:29+00:00` |
| `002-permissive` option-byte display | `2026-11-29T02:57:29+00:00` |
| `002-permissive` programming | `2026-11-29T02:58:32+00:00` |
| `002-permissive` Flash upload | `2026-11-29T02:59:09+00:00` |
| `002-permissive` RESET 1 / LED / collection | `2026-11-29T02:58:42+00:00` / `2026-11-29T02:58:49+00:00` / `2026-11-29T02:58:50+00:00` |
| `002-permissive` RESET 2 / LED / collection | `2026-11-29T02:59:01+00:00` / `2026-11-29T02:59:08+00:00` / `2026-11-29T02:59:09+00:00` |
| `002-restrictive` board check | `2026-11-29T02:59:09+00:00` |
| `002-restrictive` option-byte display | `2026-11-29T02:59:10+00:00` |
| `002-restrictive` programming | `2026-11-29T03:00:49+00:00` |
| `002-restrictive` Flash upload | `2026-11-29T03:01:25+00:00` |
| `002-restrictive` RESET 1 / LED / collection | `2026-11-29T03:00:59+00:00` / `2026-11-29T03:01:06+00:00` / `2026-11-29T03:01:08+00:00` |
| `002-restrictive` RESET 2 / LED / collection | `2026-11-29T03:01:16+00:00` / `2026-11-29T03:01:24+00:00` / `2026-11-29T03:01:25+00:00` |

## Physical observations

Both configurations use privileged Thread mode with MSP and CONTROL=0.
The initial active SP is `0x20003000`. The positive `SUB SP,#256`
at `0x08000314`
reached `0x20002F00`; `ADD SP,#256` at
`0x08000324`
restored `0x20003000`. The next `SUB SP,#264` at
`0x0800033E` targeted `0x20002EF8`; its immediate continuation is
`0x08000340`. The complete probe machine code is byte-identical
between the two configurations.

The permissive `MSPLIM` was `0x20002E00`. Its second subtraction
reached `0x20002EF8`, its second restoration reached
`0x20003000`, and positive, restoration, pre-stimulus, second-operation,
and continuation markers were all one. External ICSR, CFSR, and HFSR
were zero; no exception frame was collected. Its protected
Status=0/Phase=3 is the completed startup state, not a fault-handler
success marker. The operator reported LD1 dark, which is corroborative
rather than sufficient evidence of completion.

The restrictive `MSPLIM` was `0x20002F00`. The first
subtraction reached that limit exactly and was restored. The second
subtraction entered UsageFault IPSR=6, with CFSR=`00100000` (STKOF
only), HFSR=0, ICSR=`00000806`, SHCSR=`00050008`, handler
CONTROL=0, EXC_RETURN=`FFFFFFB8` and a complete
basic frame at `0x20002FE0`. Stacked PC=`0800033E` identifies
the second SUB. Stacked xPSR=`69000000` identifies Thumb Thread
execution without alignment padding. Handler-entry MSP was
`0x20002FE0`. The continuation markers
remained zero; the operator reported repeating three slow green LD1
flashes. No HardFault escalation appeared.

Each run contained 99 words in the permissive
configuration and 107 in the restrictive configuration: 70 protected,
16 user, four guards, one sentinel, one CCR, one ICSR, three SCB, two
raw FAR, one CPUID, and eight direct frame words only when restrictive.
The two runs of each configuration reproduced every word exactly:
zero differences in 99 or 107 address-level comparisons. Thus this
record contains 412 observed words and 206 repeat comparisons; the
two FLT-05 records together contain 824 observations and 412
comparisons.

### `002-permissive`: complete representative capture

The following unsigned 32-bit words are indexed from each stated base;
word *i* is at base + 4*i. They were independently decoded from the
run-1 raw STM32CubeProgrammer transcript. Run 2 reproduced every listed
word at the same address exactly, including incidental raw FAR values.

**Protected record at `0x20002004` (70 words):**

```text
00:00000000 01:00000003 02:00000003 03:00000000
04:00000000 05:20003000 06:00000000 07:00000000
08:00000201 09:00000201 10:20002E00 11:20001E00
12:00000800 13:00000000 14:00000005 15:00000044
16:00000000 17:08000006 18:08001FE1 19:20001003
20:20001FE1 21:20002001 22:20002FE1 23:00000000
24:00000000 25:00050000 26:00000000 27:00000000
28:00000000 29:00000000 30:08000314 31:08000324
32:0800033E 33:08000340 34:00000000 35:00000000
36:00000000 37:A5C35A3C 38:00000000 39:00000000
40:00000000 41:00000000 42:00000000 43:00000000
44:00000000 45:00000000 46:00000000 47:00000000
48:00000000 49:00000000 50:00000000 51:00000000
52:00000000 53:00000000 54:00000000 55:00000000
56:00000000 57:00000000 58:00000000 59:00000000
60:00000000 61:00000000 62:00000000 63:00000000
64:00000000 65:00000000 66:00000000 67:00000000
68:00000000 69:00000000
```

**User record at `0x20001000` (16 words):**

```text
00:A6074B19 01:20003000 02:20002F00 03:20003000
04:20002EF8 05:00000001 06:00000001 07:00000001
08:20002EF8 09:20003000 10:00000001 11:00000001
12:00000000 13:5A3CA5C3 14:00000000 15:00000000
```

No exception frame was expected or read in this permissive run.

External reads in order: protected sentinel at `0x20002000` =
`A5C35A3C`; guards at `0x20001EF0`, `0x20001F00`,
`0x20002EF0`, `0x20002F00` =
`13579BDF/13579BDF/13579BDF/13579BDF`; CCR=`00000201`;
ICSR=`00000000`; SHCSR/CFSR/HFSR =
`00050000/00000000/00000000`; raw external MMFAR/BFAR =
`2000102C/2000102C`; CPUID=`410FD214`.
The permissive protected record's
MMFAR/BFAR words are `00000000/00000000`.
MMARVALID and BFARVALID are clear; neither internal nor external raw
FAR content is interpreted as an attributed fault address.

### `002-restrictive`: complete representative capture

The following unsigned 32-bit words are indexed from each stated base;
word *i* is at base + 4*i. They were independently decoded from the
run-1 raw STM32CubeProgrammer transcript. Run 2 reproduced every listed
word at the same address exactly, including incidental raw FAR values.

**Protected record at `0x20002004` (70 words):**

```text
00:00000001 01:00000004 02:00000004 03:00000000
04:00000000 05:20003000 06:00000000 07:00000000
08:00000201 09:00000201 10:20002F00 11:20001E00
12:00000800 13:00000000 14:00000005 15:00000044
16:00000000 17:08000006 18:08001FE1 19:20001003
20:20001FE1 21:20002001 22:20002FE1 23:00000000
24:00000000 25:00050000 26:00000000 27:00000000
28:00000000 29:00000000 30:08000314 31:08000324
32:0800033E 33:08000340 34:0000B0C0 35:0000B040
36:0000B0C2 37:A5C35A3C 38:A5C35A3C 39:00000006
40:00000000 41:20002FE0 42:20002FE0 43:20002000
44:20002F00 45:20001E00 46:FFFFFFB8 47:00000000
48:00000000 49:00000000 50:00000806 51:00050008
52:00100000 53:00000000 54:E000ED34 55:E000ED38
56:00000001 57:00000000 58:00000000 59:20003000
60:00000201 61:20001E00 62:20002F00 63:0800033E
64:69000000 65:13579BDF 66:13579BDF 67:13579BDF
68:13579BDF 69:00000000
```

**User record at `0x20001000` (16 words):**

```text
00:A6074B19 01:20003000 02:20002F00 03:20003000
04:20002EF8 05:00000001 06:00000001 07:00000001
08:00000000 09:00000000 10:00000000 11:00000000
12:00000000 13:5A3CA5C3 14:00000000 15:00000000
```

**Direct physical basic frame at `0x20002FE0` (8 words,
R0/R1/R2/R3/R12/LR/PC/xPSR):**

```text
00:00000000 01:00000000 02:20003000 03:00000201
04:20001E00 05:20002F00 06:0800033E 07:69000000
```

These eight direct physical words equal protected record words 57–64 in
both RESET executions. The frame was collected independently after the
handler had stopped; it is not inferred from the protected copy alone.

External reads in order: protected sentinel at `0x20002000` =
`A5C35A3C`; guards at `0x20001EF0`, `0x20001F00`,
`0x20002EF0`, `0x20002F00` =
`13579BDF/13579BDF/13579BDF/13579BDF`; CCR=`00000201`;
ICSR=`00000806`; SHCSR/CFSR/HFSR =
`00050008/00100000/00000000`; raw external MMFAR/BFAR =
`E000E010/E000E010`; CPUID=`410FD214`.
The restrictive protected record's
MMFAR/BFAR words are `E000ED34/E000ED38`.
MMARVALID and BFARVALID are clear; neither internal nor external raw
FAR content is interpreted as an attributed fault address.

## Reconciliation and interpretation

Both positive controls reached the restrictive limit exactly without
STKOF. The permissive control then reached `0x20002EF8` and
restored SP. In the restrictive configuration, STKOF, the original
Thread context in the basic frame, the frame at `0x20002FE0`,
and the adjacent faulting PC collectively support ARM-ARM DDI0553B.z
§B3.21 and §§E2.1.356/E2.1.12: this selected checked ordinary SP
update did not install its below-limit target. The experiment does
not directly observe an internal processor assignment step.

Ordinary hardware exception stacking remained possible after this
instruction-induced fault. This is especially useful evidence because both the interrupted Thread and the exception handler used MSP: the basic frame and subsequent handler software stack occupied the same MSP reserve, without violating MSPLIM.
The directly read frame and protected frame copy agreed twice. The
intended optimized handler-path calculation in the historical static
report is 96 bytes including the 32-byte basic frame, reaching
`20002FA0` and leaving 160 bytes above restrictive MSPLIM=`20002F00`;
it is not a runtime high-water or arbitrary-fault bound.

All eight executions across FLT-05-001–002 externally read
CCR=`00000201`, agreeing with each protected startup CCR capture.
Bit 9 was one and STKOFHFNMIGN bit 10 was zero. This tested processor
agrees with ARM-ARM DDI0553B.z §D1.2.9 (bit 9 RES1) and disagrees
with PM0264 Rev. 8 §4.3.9, printed p. 198 (bit 9 RES0). See the
[hardware-reference discrepancy note](../2026-11-29-ccr-bit9-reference-discrepancy.md).
Bit 9 is reserved, not a software-configurable STKALIGN control; no
write to that bit was tested or recommended. This is a measured result
for STM32U5A5ZJ revision X, Cortex-M33 r0p4, CPUID `410FD214`, in
the recorded reset and firmware configuration, not a claim about all
Cortex-M33 implementations or STM32 revisions.

All four selected guard words retained `13579BDF` and the protected
sentinel retained `A5C35A3C` in all eight executions. These selected
locations show no observed change; they do not prove all memory was
unchanged. Stack-limit registers check selected SP updates; they are
not general memory-access boundaries. MPU protection remains necessary
for memory-access isolation. The STKOF syndrome leaves MMARVALID and
BFARVALID clear. Internal and external raw FAR values are retained
above, but neither validity nor attribution follows from their
plausibility or repeatability. The original FLT-04
[fault-address constraint](2026-11-28-cortex-m33-fault-escalation-mem.md)
continues to apply.

## Limits

The result covers controlled ordinary, register-only `SUB SP`
operations, not stack-writing PUSH/STM or other SP updates. It does not
characterize limit violation during hardware exception stacking,
corrupt or incomplete frames, unstacking, nested faults, faults during
handling, lockup, or general recovery. TrustZone was disabled;
MPU_CTRL.HFNMIENA and CCR.STKOFHFNMIGN were clear. No HardFault
handler containment or production security-isolation claim follows.
The physical RESET confirmations and LED observations are operator
reports. Option bytes were measured before each deployment, not after
the final execution. Flash readbacks cover the programming-image
intervals, not whole erased pages; recovery-image availability was
not independently established. There is no FIPS validation claim.
