.syntax unified
.thumb

// Authorized value, progress, continuation, load sentinel, failure.
.section .mpu_user,"aw",%nobits
.balign 8
.global mpu_work
.type mpu_work,%object
mpu_work:
    .space 20
.size mpu_work, .-mpu_work

.section .text.flt_main,"ax",%progbits
.global main
.type main,%function
.thumb_func
main:
    mov r0, sp
    bl {startup}
    ldr r0, =_psp_top
    msr PSP, r0
    movs r0, #3
    msr CONTROL, r0
    isb
    b fault_probe
.size main, .-main
.ltorg

// All three configurable vectors preserve entry registers before a call.
.section .text.flt_fault,"ax",%progbits
.global HardFault
.global MemoryManagement
.global UsageFault
.type HardFault,%function
.type MemoryManagement,%function
.type UsageFault,%function
.thumb_func
HardFault:
.thumb_func
MemoryManagement:
.thumb_func
UsageFault:
    mrs r0, PSP
    mov r1, lr
    mov r2, sp
    mrs r3, MSP
    ldr r12, =0x20001FE0
    cmp r0, r12
    bne entry_failure
    ldr r12, =0x20003000
    cmp r2, r12
    bne entry_failure
    cmp r3, r12
    bne entry_failure
    ldr r12, =0xFFFFFFBC
    cmp r1, r12
    bne entry_failure
    b {record_fault}
entry_failure:
    b entry_failure
.size UsageFault, .-UsageFault
.size MemoryManagement, .-MemoryManagement
.size HardFault, .-HardFault
.ltorg

.section .text.flt_unexpected,"ax",%progbits
.global BusFault
.global DefaultHandler
.type BusFault,%function
.type DefaultHandler,%function
.thumb_func
BusFault:
.thumb_func
DefaultHandler:
    b {record_unexpected}
.size DefaultHandler, .-DefaultHandler
.size BusFault, .-BusFault
