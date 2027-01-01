//! Small, firmware-independent drawing primitives for the YVANO framebuffer.
//!
//! The framebuffer address and mode are captured from UEFI GOP before
//! ExitBootServices. No UEFI protocol is called by this module.

#[derive(Clone, Copy)]
pub(super) enum PixelOrder {
    Rgb,
    Bgr,
}

#[derive(Clone, Copy)]
struct ClipRect {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

pub(super) struct Framebuffer {
    base: *mut u8,
    size: usize,
    width: usize,
    height: usize,
    stride: usize,
    order: PixelOrder,
    clip: Option<ClipRect>,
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
            clip: None,
        })
    }

    pub(super) fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Restrict subsequent rectangle and text drawing to a screen-space region.
    pub(super) fn set_clip(&mut self, x: usize, y: usize, width: usize, height: usize) {
        let left = x.min(self.width);
        let top = y.min(self.height);
        self.clip = Some(ClipRect {
            left,
            top,
            right: x.saturating_add(width).min(self.width),
            bottom: y.saturating_add(height).min(self.height),
        });
    }

    pub(super) fn clear_clip(&mut self) {
        self.clip = None;
    }

    /// Return the active screen-space drawing bounds, or the full framebuffer.
    pub(super) fn clip_bounds(&self) -> (usize, usize, usize, usize) {
        self.clip
            .map(|clip| (clip.left, clip.top, clip.right, clip.bottom))
            .unwrap_or((0, 0, self.width, self.height))
    }

    pub(super) fn fill_rect(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        color: u32,
    ) {
        let mut x_start = x.min(self.width);
        let mut y_start = y.min(self.height);
        let mut x_end = x.saturating_add(width).min(self.width);
        let mut y_end = y.saturating_add(height).min(self.height);
        if let Some(clip) = self.clip {
            x_start = x_start.max(clip.left);
            y_start = y_start.max(clip.top);
            x_end = x_end.min(clip.right);
            y_end = y_end.min(clip.bottom);
        }
        if x_start >= x_end || y_start >= y_end {
            return;
        }

        // The GOP framebuffer is a 32-bit pixel surface. Pack the pixel once
        // and issue one aligned volatile store per pixel instead of four
        // byte-sized stores plus repeated bounds/address calculations.
        let red = ((color >> 16) & 0xff) as u32;
        let green = ((color >> 8) & 0xff) as u32;
        let blue = (color & 0xff) as u32;
        let (first, third) = match self.order {
            PixelOrder::Rgb => (red, blue),
            PixelOrder::Bgr => (blue, red),
        };
        let pixel = first | (green << 8) | (third << 16);
        let row_bytes = self.stride.checked_mul(4);
        let Some(row_bytes) = row_bytes else {
            return;
        };

        for py in y_start..y_end {
            let Some(row_offset) = py.checked_mul(row_bytes) else {
                continue;
            };
            let Some(pixel_offset) = x_start.checked_mul(4) else {
                continue;
            };
            let Some(start_offset) = row_offset.checked_add(pixel_offset) else {
                continue;
            };
            let Some(end_offset) = row_offset
                .checked_add(x_end.saturating_mul(4))
            else {
                continue;
            };
            if end_offset > self.size || start_offset >= end_offset {
                continue;
            }

            // SAFETY: GOP base is page-aligned, pixel offsets are multiples
            // of four, and the complete row span was checked against size.
            let row = unsafe { self.base.add(start_offset).cast::<u32>() };
            for column in 0..(x_end - x_start) {
                unsafe {
                    row.add(column).write_volatile(pixel);
                }
            }
        }
    }

    pub(super) fn draw_text(
        &mut self,
        mut x: usize,
        y: usize,
        text: &str,
        color: u32,
        scale: usize,
    ) {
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
