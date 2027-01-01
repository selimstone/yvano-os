#![no_std]

//! Core kernel library for YVANO OS.
//!
//! This crate is intentionally `no_std`. Architecture setup, memory management,
//! interrupts, scheduling, drivers, and system calls will be added in separate
//! modules as their milestones are implemented and tested.

/// Current kernel implementation version.
pub const KERNEL_VERSION: &str = env!("CARGO_PKG_VERSION");
