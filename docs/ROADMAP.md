# YVANO OS Roadmap

> **Dal kapsamı (MVP 0.1.0):** Bu dal yalnızca UEFI bootloader/kernel açılış zincirini kapsar. GOP masaüstü, PS/2 girdi, dosya sistemi, ağ, güç yönetimi ve güncelleme özellikleri bu sürümde yoktur; sonraki sürüm dallarına aittir.

A milestone is complete only when its exit criterion is tested and documented.

## M0 — Repository bootstrap
- [x] Establish repository identity and initial documentation
- [x] Add Rust workspace and toolchain configuration
- [x] Add CI formatting, lint, and target checks

## M1 — Minimal UEFI MVP
- [x] Add Rust UEFI bootloader
- [x] Load a separate kernel image from the EFI system partition
- [x] Start the kernel image through UEFI image services
- [x] Print the MVP banner from the kernel
- [x] Exit UEFI Boot Services in the kernel
- [x] Emit a post-handoff COM1 confirmation
- [x] Verify QEMU/OVMF test in CI
- [ ] Verify local QEMU boot on Windows
- [ ] Verify physical USB boot on supported x86-64 UEFI hardware

**Exit criterion:** QEMU/OVMF reaches the kernel and the COM1 log contains all four MVP banner lines after the kernel has exited UEFI Boot Services.

## M2 — Native kernel foundations
- [ ] Replace the UEFI PE/COFF kernel image with a freestanding ELF kernel and a custom ELF loader
- [ ] Establish GDT and IDT
- [ ] Handle CPU exceptions and page faults
- [ ] Establish explicit kernel entry ABI and boot information contract

## M3 — Memory and devices
- [ ] Parse and own the UEFI memory map
- [ ] Implement physical frame allocation and virtual memory
- [ ] Add framebuffer output independent of UEFI console
- [ ] Add basic interrupt and device support

## M4 — Runtime
- [ ] Implement a scheduler and basic userspace
- [ ] Define system calls
- [ ] Add storage and filesystem support

## M5 — Desktop and hardware
- [ ] Add graphics, compositor, and desktop shell
- [ ] Expand hardware support and prepare an installer
