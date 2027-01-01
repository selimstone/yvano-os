# YVANO OS

**An independent x86_64 desktop operating system built from scratch with Rust.**

> **Development note:** YVANO OS is being developed by Selim Aktaş with assistance from ChatGPT. ChatGPT supports research, architecture planning, implementation guidance, documentation, and code review. Project direction and repository ownership remain with the project maintainer.

YVANO is an experimental, open-source operating system project. Its long-term goal is to provide a native desktop environment on top of a kernel, boot path, memory manager, process model, drivers, and filesystem developed specifically for YVANO.

> **Status: Pre-alpha / project bootstrap.** Nothing in this repository should be considered a working operating system yet.

## Project principles

- Build the kernel and core operating-system services from source.
- Use Rust as the primary implementation language, with assembly only where the architecture requires it.
- Keep the kernel modular and keep the eventual desktop environment in userspace.
- Develop and test in QEMU before attempting real-hardware support.
- Prefer small, testable milestones and document design decisions.

## Initial target

| Area | Initial decision |
|---|---|
| CPU architecture | x86_64 |
| Firmware | UEFI |
| Kernel | Custom Rust `no_std` kernel |
| Boot path | Custom Rust UEFI loader |
| First emulator | QEMU + OVMF |
| First output | Serial console (COM1) |
| Graphics | UEFI GOP framebuffer, then a native 2D stack |
| Repository license | MIT |

## Roadmap

1. Repository and toolchain bootstrap
2. UEFI bootloader and kernel handoff
3. Kernel entry point, serial logging, panic handling
4. CPU exceptions, GDT, IDT, and memory management
5. Interrupts, timer, keyboard, and basic drivers
6. Scheduling, processes, userspace, and system calls
7. VFS and persistent storage
8. Graphics, compositor, and window management
9. Desktop shell and native applications
10. Hardware compatibility, installer, and release engineering

See [ROADMAP.md](docs/ROADMAP.md) and [ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Development

The first development environment is planned around Rust, QEMU, and OVMF. Build instructions will be added once the first bootable milestone and exact toolchain are in place.

## Project status

This project is under active initial design. APIs, architecture, and directory layout may change before the first tagged release.

## License

YVANO OS is released under the MIT License. See the [`LICENSE`](LICENSE) file for the full license text.
