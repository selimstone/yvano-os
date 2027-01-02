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

    /// Draw a rounded rectangle with 4x4 coverage sampling on its corners.
    /// The straight body is filled in bulk; only the small corner regions need
    /// supersampling, so large panels remain inexpensive to compose.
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

        let inner_width = width.saturating_sub(radius.saturating_mul(2));
        let middle_height = height.saturating_sub(radius.saturating_mul(2));
        self.fill_rect(x.saturating_add(radius), y, inner_width, height, color);
        self.fill_rect(x, y.saturating_add(radius), radius, middle_height, color);
        self.fill_rect(
            x.saturating_add(width.saturating_sub(radius)),
            y.saturating_add(radius),
            radius,
            middle_height,
            color,
        );

        const SAMPLE_OFFSETS: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
        let radius_f = radius as f32;
        let radius_squared = radius_f * radius_f;

        for py in 0..radius {
            for px in 0..radius {
                let mut top_left = 0u16;
                let mut top_right = 0u16;
                let mut bottom_left = 0u16;
                let mut bottom_right = 0u16;

                for sample_y in SAMPLE_OFFSETS {
                    for sample_x in SAMPLE_OFFSETS {
                        let left_dx = px as f32 + sample_x - radius_f;
                        let right_dx = px as f32 + sample_x;
                        let top_dy = py as f32 + sample_y - radius_f;
                        let bottom_dy = py as f32 + sample_y;

                        if left_dx * left_dx + top_dy * top_dy <= radius_squared {
                            top_left += 1;
                        }
                        if right_dx * right_dx + top_dy * top_dy <= radius_squared {
                            top_right += 1;
                        }
                        if left_dx * left_dx + bottom_dy * bottom_dy <= radius_squared {
                            bottom_left += 1;
                        }
                        if right_dx * right_dx + bottom_dy * bottom_dy <= radius_squared {
                            bottom_right += 1;
                        }
                    }
                }

                let alpha = |coverage: u16| ((coverage * 255) / 16) as u8;
                let top_y = y.saturating_add(py);
                let bottom_y = y
                    .saturating_add(height.saturating_sub(radius))
                    .saturating_add(py);
                let left_x = x.saturating_add(px);
                let right_x = x
                    .saturating_add(width.saturating_sub(radius))
                    .saturating_add(px);

                self.draw_pixel_alpha(left_x, top_y, color, alpha(top_left));
                self.draw_pixel_alpha(right_x, top_y, color, alpha(top_right));
                self.draw_pixel_alpha(left_x, bottom_y, color, alpha(bottom_left));
                self.draw_pixel_alpha(right_x, bottom_y, color, alpha(bottom_right));
            }
        }
    }

    /// Fill a circle using sixteen coverage samples per pixel.
    ///
    /// The sampling grid is limited to the circle's bounding box, and every
    /// pixel still passes through the active framebuffer clip and alpha blend.
    pub(super) fn fill_circle(
        &mut self,
        center_x: f32,
        center_y: f32,
        radius: f32,
        color: u32,
    ) {
        if radius <= 0.0 || !radius.is_finite() {
            return;
        }

        const SAMPLE_OFFSETS: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
        let padding = radius + 1.0;
        let min_x = floor_clamped(center_x - padding, self.width);
        let min_y = floor_clamped(center_y - padding, self.height);
        let max_x = ceil_clamped(center_x + padding, self.width);
        let max_y = ceil_clamped(center_y + padding, self.height);
        let radius_squared = radius * radius;

        for py in min_y..max_y {
            for px in min_x..max_x {
                let mut coverage = 0u16;
                for sample_y in SAMPLE_OFFSETS {
                    for sample_x in SAMPLE_OFFSETS {
                        let dx = px as f32 + sample_x - center_x;
                        let dy = py as f32 + sample_y - center_y;
                        if dx * dx + dy * dy <= radius_squared {
                            coverage += 1;
                        }
                    }
                }

                if coverage > 0 {
                    let alpha = ((coverage * 255) / 16) as u8;
                    self.draw_pixel_alpha(px, py, color, alpha);
                }
            }
        }
    }

    /// Draw an anti-aliased line segment with round caps.
    ///
    /// The renderer samples each covered pixel at sixteen sub-pixel positions
    /// and blends its coverage into the framebuffer. This is intended for
    /// vector-style controls, glyph details and pointer artwork.
    pub(super) fn draw_line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        thickness: f32,
        color: u32,
    ) {
        if thickness <= 0.0 || self.width == 0 || self.height == 0 {
            return;
        }

        const SAMPLE_OFFSETS: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
        let half_width = thickness.max(1.0) * 0.5;
        let padding = half_width + 1.0;
        let min_x = floor_clamped(x1.min(x2) - padding, self.width);
        let min_y = floor_clamped(y1.min(y2) - padding, self.height);
        let max_x = ceil_clamped(x1.max(x2) + padding, self.width);
        let max_y = ceil_clamped(y1.max(y2) + padding, self.height);
        let delta_x = x2 - x1;
        let delta_y = y2 - y1;
        let length_squared = delta_x * delta_x + delta_y * delta_y;
        let radius_squared = half_width * half_width;

        // Scan only a narrow band around the segment's major axis. A plain
        // two-dimensional bounding-box scan would inspect many empty pixels
        // on the long, shallow contours used by the desktop wallpaper.
        let scan_horizontal = delta_x.abs() >= delta_y.abs();
        if scan_horizontal {
            for px in min_x..max_x {
                let scan_x = px as f32 + 0.5;
                let projection = if delta_x.abs() > f32::EPSILON {
                    ((scan_x - x1) / delta_x).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let center_y = y1 + projection * delta_y;
                let first_y = floor_clamped(center_y - padding, max_y).max(min_y);
                let last_y = ceil_clamped(center_y + padding, max_y).min(max_y);

                for py in first_y..last_y {
                    let mut coverage = 0u16;
                    for sample_y in SAMPLE_OFFSETS {
                        for sample_x in SAMPLE_OFFSETS {
                            let point_x = px as f32 + sample_x;
                            let point_y = py as f32 + sample_y;
                            let relative_x = point_x - x1;
                            let relative_y = point_y - y1;
                            let projection = if length_squared > f32::EPSILON {
                                ((relative_x * delta_x + relative_y * delta_y) / length_squared)
                                    .clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let nearest_x = x1 + projection * delta_x;
                            let nearest_y = y1 + projection * delta_y;
                            let distance_x = point_x - nearest_x;
                            let distance_y = point_y - nearest_y;
                            if distance_x * distance_x + distance_y * distance_y <= radius_squared {
                                coverage += 1;
                            }
                        }
                    }

                    if coverage > 0 {
                        let alpha = ((coverage * 255) / 16) as u8;
                        self.draw_pixel_alpha(px, py, color, alpha);
                    }
                }
            }
        } else {
            for py in min_y..max_y {
                let scan_y = py as f32 + 0.5;
                let projection = if delta_y.abs() > f32::EPSILON {
                    ((scan_y - y1) / delta_y).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let center_x = x1 + projection * delta_x;
                let first_x = floor_clamped(center_x - padding, max_x).max(min_x);
                let last_x = ceil_clamped(center_x + padding, max_x).min(max_x);

                for px in first_x..last_x {
                    let mut coverage = 0u16;
                    for sample_y in SAMPLE_OFFSETS {
                        for sample_x in SAMPLE_OFFSETS {
                            let point_x = px as f32 + sample_x;
                            let point_y = py as f32 + sample_y;
                            let relative_x = point_x - x1;
                            let relative_y = point_y - y1;
                            let projection = if length_squared > f32::EPSILON {
                                ((relative_x * delta_x + relative_y * delta_y) / length_squared)
                                    .clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let nearest_x = x1 + projection * delta_x;
                            let nearest_y = y1 + projection * delta_y;
                            let distance_x = point_x - nearest_x;
                            let distance_y = point_y - nearest_y;
                            if distance_x * distance_x + distance_y * distance_y <= radius_squared {
                                coverage += 1;
                            }
                        }
                    }

                    if coverage > 0 {
                        let alpha = ((coverage * 255) / 16) as u8;
                        self.draw_pixel_alpha(px, py, color, alpha);
                    }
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
                // Never switch to the legacy block bitmap font. The Inter atlas
                // is the sole text renderer; unsupported glyphs keep spacing.
                x = x.saturating_add(7 * scale.max(1));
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

/// Clamp a non-negative raster coordinate and truncate it toward negative
/// infinity. All negative coordinates map to the framebuffer origin.
fn floor_clamped(value: f32, upper: usize) -> usize {
    if value <= 0.0 {
        0
    } else if value >= upper as f32 {
        upper
    } else {
        value as usize
    }
}

/// Clamp a raster coordinate and round it toward positive infinity without
/// requiring floating-point libm support in the kernel.
fn ceil_clamped(value: f32, upper: usize) -> usize {
    if value <= 0.0 {
        0
    } else if value >= upper as f32 {
        upper
    } else {
        let truncated = value as usize;
        if (truncated as f32) < value {
            truncated.saturating_add(1).min(upper)
        } else {
            truncated
        }
    }
}
