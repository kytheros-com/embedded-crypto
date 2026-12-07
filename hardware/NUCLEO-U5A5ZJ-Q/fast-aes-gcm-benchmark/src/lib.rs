//! Host-testable cycle window validation shared with the board image.

#![no_std]

#[path = "../../aes-gcm-benchmark/src/timing.rs"]
pub mod timing;

pub mod journal;

pub mod payload;
