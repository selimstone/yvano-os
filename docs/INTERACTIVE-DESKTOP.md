# YVANO OS — First interactive desktop experiment

## Implemented in this step

- GOP framebuffer desktop with taskbar, desktop icons, Start menu, and windows.
- Window focus, title-bar dragging, and close controls.
- System Information and Settings information windows.
- Terminal window with PS/2 keyboard ASCII input, Backspace, and Enter.
- Bounded i8042 PS/2 polling and a 64-entry single-owner event queue.

## Hardware and correctness limits

This is not a USB HID driver. Input currently uses the classic i8042/PS/2-compatible device path exposed by QEMU. PCI discovery, xHCI controller support, USB enumeration, HID report parsing, and USB interrupt transfers are not implemented. Internal laptop touchpads and keyboards are not supported.

CPU interrupts remain disabled. Input is polled by the kernel main loop; the current GDT/IDT setup is not full IRQ or exception handling. This step does not complete timer, APIC, scheduler, virtual memory, or heap support. The physical frame allocator still only returns physical addresses.

Terminal input exists only in a temporary RAM buffer. There is no FAT filesystem, persistent file access, file manager, or text editor. A clock is omitted until a real timer exists.

## QEMU test

Run the PowerShell build script and then the QEMU launcher from the repository root.

Click inside the QEMU window. With a PS/2-compatible mouse, move the cursor and click Start. Open System Information, Settings, or Terminal. Drag a window by its title bar and close it with the X control. Click inside Terminal and type; Backspace deletes and Enter clears the current line.

The serial marker Interactive framebuffer desktop initialized means the desktop loop was reached. PS/2 keyboard READY and PS/2 mouse READY mean the devices acknowledged initialization commands; those lines alone do not prove mouse movement, clicks, or text entry. Those actions must still be manually verified in the QEMU window.

## Remaining required work

1. Separate boot ABI and kernel-owned virtual memory/page-table setup.
2. Kernel heap and explicit physical-frame reservations.
3. CPU exception frames, PIC/APIC, real IRQ handlers, and timer.
4. PCI discovery, xHCI, and USB HID keyboard/mouse.
5. Automated interaction tests using real QEMU virtual-device input.
6. Persistent block-device and FAT support.
7. External USB keyboard/mouse testing on the Acer Nitro ANV15-52.

Acer compatibility is not claimed until that physical test is run.


## Otomatik QEMU PS/2 etkileşim testi

CI ikinci bir QEMU/OVMF örneği başlatır ve QMP \`input-send-event\` üzerinden sanal klavye/fare aygıtlarına hareket, sol tıklama ve tuş geçişleri gönderir. Kernel seri günlüğünde fare hareketi, Başlat menüsünün açılması, Terminal penceresinin açılması/taşınması/kapatılması ve Terminal'e yazı girişi ayrı işaretlerle doğrulanır.

Bu test gerçek bir QEMU sanal aygıt yolunu çalıştırır; doğrudan masaüstü fonksiyonlarına sahte \`InputEvent\` nesneleri enjekte etmez. Yine de bu **QEMU emülasyon testi**dir; USB HID/xHCI veya fiziksel Acer donanımını doğrulamaz.
