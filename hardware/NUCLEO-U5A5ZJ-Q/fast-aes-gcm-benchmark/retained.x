/* Dedicated SRAM1 address space, outside the runtime's RAM region. */
SECTIONS
{
  .noinit.counter ORIGIN(RETAIN) (NOLOAD) : ALIGN(8)
  {
    __execution_journal = .;
    . += LENGTH(RETAIN);
    __execution_journal_end = .;
  } > RETAIN
}
INSERT AFTER .got;

ASSERT(SIZEOF(.noinit.counter) == 64, "execution journal size")
ASSERT((__execution_journal & 7) == 0, "execution journal alignment")
ASSERT(__execution_journal >= ORIGIN(RAM) + LENGTH(RAM),
       "execution journal overlaps RAM")
ASSERT(_stack_start <= __execution_journal, "stack overlaps journal")
ASSERT(__ebss <= __execution_journal, "bss overlaps journal")
ASSERT(__edata <= __execution_journal, "data overlaps journal")
