# YVANO OS Roadmap

This roadmap describes intended milestones, not completed functionality.

## M0 — Repository bootstrap
- [x] Establish repository identity and initial documentation
- [x] Add Rust workspace and toolchain configuration
- [ ] Add CI formatting, lint, and build checks

## M1 — First boot
- [ ] Implement UEFI boot application
- [ ] Load a kernel ELF image
- [ ] Define and validate the boot-information handoff
- [ ] Exit UEFI boot services safely
- [ ] Enter the kernel and print a serial banner in QEMU

**Exit criterion:** a reproducible QEMU/UEFI run reaches the custom kernel and emits a YVANO banner over COM1.

## M2 — CPU foundations
- [ ] Establish GDT and IDT
- [ ] Handle CPU exceptions and page faults
- [ ] Add structured panic diagnostics

## M3 — Memory management
- [ ] Parse the firmware memory map
- [ ] Implement physical frame allocation
- [ ] Establish kernel page tables and virtual-memory primitives
- [ ] Add a kernel heap allocator

## M4 — Interrupts and devices
- [ ] Configure interrupt controllers and a timer
- [ ] Add keyboard input
- [ ] Add framebuffer drawing primitives

## M5 — Tasks and userspace
- [ ] Implement context switching and a scheduler
- [ ] Define the system-call ABI
- [ ] Enter ring 3 and run a minimal userspace program

## M6 — Storage
- [ ] Define VFS interfaces
- [ ] Add an initial in-memory filesystem
- [ ] Add a virtual block-device driver and persistent filesystem support

## M7 — Native graphics
- [ ] Add fonts and a 2D renderer
- [ ] Implement a compositor and window management
- [ ] Move the desktop shell into userspace

## M8 — Desktop preview
- [ ] Build a terminal, file manager, settings app, and launcher
- [ ] Add application lifecycle and basic IPC

## M9 — Hardware and release readiness
- [ ] Networking and audio foundations
- [ ] Installer and disk-image tooling
- [ ] Security review and compatibility testing
- [ ] Publish a documented, reproducible pre-release

A milestone is complete only when its exit criterion is tested and documented. A roadmap checkbox is not evidence that a feature works.
