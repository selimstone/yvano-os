#![no_main]
#![no_std]

//! YVANO kernel entry point. The first interactive shell currently uses the
//! firmware-provided framebuffer and a polled legacy PS/2 compatibility path.

mod desktop;
mod font;
mod graphics;
mod input;
mod interrupts;
mod memory;
mod notifications;
mod ramfs;
mod rtc;

use desktop::{Desktop, PowerAction};
use graphics::{Framebuffer, PixelOrder};
use input::{EventQueue, InputEvent, Ps2Controller};
use uefi::{
    boot,
    prelude::*,
    proto::console::gop::{GraphicsOutput, PixelFormat},
};
/// SBAT metadata embedded by the linker in this EFI image.
#[used]
#[unsafe(link_section = ".sbat")]
static SBAT_METADATA: [u8; 150] = *b"sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md\nyvano,1,Selim Aktas,YVANO OS,0.3.1,https://github.com/selimstone/yvano-os\n";

#[entry]
fn main() -> Status {
    uefi::helpers::init().expect("kernel helper initialization failed");

    // Build the static font cache while firmware allocation is available.
    let inter_ready = font::initialize();

    let mut framebuffer = capture_framebuffer();
    let software_backbuffer_ready = if let Some(fb) = framebuffer.as_mut() {
        fb.enable_backbuffer()
    } else {
        false
    };
    uefi::println!("");
    uefi::println!("YVANO OS");
    uefi::println!("Kernel successfully started.");
    uefi::println!("Capturing UEFI GOP framebuffer...");
    if framebuffer.is_some() {
        uefi::println!("Framebuffer available. Leaving UEFI boot services...");
    } else {
        uefi::println!("Direct framebuffer unavailable; serial diagnostics remain active.");
    }

    // SAFETY: The kernel takes ownership of the machine after releasing all
    // borrowed UEFI protocol handles in capture_framebuffer.
    let memory_map = unsafe { boot::exit_boot_services(None) };
    let mut frame_allocator = memory::PhysicalFrameAllocator::from_memory_map(&memory_map);

    serial_initialize();
    serial_write(if software_backbuffer_ready {
        b"Software framebuffer backbuffer: READY (2x supersampled)\r\n"
    } else {
        b"Software framebuffer backbuffer: UNAVAILABLE; direct GOP rendering\r\n"
    });
    serial_write(if inter_ready {
        b"Inter font atlas: READY\r\n"
    } else {
        b"Inter font atlas: UNAVAILABLE\r\n"
    });
    serial_write(b"Installing GDT and fail-safe IDT...\r\n");
    unsafe { interrupts::initialize() };
    serial_write(b"GDT/IDT initialization: PASS (IRQs remain disabled)\r\n");
    serial_write(b"YVANO OS\r\n");
    serial_write(b"Minimal Operating System\r\n");
    serial_write(b"Kernel successfully started.\r\n");
    serial_write(b"MVP Version 0.1.0\r\n");
    serial_write(b"YVANO OS 0.2.0 interactive input milestone\r\n");
    serial_write(b"UEFI Boot Services exited.\r\n");
    serial_write(b"Conventional memory regions: ");
    serial_write_u64(frame_allocator.region_count() as u64);
    serial_write(b"\r\n");
    serial_write(b"Total conventional 4 KiB frames: ");
    serial_write_u64(frame_allocator.total_frames());
    serial_write(b"\r\n");
    serial_write(b"Available 4 KiB frames before self-check: ");
    serial_write_u64(frame_allocator.available_frames());
    serial_write(b"\r\n");

    let first_frame = frame_allocator.allocate_frame();
    let second_frame = frame_allocator.allocate_frame();
    let allocator_ok = matches!(
        (first_frame, second_frame),
        (Some(first), Some(second))
            if first != second
                && first % memory::PAGE_SIZE_FOR_DIAGNOSTICS == 0
                && second % memory::PAGE_SIZE_FOR_DIAGNOSTICS == 0
    );
    if allocator_ok
        && frame_allocator.allocated_frames() == 2
        && frame_allocator.available_frames() + frame_allocator.allocated_frames()
            == frame_allocator.total_frames()
    {
        serial_write(
            b"Physical frame allocator self-check: PASS (alignment, uniqueness, accounting)\r\n",
        );
    } else {
        serial_write(b"Physical frame allocator self-check: FAIL\r\n");
    }

    let mut controller = Ps2Controller::new();
    let device_status = controller.initialize();
    serial_write(b"PS/2 keyboard: ");
    serial_write(if device_status.keyboard {
        b"READY\r\n"
    } else {
        b"NOT AVAILABLE\r\n"
    });
    serial_write(b"PS/2 mouse: ");
    serial_write(if device_status.mouse {
        b"READY\r\n"
    } else {
        b"NOT AVAILABLE\r\n"
    });
    serial_write(b"Input mode: bounded PS/2 polling (not USB HID, no IRQs)\r\n");

    if let Some(ref mut fb) = framebuffer {
        let (width, height) = fb.dimensions();
        let mut desktop = Desktop::new(width, height);
        let mut events = EventQueue::new();
        let initial_time = rtc::read();
        desktop.update_clock(initial_time);
        serial_write(if initial_time.is_some() {
            b"RTC time source: READY\r\n"
        } else {
            b"RTC time source: UNAVAILABLE\r\n"
        });
        serial_write(b"Framebuffer resolution: ");
        serial_write_u64(width as u64);
        serial_write(b"x");
        serial_write_u64(height as u64);
        serial_write(b"\r\n");
        desktop.draw(fb);
        fb.present_dirty();
        serial_write(b"Interactive framebuffer desktop initialized.\r\n");

        let mut clock_poll_counter = 0u32;
        let mut mouse_motion_reported = false;
        let mut interaction_redraw_reported = false;
        let mut focused_click_reported = false;
        let mut window_move_fast_path_reported = false;
        let mut window_drag_action_reported = false;
        let mut cursor_redraw_reported = false;
        let mut taskbar_switches = 0u8;
        let mut file_name_typing_reported = false;
        let mut search_click_reported = false;
        let mut empty_slot_click_reported = false;
        let mut notification_target_reported = false;
        let mut notification_click_reported = false;
        let mut first_left_click_location_reported = false;
        let mut first_nonzero_mouse_buttons_reported = false;
        let mut raw_mouse_button_packet_reported = false;

        loop {
            controller.poll(&mut events);
            let (raw_button_bytes, _sync_rejections, parsed_button_packets, last_button_status) =
                controller.mouse_debug_counters();
            if raw_button_bytes > 0 && !raw_mouse_button_packet_reported {
                serial_write(b"PS/2 raw mouse button status byte: ");
                serial_write_u64(last_button_status as u64);
                serial_write(b"\r\nPS/2 raw mouse button bytes: ");
                serial_write_u64(raw_button_bytes);
                serial_write(b"\r\nPS/2 parsed mouse button packets: ");
                serial_write_u64(parsed_button_packets);
                serial_write(b"\r\nPS/2 raw mouse button diagnostic: PASS\r\n");
                raw_mouse_button_packet_reported = true;
            }
            let before = desktop.snapshot();
            let mut left_click_seen = false;
            let mut window_drag_moved = false;

            clock_poll_counter = clock_poll_counter.wrapping_add(1);
            if clock_poll_counter >= 10_000_000 {
                clock_poll_counter = 0;
                desktop.update_clock(rtc::read());
            }

            // Process queued input as one state transition. Repainting happens
            // once from the before/after snapshots, not once per PS/2 packet.
            while let Some(event) = events.pop() {
                match event {
                    InputEvent::MouseMove { .. } => {
                        let old_window_position = desktop.snapshot().top_window_position;
                        let _ = desktop.handle_event(event);
                        window_drag_moved |=
                            old_window_position != desktop.snapshot().top_window_position;
                    }
                    InputEvent::MouseButtons { buttons } => {
                        if buttons != 0 && !first_nonzero_mouse_buttons_reported {
                            serial_write(b"PS/2 first nonzero mouse button mask: ");
                            serial_write_u64(buttons as u64);
                            serial_write(b"\r\nPS/2 nonzero mouse button event: PASS\r\n");
                            first_nonzero_mouse_buttons_reported = true;
                        }
                        left_click_seen |= buttons & 1 != 0;
                        let _ = desktop.handle_event(event);
                    }
                    _ => {
                        let _ = desktop.handle_event(event);
                    }
                }
            }

            if let Some(action) = desktop.take_power_action() {
                let (reset_type, message) = match action {
                    PowerAction::Shutdown => (
                        uefi::runtime::ResetType::SHUTDOWN,
                        b"Power action requested: shutdown\r\n" as &[u8],
                    ),
                    PowerAction::Reboot => (
                        uefi::runtime::ResetType::WARM,
                        b"Power action requested: reboot\r\n" as &[u8],
                    ),
                };
                serial_write(message);
                // UEFI Runtime ResetSystem maps shutdown to the platform's
                // ACPI S5/G2 power state and reboot to a warm platform reset.
                // The firmware may decline runtime resets after ExitBootServices.
                uefi::runtime::reset(reset_type, Status::SUCCESS, None);
                serial_write(b"UEFI ResetSystem returned; requested power action unavailable.\r\n");
                desktop.report_power_action_unavailable();
            }

            let after = desktop.snapshot();
            if after.turkish_input_chars > before.turkish_input_chars {
                serial_write(b"Turkish Q keyboard mapping: PASS\r\n");
            }
            // UART writes are blocking on this polling-only kernel. Emit motion
            // diagnostics once, never once per mouse packet during a drag.
            if before.cursor != after.cursor && !mouse_motion_reported {
                serial_write(b"PS/2 mouse motion event: PASS\r\n");
                mouse_motion_reported = true;
            }
            if left_click_seen && !first_left_click_location_reported {
                serial_write(b"PS/2 first left click X: ");
                serial_write_u64(after.cursor.0 as u64);
                serial_write(b"\r\nPS/2 first left click Y: ");
                serial_write_u64(after.cursor.1 as u64);
                serial_write(b"\r\nPS/2 first left click location logged: PASS\r\n");
                first_left_click_location_reported = true;
            }
            let notification_x = width.saturating_sub(46);
            let notification_y = height.saturating_sub(54);
            if (notification_x.saturating_sub(5)..notification_x.saturating_add(34))
                .contains(&after.cursor.0)
                && (notification_y.saturating_sub(5)..notification_y.saturating_add(33))
                    .contains(&after.cursor.1)
                && !notification_target_reported
            {
                serial_write(b"PS/2 notification target position: PASS\r\n");
                notification_target_reported = true;
            }
            if left_click_seen
                && (notification_x.saturating_sub(5)..notification_x.saturating_add(34))
                    .contains(&after.cursor.0)
                && (notification_y.saturating_sub(5)..notification_y.saturating_add(33))
                    .contains(&after.cursor.1)
                && after.cursor_on_taskbar
                && !notification_click_reported
            {
                serial_write(b"PS/2 notification click event: PASS\r\n");
                notification_click_reported = true;
            }
            if before.notification_open != after.notification_open {
                serial_write(if after.notification_open {
                    b"Desktop notification panel open: PASS\r\n"
                } else {
                    b"Desktop notification panel close: PASS\r\n"
                });
            }
            if after.file_operations > before.file_operations {
                serial_write(b"File Manager filesystem mutation: PASS\r\n");
            }
            if before.file_name_editing
                && after.file_name_editing
                && before.file_name_len != after.file_name_len
                && !file_name_typing_reported
            {
                serial_write(b"File Manager filename field input: PASS\r\n");
                file_name_typing_reported = true;
            }
            if !before.start_menu_open && after.start_menu_open {
                serial_write(b"Desktop Start menu click: PASS\r\n");
            }
            if left_click_seen
                && before.cursor_on_taskbar
                && (130..450).contains(&before.cursor.0)
                && before.start_menu_open == after.start_menu_open
                && !search_click_reported
            {
                serial_write(b"Taskbar search click no-op: PASS\r\n");
                search_click_reported = true;
            }
            if left_click_seen
                && before.cursor_on_taskbar
                && (width / 2 + 80..width / 2 + 132).contains(&before.cursor.0)
                && before.start_menu_open == after.start_menu_open
                && !empty_slot_click_reported
            {
                serial_write(b"Taskbar removed launcher slot no-op: PASS\r\n");
                empty_slot_click_reported = true;
            }
            if after.open_windows > before.open_windows {
                serial_write(b"Desktop window open action: PASS\r\n");
            }
            if after.open_windows < before.open_windows {
                serial_write(b"Desktop window close action: PASS\r\n");
            }
            if before.open_windows == after.open_windows
                && after.open_windows > 0
                && before.top_window_position.is_some()
                && after.top_window_position.is_some()
                && before.top_window_position != after.top_window_position
                && !window_drag_action_reported
            {
                serial_write(b"Desktop window drag action: PASS\r\n");
                window_drag_action_reported = true;
            }
            if after.terminal_len > before.terminal_len {
                serial_write(b"Terminal keyboard text input: PASS\r\n");
            }
            if after.terminal_commands > before.terminal_commands {
                serial_write(b"Terminal command execution: PASS\r\n");
            }
            if after.minimized_windows > before.minimized_windows {
                serial_write(b"Desktop window minimize action: PASS\r\n");
            }
            if after.minimized_windows < before.minimized_windows {
                serial_write(b"Desktop window restore action: PASS\r\n");
            }
            if before.top_window_position == after.top_window_position
                && before.top_window_size != after.top_window_size
                && after.top_window_size.is_some()
                && before.top_window_maximized == after.top_window_maximized
            {
                serial_write(b"Desktop window resize action: PASS\r\n");
            }
            if before.top_window_maximized != after.top_window_maximized {
                serial_write(if after.top_window_maximized == Some(true) {
                    b"Desktop window maximize action: PASS\r\n"
                } else {
                    b"Desktop window restore-size action: PASS\r\n"
                });
            }

            if left_click_seen
                && before.cursor_on_taskbar
                && after.cursor_on_taskbar
                && before.active_window != after.active_window
            {
                taskbar_switches = taskbar_switches.saturating_add(1);
                serial_write(b"Taskbar window switch: PASS\r\n");
            }
            if left_click_seen && before == after && !focused_click_reported {
                serial_write(b"Focused window click avoided redraw: PASS\r\n");
                focused_click_reported = true;
            }
            if before != after {
                let interaction_changed = before.interaction_changed(after);
                let used_window_move_fast_path = desktop.redraw_changes(fb, before, after);
                fb.present_dirty();
                if window_drag_moved
                    && used_window_move_fast_path
                    && !window_move_fast_path_reported
                {
                    serial_write(b"Window drag combined-region redraw: PASS\r\n");
                    window_move_fast_path_reported = true;
                }
                if interaction_changed && !interaction_redraw_reported {
                    serial_write(b"Interaction dirty-region redraw: PASS\r\n");
                    interaction_redraw_reported = true;
                } else if !interaction_changed
                    && before.cursor != after.cursor
                    && !cursor_redraw_reported
                {
                    serial_write(b"Cursor-only dirty-region redraw: PASS\r\n");
                    cursor_redraw_reported = true;
                }
            }
            core::hint::spin_loop();
        }
    }

    serial_write(b"GOP framebuffer unavailable; halting after diagnostics.\r\n");
    loop {
        // SAFETY: No framebuffer or scheduler is available for an idle loop.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

fn capture_framebuffer() -> Option<Framebuffer> {
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().ok()?;
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).ok()?;
    let mode = gop.current_mode_info();
    let (width, height) = mode.resolution();
    let stride = mode.stride();

    let order = match mode.pixel_format() {
        PixelFormat::Rgb => PixelOrder::Rgb,
        PixelFormat::Bgr => PixelOrder::Bgr,
        PixelFormat::Bitmask | PixelFormat::BltOnly => return None,
    };

    let (base, size) = {
        let mut firmware_framebuffer = gop.frame_buffer();
        (
            firmware_framebuffer.as_mut_ptr(),
            firmware_framebuffer.size(),
        )
    };
    drop(gop);

    // SAFETY: GOP supplied the device framebuffer address and byte length.
    unsafe { Framebuffer::from_raw(base, size, width, height, stride, order) }
}

fn serial_write_u64(mut value: u64) {
    let mut buffer = [0u8; 20];
    let mut index = buffer.len();
    if value == 0 {
        serial_write(b"0");
        return;
    }
    while value > 0 {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    serial_write(&buffer[index..]);
}

fn serial_initialize() {
    // Initialize the standard PC COM1 UART (I/O base 0x3F8).
    unsafe {
        port_write(0x3F9, 0x00);
        port_write(0x3FB, 0x80);
        port_write(0x3F8, 0x03);
        port_write(0x3F9, 0x00);
        port_write(0x3FB, 0x03);
        port_write(0x3FA, 0xC7);
        port_write(0x3FC, 0x0B);
    }
}

fn serial_write(bytes: &[u8]) {
    for byte in bytes {
        let mut spins = 0usize;
        while spins < 1_000_000 {
            if unsafe { port_read(0x3FD) } & 0x20 != 0 {
                unsafe {
                    port_write(0x3F8, *byte);
                }
                break;
            }
            spins += 1;
        }
    }
}

unsafe fn port_write(port: u16, value: u8) {
    // SAFETY: Caller selects a legacy x86 I/O port and has ring-0 privilege.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

unsafe fn port_read(port: u16) -> u8 {
    let value: u8;
    // SAFETY: Caller selects a legacy x86 I/O port and has ring-0 privilege.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}
