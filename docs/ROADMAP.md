# YVANO OS Roadmap

A milestone is complete only when its exit criterion is tested and documented. A visual placeholder does not count as an interactive feature, and a successful build does not count as a hardware test.

## M0 — Repository bootstrap
- [x] Establish repository identity and initial documentation
- [x] Add Rust workspace and toolchain configuration
- [x] Add CI formatting, lint, and target checks

## M1 — Minimal UEFI MVP 0.1.0
- [x] Add Rust UEFI bootloader
- [x] Load a separate kernel image from the EFI system partition
- [x] Start the kernel image through UEFI image services
- [x] Print the MVP banner from the kernel
- [x] Exit UEFI Boot Services in the kernel
- [x] Emit a post-handoff COM1 confirmation
- [x] Verify QEMU/OVMF test in CI
- [ ] Verify local QEMU boot on Windows
- [ ] Verify physical USB boot on supported x86-64 UEFI hardware

## M2 — GOP framebuffer graphics foundation (0.2.0 development)
- [x] Capture GOP framebuffer address and mode before ExitBootServices
- [x] Release the GOP protocol handle before firmware handoff
- [x] Add bounded pixel and rectangle drawing
- [x] Add a minimal bitmap text renderer
- [x] Use framebuffer primitives for the post-ExitBootServices desktop rendering prototype
- [ ] Verify framebuffer output in QEMU/OVMF CI
- [ ] Verify framebuffer output in local Windows QEMU
- [ ] Verify framebuffer output on physical Acer hardware

## M3 — Native kernel foundations
- [ ] Replace the UEFI PE/COFF kernel image with a freestanding ELF kernel and custom loader
- [x] Establish ring-0 GDT and fail-safe IDT (all vectors halt; IRQs remain disabled)
- [ ] Handle CPU exceptions and page faults
- [ ] Establish a versioned boot information ABI
- [x] Parse the final UEFI memory map and identify conventional-memory ranges
- [x] Add a bounded 4 KiB physical frame allocator (physical addresses only; not yet mapped)
- [ ] Implement virtual memory
- [ ] Implement a kernel heap allocator

## M4 — Interrupts and device discovery
- [ ] Add interrupt descriptor and controller setup
- [ ] Add PCI configuration-space discovery
- [ ] Discover xHCI controllers without claiming device support prematurely
- [ ] Implement USB enumeration and transfer primitives
- [ ] Implement USB HID keyboard and mouse reports

## M5 — Interactive desktop
- [ ] Add a bounded single-owner kernel input event queue (polling producer; runtime validation pending)
- [ ] Add PS/2 polling mouse cursor and keyboard event handling (QEMU compatibility path; runtime validation pending)
- [ ] Add an early window manager with focus, movement, and close (resize pending; runtime validation pending)
- [ ] Add desktop shell, taskbar, and start menu (runtime validation pending)
- [ ] Add System Information and Settings information windows (runtime validation pending)
- [ ] Add resize support and automated real-input interaction tests
- [ ] Replace PS/2 fallback with PCI-discovered xHCI + USB HID on modern hardware

## M6 — Persistent storage and file manager
- [ ] Add USB Mass Storage Bulk-Only Transport
- [ ] Add block-device abstraction and partition discovery
- [ ] Implement FAT32 read support
- [ ] Implement FAT32 write support
- [ ] Add directory and file operations
- [ ] Add file manager and text editor
- [ ] Verify data survives a full QEMU reboot

## M7 — Integration and physical hardware
- [ ] Run repeatable QEMU/OVMF boot and interaction tests
- [ ] Verify USB keyboard and mouse in QEMU
- [ ] Verify persistent storage in QEMU
- [ ] Prepare a removable-media image without touching internal disks
- [ ] Test external USB keyboard, mouse, and storage on Acer Nitro ANV15-52
- [ ] Document unsupported internal laptop devices and remaining limitations

## Release gate for 0.2.0

Do not tag or publish 0.2.0 as a completed desktop MVP until the interactive desktop, native input, persistent FAT32 writes, and reboot persistence criteria above have actually passed. The current GOP screen is an intermediate graphics milestone only.
