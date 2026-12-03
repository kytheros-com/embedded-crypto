//! Volatile access to the linker-reserved, uninitialized SRAM1 journal.

use core::ptr::{read_volatile, write_volatile};
use stm32u5_fast_aes_gcm_benchmark::journal::{self, Error, Storage, Update};

unsafe extern "C" {
    static __execution_journal: u8;
}

struct Retained;

fn address(slot: usize, word: usize) -> *mut u32 {
    assert!(slot < 2 && word < journal::WORDS);
    let base = (&raw const __execution_journal).addr();
    let offset_in_bytes = (slot * journal::WORDS + word) * size_of::<u32>();
    // This linker symbol names an address, not a Rust allocation.
    core::ptr::without_provenance_mut(base + offset_in_bytes)
}

impl Storage for Retained {
    fn read_slot(&self, index: usize) -> [u32; journal::WORDS] {
        core::array::from_fn(|word| {
            // SAFETY: retained.x reserves the aligned word in non-ECC
            // SRAM1. Any physical u32 bit pattern is valid. Only reset
            // entry accesses the slots, with interrupts masked.
            unsafe { read_volatile(address(index, word)) }
        })
    }

    fn write(&mut self, slot: usize, word: usize, value: u32) {
        // SAFETY: Same bounded linker-reserved region as read_slot.
        unsafe { write_volatile(address(slot, word), value) }
    }

    fn barrier(&mut self) {
        cortex_m::asm::dsb();
    }
}

pub fn advance(reset: u32, options: u32) -> Result<Update, Error> {
    // FLASH_OPTR.SRAM_RST must permit retention; TZEN must be clear.
    if options & 0x8000_8000 != 0x0000_8000 {
        return Err(Error::UnsupportedOptions);
    }
    if reset & 0xfe00_0000 == 0 {
        return Err(Error::MissingResetCause);
    }
    journal::advance(&mut Retained, journal::warm_reset(reset))
}
