//! Small, firmware-independent drawing primitives for the YVANO framebuffer.
//!
//! The framebuffer address and mode are captured from UEFI GOP before
//! ExitBootServices. No UEFI protocol is called by this module.

#[derive(Clone, Copy)]
pub(super) enum PixelOrder {
    Rgb,
    Bgr,
}

pub(super) struct Framebuffer {
    base: *mut u8,
    size: usize,
    width: usize,
    height: usize,
    stride: usize,
    order: PixelOrder,
}

impl Framebuffer {
    /// # Safety
    /// base must point to a mapped, writable GOP framebuffer of size bytes.
    /// The dimensions and stride must describe that exact framebuffer.
    pub(super) unsafe fn from_raw(
        base: *mut u8,
        size: usize,
        width: usize,
        height: usize,
        stride: usize,
        order: PixelOrder,
    ) -> Option<Self> {
        if base.is_null()
            || width == 0
            || height == 0
            || stride < width
            || stride.checked_mul(height)?.checked_mul(4)? > size
        {
            return None;
        }

        Some(Self {
            base,
            size,
            width,
            height,
            stride,
            order,
        })
    }

    fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn clear(&mut self, color: u32) {
        self.fill_rect(0, 0, self.width, self.height, color);
    }

    fn fill_rect(&mut self, x: usize, y: usize, width: usize, height: usize, color: u32) {
        let x_end = x.saturating_add(width).min(self.width);
        let y_end = y.saturating_add(height).min(self.height);
        let x_start = x.min(self.width);
        let y_start = y.min(self.height);

        for py in y_start..y_end {
            for px in x_start..x_end {
                self.draw_pixel(px, py, color);
            }
        }
    }

    fn draw_text(&mut self, mut x: usize, y: usize, text: &str, color: u32, scale: usize) {
        let scale = scale.max(1);
        for character in text.bytes() {
            let glyph = glyph_for(character.to_ascii_uppercase());
            for (row, bits) in glyph.iter().enumerate() {
                for column in 0..5 {
                    if bits & (1 << (4 - column)) != 0 {
                        self.fill_rect(x + column * scale, y + row * scale, scale, scale, color);
                    }
                }
            }
            x = x.saturating_add(6 * scale);
            if x >= self.width {
                break;
            }
        }
    }

    fn draw_pixel(&mut self, x: usize, y: usize, color: u32) {
        if x >= self.width || y >= self.height {
            return;
        }

        let Some(offset) = y
            .checked_mul(self.stride)
            .and_then(|row| row.checked_add(x))
            .and_then(|pixel| pixel.checked_mul(4))
        else {
            return;
        };
        if offset.saturating_add(4) > self.size {
            return;
        }

        let red = ((color >> 16) & 0xff) as u8;
        let green = ((color >> 8) & 0xff) as u8;
        let blue = (color & 0xff) as u8;
        let (first, third) = match self.order {
            PixelOrder::Rgb => (red, blue),
            PixelOrder::Bgr => (blue, red),
        };

        // SAFETY: Constructor validates the mapped framebuffer range and this
        // method checks the pixel offset against both dimensions and byte size.
        unsafe {
            self.base.add(offset).write_volatile(first);
            self.base.add(offset + 1).write_volatile(green);
            self.base.add(offset + 2).write_volatile(third);
            self.base.add(offset + 3).write_volatile(0);
        }
    }
}

pub(super) fn draw_desktop(framebuffer: &mut Framebuffer) {
    let (width, height) = framebuffer.dimensions();
    framebuffer.clear(0x111923);
    framebuffer.fill_rect(0, 0, 8, height, 0x7595f5);
    framebuffer.fill_rect(8, 0, width.saturating_sub(8), 3, 0x26364d);

    framebuffer.fill_rect(8, 0, width.saturating_sub(8), 42, 0x171f2b);
    framebuffer.draw_text(28, 15, "YVANO OS", 0xe7edf7, 2);
    framebuffer.draw_text(
        width.saturating_sub(190),
        17,
        "GRAPHICS PREVIEW",
        0x91a6c8,
        1,
    );

    let panel_width = width.saturating_sub(96).min(620);
    let panel_height = 190.min(height.saturating_sub(150));
    let panel_x = width.saturating_sub(panel_width) / 2;
    let panel_y = height.saturating_sub(panel_height) / 2;
    framebuffer.fill_rect(
        panel_x + 4,
        panel_y + 5,
        panel_width,
        panel_height,
        0x0b1018,
    );
    framebuffer.fill_rect(panel_x, panel_y, panel_width, panel_height, 0x202b3a);
    framebuffer.fill_rect(panel_x, panel_y, panel_width, 4, 0x7595f5);
    framebuffer.draw_text(panel_x + 28, panel_y + 28, "WELCOME TO YVANO", 0xf2f5fb, 2);
    framebuffer.draw_text(
        panel_x + 28,
        panel_y + 72,
        "NATIVE FRAMEBUFFER OUTPUT",
        0x9eb2d4,
        1,
    );
    framebuffer.draw_text(
        panel_x + 28,
        panel_y + 98,
        "GRAPHICS MILESTONE 0.2.0",
        0x9eb2d4,
        1,
    );
    framebuffer.fill_rect(panel_x + 28, panel_y + 132, 150, 28, 0x354d70);
    framebuffer.draw_text(panel_x + 43, panel_y + 142, "KERNEL ACTIVE", 0xffffff, 1);

    let taskbar_height = 48.min(height);
    framebuffer.fill_rect(
        8,
        height.saturating_sub(taskbar_height),
        width.saturating_sub(8),
        taskbar_height,
        0x171f2b,
    );
    framebuffer.fill_rect(24, height.saturating_sub(37), 28, 26, 0x7595f5);
    framebuffer.fill_rect(30, height.saturating_sub(31), 16, 14, 0xe7edf7);
    framebuffer.draw_text(68, height.saturating_sub(29), "START", 0xd8e1ef, 1);
    framebuffer.draw_text(
        width.saturating_sub(130),
        height.saturating_sub(29),
        "YVANO 0.2",
        0x9eb2d4,
        1,
    );
}

fn glyph_for(character: u8) -> [u8; 7] {
    match character {
        b'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        b'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        b'C' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        b'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        b'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        b'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        b'G' => [
            0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        b'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        b'I' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        b'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        b'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        b'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        b'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        b'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        b'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        b'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        b'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        b'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        b'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        b'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
        b'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        b'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        b'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        b'0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        b'1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        b'3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b' ' => [0; 7],
        b'-' => [0, 0, 0, 0b11111, 0, 0, 0],
        b'.' => [0, 0, 0, 0, 0, 0b00110, 0b00110],
        b':' => [0, 0b00110, 0b00110, 0, 0b00110, 0b00110, 0],
        _ => [
            0b11111, 0b10001, 0b00110, 0b00100, 0b00110, 0b10001, 0b11111,
        ],
    }
}
