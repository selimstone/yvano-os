# YVANO OS Architecture

> **Dal kapsamı (MVP 0.1.0):** Bu dal yalnızca UEFI bootloader/kernel açılış zincirini kapsar. GOP masaüstü, PS/2 girdi, dosya sistemi, ağ, güç yönetimi ve güncelleme özellikleri bu sürümde yoktur; sonraki sürüm dallarına aittir.

## MVP 0.1.0 scope

The MVP is a two-image UEFI boot chain for x86-64:

1. Firmware launches `EFI/BOOT/BOOTX64.EFI`.
2. The Rust UEFI bootloader opens the filesystem associated with its own image, reads `EFI/BOOT/YVANO.EFI`, and loads/starts that image through UEFI `LoadImage` and `StartImage`.
3. The kernel image prints the YVANO banner through the UEFI text console.
4. The kernel calls `ExitBootServices`, takes responsibility for the machine, writes a confirmation banner to COM1, and enters a `hlt` loop.

For this first milestone the kernel is also packaged as a UEFI PE/COFF image. This keeps the initial loader small and lets the project validate the bootloader-to-kernel transition before implementing a custom ELF loader. It is a deliberate MVP simplification, not the intended final kernel image format.

## Current boundaries

- Architecture: x86-64
- Firmware: UEFI
- Language: Rust, `no_std`
- Boot path: removable-media fallback path `EFI/BOOT/BOOTX64.EFI`
- Kernel image: `EFI/BOOT/YVANO.EFI`
- Console: UEFI text output before ExitBootServices
- Diagnostics: COM1 serial output after ExitBootServices
- Emulator: QEMU + OVMF

## Post-MVP work

The MVP does not include a custom ELF loader, GDT/IDT setup, exception handlers, physical or virtual memory manager, scheduler, filesystem, device drivers, userspace, or desktop environment. Those remain future milestones.
