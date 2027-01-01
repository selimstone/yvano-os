# YVANO OS Architecture

## Scope

YVANO is a from-scratch operating-system project targeting x86_64 PCs. The initial implementation uses UEFI firmware and a custom Rust boot application to load a custom Rust kernel. Linux is not part of the runtime system.

## High-level layers

1. **Firmware:** UEFI initializes the platform and launches the YVANO boot application.
2. **Boot application:** discovers firmware services, loads the kernel image, gathers the memory map and framebuffer metadata, then exits boot services and transfers control.
3. **Kernel:** a freestanding `no_std` Rust binary/library responsible for CPU setup, memory, interrupts, scheduling, drivers, system calls, and core resource management.
4. **Userspace:** a future set of isolated processes, system services, shell, compositor, and desktop applications.
5. **Desktop:** a native graphics stack and windowing environment running above the kernel interfaces.

## Kernel design

The initial kernel direction is a modular monolithic kernel. Core services execute in kernel mode, but the codebase is divided into explicit subsystems. The long-term desktop and ordinary applications are intended to run in user mode rather than being embedded in the kernel.

## Initial platform

- Architecture: x86_64
- Firmware: UEFI
- Emulator: QEMU with OVMF firmware
- First diagnostics: serial output through COM1
- First graphics interface: UEFI GOP framebuffer information passed through a versioned boot-information structure

## Boot handoff contract

The boot application must collect all information the kernel needs before calling `ExitBootServices`, including the final UEFI memory map, framebuffer description, and relevant firmware table pointers. After boot services are exited, the kernel must not call UEFI boot-service functions.

The handoff structure will live in `crates/boot-info` and will be versioned as it evolves. Pointers and memory regions must have documented ownership and lifetime rules.

## Engineering constraints

- Keep unsafe Rust small, documented, and isolated behind subsystem boundaries.
- Do not assume a fixed physical memory layout.
- Validate all addresses, lengths, and alignment at trust boundaries.
- Prefer QEMU reproducibility before adding real-hardware-specific behavior.
- Add a test or an observable boot-time check for each milestone.
