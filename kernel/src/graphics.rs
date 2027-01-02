//! Small, firmware-independent drawing primitives for the YVANO framebuffer.
//!
//! The framebuffer address and mode are captured from UEFI GOP before
//! ExitBootServices. No UEFI protocol is called by this module.

use crate::font;

const BACKBUFFER_MAX_WIDTH: usize = 1920;
const BACKBUFFER_MAX_HEIGHT: usize = 1200;
const DIRTY_RECT_CAPACITY: usize = 32;

static mut BACKBUFFER: [u32; BACKBUFFER_MAX_WIDTH * BACKBUFFER_MAX_HEIGHT] =
    [0; BACKBUFFER_MAX_WIDTH * BACKBUFFER_MAX_HEIGHT];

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
    // Drawing surface. This points to the software backbuffer when enabled.
    base: *mut u8,
    size: usize,
    stride: usize,
    // Firmware-provided GOP surface used only by present_dirty().
    display_base: *mut u8,
    display_size: usize,
    display_stride: usize,
    width: usize,
    height: usize,
    order: PixelOrder,
    clip: Option<ClipRect>,
    shadow_enabled: bool,
    full_dirty: bool,
    dirty: [Option<ClipRect>; DIRTY_RECT_CAPACITY],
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
            || !(base as usize).is_multiple_of(core::mem::align_of::<u32>())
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
            stride,
            display_base: base,
            display_size: size,
            display_stride: stride,
            width,
            height,
            order,
            clip: None,
            shadow_enabled: false,
            full_dirty: false,
            dirty: [None; DIRTY_RECT_CAPACITY],
        })
    }

    pub(super) fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Switch drawing to a bounded RAM backbuffer and retain GOP as the
    /// presentation target. Unsupported display modes safely keep direct GOP
    /// rendering rather than attempting an out-of-bounds allocation.
    pub(super) fn enable_backbuffer(&mut self) -> bool {
        if self.width > BACKBUFFER_MAX_WIDTH || self.height > BACKBUFFER_MAX_HEIGHT {
            return false;
        }

        let Some(byte_len) = self
            .width
            .checked_mul(self.height)
            .and_then(|pixels| pixels.checked_mul(core::mem::size_of::<u32>()))
        else {
            return false;
        };

        // SAFETY: One Framebuffer owns this static memory in the single-threaded
        // kernel. Interrupts and concurrent drawing are not enabled.
        let backbuffer = core::ptr::addr_of_mut!(BACKBUFFER).cast::<u8>();
        if backbuffer.is_null() {
            return false;
        }

        self.base = backbuffer;
        self.size = byte_len;
        self.stride = self.width;
        self.shadow_enabled = true;
        self.full_dirty = true;
        self.dirty = [None; DIRTY_RECT_CAPACITY];
        true
    }

    /// Present accumulated dirty regions from RAM to the GOP framebuffer.
    /// This batches scene composition before touching visible scanout memory;
    /// it is software buffering, not hardware vsync or GPU composition.
    pub(super) fn present_dirty(&mut self) {
        if !self.shadow_enabled {
            return;
        }

        let full_dirty = self.full_dirty;
        let dirty = self.dirty;
        self.full_dirty = false;
        self.dirty = [None; DIRTY_RECT_CAPACITY];

        if full_dirty {
            self.present_rect(ClipRect {
                left: 0,
                top: 0,
                right: self.width,
                bottom: self.height,
            });
            return;
        }

        for rect in dirty.into_iter().flatten() {
            self.present_rect(rect);
        }
    }

    fn record_dirty(&mut self, mut rect: ClipRect) {
        if !self.shadow_enabled
            || self.full_dirty
            || rect.left >= rect.right
            || rect.top >= rect.bottom
        {
            return;
        }

        let mut index = 0;
        while index < self.dirty.len() {
            if let Some(existing) = self.dirty[index] {
                let touches = rect.left <= existing.right
                    && existing.left <= rect.right
                    && rect.top <= existing.bottom
                    && existing.top <= rect.bottom;
                if touches {
                    rect = ClipRect {
                        left: rect.left.min(existing.left),
                        top: rect.top.min(existing.top),
                        right: rect.right.max(existing.right),
                        bottom: rect.bottom.max(existing.bottom),
                    };
                    self.dirty[index] = None;
                    index = 0;
                    continue;
                }
            }
            index += 1;
        }

        if let Some(slot) = self.dirty.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(rect);
        } else {
            // Never silently drop damaged pixels if the small queue fills.
            self.full_dirty = true;
            self.dirty = [None; DIRTY_RECT_CAPACITY];
        }
    }

    fn present_rect(&self, rect: ClipRect) {
        let left = rect.left.min(self.width);
        let top = rect.top.min(self.height);
        let right = rect.right.min(self.width);
        let bottom = rect.bottom.min(self.height);
        if left >= right || top >= bottom {
            return;
        }

        let Some(source_row_bytes) = self.stride.checked_mul(4) else {
            return;
        };
        let Some(display_row_bytes) = self.display_stride.checked_mul(4) else {
            return;
        };

        for y in top..bottom {
            let Some(source_start) = y
                .checked_mul(source_row_bytes)
                .and_then(|offset| offset.checked_add(left.saturating_mul(4)))
            else {
                continue;
            };
            let Some(display_start) = y
                .checked_mul(display_row_bytes)
                .and_then(|offset| offset.checked_add(left.saturating_mul(4)))
            else {
                continue;
            };
            let Some(row_bytes) = (right - left).checked_mul(4) else {
                continue;
            };
            if source_start.saturating_add(row_bytes) > self.size
                || display_start.saturating_add(row_bytes) > self.display_size
            {
                continue;
            }

            for column in 0..(right - left) {
                // SAFETY: Both row ranges were checked against their backing
                // sizes. The source is normal RAM; the destination is GOP MMIO.
                let pixel = unsafe {
                    self.base
                        .add(source_start + column * 4)
                        .cast::<u32>()
                        .read()
                };
                unsafe {
                    self.display_base
                        .add(display_start + column * 4)
                        .cast::<u32>()
                        .write_volatile(pixel);
                }
            }
        }
    }

    /// Restrict subsequent drawing to a screen-space rectangle.
    pub(super) fn set_clip(&mut self, x: usize, y: usize, width: usize, height: usize) {
        let left = x.min(self.width);
        let top = y.min(self.height);
        let clip = ClipRect {
            left,
            top,
            right: x.saturating_add(width).min(self.width),
            bottom: y.saturating_add(height).min(self.height),
        };
        self.clip = Some(clip);
        self.record_dirty(clip);
    }

    pub(super) fn clear_clip(&mut self) {
        self.clip = None;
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

        // Pack the pixel once and perform one aligned 32-bit volatile write
        // per pixel. This avoids four byte stores and repeated per-pixel
        // bounds/offset calculations on large filled areas.
        let red = (color >> 16) & 0xff;
        let green = (color >> 8) & 0xff;
        let blue = color & 0xff;
        let (first, third) = match self.order {
            PixelOrder::Rgb => (red, blue),
            PixelOrder::Bgr => (blue, red),
        };
        let pixel = first | (green << 8) | (third << 16);
        let Some(row_bytes) = self.stride.checked_mul(4) else {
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
            let Some(end_offset) = row_offset.checked_add(x_end.saturating_mul(4)) else {
                continue;
            };
            if end_offset > self.size || start_offset >= end_offset {
                continue;
            }

            // SAFETY: from_raw validates u32 alignment; row offsets are
            // multiples of four and the complete span is within framebuffer.
            let row = unsafe { self.base.add(start_offset).cast::<u32>() };
            for column in 0..(x_end - x_start) {
                unsafe {
                    row.add(column).write_volatile(pixel);
                }
            }
        }
    }

    pub(super) fn fill_rounded_rect(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        radius: usize,
        color: u32,
    ) {
        if width == 0 || height == 0 {
            return;
        }

        let radius = radius.min(width / 2).min(height / 2);
        for row in 0..height {
            let edge_distance = row.min(height - 1 - row);
            let depth = radius.saturating_sub(edge_distance);
            let remaining = radius.saturating_mul(radius).saturating_sub(depth * depth);
            let mut root = 0usize;
            while (root + 1).saturating_mul(root + 1) <= remaining {
                root += 1;
            }
            let inset = radius.saturating_sub(root);
            self.fill_rect(
                x.saturating_add(inset),
                y.saturating_add(row),
                width.saturating_sub(inset.saturating_mul(2)),
                1,
                color,
            );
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
        let size_index = usize::from(scale >= 2);
        let ascent = font::ascent(size_index) as isize;

        for character in text.chars() {
            if let Some(glyph) = font::glyph(character, size_index) {
                let origin_x = x as isize + isize::from(glyph.offset_x);
                let origin_y = y as isize + ascent + isize::from(glyph.offset_y);

                for row in 0..usize::from(glyph.height) {
                    for column in 0..usize::from(glyph.width) {
                        let coverage = glyph.coverage[row * font::GLYPH_STRIDE + column];
                        if coverage == 0 {
                            continue;
                        }

                        let pixel_x = origin_x + column as isize;
                        let pixel_y = origin_y + row as isize;
                        if pixel_x >= 0 && pixel_y >= 0 {
                            self.draw_pixel_alpha(
                                pixel_x as usize,
                                pixel_y as usize,
                                color,
                                coverage,
                            );
                        }
                    }
                }

                x = x.saturating_add(usize::from(glyph.advance));
            } else {
                let fallback = glyph_for(character.to_uppercase().next().unwrap_or(character));
                let fallback_scale = scale.max(1);

                for (row, bits) in fallback.iter().enumerate() {
                    for column in 0..5 {
                        if bits & (1 << (4 - column)) != 0 {
                            self.fill_rect(
                                x + column * fallback_scale,
                                y + row * fallback_scale,
                                fallback_scale,
                                fallback_scale,
                                color,
                            );
                        }
                    }
                }

                x = x.saturating_add(6 * fallback_scale);
            }

            if x >= self.width {
                break;
            }
        }
    }

    fn draw_pixel_alpha(&mut self, x: usize, y: usize, color: u32, alpha: u8) {
        if alpha == 0 || x >= self.width || y >= self.height {
            return;
        }
        if let Some(clip) = self.clip
            && (x < clip.left || x >= clip.right || y < clip.top || y >= clip.bottom)
        {
            return;
        }
        if alpha == u8::MAX {
            self.draw_pixel(x, y, color);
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

        // SAFETY: The constructor validates the framebuffer range and the
        // computed pixel offset is checked against that range.
        let (first, green, third) = unsafe {
            (
                self.base.add(offset).read_volatile(),
                self.base.add(offset + 1).read_volatile(),
                self.base.add(offset + 2).read_volatile(),
            )
        };
        let (background_red, background_blue) = match self.order {
            PixelOrder::Rgb => (first, third),
            PixelOrder::Bgr => (third, first),
        };
        let inverse = 255u16 - u16::from(alpha);
        let blend = |foreground: u8, background: u8| {
            ((u16::from(foreground) * u16::from(alpha) + u16::from(background) * inverse + 127)
                / 255) as u8
        };
        let red = blend(((color >> 16) & 0xff) as u8, background_red);
        let green = blend(((color >> 8) & 0xff) as u8, green);
        let blue = blend((color & 0xff) as u8, background_blue);

        self.draw_pixel(
            x,
            y,
            (u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue),
        );
    }

    fn draw_pixel(&mut self, x: usize, y: usize, color: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        if let Some(clip) = self.clip
            && (x < clip.left || x >= clip.right || y < clip.top || y >= clip.bottom)
        {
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

fn glyph_for(character: char) -> [u8; 7] {
    match character {
        'Ç' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        'Ğ' => [
            0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'İ' => [
            0b00100, 0b00000, 0b11111, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        'Ö' => [
            0b01010, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'Ş' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'Ü' => [
            0b01010, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 0b00110, 0b00110],
        ':' => [0, 0b00110, 0b00110, 0, 0b00110, 0b00110, 0],
        _ => [
            0b11111, 0b10001, 0b00110, 0b00100, 0b00110, 0b10001, 0b11111,
        ],
    }
}
