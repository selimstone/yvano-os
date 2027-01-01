#![no_main]
#![no_std]

//! Minimal YVANO kernel entry point.
//!
//! The MVP kernel is delivered as a small UEFI PE/COFF image. The bootloader
//! loads this image from the EFI system partition and starts it as a child
//! image. The kernel prints its banner, exits UEFI boot services, and halts.

use uefi::prelude::*;

#[entry]
fn main() -> Status {
    uefi::helpers::init().expect("kernel helper initialization failed");

    // This is the last screen output: UEFI console services are unavailable
    // after ExitBootServices succeeds.
    uefi::println!("");
    uefi::println!("YVANO OS");
    uefi::println!("Minimal Operating System");
    uefi::println!("Kernel successfully started.");
    uefi::println!("MVP Version 0.1.0");
    uefi::println!("");
    uefi::println!("Leaving UEFI boot services...");

    // SAFETY: This image is the OS kernel entry point. It intentionally takes
    // ownership of the machine from UEFI and does not call boot services again.
    let _memory_map = unsafe { uefi::boot::exit_boot_services(None) };

    serial_initialize();
    serial_write(b"YVANO OS\r\n");
    serial_write(b"Minimal Operating System\r\n");
    serial_write(b"Kernel successfully started.\r\n");
    serial_write(b"MVP Version 0.1.0\r\n");

    // The MVP has no scheduler yet. Keep the CPU in a low-power halt loop.
    loop {
        // SAFETY: HLT is valid at this privilege level and the kernel owns the
        // machine after ExitBootServices.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

fn serial_initialize() {
    // Initialize the standard PC COM1 UART (I/O base 0x3F8).
    unsafe {
        port_write(0x3F9, 0x00);
        port_write(0x3FB, 0x80);
        port_write(0x3F8, 0x03);
        port_write(0x3F9, 0x00);
        port_write(0x3FB, 0x03);
        port_write(0x3FA, 0xC7);
        port_write(0x3FC, 0x0B);
    }
}

fn serial_write(bytes: &[u8]) {
    for byte in bytes {
        let mut spins = 0usize;
        while spins < 1_000_000 {
            let ready = unsafe { port_read(0x3FD) } & 0x20 != 0;
            if ready {
                unsafe {
                    port_write(0x3F8, *byte);
                }
                break;
            }
            spins += 1;
        }
    }
}

unsafe fn port_write(port: u16, value: u8) {
    // SAFETY: The caller is responsible for using a valid x86 I/O port.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

unsafe fn port_read(port: u16) -> u8 {
    let value: u8;
    // SAFETY: The caller is responsible for using a valid x86 I/O port.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}
