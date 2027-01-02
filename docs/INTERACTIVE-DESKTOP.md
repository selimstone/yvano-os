# YVANO OS — Interactive desktop implementation status

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

## Implemented

- GOP framebuffer desktop with a graphite/blue visual hierarchy, large application cards, a current graphics/input/storage status panel, taskbar, Start menu, pointer, and distinct window surfaces.
- System Information and Settings information windows.
- A bounded window manager with one instance per built-in app, focus/raise, cascaded window placement, title-bar movement, bottom-right resizing, minimizing, taskbar restore, and close.
- PS/2 keyboard text entry in the terminal's fixed-size RAM buffer, including Backspace and Enter.
- Four explicit terminal built-ins: `help`, `clear`, `about`, and `status`. Unknown commands return an error line. These commands do not pretend to access files or launch processes.
- Fixed-capacity input queue and a bounded per-loop PS/2 polling read.
- Cursor movement, window dragging/resizing, and click/key state changes use clipped dirty-region composition rather than repainting the full desktop. Overlapping old/new damage rectangles are coalesced, and wallpaper rendering iterates only inside the active clip.
- Mouse-motion serial diagnostics are emitted once, not once per movement packet.\n- Clicks and keyboard-driven UI state changes repaint only affected window, menu, cursor, and taskbar regions instead of repainting the whole desktop.
- Clicking an already focused, topmost window no longer raises its z-order or repaints the window; focus changes occur only when a different window is selected.
- CI QEMU/QMP test that injects events into QEMU's emulated PS/2 devices and checks serial markers for cursor movement, Start, app open, move, text entry, command execution, resize, minimize, restore, and close.

## Hardware and correctness limits

This is **not** a USB HID driver. Input currently uses the classic i8042/PS/2-compatible device path exposed by QEMU. PCI discovery, xHCI controller support, USB enumeration, HID report parsing, and USB interrupt transfers are not implemented. Internal laptop touchpads and keyboards are not supported.

CPU interrupts remain disabled. Input is polled by the kernel main loop; the current GDT/IDT setup is not full IRQ or exception handling. This implementation does not complete timer, APIC, scheduler, virtual memory, or heap support. The physical frame allocator still only returns physical addresses.

Terminal input exists only in a temporary RAM buffer. There is no FAT filesystem, persistent file access, file manager, or text editor. A real-time clock and date are omitted until a supported timer/clock source exists. Settings are informational/read-only.

## QEMU test

From Windows PowerShell in the repository root:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

The QEMU input CI test starts a separate QEMU/OVMF instance and uses QMP `input-send-event` to drive virtual mouse and keyboard device events. It performs a rapid 32-point pointer sweep, opens the context menu through a real click, verifies dirty-region redraws, clicks inside the already focused Terminal window to assert that this no-op focus action does not trigger a redraw, and drags the Terminal title bar through multiple intermediate positions while asserting that the drag uses dirty-region rendering. Mouse-motion and interaction diagnostics remain one-shot. The test verifies state transitions through kernel serial markers; it does not inject synthetic `InputEvent` values into the desktop itself.

The result is an **emulator integration test**, not a physical USB or Acer laptop test. QEMU's PS/2 path does not demonstrate xHCI/HID compatibility.

## Remaining required work

1. Establish a kernel-owned virtual address space and page-table manager.
2. Add a kernel heap and explicit image/stack/framebuffer reservations.
3. Install CPU exception handlers, PIC/APIC configuration, real IRQ handlers, and a timer.
4. Add PCI discovery, xHCI, USB enumeration, and USB HID keyboard/mouse.
5. Implement block-device access, USB mass storage, partition discovery, and a read/write FAT32 driver.
6. Build a persistent file manager and text editor on the filesystem API.
7. Verify create/write/reboot/read persistence using a disposable QEMU disk image.
8. Run QEMU long-duration and failure-path tests, capture and inspect desktop screenshots, then test supported external USB peripherals on the Acer Nitro ANV15-52.

Acer compatibility, physical-device operation, file persistence, and the 0.2.0 desktop MVP release are not claimed until their tests pass.


## QEMU visual captures

The CI interaction test uses the QMP `screendump` command, converts its raw PPM output to standards-compliant PNG, and saves the real guest framebuffer: initial desktop, System Information, two open windows, Start menu, and Terminal command output. They are uploaded as the `yvano-os-0.2.0-qemu-desktop-screenshots` Actions artifact. These captures are for visual inspection of implemented screens only; they do not imply a File Manager or text editor exists.
