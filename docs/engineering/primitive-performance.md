# Primitive performance reference

Consolidated engineering reference from historical benchmark records. Deployment and integration costs require their own evidence.

## Planning estimates

For sufficiently large contiguous messages on the tested STM32U5A5 at nominal 152 MHz, use the following rounded-down engineering estimates. These are judgmental planning figures, not guaranteed minima or worst-case bounds.

| Primitive | Implementation | Planning estimate (Mbit/s) |
|---|---|---:|
| AES-256-GCM | Software, ICACHE enabled | 3 |
| AES-256-GCM | CPU-driven Fast AES, optimized, ICACHE enabled | 100 |
| SHA-256 | Software | 2.5 |
| SHA-512 | Software | 2 |
| SHA-256 | CPU-driven HASH, contiguous | 180 |

The HASH estimate is not applicable to arbitrary fragmentation. No hardware SHA-512 result is established. Exceeding 200 Mbit/s for CPU-driven AES-GCM would require further engineering and is not established by these experiments; no claim about DMA limits is made.

## Measurement conventions

Board: NUCLEO-U5A5ZJ-Q, STM32U5A5ZJ, Cortex-M33. AES marginal campaign used revision X, nominal 152 MHz CPU/AHB, four Flash wait states, prefetch disabled, Rust 1.98.1, thumbv8m.main-none-eabi, opt-level 3, fat LTO, one codegen unit. ICACHE profiles are identified below. SHA CSVs imply nominal 152 MHz from their throughput fields; exact compiler, clock/cache register snapshots and deployed revisions must be reconciled from original bundles. No DMA in the reported hardware campaigns.

Raw medians are retained without subtracting empty-window overhead. For n bytes and T cycles, actual cost = T/n and nominal throughput = 1216 n/T Mbit/s. Marginal cost = (T(n+m)-T(n))/m; SUPERCOP interval is 128 to 2048 bytes. Frequency-scaled 160 MHz projection = nominal rate × 160/152, not a measured result. Decimal Mbit/s; KiB = 1024 bytes. No throughput for zero-byte operations.

## AES-256-GCM marginal campaign

96-bit IV, 128-bit tag, zero AAD, block-aligned payloads through 16 KiB. Three windows: payload, resident key (init/payload/final), including key setup. The five reviewed CSVs each contain 402 metric rows. Nominal rates and projections below are calculated from the reported cycle values. E/D denote encryption/authenticated decryption.

| Profile | Marginal cycles/byte E / D | 152 MHz Mbit/s E / D | 160 MHz projected E / D |
|---|---:|---:|---:|
| Software cache off | 606.6875 / 608.2500 | 2.004 / 1.999 | 2.110 / 2.104 |
| Hardware cache off | 30.6875 / 30.3750 | 39.625 / 40.033 | 41.711 / 42.140 |
| Software two-way ICACHE | 388.5000 / 389.4375 | 3.130 / 3.122 | 3.295 / 3.287 |
| Hardware two-way ICACHE | 19.5625 / 19.4375 | 62.160 / 62.559 | 65.431 / 65.852 |
| Hardware optimized two-way ICACHE | 8.8750 / 8.8750 | 137.014 / 137.014 | 144.225 / 144.225 |

### Actual complete 16 KiB operation

| Profile | Cycles E / D | Cycles/byte E / D | Nominal Mbit/s E / D |
|---|---:|---:|---:|
| Software cache off | 9,970,683 / 9,996,619 | 608.5622 / 610.1452 | 1.998 / 1.993 |
| Hardware cache off | 503,539 / 498,513 | 30.7336 / 30.4268 | 39.566 / 39.965 |
| Software two-way ICACHE | 6,384,713 / 6,400,309 | 389.6920 / 390.6439 | 3.120 / 3.113 |
| Hardware two-way ICACHE | 321,080 / 319,093 | 19.5972 / 19.4759 | 62.050 / 62.436 |
| Hardware optimized two-way ICACHE | 145,962 / 146,023 | 8.9088 / 8.9125 | 136.494 / 136.437 |

### Optimized hardware finite-message costs

For measured nonempty block-aligned payloads k=n/16, payload = 120+142k; resident key = 481+142k E or 542+142k D; including key setup = 554+142k E or 615+142k D. Zero-length paths differ. ST RM0456 rev. 7 §49.6 table 476 gives 75 accelerator cycles per AES-256-GCM payload block, not CPU-driven end-to-end throughput. At 152 MHz this reference corresponds to 259.4 Mbit/s with 1:1 clocks. The remaining 67 cycles are not an independently measured phase decomposition.

| Bytes | Complete E cycles | Complete D cycles | E Mbit/s | D Mbit/s |
|---:|---:|---:|---:|---:|
| 16 | 696 | 757 | 27.954 | 25.701 |
| 64 | 1122 | 1183 | 69.362 | 65.785 |
| 128 | 1690 | 1751 | 92.099 | 88.891 |
| 256 | 2826 | 2887 | 110.154 | 107.827 |
| 512 | 5098 | 5159 | 122.125 | 120.681 |
| 1024 | 9642 | 9703 | 129.142 | 128.330 |
| 2048 | 18730 | 18791 | 132.961 | 132.530 |
| 4096 | 36906 | 36967 | 134.957 | 134.735 |
| 8192 | 73258 | 73319 | 135.978 | 135.865 |
| 16384 | 145962 | 146023 | 136.494 | 136.437 |

## SHA-2 complete operation results

Software one-shot covers construction, one byte-aligned update and finalization. Hardware complete includes clock enable/reset/init, feed, finalization, digest read and cleanup; the resident-clock window excludes clock gate/reset. Incremental rows include fragmentation overhead. The hardware feed-only window ends with one supplied block still pending finalization. CSVs contain 170 software and 116 hardware descriptors; nine raw samples each.

| Implementation | Bytes | Update bytes (0 = contiguous) | Cycles | Cycles/byte | Mbit/s |
|---|---:|---:|---:|---:|---:|
| Software SHA-256 | 64 | 0 | 36783 | 574.7344 | 2.116 |
| Software SHA-256 | 64 | 7 | 38187 | 596.6719 | 2.038 |
| Software SHA-256 | 64 | 64 | 36792 | 574.8750 | 2.115 |
| Software SHA-256 | 64 | 128 | 36792 | 574.8750 | 2.115 |
| Software SHA-256 | 128 | 0 | 64768 | 506.0000 | 2.403 |
| Software SHA-256 | 128 | 7 | 67567 | 527.8672 | 2.304 |
| Software SHA-256 | 128 | 64 | 64895 | 506.9922 | 2.398 |
| Software SHA-256 | 128 | 128 | 64777 | 506.0703 | 2.403 |
| Software SHA-256 | 1024 | 0 | 456558 | 445.8574 | 2.727 |
| Software SHA-256 | 1024 | 7 | 479123 | 467.8936 | 2.599 |
| Software SHA-256 | 1024 | 64 | 458337 | 447.5947 | 2.717 |
| Software SHA-256 | 1024 | 128 | 457393 | 446.6729 | 2.722 |
| Software SHA-256 | 4096 | 0 | 1799838 | 439.4136 | 2.767 |
| Software SHA-256 | 4096 | 7 | 1890189 | 461.4719 | 2.635 |
| Software SHA-256 | 4096 | 64 | 1807281 | 441.2307 | 2.756 |
| Software SHA-256 | 4096 | 128 | 1803505 | 440.3088 | 2.762 |
| Software SHA-256 | 16384 | 0 | 7172958 | 437.8026 | 2.778 |
| Software SHA-256 | 16384 | 7 | 7534335 | 459.8593 | 2.644 |
| Software SHA-256 | 16384 | 64 | 7203057 | 439.6397 | 2.766 |
| Software SHA-256 | 16384 | 128 | 7187953 | 438.7178 | 2.772 |
| Software SHA-512 | 64 | 0 | 48103 | 751.6094 | 1.618 |
| Software SHA-512 | 64 | 7 | 49641 | 775.6406 | 1.568 |
| Software SHA-512 | 64 | 64 | 48111 | 751.7344 | 1.618 |
| Software SHA-512 | 64 | 128 | 48111 | 751.7344 | 1.618 |
| Software SHA-512 | 128 | 0 | 94912 | 741.5000 | 1.640 |
| Software SHA-512 | 128 | 7 | 97980 | 765.4688 | 1.589 |
| Software SHA-512 | 128 | 64 | 95090 | 742.8906 | 1.637 |
| Software SHA-512 | 128 | 128 | 94920 | 741.5625 | 1.640 |
| Software SHA-512 | 1024 | 0 | 569029 | 555.6924 | 2.188 |
| Software SHA-512 | 1024 | 7 | 593823 | 579.9053 | 2.097 |
| Software SHA-512 | 1024 | 64 | 571349 | 557.9580 | 2.179 |
| Software SHA-512 | 1024 | 128 | 569989 | 556.6299 | 2.185 |
| Software SHA-512 | 4096 | 0 | 2194573 | 535.7844 | 2.270 |
| Software SHA-512 | 4096 | 7 | 2293895 | 560.0330 | 2.171 |
| Software SHA-512 | 4096 | 64 | 2204237 | 538.1438 | 2.260 |
| Software SHA-512 | 4096 | 128 | 2198797 | 536.8157 | 2.265 |
| Software SHA-512 | 16384 | 0 | 8696749 | 530.8074 | 2.291 |
| Software SHA-512 | 16384 | 7 | 9093945 | 555.0504 | 2.191 |
| Software SHA-512 | 16384 | 64 | 8735789 | 533.1902 | 2.281 |
| Software SHA-512 | 16384 | 128 | 8714029 | 531.8621 | 2.286 |
| Hardware SHA-256 | 64 | 0 | 1117 | 17.4531 | 69.672 |
| Hardware SHA-256 | 64 | 7 | 3767 | 58.8594 | 20.659 |
| Hardware SHA-256 | 64 | 64 | 1126 | 17.5938 | 69.115 |
| Hardware SHA-256 | 64 | 128 | 1126 | 17.5938 | 69.115 |
| Hardware SHA-256 | 128 | 0 | 1485 | 11.6016 | 104.813 |
| Hardware SHA-256 | 128 | 7 | 6750 | 52.7344 | 23.059 |
| Hardware SHA-256 | 128 | 64 | 1675 | 13.0859 | 92.924 |
| Hardware SHA-256 | 128 | 128 | 1494 | 11.6719 | 104.182 |
| Hardware SHA-256 | 1024 | 0 | 6637 | 6.4814 | 187.612 |
| Hardware SHA-256 | 1024 | 7 | 48652 | 47.5117 | 25.594 |
| Hardware SHA-256 | 1024 | 64 | 9361 | 9.1416 | 133.018 |
| Hardware SHA-256 | 1024 | 128 | 7913 | 7.7275 | 157.359 |
| Hardware SHA-256 | 4096 | 0 | 24301 | 5.9329 | 204.960 |
| Hardware SHA-256 | 4096 | 7 | 192326 | 46.9546 | 25.897 |
| Hardware SHA-256 | 4096 | 64 | 35713 | 8.7190 | 139.466 |
| Hardware SHA-256 | 4096 | 128 | 29921 | 7.3049 | 166.463 |
| Hardware SHA-256 | 16384 | 0 | 94957 | 5.7957 | 209.810 |
| Hardware SHA-256 | 16384 | 7 | 766813 | 46.8026 | 25.981 |
| Hardware SHA-256 | 16384 | 64 | 141121 | 8.6133 | 141.176 |
| Hardware SHA-256 | 16384 | 128 | 117953 | 7.1993 | 168.906 |

Hardware HASH feed-only at 16 KiB: 94,421 cycles for 256 supplied blocks (255 intermediate blocks processed), 368.832 cycles per supplied block. This is not the pure compression latency. Complete operation 94,957 cycles; clock-enabled 94,907 cycles. The CSVs do not establish hardware SHA-512 performance.

## Earlier software AES and GHASH phase measurements

Historical 152 MHz rollover-fixed run 2; ICACHE disabled (`icache_cr=4`), 4 Flash wait states, 446 descriptors. Raw cycle medians; separate phases need not sum exactly to independently measured complete operations.

| Operation | Bytes | AAD bytes | Update bytes | Cycles | Mbit/s (where applicable) |
|---|---:|---:|---:|---:|---:|
| aes_expand | 0 | 0 | 0 | 16613 | — |
| aes_one | 16 | 0 | 0 | 8591 | 2.265 |
| aes_two | 32 | 0 | 0 | 8580 | 4.535 |
| aes_two_repeated | 1024 | 0 | 0 | 273184 | 4.558 |
| ghash_multiply | 16 | 0 | 0 | 5365 | — |
| ghash_update | 16384 | 0 | 0 | 5343488 | 3.728 |
| ghash_finalize | 16384 | 0 | 0 | 370 | — |
| ghash_update | 16384 | 0 | 7 | 5960131 | 3.343 |
| ghash_finalize | 16384 | 0 | 7 | 370 | — |
| gcm_init | 16384 | 0 | 0 | 8954 | — |
| gcm_aad | 16384 | 0 | 0 | 294 | — |
| gcm_encrypt_payload | 16384 | 0 | 0 | 9863110 | 2.020 |
| gcm_decrypt_payload | 16384 | 0 | 0 | 9894037 | 2.014 |
| gcm_generate_tag | 16384 | 0 | 0 | 5687 | — |
| gcm_verify_tag | 16384 | 0 | 0 | 5799 | — |
| gcm_encrypt_expanded | 16384 | 0 | 0 | 9877761 | 2.017 |
| gcm_decrypt_expanded | 16384 | 0 | 0 | 9908796 | 2.011 |
| gcm_encrypt_with_expansion | 16384 | 0 | 0 | 9893468 | 2.014 |
| gcm_decrypt_with_expansion | 16384 | 0 | 0 | 9924502 | 2.007 |
| gcm_init | 16384 | 0 | 7 | 8954 | — |
| gcm_aad | 16384 | 0 | 7 | 294 | — |
| gcm_encrypt_payload | 16384 | 0 | 7 | 15473768 | 1.288 |
| gcm_decrypt_payload | 16384 | 0 | 7 | 15857739 | 1.256 |
| gcm_generate_tag | 16384 | 0 | 7 | 5687 | — |
| gcm_verify_tag | 16384 | 0 | 7 | 5799 | — |
| gcm_encrypt_expanded | 16384 | 0 | 7 | 15486079 | 1.287 |
| gcm_decrypt_expanded | 16384 | 0 | 7 | 15872498 | 1.255 |
| gcm_encrypt_with_expansion | 16384 | 0 | 7 | 15501786 | 1.285 |
| gcm_decrypt_with_expansion | 16384 | 0 | 7 | 15888204 | 1.254 |
| gcm_init | 16384 | 20 | 0 | 8954 | — |
| gcm_aad | 16384 | 20 | 0 | 6339 | — |
| gcm_encrypt_payload | 16384 | 20 | 0 | 9868410 | 2.019 |
| gcm_decrypt_payload | 16384 | 20 | 0 | 9899337 | 2.013 |
| gcm_generate_tag | 16384 | 20 | 0 | 5687 | — |
| gcm_verify_tag | 16384 | 20 | 0 | 5799 | — |
| gcm_encrypt_expanded | 16384 | 20 | 0 | 9889103 | 2.015 |
| gcm_decrypt_expanded | 16384 | 20 | 0 | 9920134 | 2.008 |
| gcm_encrypt_with_expansion | 16384 | 20 | 0 | 9904810 | 2.011 |
| gcm_decrypt_with_expansion | 16384 | 20 | 0 | 9935840 | 2.005 |
| gcm_init | 16384 | 20 | 7 | 8954 | — |
| gcm_aad | 16384 | 20 | 7 | 6339 | — |
| gcm_encrypt_payload | 16384 | 20 | 7 | 15479068 | 1.287 |
| gcm_decrypt_payload | 16384 | 20 | 7 | 15863039 | 1.256 |
| gcm_generate_tag | 16384 | 20 | 7 | 5687 | — |
| gcm_verify_tag | 16384 | 20 | 7 | 5799 | — |
| gcm_encrypt_expanded | 16384 | 20 | 7 | 15497421 | 1.286 |
| gcm_decrypt_expanded | 16384 | 20 | 7 | 15883836 | 1.254 |
| gcm_encrypt_with_expansion | 16384 | 20 | 7 | 15513128 | 1.284 |
| gcm_decrypt_with_expansion | 16384 | 20 | 7 | 15899542 | 1.253 |

## Evidence index and verification

The three newly supplied CSVs were checked against all nine samples per descriptor: all 732 descriptors (6,588 samples) have matching minimum, median and maximum, and all nine samples within each descriptor are equal. That earlier review checked decoded data consistency. This consolidation reviewed the recorded numbers and did not replay the original binaries. The AES marginal values above were read from the five supplied metric CSVs; original binary replay was not performed.

| Capture | UUID / identifier | Reported raw SHA-256 | Build ID |
|---|---|---|---|
| Software cache off | fa23c168-cc5d-42f7-94cb-8829a8511d0a | `3d61586646273a190b10dda1dae84a5c1ab914decb587c348033c1890713b095` | `66a53c4d87d9a93d2dc69a18a6bed7b5de79f240b7924c711efeae27843adad2` |
| Hardware cache off | b5926d40-3d00-41b9-9102-6e5a4e8925ca | `1bf9f8188003a4cc2342c12f88e7985dbce2bba12b09a289208e492e64593e55` | `a9975f4040e5fcaef8f2116cdd7e91a133c2dd5cd7877069dbc8064b9aa3cdad` |
| Software two-way ICACHE | f87bf0d0-5722-445e-9770-0704a869b2ad | `4b744ccd8404dc59806a6cf31fabd3aad082a1394f08af7801b499821eaa35c7` | `9501f6af89187ce018f6273e4e292e952d3b65eeb50b15863c01fe7d6dc3c698` |
| Hardware two-way ICACHE | 78783b58-81aa-4a9f-beba-0b60784bdda8 | `a6ed1c54fdfdb9659bc8ad88d2a903f38762b05e547bd08ff4646dcfc0b628cd` | `6aaa6d0974f5b0e34dad833efe86681d4c120448288af7f98b1fc963112478be` |
| Hardware optimized two-way ICACHE | 1ebafca6-af07-4bd3-842b-8d2f5209a425 | `95d7a370473def7ddf6528fd1c2c8384649ed5728042f2759d013994c6436b2e` | `f9e763c566fe632e659c2cf3ec4696a385302d3569471cdf3f7eeb670ad80ac4` |
| Software SHA-2 | 08bc28e0-b422-402a-ae56-d7e8025b8a6c | `777713c37f1831a69ba3452628419266dbad9ec4a018ff019399b64281136c44` | `39c64fbd8e8658caad72f7cd91b9b71fb64d981073abcb096a21bab7a41a170b` |
| Hardware HASH SHA-256 | c87f93e5-bc6c-48e0-b006-fcea752d43b9 | `4065ffd6afcc0f4b4c7cace60de02a59657c4770247d82d013bd10ffb5fd1346` | `098b015977875cb5745f58b3c17fdd2341651fb9662a2ca828d2d1915d04a86f` |
| Earlier AES phases | Not recorded in CSV | `a4b0bab514d2bae505a1561ff382032df45a363cd3926dd67d9cb935a3698f4a` | `da7e485d325bf14171570084c84e6758245304be6f298afba74c5b6fb4236329` |

Source anchors (verify exact deployed revisions against archived manifests): cache off `495c85549873d9a9e2b9a917beac07e16fd39d5d`; ICACHE `7056a1d0542e99ab43a5bda8a6c71dd493950046`; optimized `1b41a770c912df71d1f7f98f11793652462d9c74`. SHA harness introduction commits `031977fb5bb9196316940a503fae5fe5ec867616` and `eaebc3321ae1591b44dbc998d69a00051495de67` are not proof of deployed revisions. Earlier AES phase CSV identifies AES source `4d3f7f6575b41dd79a25a0b831521879c5334772` and board source `b7dc167dcdc4b100e77e036ff3228a0a29f194eb`.

Retain the historical source anchors and the capture provenance below. The engineering record is sufficient for the exploratory performance results. Existing locally held artifacts are left in place. Hardware assurance evidence remains subject to its separate retention requirements. Software cache-off marginal CSVs, build manifest, capture UUID, Git revision and SWD upload log were recovered from the operator's temporary directory and reconciled on 2026-12-07. The two CSVs are byte-identical to the previously supplied files; all 187 descriptors (1,683 samples) have matching recomputed minima, medians and maxima, with nine identical samples per descriptor. All positive-length metric cycle/byte arithmetic agrees. The manifest build ID was independently recomputed successfully. The recorded source commit is `495c85549873d9a9e2b9a917beac07e16fd39d5d`; the manifest ELF SHA-256 is `a0052cffb76792d944d761658ce2f2c09113aa8a9b10a78ab03baefea883de71`. The SWD log reports a successful 15,072-byte upload at `0x20000000`. The actual raw binary and exact ELF were not supplied in this recovery upload, so the earlier review could not verify their digests against the artifacts. Earlier reset-clock and initial hardware AES runs are outside this reference. The operator-reported ELF SHA-256 for optimized fast AES is `7199fa03c5067b008b2f0ab584beb01e6e1c059b093eaed59a27e8a24721837b`.

## Integration qualifications

No benchmark establishes completed MCL/PIL module throughput, worst-case latency, energy consumption, or validation status. Mailbox copies, integrity checks, isolation transitions, nonce management, context handling, self-tests and cleanup may reduce throughput. Preserve authenticated-decryption quarantine and all required error checks. Rebenchmark integrated code if a customer requirement calls for a measured guarantee. See `rust-memory-transfers.md` for engineering lessons. No further optimization is recommended absent a demonstrated requirement.
