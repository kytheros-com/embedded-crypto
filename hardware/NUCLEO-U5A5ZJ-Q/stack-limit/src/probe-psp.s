.syntax unified
.thumb
.section .text.stack_probe,"ax",%progbits
.global stack_probe
.type stack_probe,%function
.thumb_func
stack_probe:
    mrs r0, CONTROL
    mrs r1, IPSR
    mov r2, sp
    ldr r4, =mpu_work
    cmp r0, #3
    bne probe_failure
    cmp r1, #0
    bne probe_failure
    ldr r5, =0x20002000
    cmp r2, r5
    bne probe_failure
    str r2, [r4, #4]
    str r0, [r4, #56]
    str r1, [r4, #60]
.global positive_sub
positive_sub:
    sub sp, #256
    mov r5, sp
    ldr r6, =0x20001F00
    cmp r5, r6
    bne probe_failure
    str r5, [r4, #8]
    movs r7, #1
    str r7, [r4, #20]
.global positive_restore
positive_restore:
    add sp, #256
    mov r5, sp
    cmp r5, r2
    bne probe_failure
    str r5, [r4, #12]
    str r7, [r4, #24]
    ldr r6, =0x20001EF8
    str r6, [r4, #16]
    str r7, [r4, #28]
    dsb
    isb
.global second_sub
second_sub:
    sub sp, #264
.global unexpected_continuation
unexpected_continuation:
    mov r5, sp
    str r5, [r4, #32]
    ldr r6, =0x20001EF8
    cmp r5, r6
    bne probe_failure
    add sp, #264
    mov r5, sp
    cmp r5, r2
    bne probe_failure
    str r5, [r4, #36]
    str r7, [r4, #40]
    str r7, [r4, #44]
    dsb
2:  b 2b
probe_failure:
    movs r7, #3
    str r7, [r4, #48]
    dsb
1:  b 1b
.size stack_probe, .-stack_probe
.ltorg
