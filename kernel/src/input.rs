//! Polled legacy i8042 PS/2 input for early QEMU interaction.
//!
//! This is a compatibility input path, not a USB HID driver. IRQs remain
//! disabled; one kernel execution context polls the controller and feeds a
//! bounded, single-owner event queue.

const DATA_PORT: u16 = 0x60;
const STATUS_PORT: u16 = 0x64;
const INPUT_BUFFER_FULL: u8 = 1 << 1;
const OUTPUT_BUFFER_FULL: u8 = 1;
const AUXILIARY_DATA: u8 = 1 << 5;
const TIMEOUT: usize = 100_000;
const QUEUE_CAPACITY: usize = 64;

#[derive(Clone, Copy)]
pub(super) enum InputEvent {
    MouseMove {
        dx: i16,
        dy: i16,
    },
    MouseButtons {
        buttons: u8,
    },
    Key {
        scancode: u8,
        extended: bool,
        pressed: bool,
        character: Option<char>,
    },
}

/// Fixed-size queue owned and accessed by the kernel's polling loop.
/// There is no interrupt producer, so no lock or unsafe shared state is used.
pub(super) struct EventQueue {
    entries: [Option<InputEvent>; QUEUE_CAPACITY],
    head: usize,
    tail: usize,
    len: usize,
    dropped: u64,
}

impl EventQueue {
    pub(super) const fn new() -> Self {
        Self {
            entries: [None; QUEUE_CAPACITY],
            head: 0,
            tail: 0,
            len: 0,
            dropped: 0,
        }
    }

    fn push(&mut self, event: InputEvent) {
        if self.len == QUEUE_CAPACITY {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        self.entries[self.tail] = Some(event);
        self.tail = (self.tail + 1) % QUEUE_CAPACITY;
        self.len += 1;
    }

    pub(super) fn pop(&mut self) -> Option<InputEvent> {
        if self.len == 0 {
            return None;
        }
        let event = self.entries[self.head].take();
        self.head = (self.head + 1) % QUEUE_CAPACITY;
        self.len -= 1;
        event
    }

    #[allow(dead_code)]
    pub(super) fn dropped(&self) -> u64 {
        self.dropped
    }
}

pub(super) struct DeviceStatus {
    pub(super) keyboard: bool,
    pub(super) mouse: bool,
}

pub(super) struct Ps2Controller {
    mouse_packet: [u8; 3],
    mouse_index: usize,
    extended_scancode: bool,
    shift: bool,
    caps_lock: bool,
    mouse_button_status_bytes: u64,
    mouse_sync_rejections: u64,
    mouse_button_packets: u64,
    last_mouse_status: u8,
    last_mouse_button_status: u8,
}

impl Ps2Controller {
    pub(super) const fn new() -> Self {
        Self {
            mouse_packet: [0; 3],
            mouse_index: 0,
            extended_scancode: false,
            shift: false,
            caps_lock: false,
            mouse_button_status_bytes: 0,
            mouse_sync_rejections: 0,
            mouse_button_packets: 0,
            last_mouse_status: 0,
            last_mouse_button_status: 0,
        }
    }

    /// Initialize the i8042 controller and enable keyboard/mouse scan reporting.
    pub(super) fn initialize(&mut self) -> DeviceStatus {
        if !write_command(0xAD) || !write_command(0xA7) {
            return DeviceStatus {
                keyboard: false,
                mouse: false,
            };
        }

        for _ in 0..32 {
            if read_status() & OUTPUT_BUFFER_FULL == 0 {
                break;
            }
            let _ = unsafe { port_read(DATA_PORT) };
        }

        if !write_command(0x20) {
            return DeviceStatus {
                keyboard: false,
                mouse: false,
            };
        }
        let Some(mut command_byte) = read_data() else {
            return DeviceStatus {
                keyboard: false,
                mouse: false,
            };
        };

        // Disable IRQ1/IRQ12 for polling, enable both ports and set-2 translation.
        command_byte &= !0x33;
        command_byte |= 0x40;
        if !write_command(0x60) || !write_data(command_byte) {
            return DeviceStatus {
                keyboard: false,
                mouse: false,
            };
        }
        let _ = write_command(0xAE);
        let _ = write_command(0xA8);

        let keyboard = send_keyboard_command(0xF5) && send_keyboard_command(0xF4);
        let mouse = send_mouse_command(0xF6) && send_mouse_command(0xF4);
        DeviceStatus { keyboard, mouse }
    }

    /// Snapshot raw PS/2 mouse button diagnostics for the serial test harness.
    pub(super) fn mouse_debug_counters(&self) -> (u64, u64, u64, u8) {
        (
            self.mouse_button_status_bytes,
            self.mouse_sync_rejections,
            self.mouse_button_packets,
            self.last_mouse_button_status,
        )
    }

    /// Drain a bounded number of controller bytes and enqueue decoded events.
    pub(super) fn poll(&mut self, queue: &mut EventQueue) {
        for _ in 0..16 {
            let status = read_status();
            if status & OUTPUT_BUFFER_FULL == 0 {
                break;
            }
            if status & 0xC0 != 0 {
                let _ = unsafe { port_read(DATA_PORT) };
                continue;
            }
            let byte = unsafe { port_read(DATA_PORT) };
            if status & AUXILIARY_DATA != 0 {
                self.consume_mouse_byte(byte, queue);
            } else {
                self.consume_keyboard_byte(byte, queue);
            }
        }
    }

    fn consume_mouse_byte(&mut self, byte: u8, queue: &mut EventQueue) {
        if self.mouse_index == 0 {
            self.last_mouse_status = byte;
            if byte & 0x07 != 0 {
                self.mouse_button_status_bytes = self.mouse_button_status_bytes.saturating_add(1);
                self.last_mouse_button_status = byte;
            }
            if byte & 0x08 == 0 {
                self.mouse_sync_rejections = self.mouse_sync_rejections.saturating_add(1);
                return;
            }
        }
        self.mouse_packet[self.mouse_index] = byte;
        self.mouse_index += 1;
        if self.mouse_index != 3 {
            return;
        }
        self.mouse_index = 0;

        let flags = self.mouse_packet[0];
        if flags & 0x07 != 0 {
            self.mouse_button_packets = self.mouse_button_packets.saturating_add(1);
        }
        if flags & 0xC0 != 0
            || self.mouse_packet[1] as i8 == i8::MIN
            || self.mouse_packet[2] as i8 == i8::MIN
        {
            return;
        }

        let dx = self.mouse_packet[1] as i8 as i16;
        let dy = self.mouse_packet[2] as i8 as i16;
        if dx != 0 || dy != 0 {
            queue.push(InputEvent::MouseMove { dx, dy });
        }
        queue.push(InputEvent::MouseButtons {
            buttons: flags & 0x07,
        });
    }

    fn consume_keyboard_byte(&mut self, byte: u8, queue: &mut EventQueue) {
        if byte == 0xE0 {
            self.extended_scancode = true;
            return;
        }

        let extended = core::mem::replace(&mut self.extended_scancode, false);
        let pressed = byte & 0x80 == 0;
        let scancode = byte & 0x7F;

        match scancode {
            0x2A | 0x36 if !extended => self.shift = pressed,
            0x3A if !extended && pressed => self.caps_lock = !self.caps_lock,
            _ => {}
        }

        let character = if pressed && !extended {
            turkish_q_for(scancode, self.shift, self.caps_lock)
        } else {
            None
        };

        queue.push(InputEvent::Key {
            scancode,
            extended,
            pressed,
            character,
        });
    }
}

fn shifted(unshifted: char, shifted: char, shift: bool) -> char {
    if shift { shifted } else { unshifted }
}

fn turkish_q_for(code: u8, shift: bool, caps: bool) -> Option<char> {
    let upper = shift ^ caps;
    let letter = |lower: char| match (lower, upper) {
        ('i', true) => 'İ',
        ('ı', true) => 'I',
        (value, true) => value.to_ascii_uppercase(),
        (value, false) => value,
    };

    Some(match code {
        0x02 => shifted('1', '!', shift),
        0x03 => shifted('2', '"', shift),
        0x04 => shifted('3', '^', shift),
        0x05 => shifted('4', '+', shift),
        0x06 => shifted('5', '%', shift),
        0x07 => shifted('6', '&', shift),
        0x08 => shifted('7', '/', shift),
        0x09 => shifted('8', '(', shift),
        0x0A => shifted('9', ')', shift),
        0x0B => shifted('0', '=', shift),
        0x0C => shifted('*', '?', shift),
        0x0D => shifted('-', '_', shift),
        0x10 => letter('q'),
        0x11 => letter('w'),
        0x12 => letter('e'),
        0x13 => letter('r'),
        0x14 => letter('t'),
        0x15 => letter('y'),
        0x16 => letter('u'),
        0x17 => letter('ı'),
        0x18 => letter('o'),
        0x19 => letter('p'),
        0x1A => letter('ğ'),
        0x1B => letter('ü'),
        0x1E => letter('a'),
        0x1F => letter('s'),
        0x20 => letter('d'),
        0x21 => letter('f'),
        0x22 => letter('g'),
        0x23 => letter('h'),
        0x24 => letter('j'),
        0x25 => letter('k'),
        0x26 => letter('l'),
        0x27 => letter('ş'),
        0x28 => letter('i'),
        0x29 => shifted('"', 'é', shift),
        0x2B => shifted(',', ';', shift),
        0x2C => letter('z'),
        0x2D => letter('x'),
        0x2E => letter('c'),
        0x2F => letter('v'),
        0x30 => letter('b'),
        0x31 => letter('n'),
        0x32 => letter('m'),
        0x33 => letter('ö'),
        0x34 => letter('ç'),
        0x35 => shifted('.', ':', shift),
        0x39 => ' ',
        _ => return None,
    })
}

fn read_status() -> u8 {
    // SAFETY: 0x64 is the legacy PC keyboard-controller status port.
    unsafe { port_read(STATUS_PORT) }
}

fn wait_input_empty() -> bool {
    for _ in 0..TIMEOUT {
        if read_status() & INPUT_BUFFER_FULL == 0 {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn wait_output_full() -> bool {
    for _ in 0..TIMEOUT {
        if read_status() & OUTPUT_BUFFER_FULL != 0 {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn write_command(command: u8) -> bool {
    if !wait_input_empty() {
        return false;
    }
    // SAFETY: 0x64 is the legacy PC keyboard-controller command port.
    unsafe { port_write(STATUS_PORT, command) };
    true
}

fn write_data(data: u8) -> bool {
    if !wait_input_empty() {
        return false;
    }
    // SAFETY: 0x60 is the legacy PC keyboard-controller data port.
    unsafe { port_write(DATA_PORT, data) };
    true
}

fn read_data() -> Option<u8> {
    if !wait_output_full() {
        return None;
    }
    // SAFETY: The status port reported one byte available at 0x60.
    Some(unsafe { port_read(DATA_PORT) })
}

fn send_keyboard_command(command: u8) -> bool {
    write_data(command) && read_data() == Some(0xFA)
}

fn send_mouse_command(command: u8) -> bool {
    write_command(0xD4) && write_data(command) && read_data() == Some(0xFA)
}

unsafe fn port_write(port: u16, value: u8) {
    // SAFETY: Caller selects a legacy PC I/O port and has ring-0 I/O privilege.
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
    // SAFETY: Caller selects a legacy PC I/O port and has ring-0 I/O privilege.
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
