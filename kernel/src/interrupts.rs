//! Minimal x86-64 GDT and fail-safe IDT setup.
//!
//! All vectors currently route to a non-returning halt stub. This prevents
//! returning through an unknown firmware handler; real exception diagnostics
//! and interrupt handlers are separate milestones.

use core::arch::{asm, global_asm};

static GDT: [u64; 3] = [
    0,
    0x00AF_9B00_0000_FFFF, // Ring 0, 64-bit code; accessed bit is pre-set.
    0x00CF_9300_0000_FFFF, // Ring 0 data; accessed bit is pre-set.
];

#[repr(C, packed)]
struct DescriptorTablePointer {
    limit: u16,
    base: u64,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    options: u16,
    offset_middle: u16,
    offset_high: u32,
    reserved: u32,
}

impl IdtEntry {
    const MISSING: Self = Self {
        offset_low: 0,
        selector: 0,
        options: 0,
        offset_middle: 0,
        offset_high: 0,
        reserved: 0,
    };

    fn interrupt_gate(handler: u64) -> Self {
        Self {
            offset_low: handler as u16,
            selector: 0x08,
            options: 0x8E,
            offset_middle: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        }
    }
}

static mut IDT: [IdtEntry; 256] = [IdtEntry::MISSING; 256];

global_asm!(
    ".global yvano_load_gdt",
    "yvano_load_gdt:",
    "lgdt [rcx]",
    "push 0x08",
    "lea rax, [rip + 1f]",
    "push rax",
    "retfq",
    "1:",
    "mov ax, 0x10",
    "mov ds, ax",
    "mov es, ax",
    "mov ss, ax",
    "ret",
    ".global yvano_exception_halt",
    "yvano_exception_halt:",
    "cli",
    "2:",
    "hlt",
    "jmp 2b",
);

unsafe extern "C" {
    fn yvano_load_gdt(pointer: *const DescriptorTablePointer);
    fn yvano_exception_halt() -> !;
}

/// Install a small kernel GDT and a fail-safe IDT.
///
/// Interrupts remain disabled. Every IDT vector points to a handler that
/// halts the CPU permanently; no IRQ or exception is claimed as handled.
pub(super) unsafe fn initialize() {
    // SAFETY: The GDT is static for the lifetime of the kernel and the
    // descriptor pointer references its exact byte range.
    let gdtr = DescriptorTablePointer {
        limit: (core::mem::size_of_val(&GDT) - 1) as u16,
        base: core::ptr::addr_of!(GDT) as u64,
    };

    // SAFETY: This assembly loads the new GDT, reloads CS, and refreshes the
    // data segment selectors with the ring-0 descriptors defined above.
    unsafe {
        asm!("cli", options(nomem, nostack));
        yvano_load_gdt(&gdtr);
    }

    let handler = yvano_exception_halt as *const () as usize as u64;
    let idt_ptr = core::ptr::addr_of_mut!(IDT).cast::<IdtEntry>();

    // SAFETY: IDT is a static 256-entry table and every write stays in bounds.
    unsafe {
        for vector in 0..256 {
            idt_ptr.add(vector).write(IdtEntry::interrupt_gate(handler));
        }
    }

    let idtr = DescriptorTablePointer {
        limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
        base: idt_ptr as u64,
    };

    // SAFETY: IDTR points to the initialized static IDT. Interrupts remain
    // disabled until real interrupt controllers and handlers are installed.
    unsafe {
        asm!("lidt [{}]", in(reg) &idtr, options(readonly, nostack, preserves_flags));
    }
}
