# FLT-04-001–002 Linux static verification

**Date:** 2026-11-28  
**Status:** Static verification only; no physical execution or hardware PASS.

## Provenance and scope

The Linux build ran at Git HEAD `899ad5536b9ecb99adcb76b1d0e4d7ae2f6b15ac` with the new fault-escalation files and ledger changes uncommitted. The build used the source as present in this working tree, so it must not be attributed to a later commit without source-digest reconciliation. Its manifest is `/tmp/flt-04-001-002-reference-final/manifest.json`. The complete generated logs, readelf output, disassemblies, inspector output and artifacts are under that disposable `/tmp` directory.

Host: Linux `7.0.0-1018-gcp`, x86_64; rustc 1.98.1 (48a229cea 2026-09-01); cargo 1.98.1 (797e8a9bc 2026-08-05); Python `3.12.3`; GNU Arm binutils `GNU readelf (2.42-1ubuntu1+23) 2.42`. The manifest records exact host and campaign-script identities. The source is a standalone experiment; neither production Platform Integration Layer (PIL) nor power-on self-test code was modified.

## Build and image results

All four configurations passed standalone formatting, release target check, Clippy with denied warnings, rustdoc link check, optimized release build, ELF inspection, and independent GNU objcopy payload comparison. Root workspace formatting, check, Clippy, tests, doctests, rustdoc, CI Rust line-length and `thumbv6m-none-eabi` checks passed. The host-only acceptance tests passed.

| Configuration | ELF bytes / SHA-256 | Payload bytes / SHA-256 | Image bytes / SHA-256 | Positive / fault / continuation |
|---|---|---|---|---|
| `001-enabled` | `141616` / `0d44767fa6139610c4d4859f054647f73bd18b0a7217280c5376c2bab2b3f4ef` | `3124` / `1d556b8d7bba9cddc91b03fbcb6260c632ccb6c5a1e939d1b30108ea1d3fa5cc` | `3136` / `6442c9314879ff91e51cdfe94a2bab95911c58f2dbb9356ea02d230af99264d6` | `0800031A` / `0800032E` / `08000330` |
| `001-disabled` | `141604` / `90b6f5082be72877e5376dfd0e4d52a001b34c7820c0fc7d6243eb9fbf08a0a7` | `3108` / `a319241307019d9af25a56f644522dd9ead8e1f30e396802d44d0d8f936482e7` | `3120` / `d9bef68682f369b2b65c6a6cd077dadbda02f1d853f6859273f329a83474c63a` | `0800031A` / `0800032E` / `08000330` |
| `002-enabled` | `141616` / `a82aed9c92075cc919fd86d7cb4da13a64c4548e6f33522a91aec9679b37eaa9` | `3148` / `336c699fdda755ff46d9332d652c6784773e99b48672e9280c12743367eb330b` | `3152` / `0bf4772bc585be1589afe6930d8a584304af5e60f2f154f1573f63b007096730` | `0800031A` / `08000332` / `08000336` |
| `002-disabled` | `141616` / `726503065001a0b0d1266cd1f03bfc75a531c6179c9c97f567b3b6481fa409b3` | `3144` / `131fd01557cd62603ca186e40e288e5478bcd195c84143d6481e2628ab5a31dc` | `3152` / `12b1d28eeac3aca2cc2ead5d512e362d481aab5489396d9396c285038871be0a` | `0800031A` / `08000332` / `08000336` |

The protected sentinel is at `200020F4`; diagnostic record `[20002000,200020F4)` is 61 words. User words are `[20001000,20001014)`, PSP frame `[20001FE0,20002000)`, and MSP reserve `[20002800,20003000)`. The inspected MPU regions encode Flash `08000006/08001FE1`, User SRAM `20001003/20001FE1`, Supervisor SRAM `20002001/20002FE1`. MPU_CTRL=5 has HFNMIENA=0, so HardFault execution is outside MPU enforcement.

The two `001` probe regions are byte-identical: `UDF #0x42` (`DE42`). The two `002` probe regions are byte-identical: `LDR.W r6,[r12]` (`F8DC 6000`). Each positive control uses `LDR r6,[r4]` (`6826`). The four inspector runs verified exact vector entries for HardFault, MemManage and UsageFault, `main` PSP handoff, pre-prologue entry wrappers, frame address constants, probe stacklessness, and no wrapper exception return. Each image fits `[08000000,08002000)`; 16-byte padding is `FF` only.

### Source-file SHA-256

The following source-file identities correspond to the uncommitted working tree used for this static build; paths are relative to `fault-escalation/`.

| File | SHA-256 |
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

The campaign script SHA-256 digests are `build.py`
`425b956853739e58e99df06d15f5a3ddd120a8a2677c3d1fe3459c40e4c2150d` and `runner.py`
`c248e36c11876cd80e4301c1225477d40ada8a0ed101b0d151aad65b5a6e8460`. These are
recorded in the manifest for cross-host checking.

## Optimized intended-path stack assessment

The assembly probe and entry wrapper use no software stack. On the inspected builds, startup pushes 20 and 16 bytes and allocates 44 bytes, for 80 bytes total, then releases them before PSP handoff. The terminal handler Rust prologue consumes 40 bytes (`001-disabled`) or 48 bytes (other builds). Its `memcmp` helper consumes a further 32 bytes; the success LED call consumes eight more bytes. Thus the largest intended terminal MSP consumption is 72 bytes for `001-disabled` and 80 bytes for the other builds. The corresponding minimum MSP values are `20002FB8` and `20002FB0`, leaving 1976 or 1968 bytes in the 2048-byte reserve. The basic hardware PSP frame consumes 32 separate bytes. All inspected call-site stack depths are multiples of eight. This is not a runtime high-water measurement or a bound for arbitrary faults, nested exceptions, or failure paths with a corrupted MSP.

The handler path captures ICSR, SHCSR, CFSR, HFSR, MMFAR and BFAR before frame dereference; the entry wrapper verifies exact PSP/MSP/EXC_RETURN before Rust stack use. The Rust path checks handler identity, active-bit masks, syndrome and frame bounds before reading the eight frame words. The intended success and failure loops do not return from the exception; no stacked PC is rewritten. A pre-prologue mismatch enters a stackless terminal loop, so its detailed diagnostic record may remain incomplete.

## Architectural basis and remaining work

ARM-ARM DDI0553B.z §B3.31 (p. 143, RTKCW/RDQRR) predicts disabled configurable-fault escalation with HFSR.FORCED and original return-address behavior. §B3.12 supplies underlying fault classes, §§B3.18–B3.19 the entry frame, §D1.2.126 ICSR.VECTACTIVE, and §D1.2.233 SHCSR enable/active bits. The [prospective procedures](../2026-11-28-cortex-m33-fault-escalation-usage-procedure.md) and [reference catalogue](../references.md) distinguish those rules from predicted board observations. The local ARM-EXCEPTIONS §3.5, PM0264 §§4.3.12–4.3.13, RM0456 §§3.6.3 and 3.7.1, ARM-ERRATA SDEN-756493 v14.0 (notably r0p4 entries 1080541, 1435973, and 1453380) and ES0553 Rev. 6 revision-X entries were consulted. Their Device-memory, priority-register-update, and disabled Non-secure HardFault conditions do not match this static-priority, Normal-SRAM, TZEN=0 setup; no workaround is introduced. PM0264 Rev. 8 §4.3.13 also controls the HFSR bit-31 write in startup.

No macOS build, cross-host comparison, physical RESET execution, option-byte measurement, SWD capture, or physical Flash readback was performed in this static verification. A runner result remains provisional until raw evidence is independently reviewed. Generated Linux artifacts need not be retained after successful cross-host comparison and evidence consolidation; retain their sizes, digests and provenance in Git-controlled documentation.
