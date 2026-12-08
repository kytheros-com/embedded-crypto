//! Experimental CPU-driven cryptographic accelerators for STM32U5A5.
//!
//! The caller supplies peripheral ownership and protected working storage.
//! See the crate README for hardware and integration preconditions.

#![no_std]

pub mod aes_gcm;
mod aes_payload;
mod hash_packing;
pub mod hash_sha256;
