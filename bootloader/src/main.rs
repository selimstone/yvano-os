#![no_main]
#![no_std]

//! First-stage UEFI application for YVANO OS.

use log::info;
use uefi::prelude::*;

/// UEFI application entry point.
///
/// This first milestone verifies that firmware can load and execute our
/// Rust UEFI binary. Kernel loading and the boot-services handoff come next.
#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();

    info!("================================");
    info!("          YVANO OS");
    info!("     Rust UEFI bootloader");
    info!("================================");
    info!("Bootloader started successfully.");

    Status::SUCCESS
}
