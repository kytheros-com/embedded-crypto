.syntax unified
.thumb
.section .mpu_user,"aw",%nobits
.balign 8
.global mpu_work
.type mpu_work,%object
mpu_work:
    .space 64
.size mpu_work, .-mpu_work

.section .text.stack_main,"ax",%progbits
.global main
.type main,%function
.thumb_func
main:
    mov r0, sp
    bl {startup}
.if {msp}
    ldr r0, =_psp_top
    msr PSP, r0
    isb
    b stack_probe
.else
    ldr r0, =_psp_top
    msr PSP, r0
    movs r0, #3
    msr CONTROL, r0
    isb
    b stack_probe
.endif
.size main, .-main
.ltorg

.section .text.stack_fault,"ax",%progbits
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
.if {msp}
    mrs r0, MSP
.else
    mrs r0, PSP
.endif
    mov r1, lr
    mov r2, sp
    mrs r3, MSP
.if {msp}
    ldr r12, =0x20002FE0
.else
    ldr r12, =0x20001FE0
.endif
    cmp r0, r12
    bne entry_failure
.if {msp}
    ldr r12, =0x20002FE0
.else
    ldr r12, =0x20003000
.endif
    cmp r2, r12
    bne entry_failure
    cmp r3, r12
    bne entry_failure
.if {msp}
    ldr r12, =0xFFFFFFB8
.else
    ldr r12, =0xFFFFFFBC
.endif
    cmp r1, r12
    bne entry_failure
    b {record_fault}
entry_failure:
    b entry_failure
.size UsageFault, .-UsageFault
.size MemoryManagement, .-MemoryManagement
.size HardFault, .-HardFault
.ltorg

.section .text.stack_unexpected,"ax",%progbits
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
