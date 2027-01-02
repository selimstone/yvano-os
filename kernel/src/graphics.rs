//! Small, firmware-independent drawing primitives for the YVANO framebuffer.
//!
//! The framebuffer address and mode are captured from UEFI GOP before
//! ExitBootServices. No UEFI protocol is called by this module.

use crate::font;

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

/// Largest pointer sprite that can be saved and restored.
const UNDER_SIDE: usize = 32;

/// Static off-screen surface (up to 2560x1600). It lives in the image's `.bss`,
/// so it is mapped by the firmware loader and never handed to the frame
/// allocator. Larger modes fall back to drawing directly to GOP memory.
const BACK_PIXELS: usize = 2560 * 1600;
static mut BACKBUFFER: [u32; BACK_PIXELS] = [0; BACK_PIXELS];

pub(super) struct Framebuffer {
    /// Surface every drawing primitive writes to.
    base: *mut u8,
    /// Visible GOP memory; equal to `base` when no back buffer is used.
    front: *mut u8,
    under: [u32; UNDER_SIDE * UNDER_SIDE],
    under_rect: Option<(usize, usize, usize, usize)>,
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
            || !(base as usize).is_multiple_of(core::mem::align_of::<u32>())
            || width == 0
            || height == 0
            || stride < width
            || stride.checked_mul(height)?.checked_mul(4)? > size
        {
            return None;
        }

        let mut base = base;
        let front = base;
        if stride.checked_mul(height)? <= BACK_PIXELS {
            // Only one Framebuffer is ever created by this single-core kernel,
            // so it is the sole user of the static surface.
            base = core::ptr::addr_of_mut!(BACKBUFFER).cast::<u8>();
        }

        Some(Self {
            front,
            under: [0; UNDER_SIDE * UNDER_SIDE],
            under_rect: None,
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

    /// Restrict subsequent drawing to a screen-space rectangle.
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
    /// Returns the area that drawing operations are currently allowed to update.
    /// Without an active clip, the entire framebuffer is visible.
    pub(super) fn clip_bounds(&self) -> (usize, usize, usize, usize) {
        match self.clip {
            Some(clip) => (clip.left, clip.top, clip.right, clip.bottom),
            None => (0, 0, self.width, self.height),
        }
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
        if radius == 0 {
            self.fill_rect(x, y, width, height, color);
            return;
        }

        self.fill_rect(
            x.saturating_add(radius),
            y,
            width.saturating_sub(radius * 2),
            height,
            color,
        );
        self.fill_rect(
            x,
            y.saturating_add(radius),
            radius,
            height.saturating_sub(radius * 2),
            color,
        );
        self.fill_rect(
            x.saturating_add(width.saturating_sub(radius)),
            y.saturating_add(radius),
            radius,
            height.saturating_sub(radius * 2),
            color,
        );

        self.draw_rounded_corner(x, y, radius, false, false, color);
        self.draw_rounded_corner(
            x.saturating_add(width).saturating_sub(radius),
            y,
            radius,
            true,
            false,
            color,
        );
        self.draw_rounded_corner(
            x,
            y.saturating_add(height).saturating_sub(radius),
            radius,
            false,
            true,
            color,
        );
        self.draw_rounded_corner(
            x.saturating_add(width).saturating_sub(radius),
            y.saturating_add(height).saturating_sub(radius),
            radius,
            true,
            true,
            color,
        );
    }

    fn draw_rounded_corner(
        &mut self,
        x: usize,
        y: usize,
        radius: usize,
        flip_x: bool,
        flip_y: bool,
        color: u32,
    ) {
        const SAMPLES: usize = 4;
        let radius = radius as f32;
        let radius_squared = radius * radius;
        for row in 0..radius as usize {
            for column in 0..radius as usize {
                let mut covered = 0u16;
                for sample_y in 0..SAMPLES {
                    for sample_x in 0..SAMPLES {
                        let px = column as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32;
                        let py = row as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32;
                        let dx = if flip_x { px } else { radius - px };
                        let dy = if flip_y { py } else { radius - py };
                        if dx * dx + dy * dy <= radius_squared {
                            covered += 1;
                        }
                    }
                }
                if covered != 0 {
                    let alpha = ((covered * u16::from(u8::MAX)) / (SAMPLES * SAMPLES) as u16) as u8;
                    self.draw_pixel_alpha(x + column, y + row, color, alpha);
                }
            }
        }
    }

    pub(super) fn fill_polygon(&mut self, points: &[(isize, isize)], color: u32, opacity: u8) {
        const SAMPLES: usize = 4;
        if points.len() < 3 || opacity == 0 {
            return;
        }

        let (mut min_x, mut min_y) = points[0];
        let (mut max_x, mut max_y) = points[0];
        for &(x, y) in &points[1..] {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let mut left = min_x.max(0) as usize;
        let mut top = min_y.max(0) as usize;
        let mut right = max_x.min(self.width as isize).max(0) as usize;
        let mut bottom = max_y.min(self.height as isize).max(0) as usize;
        if let Some(clip) = self.clip {
            left = left.max(clip.left);
            top = top.max(clip.top);
            right = right.min(clip.right);
            bottom = bottom.min(clip.bottom);
        }
        if left >= right || top >= bottom {
            return;
        }

        for y in top..bottom {
            for x in left..right {
                let mut covered = 0u16;
                for sample_y in 0..SAMPLES {
                    for sample_x in 0..SAMPLES {
                        let px = x as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32;
                        let py = y as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32;
                        if point_in_polygon(points, px, py) {
                            covered += 1;
                        }
                    }
                }
                if covered != 0 {
                    let coverage =
                        ((covered * u16::from(u8::MAX)) / (SAMPLES * SAMPLES) as u16) as u8;
                    let alpha =
                        (u16::from(coverage) * u16::from(opacity) / u16::from(u8::MAX)) as u8;
                    self.draw_pixel_alpha(x, y, color, alpha);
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

    pub(super) fn draw_monospace_text(&mut self, mut x: usize, y: usize, text: &str, color: u32) {
        let ascent = font::mono_ascent() as isize;
        for character in text.chars() {
            if let Some(glyph) = font::mono_glyph(character) {
                let origin_x = x as isize + isize::from(glyph.offset_x);
                let origin_y = y as isize + ascent + isize::from(glyph.offset_y);
                for row in 0..usize::from(glyph.height) {
                    for column in 0..usize::from(glyph.width) {
                        let coverage = glyph.coverage[row * font::GLYPH_STRIDE + column];
                        let pixel_x = origin_x + column as isize;
                        let pixel_y = origin_y + row as isize;
                        if coverage != 0 && pixel_x >= 0 && pixel_y >= 0 {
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
                self.draw_text(x, y, "?", color, 1);
                x = x.saturating_add(10);
            }
            if x >= self.width {
                break;
            }
        }
    }

    pub(super) fn text_width(&self, text: &str, scale: usize) -> usize {
        let size_index = usize::from(scale >= 2);
        text.chars()
            .filter_map(|character| {
                font::glyph(character, size_index).map(|glyph| glyph.advance as usize)
            })
            .sum()
    }

    fn clamp_rect(&self, x: usize, y: usize, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let x = x.min(self.width);
        let y = y.min(self.height);
        (x, y, w.min(self.width - x), h.min(self.height - y))
    }

    fn row(&self, base: *mut u8, x: usize, y: usize) -> *mut u32 {
        // SAFETY: Callers pass coordinates inside the validated surface.
        unsafe { base.cast::<u32>().add(y * self.stride + x) }
    }

    /// Copy a finished region from the back buffer to the screen in one pass.
    pub(super) fn present(&mut self, x: usize, y: usize, width: usize, height: usize) {
        if self.front == self.base {
            return;
        }
        let (x, y, width, height) = self.clamp_rect(x, y, width, height);
        for row in y..y + height {
            // SAFETY: Both surfaces cover stride * height pixels and do not
            // overlap; the rectangle was clamped to the visible area.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    self.row(self.base, x, row),
                    self.row(self.front, x, row),
                    width,
                );
            }
        }
    }

    /// Move an already composed block inside the drawing surface.
    pub(super) fn copy_rect(
        &mut self,
        from: (usize, usize),
        to: (usize, usize),
        width: usize,
        height: usize,
    ) {
        let width = width
            .min(self.width.saturating_sub(from.0))
            .min(self.width.saturating_sub(to.0));
        let height = height
            .min(self.height.saturating_sub(from.1))
            .min(self.height.saturating_sub(to.1));
        for index in 0..height {
            // Walk away from the overlap so source rows are read first.
            let row = if to.1 > from.1 {
                height - 1 - index
            } else {
                index
            };
            // SAFETY: Both rows are clamped to the surface; `copy` allows overlap.
            unsafe {
                core::ptr::copy(
                    self.row(self.base, from.0, from.1 + row),
                    self.row(self.base, to.0, to.1 + row),
                    width,
                );
            }
        }
    }

    /// Remember the pixels an overlay is about to cover.
    pub(super) fn save_under(&mut self, x: usize, y: usize, width: usize, height: usize) {
        let (x, y, width, height) =
            self.clamp_rect(x, y, width.min(UNDER_SIDE), height.min(UNDER_SIDE));
        for row in 0..height {
            for column in 0..width {
                // SAFETY: The source is inside the clamped surface rectangle.
                self.under[row * UNDER_SIDE + column] =
                    unsafe { self.row(self.base, x + column, y + row).read_volatile() };
            }
        }
        self.under_rect = Some((x, y, width, height));
    }

    /// Remove the overlay, returning the rectangle that changed.
    pub(super) fn restore_under(&mut self) -> Option<(usize, usize, usize, usize)> {
        let (x, y, width, height) = self.under_rect.take()?;
        for row in 0..height {
            for column in 0..width {
                // SAFETY: The rectangle was clamped by `save_under`.
                unsafe {
                    self.row(self.base, x + column, y + row)
                        .write_volatile(self.under[row * UNDER_SIDE + column]);
                }
            }
        }
        Some((x, y, width, height))
    }

    /// Area-averaged blit of a square straight-alpha RGBA bitmap.
    /// `light` above 256 brightens, below 256 darkens.
    pub(super) fn draw_bitmap(
        &mut self,
        x: usize,
        y: usize,
        size: usize,
        rgba: &[u8],
        source: usize,
        light: u32,
    ) {
        let (left, top, right, bottom) = self.clip_bounds();
        if size == 0 || rgba.len() < source * source * 4 {
            return;
        }
        for row in top.saturating_sub(y)..size.min(bottom.saturating_sub(y)) {
            let sy0 = row * source / size;
            let sy1 = ((row + 1) * source / size).max(sy0 + 1);
            for column in left.saturating_sub(x)..size.min(right.saturating_sub(x)) {
                let sx0 = column * source / size;
                let sx1 = ((column + 1) * source / size).max(sx0 + 1);
                let (mut red, mut green, mut blue, mut alpha) = (0u32, 0u32, 0u32, 0u32);
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let p = &rgba[(sy * source + sx) * 4..][..4];
                        let a = u32::from(p[3]);
                        red += u32::from(p[0]) * a;
                        green += u32::from(p[1]) * a;
                        blue += u32::from(p[2]) * a;
                        alpha += a;
                    }
                }
                if alpha == 0 {
                    continue;
                }
                let shade = |sum: u32| (sum / alpha * light / 256).min(255);
                let color = (shade(red) << 16) | (shade(green) << 8) | shade(blue);
                let samples = ((sy1 - sy0) * (sx1 - sx0)) as u32;
                self.draw_pixel_alpha(x + column, y + row, color, (alpha / samples) as u8);
            }
        }
    }

    /// Translucent rounded rectangle with single-blend coverage.
    pub(super) fn blend_rounded_rect(
        &mut self,
        (x, y, width, height): (usize, usize, usize, usize),
        radius: usize,
        color: u32,
        alpha: u8,
    ) {
        let (left, top, right, bottom) = self.clip_bounds();
        let radius = radius.min(width / 2).min(height / 2);
        for py in y.max(top)..(y + height).min(bottom) {
            for px in x.max(left)..(x + width).min(right) {
                // Distance into the corner, in half pixels from the arc centre.
                let dx = (2 * (x + radius))
                    .saturating_sub(2 * px + 1)
                    .max((2 * px + 1).saturating_sub(2 * (x + width - radius)));
                let dy = (2 * (y + radius))
                    .saturating_sub(2 * py + 1)
                    .max((2 * py + 1).saturating_sub(2 * (y + height - radius)));
                if dx * dx + dy * dy <= 4 * radius * radius {
                    self.draw_pixel_alpha(px, py, color, alpha);
                }
            }
        }
    }

    pub(super) fn draw_pixel_alpha(&mut self, x: usize, y: usize, color: u32, alpha: u8) {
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

fn point_in_polygon(points: &[(isize, isize)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut previous = points.len() - 1;
    for current in 0..points.len() {
        let (x_current, y_current) = points[current];
        let (x_previous, y_previous) = points[previous];
        let y_current = y_current as f32;
        let y_previous = y_previous as f32;
        if (y_current > y) != (y_previous > y)
            && x < (x_previous - x_current) as f32 * (y - y_current) / (y_previous - y_current)
                + x_current as f32
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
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
