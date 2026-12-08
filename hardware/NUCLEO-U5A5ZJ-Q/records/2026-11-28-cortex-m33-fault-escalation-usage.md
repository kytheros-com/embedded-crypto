# FLT-04-001 — UsageFault escalation evidence

**Hardware execution date:** 2026-11-28 EST (2026-11-29 UTC)  
**Result:** PASS against the committed prospective criteria; two independent physical RESET executions per configuration  
**Scope:** Standalone Platform Integration Layer (PIL) characterization

## Basis and provenance

The [prospective procedure](../2026-11-28-cortex-m33-fault-escalation-usage-procedure.md) supplies the acceptance criteria; this completed record does not revise them. The [campaign protocol](../fault-escalation-campaign/README.md), [historical Linux static report](../fault-escalation-campaign/static-verification.md), and [test ledger](../test-ledger.md) are distinct records. The deployed implementation and tooling were committed at `5273a96786932800a9a7418ee72d4e55caf97d6f` on `hardware/NUCLEO-U5A5ZJ-Q`. The Linux reference was built earlier at HEAD `899ad5536b9ecb99adcb76b1d0e4d7ae2f6b15ac` while this experiment was uncommitted. Matching source digests reconcile the build inputs; the static report retains its original provenance.

The independently verified SHA-256 values are: Linux manifest `bf135f515d818f19eb37ebe4aff91f3aceaf345acafb7d912bdfd3f12167d71a`; macOS manifest `941341684ca74293aedbdecc0075c1d3a8494b60ab5252ae925553f8723016fc`; physical archive `99670e47312d74080df037147a7ae081ade7236dc3e30c6b73131661f71c0edb`; and physical `summary.json` `bd3e4e56807baa799526caa9040aa83148233415a6bee13282068eb2e54f6a1e`. The campaign identity binds the physical evidence to both manifests and all four image hashes. The operator holds the original archives; complete diagnostic words are transcribed below.

Linux: x86_64, Linux 7.0.0-1018-gcp, rustc/cargo 1.98.1, Python 3.12.3, GNU Arm binutils 2.42 (`2.42-1ubuntu1+23`). macOS: arm64, macOS 27.2.1 (Darwin 27.2.0), rustc/cargo 1.98.1, Python 3.14.7, GNU Arm binutils 2.47.20260726. The macOS manifest reports a clean tracked working tree at the committed revision. Both manifests record the same campaign-script SHA-256 values: `build.py` `425b956853739e58e99df06d15f5a3ddd120a8a2677c3d1fe3459c40e4c2150d` and `runner.py` `c248e36c11876cd80e4301c1225477d40ada8a0ed101b0d151aad65b5a6e8460`.

The board-info transcripts identify NUCLEO-U5A5ZJ-Q, STM32U5A5ZJ device ID `0x481`, revision X, 4 MiB NVM, Cortex-M33 r0p4 (`CPUID=410FD214`), ST-LINK V3J10M3 serial `003800353335511835383531`, STM32CubeProgrammer 2.24.0, and 1000 kHz SWD. Each of four predeployment displays matched all 35 fields in the [original option-byte baseline](../stm32u5a5zj-original-option-bytes.txt), including RDP Level 0 and TZEN=0. Voltage was reported as 3.27 V in 83 transcripts and 3.28 V in `002-enabled` run 1’s user-record read.

### Source-file SHA-256

The source tree is [`fault-escalation/`](../fault-escalation/). Every listed digest matches both manifests and the committed source.

| File (relative to source tree) | SHA-256 |
|---|---|
| `Cargo.toml` | `497da7531f1c8fe88a085e798487b703465413016aead619b6928894abcfea21` |
| `Cargo.lock` | `99dc1018a664fdf258aede0521e8d75754ceb54ede067cdef00da6a53e6fbec7` |
| `build.rs` | `e03c4bf416547fd9c44ee88628f3b5c8010a3e18a9930c8500f9aeac65f12804` |
| `memory.x` | `2f8e89e9efc0b6e9255535fce0dd0d305041170e2557acaf7f690afa83ed87a5` |
| `inspect-elf.py` | `655c0f8d38b1efedc27ede9f7dd735445a45c7515f03cbd7f9869318b6d1023d` |
| `src/main.rs` | `19d3fbebb6ff0bc8d215ca532c6fc7b976be1d585b7575fe3f08973adda3699f` |
| `src/transition.s` | `65b2d7c6eeb40f3db19426d30c693ddc278629b2acacbbbe7cc3f152fbd8048b` |
| `src/probe-mem.s` | `bf05ca50dc9ca0b92853dc79c821efc5aacff3e03cc0015fbe7f56f6152ae83d` |
| `src/probe-usage.s` | `a49f1b42356af3ee725565bfe7595bc795cd5335c3ec6179d6b5c9f57e79511d` |

### Artifact identities and static checks

| Configuration / artifact | Bytes | SHA-256 |
|---|---:|---|
| `001-enabled` Linux ELF | 141,616 | `0d44767fa6139610c4d4859f054647f73bd18b0a7217280c5376c2bab2b3f4ef` |
| `001-enabled` macOS ELF | 141,628 | `7e2f1acd661d46a8aa00102458d540539a16533ec6d95b6c661289264304c342` |
| `001-enabled` payload, both hosts | 3,124 | `1d556b8d7bba9cddc91b03fbcb6260c632ccb6c5a1e939d1b30108ea1d3fa5cc` |
| `001-enabled` programming image, both hosts | 3,136 | `6442c9314879ff91e51cdfe94a2bab95911c58f2dbb9356ea02d230af99264d6` |
| `001-enabled` physical Flash readback | 3,136 | `6442c9314879ff91e51cdfe94a2bab95911c58f2dbb9356ea02d230af99264d6` |
| `001-disabled` Linux ELF | 141,604 | `90b6f5082be72877e5376dfd0e4d52a001b34c7820c0fc7d6243eb9fbf08a0a7` |
| `001-disabled` macOS ELF | 141,628 | `9a743fec6ae217366ec569f50c446f2b982424b43017907ad945548bc26cbac0` |
| `001-disabled` payload, both hosts | 3,108 | `a319241307019d9af25a56f644522dd9ead8e1f30e396802d44d0d8f936482e7` |
| `001-disabled` programming image, both hosts | 3,120 | `d9bef68682f369b2b65c6a6cd077dadbda02f1d853f6859273f329a83474c63a` |
| `001-disabled` physical Flash readback | 3,120 | `d9bef68682f369b2b65c6a6cd077dadbda02f1d853f6859273f329a83474c63a` |

All macOS artifact sizes and digests were recomputed from the supplied files. Each Flash payload was reconstructed from actual ELF load segments and matched the supplied payload and independent GNU objcopy output. Linux and macOS payload and programming-image hashes match; their complete ELF containers differ. Actual vector-table entries, linked symbols, instruction encodings, pairwise complete probe bytes, 16-byte image padding, and containment within Flash page 0 were checked against the supplied images, disassemblies, and inspection outputs. Both hosts recorded passing inspection and objcopy comparison. Each physical readback was independently hashed and byte-compared with its supplied macOS image. Generated binaries and disassemblies are not retained in Git.

### Physical evidence times (UTC)

| Configuration / event | Timestamp |
|---|---|
| `001-enabled` option-byte measurement | `2026-11-29T00:33:29+00:00` |
| `001-enabled` programming | `2026-11-29T00:34:06+00:00` |
| `001-enabled` Flash upload | `2026-11-29T00:34:36+00:00` |
| `001-enabled` run 1: RESET / LED / collection | `2026-11-29T00:34:15+00:00` / `2026-11-29T00:34:19+00:00` / `2026-11-29T00:34:20+00:00` |
| `001-enabled` run 2: RESET / LED / collection | `2026-11-29T00:34:30+00:00` / `2026-11-29T00:34:35+00:00` / `2026-11-29T00:34:36+00:00` |
| `001-disabled` option-byte measurement | `2026-11-29T00:34:36+00:00` |
| `001-disabled` programming | `2026-11-29T00:35:23+00:00` |
| `001-disabled` Flash upload | `2026-11-29T00:36:02+00:00` |
| `001-disabled` run 1: RESET / LED / collection | `2026-11-29T00:35:34+00:00` / `2026-11-29T00:35:42+00:00` / `2026-11-29T00:35:43+00:00` |
| `001-disabled` run 2: RESET / LED / collection | `2026-11-29T00:35:53+00:00` / `2026-11-29T00:36:01+00:00` / `2026-11-29T00:36:02+00:00` |

The campaign completed at `2026-11-29T00:39:04Z` (2026-11-28 EST). Eight RESET runs, 84 successful programmer transcripts with empty standard error, four physical image comparisons, and no reported failed execution or manual retry were independently reconciled. Each programming transcript reports erasure of internal memory sector 0 and successful verification.

## Physical observations

All values below are unsigned 32-bit hexadecimal words. Diagnostic word index zero starts at its stated byte address, with subsequent words at four-byte intervals. The two RESET runs of each configuration each yielded 82 words: 61 supervisor, five user, eight direct PSP frame, one protected sentinel, one ICSR, three SCB, two FAR, and one CPUID. Each run 2 reproduced all 82 run-1 words, including incidental registers, with zero address-level differences. Thus this record covers 328 observations and 164 pairwise comparisons; across both records the totals are 656 and 328. The values below are complete run-1 captures independently decoded from raw SWD transcripts; run-2 equality was checked against the separate raw transcripts.

### `001-enabled`: complete captured words

**Supervisor record at `0x20002000`** (61 words; decimal indices):

```text
00:00000001 01:00000004 02:00000001 03:00000000
04:00000000 05:20003000 06:00000800 07:00000000
08:00000005 09:00000044 10:00000000 11:08000006
12:08001FE1 13:20001003 14:20001FE1 15:20002001
16:20002FE1 17:00000000 18:00000000 19:00050000
20:00000000 21:00000000 22:00000000 23:00000000
24:0800032E 25:0000DE42 26:00000000 27:0800031A
28:08000330 29:A5C35A3C 30:A5C35A3C 31:00000006
32:00000001 33:20003000 34:20003000 35:20001FE0
36:FFFFFFBC 37:00000000 38:00000000 39:00000000
40:00000806 41:00050008 42:00010000 43:00000000
44:E000ED34 45:E000ED38 46:00000001 47:00000003
48:00000000 49:20002000 50:20002FE1 51:08000006
52:08001FE1 53:0800032E 54:29000000 55:00000001
56:00000000 57:A6074B19 58:A55A5AA5 59:00000000
60:00000000
```

**User words at `0x20001000`** (5 words; decimal indices):

```text
00:A6074B19 01:00000001 02:00000000 03:A55A5AA5
04:00000000
```

**Direct physical PSP frame at `0x20001FE0`** (8 words; decimal indices):

```text
00:00000003 01:00000000 02:20002000 03:20002FE1
04:08000006 05:08001FE1 06:0800032E 07:29000000
```

External physical reads: sentinel=`A5C35A3C`; ICSR=`00000806`; SHCSR/CFSR/HFSR=`00050008/00010000/00000000`; MMFAR/BFAR=`E000E010/E000E010`; CPUID=`410FD214`.

Run 2 reproduced every displayed supervisor, user, frame, sentinel, ICSR, SCB, FAR, and CPUID word exactly. The direct PSP frame matched supervisor words 47–54 on both executions.

### `001-disabled`: complete captured words

**Supervisor record at `0x20002000`** (61 words; decimal indices):

```text
00:00000001 01:00000004 02:00000002 03:00000000
04:00000000 05:20003000 06:00000800 07:00000000
08:00000005 09:00000044 10:00000000 11:08000006
12:08001FE1 13:20001003 14:20001FE1 15:20002001
16:20002FE1 17:00000000 18:00000000 19:00010000
20:00000000 21:00000000 22:00000000 23:00000000
24:0800032E 25:0000DE42 26:00000000 27:0800031A
28:08000330 29:A5C35A3C 30:A5C35A3C 31:00000003
32:00000001 33:20003000 34:20003000 35:20001FE0
36:FFFFFFBC 37:00000000 38:00000000 39:00000000
40:00000803 41:00010004 42:00010000 43:40000000
44:E000ED34 45:E000ED38 46:00000001 47:00000003
48:00000000 49:20002000 50:20002FE1 51:08000006
52:08001FE1 53:0800032E 54:29000000 55:00000001
56:00000000 57:A6074B19 58:A55A5AA5 59:00000000
60:00000000
```

**User words at `0x20001000`** (5 words; decimal indices):

```text
00:A6074B19 01:00000001 02:00000000 03:A55A5AA5
04:00000000
```

**Direct physical PSP frame at `0x20001FE0`** (8 words; decimal indices):

```text
00:00000003 01:00000000 02:20002000 03:20002FE1
04:08000006 05:08001FE1 06:0800032E 07:29000000
```

External physical reads: sentinel=`A5C35A3C`; ICSR=`00000803`; SHCSR/CFSR/HFSR=`00010004/00010000/40000000`; MMFAR/BFAR=`E000E010/E000E010`; CPUID=`410FD214`.

Run 2 reproduced every displayed supervisor, user, frame, sentinel, ICSR, SCB, FAR, and CPUID word exactly. The direct PSP frame matched supervisor words 47–54 on both executions.

## Reconciliation and interpretation

Both configurations used byte-identical complete probe machine code, including the authorized `LDR r6,[r4]` positive control at `0800031A` and `UDF #0x42` (`DE42`) at `0800032E`; the positive read returned `A6074B19` and published progress=1. The prescribed unexpected continuation at `08000330` was not executed. Enabled UsageFault delivery entered IPSR 6 (`ICSR=00000806`, `SHCSR=00050008`) with `CFSR=00010000` and HFSR=0. Disabling it entered HardFault IPSR 3 (`ICSR=00000803`, `SHCSR=00010004`) with the same UNDEFINSTR syndrome and `HFSR=40000000` (FORCED only). Both stacked PCs were `0800032E`, both xPSR words `29000000`.

Across the four-configuration campaign, all eight direct physical PSP frames matched their protected copies; the complete frames also matched across enabled and disabled images within each pair. In both configurations here, the common frame has R0/R1/R2/R3/R12/LR/PC/xPSR shown above. Handler entry captured CONTROL=1, EXC_RETURN=`FFFFFFBC`, PSP=`20001FE0`, entry SP=MSP=`20003000`, PRIMASK=BASEPRI=FAULTMASK=0, and FrameValid=1. The protected sentinel remained `A5C35A3C`; user progress was 1 and unexpected-continuation and failure markers were zero. In these controlled tests, escalation changed exception delivery without changing the captured interrupted execution context.

### Raw fault-address registers and validity

| Configuration | Handler MMFAR | External MMFAR | Handler BFAR | External BFAR |
|---|---|---|---|---|
| `001-enabled` | `E000ED34` | `E000E010` | `E000ED38` | `E000E010` |
| `001-disabled` | `E000ED34` | `E000E010` | `E000ED38` | `E000E010` |

CFSR bit 7 (MMFSR.MMFARVALID, called MMARVALID in the procedure) and bit 15 (BFSR.BFARVALID) are both clear. The handler-captured FAR words differ from the later external values, but none is a valid fault address. No microarchitectural cause is inferred from the raw contents.

ARM-ARM DDI0553B.z §B3.12 and §§D1.2.6–D1.2.7 (BFAR/BFSR), D1.2.11 (CFSR), and D1.2.166–D1.2.167 (MMFAR/MMFSR) make the syndrome validity indicators controlling for fault-address interpretation; an invalid address-register value is architecturally UNKNOWN. §D1.2.232 defines SFSR.SFARVALID for future TrustZone work. §B3.31 (RTKCW/RDQRR) governs disabled configurable-fault escalation and HFSR.FORCED, while §§B3.18–B3.19 govern the selected synchronous fault PC and basic frame. The [reference catalogue](../references.md) identifies the editions. HardFault names the exception-delivery mechanism; underlying fault classification comes from the syndrome and controlled stimulus. The original PC survived these selected escalations, but no universal HardFault attribution property follows.

### Future fault-diagnostic constraint

A fault-address register is a valid address only when its associated architectural validity indicator is asserted and the available diagnostics support attributing it to the fault being classified. Preserve raw contents separately from validity and attribution: consult CFSR bit 7 (MMFSR.MMFARVALID) for MMFAR and CFSR bit 15 (BFSR.BFARVALID) for BFAR; a future TrustZone experiment must likewise consult SFSR.SFARVALID for SFAR. Plausibility, equality with another register, or repeatability cannot replace a validity bit. Sticky status, multiple faults, or nested activity can complicate attribution even when a validity bit is set. Capture syndrome and address information before clearing diagnostic state; separately read registers do not form an architecturally atomic snapshot. Future Platform Integration Layer (PIL) diagnostics should represent unavailable, invalid, or ambiguously attributed addresses explicitly. This is a future design constraint, not an implemented diagnostic type or MCL interface change.

The interpretation keeps separate the originating unprivileged Thread/PSP context, underlying fault class, delivered handler, FORCED escalation status, valid versus raw fault-address information, available structurally checked frame, terminal containment observations, and recovery availability. The terminal handlers provided no exception return or general recovery.

## Limitations

These controlled observations do not establish that every HardFault retains sufficient information for reliable attribution. `MPU_CTRL=5` has HFNMIENA=0, so MPU enforcement during HardFault or NMI execution, and general HardFault-handler containment, were not demonstrated. The intended handlers are terminal and do not attempt exception return; no operational fault-recovery mechanism was demonstrated. Structural frame checks do not establish arbitrary frame authenticity. Nested-priority escalation, stacking or unstacking failures, faults during fault handling, corrupted frames, and lockup remain outside scope. TrustZone was disabled. The historical intended-path stack assessment is not an arbitrary-fault or nesting bound. No production security-isolation or FIPS validation claim follows.

Physical RESET confirmations and three-slow-green-flash LED descriptions are operator reports, not instrumented measurements. Option bytes were measured before each deployment, not after the final execution. The physical readbacks cover the reviewed programming-image intervals, not the whole erase page. Recovery-image availability was not independently established during this review. No change to operational fault policy is authorized; human engineering review remains required.
