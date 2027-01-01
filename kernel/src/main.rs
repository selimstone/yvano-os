#![no_main]
#![no_std]

//! Minimal YVANO kernel entry point.
//!
//! The current development milestone captures UEFI GOP metadata before
//! ExitBootServices, then draws directly to the mapped framebuffer without
//! calling UEFI services. Native device drivers and input handling are later
//! milestones and are not claimed by this graphics preview.

mod graphics;
mod interrupts;
mod memory;

use graphics::{Framebuffer, PixelOrder};
use uefi::{
    boot,
    prelude::*,
    proto::console::gop::{GraphicsOutput, PixelFormat},
};

#[entry]
fn main() -> Status {
    uefi::helpers::init().expect("kernel helper initialization failed");

    // Capture the framebuffer pointer and mode while UEFI Boot Services exist.
    let mut framebuffer = capture_framebuffer();

    uefi::println!("");
    uefi::println!("YVANO OS");
    uefi::println!("Kernel successfully started.");
    uefi::println!("Capturing UEFI GOP framebuffer...");
    if framebuffer.is_some() {
        uefi::println!("Framebuffer available. Leaving UEFI boot services...");
    } else {
        uefi::println!("Direct framebuffer unavailable; serial diagnostics remain active.");
    }

    // SAFETY: The kernel takes ownership of the machine. All UEFI protocol
    // handles and borrowed protocol data are dropped by capture_framebuffer.
    let memory_map = unsafe { boot::exit_boot_services(None) };
    let mut frame_allocator = memory::PhysicalFrameAllocator::from_memory_map(&memory_map);

    serial_initialize();
    serial_write(b"Installing GDT and IDT...\r\n");
    unsafe { interrupts::initialize() };
    serial_write(b"GDT/IDT initialization: PASS\r\n");
    serial_write(b"YVANO OS\r\n");
    serial_write(b"Minimal Operating System\r\n");
    serial_write(b"Kernel successfully started.\r\n");
    serial_write(b"MVP Version 0.1.0\r\n");
    serial_write(b"YVANO OS 0.2.0 graphics milestone\r\n");
    serial_write(b"UEFI Boot Services exited.\r\n");
    serial_write(b"Conventional 4 KiB frames: ");
    serial_write_u64(frame_allocator.total_frames());
    serial_write(b"\r\n");
    if frame_allocator.allocate_frame().is_some() {
        serial_write(b"Physical frame allocator self-check: PASS\r\n");
    } else {
        serial_write(b"Physical frame allocator self-check: NO FRAMES\r\n");
    }

    if let Some(ref mut fb) = framebuffer {
        graphics::draw_desktop(fb);
        serial_write(b"GOP framebuffer desktop preview drawn.\r\n");
    } else {
        serial_write(b"GOP framebuffer unavailable or unsupported.\r\n");
    }

    // The kernel still has no scheduler or native input drivers. Keep the CPU
    // halted until those independent subsystems are implemented.
    loop {
        // SAFETY: HLT is valid at this privilege level after ExitBootServices.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

fn capture_framebuffer() -> Option<Framebuffer> {
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().ok()?;
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).ok()?;
    let mode = gop.current_mode_info();
    let (width, height) = mode.resolution();
    let stride = mode.stride();

    let order = match mode.pixel_format() {
        PixelFormat::Rgb => PixelOrder::Rgb,
        PixelFormat::Bgr => PixelOrder::Bgr,
        PixelFormat::Bitmask | PixelFormat::BltOnly => return None,
    };

    let (base, size) = {
        let mut firmware_framebuffer = gop.frame_buffer();
        (
            firmware_framebuffer.as_mut_ptr(),
            firmware_framebuffer.size(),
        )
    };
    drop(gop);

    // SAFETY: GOP supplied the device framebuffer address and byte length.
    // The drawing module validates the dimensions and every pixel access.
    unsafe { Framebuffer::from_raw(base, size, width, height, stride, order) }
}

fn serial_write_u64(mut value: u64) {
    let mut buffer = [0u8; 20];
    let mut index = buffer.len();
    if value == 0 {
        serial_write(b"0");
        return;
    }
    while value > 0 {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    serial_write(&buffer[index..]);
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
