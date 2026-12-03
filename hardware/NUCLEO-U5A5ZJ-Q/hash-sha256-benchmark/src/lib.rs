//! Host-testable board timing and retained journal logic.

#![no_std]

#[path = "../../fast-aes-gcm-benchmark/src/journal.rs"]
pub mod journal;
#[path = "../../aes-gcm-benchmark/src/timing.rs"]
pub mod timing;

pub mod packing;
