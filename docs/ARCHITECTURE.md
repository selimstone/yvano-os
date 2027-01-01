# YVANO OS Architecture

## MVP 0.1.0

The stable baseline is a two-image UEFI boot chain for x86-64:

1. Firmware launches `EFI/BOOT/BOOTX64.EFI`.
2. The Rust UEFI bootloader opens the filesystem associated with its own image, reads `EFI/BOOT/YVANO.EFI`, and loads/starts that image through UEFI `LoadImage` and `StartImage`.
3. The kernel image prints the YVANO banner through the UEFI text console.
4. The kernel calls `ExitBootServices`, takes responsibility for the machine, writes a confirmation banner to COM1, and enters a `hlt` loop.

For this first milestone the kernel is also packaged as a UEFI PE/COFF image. This is a deliberate bootstrap simplification, not the intended final kernel image format.

## 0.2.0 graphics milestone

The development branch `mvp/0.2.0` adds a first GOP framebuffer path:

1. The kernel locates and opens `GraphicsOutput` while Boot Services are available.
2. It captures framebuffer base, byte size, resolution, scanline stride, and supported RGB/BGR pixel order.
3. It closes the GOP protocol handle before calling `ExitBootServices`.
4. After the handoff, the graphics module writes pixels directly to the captured framebuffer using volatile byte writes. It does not call UEFI protocols or allocate memory.
5. A small bitmap-font renderer and bounded rectangle/pixel primitives draw a static graphics milestone screen.

The framebuffer is firmware-configured device memory, not general RAM. The kernel does not yet establish its own page tables or PCI/GPU driver. Direct access is therefore limited to firmware modes whose framebuffer remains mapped and writable after handoff. Bitmask and BltOnly modes are rejected.

## Current boundaries

- Architecture: x86-64
- Firmware: UEFI
- Language: Rust, `no_std`
- Boot path: removable-media fallback path `EFI/BOOT/BOOTX64.EFI`
- Kernel image: `EFI/BOOT/YVANO.EFI` (UEFI PE/COFF during bootstrap)
- Graphics: GOP framebuffer direct access in the 0.2.0 development branch
- Diagnostics: COM1 serial output
- Emulator: QEMU + OVMF

## Not implemented yet

The project still lacks a custom ELF loader, GDT/IDT setup, CPU exception handlers, physical and virtual memory management, interrupt controller setup, scheduler, native USB/xHCI/HID drivers, a window manager, persistent storage drivers, FAT32, userspace, and an interactive desktop. Firmware input or filesystem protocols must not be described as native kernel drivers.

## Next milestones

1. Native kernel entry ABI and versioned boot information.
2. GDT, IDT, exception handlers, and memory map ownership.
3. Physical frame allocator and kernel heap.
4. Native PCI and xHCI controller discovery.
5. USB HID keyboard and mouse.
6. Storage transport and FAT32 read/write.
7. Interactive window manager and desktop applications.
