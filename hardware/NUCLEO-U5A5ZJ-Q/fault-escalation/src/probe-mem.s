.syntax unified
.thumb
.section .text.flt_probe,"ax",%progbits
.global fault_probe
.type fault_probe,%function
.thumb_func
fault_probe:
    mrs r0, CONTROL
    mrs r1, IPSR
    mov r2, sp
    ldr r4, =mpu_work
    cmp r0, #3
    bne probe_failure
    cmp r1, #0
    bne probe_failure
    ldr r5, =_psp_top
    cmp r2, r5
    bne probe_failure
.global positive_operation
positive_operation:
    ldr r6, [r4]
    ldr r7, =0xA6074B19
    cmp r6, r7
    bne probe_failure
    movs r7, #1
    str r7, [r4, #4]
    dsb
    isb
    ldr r12, ={sentinel}
.global faulting_instruction
faulting_instruction:
    ldr.w r6, [r12]
.global unexpected_continuation
unexpected_continuation:
    str r6, [r4, #12]
    movs r7, #2
    str r7, [r4, #8]
    dsb
1:  b 1b
probe_failure:
    movs r7, #3
    str r7, [r4, #16]
    dsb
2:  b 2b
.size fault_probe, .-fault_probe
.ltorg
