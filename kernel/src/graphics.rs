//! Small, firmware-independent drawing primitives for the YVANO framebuffer.
//!
//! The framebuffer address and mode are captured from UEFI GOP before
//! ExitBootServices. No UEFI protocol is called by this module.

use crate::font;

const SUPERSAMPLE_SCALE: usize = 2;
const BACKBUFFER_MAX_WIDTH: usize = 3840;
const BACKBUFFER_MAX_HEIGHT: usize = 2400;
const DIRTY_RECT_CAPACITY: usize = 32;
const EDGE_SAMPLES_DIRECT: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
const EDGE_SAMPLES_SUPERSAMPLED: [f32; 2] = [0.25, 0.75];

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
    // Logical GOP dimensions and the potentially supersampled RAM surface.
    width: usize,
    height: usize,
    render_width: usize,
    render_height: usize,
    render_scale: usize,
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
            render_width: width,
            render_height: height,
            render_scale: 1,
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
        let Some(render_width) = self.width.checked_mul(SUPERSAMPLE_SCALE) else {
            return false;
        };
        let Some(render_height) = self.height.checked_mul(SUPERSAMPLE_SCALE) else {
            return false;
        };
        if render_width > BACKBUFFER_MAX_WIDTH || render_height > BACKBUFFER_MAX_HEIGHT {
            return false;
        }

        let Some(byte_len) = render_width
            .checked_mul(render_height)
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
        self.stride = render_width;
        self.render_width = render_width;
        self.render_height = render_height;
        self.render_scale = SUPERSAMPLE_SCALE;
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

        let scale = self.render_scale;
        let Some(source_row_bytes) = self.stride.checked_mul(4) else {
            return;
        };
        let Some(display_row_bytes) = self.display_stride.checked_mul(4) else {
            return;
        };
        let sample_count = (scale * scale) as u32;
        if sample_count == 0 {
            return;
        }

        // Downsample the high-resolution composition into the firmware GOP
        // surface. Each logical pixel is the average of its supersample block.
        for y in top..bottom {
            for x in left..right {
                let mut first_sum = 0u32;
                let mut green_sum = 0u32;
                let mut third_sum = 0u32;

                for sample_y in 0..scale {
                    for sample_x in 0..scale {
                        let source_pixel_x = x * scale + sample_x;
                        let source_pixel_y = y * scale + sample_y;
                        let Some(source_offset) = source_pixel_y
                            .checked_mul(source_row_bytes)
                            .and_then(|offset| offset.checked_add(source_pixel_x * 4))
                        else {
                            continue;
                        };
                        if source_offset.saturating_add(4) > self.size {
                            continue;
                        }

                        // SAFETY: Supersample offsets stay within the
                        // checked render dimensions and backbuffer byte length.
                        let pixel = unsafe { self.base.add(source_offset).cast::<u32>().read() };
                        first_sum += pixel & 0xff;
                        green_sum += (pixel >> 8) & 0xff;
                        third_sum += (pixel >> 16) & 0xff;
                    }
                }

                let Some(display_offset) = y
                    .checked_mul(display_row_bytes)
                    .and_then(|offset| offset.checked_add(x * 4))
                else {
                    continue;
                };
                if display_offset.saturating_add(4) > self.display_size {
                    continue;
                }

                let pixel = (first_sum / sample_count)
                    | ((green_sum / sample_count) << 8)
                    | ((third_sum / sample_count) << 16);
                // SAFETY: Destination is inside the validated GOP framebuffer.
                unsafe {
                    self.display_base
                        .add(display_offset)
                        .cast::<u32>()
                        .write_volatile(pixel);
                }
            }
        }
    }

    /// Restrict subsequent drawing to a screen-space rectangle.
    pub(super) fn set_clip(&mut self, x: usize, y: usize, width: usize, height: usize) {
        let logical = ClipRect {
            left: x.min(self.width),
            top: y.min(self.height),
            right: x.saturating_add(width).min(self.width),
            bottom: y.saturating_add(height).min(self.height),
        };
        let scale = self.render_scale;
        self.clip = Some(ClipRect {
            left: logical.left * scale,
            top: logical.top * scale,
            right: logical.right * scale,
            bottom: logical.bottom * scale,
        });
        self.record_dirty(logical);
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
        let scale = self.render_scale;
        self.fill_rect_render(
            x.saturating_mul(scale),
            y.saturating_mul(scale),
            width.saturating_mul(scale),
            height.saturating_mul(scale),
            color,
        );
    }

    fn fill_rect_render(&mut self, x: usize, y: usize, width: usize, height: usize, color: u32) {
        let mut x_start = x.min(self.render_width);
        let mut y_start = y.min(self.render_height);
        let mut x_end = x.saturating_add(width).min(self.render_width);
        let mut y_end = y.saturating_add(height).min(self.render_height);
        if let Some(clip) = self.clip {
            x_start = x_start.max(clip.left);
            y_start = y_start.max(clip.top);
            x_end = x_end.min(clip.right);
            y_end = y_end.min(clip.bottom);
        }
        if x_start >= x_end || y_start >= y_end {
            return;
        }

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

            // SAFETY: The backbuffer is u32-aligned and the checked row span
            // stays within its allocation.
            let row = unsafe { self.base.add(start_offset).cast::<u32>() };
            for column in 0..(x_end - x_start) {
                unsafe {
                    row.add(column).write(pixel);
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
        let scale = self.render_scale;
        let x = x.saturating_mul(scale);
        let y = y.saturating_mul(scale);
        let width = width.saturating_mul(scale);
        let height = height.saturating_mul(scale);
        let radius = radius.saturating_mul(scale);
        if width == 0 || height == 0 {
            return;
        }

        let radius = radius.min(width / 2).min(height / 2);
        if radius == 0 {
            self.fill_rect_render(x, y, width, height, color);
            return;
        }

        let inner_width = width.saturating_sub(radius.saturating_mul(2));
        let middle_height = height.saturating_sub(radius.saturating_mul(2));
        self.fill_rect_render(x.saturating_add(radius), y, inner_width, height, color);
        self.fill_rect_render(x, y.saturating_add(radius), radius, middle_height, color);
        self.fill_rect_render(
            x.saturating_add(width.saturating_sub(radius)),
            y.saturating_add(radius),
            radius,
            middle_height,
            color,
        );

        // The 2x render grid already provides subpixel detail. Use 2x2
        // coverage there (instead of 4x4 per subpixel) to retain responsiveness.
        let sample_offsets: &[f32] = if self.render_scale > 1 {
            &EDGE_SAMPLES_SUPERSAMPLED
        } else {
            &EDGE_SAMPLES_DIRECT
        };
        let sample_count = (sample_offsets.len() * sample_offsets.len()) as u16;
        let radius_f = radius as f32;
        let radius_squared = radius_f * radius_f;

        for py in 0..radius {
            for px in 0..radius {
                let mut top_left = 0u16;
                let mut top_right = 0u16;
                let mut bottom_left = 0u16;
                let mut bottom_right = 0u16;

                for sample_y in sample_offsets.iter().copied() {
                    for sample_x in sample_offsets.iter().copied() {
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

                let alpha = |coverage: u16| ((coverage * 255) / sample_count) as u8;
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
    pub(super) fn fill_circle(&mut self, center_x: f32, center_y: f32, radius: f32, color: u32) {
        if radius <= 0.0 || !radius.is_finite() {
            return;
        }

        let sample_offsets: &[f32] = if self.render_scale > 1 {
            &EDGE_SAMPLES_SUPERSAMPLED
        } else {
            &EDGE_SAMPLES_DIRECT
        };
        let sample_count = (sample_offsets.len() * sample_offsets.len()) as u16;
        let scale = self.render_scale as f32;
        let center_x = center_x * scale;
        let center_y = center_y * scale;
        let radius = radius * scale;
        let padding = radius + 1.0;
        let min_x = floor_clamped(center_x - padding, self.render_width);
        let min_y = floor_clamped(center_y - padding, self.render_height);
        let max_x = ceil_clamped(center_x + padding, self.render_width);
        let max_y = ceil_clamped(center_y + padding, self.render_height);
        let radius_squared = radius * radius;

        for py in min_y..max_y {
            for px in min_x..max_x {
                let mut coverage = 0u16;
                for sample_y in sample_offsets.iter().copied() {
                    for sample_x in sample_offsets.iter().copied() {
                        let dx = px as f32 + sample_x - center_x;
                        let dy = py as f32 + sample_y - center_y;
                        if dx * dx + dy * dy <= radius_squared {
                            coverage += 1;
                        }
                    }
                }

                if coverage > 0 {
                    let alpha = ((coverage * 255) / sample_count) as u8;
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
        if thickness <= 0.0 || self.render_width == 0 || self.render_height == 0 {
            return;
        }

        let scale = self.render_scale as f32;
        let x1 = x1 * scale;
        let y1 = y1 * scale;
        let x2 = x2 * scale;
        let y2 = y2 * scale;
        let thickness = thickness * scale;

        let sample_offsets: &[f32] = if self.render_scale > 1 {
            &EDGE_SAMPLES_SUPERSAMPLED
        } else {
            &EDGE_SAMPLES_DIRECT
        };
        let sample_count = (sample_offsets.len() * sample_offsets.len()) as u16;
        let half_width = thickness.max(1.0) * 0.5;
        let padding = half_width + 1.0;
        let min_x = floor_clamped(x1.min(x2) - padding, self.render_width);
        let min_y = floor_clamped(y1.min(y2) - padding, self.render_height);
        let max_x = ceil_clamped(x1.max(x2) + padding, self.render_width);
        let max_y = ceil_clamped(y1.max(y2) + padding, self.render_height);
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
                    for sample_y in sample_offsets.iter().copied() {
                        for sample_x in sample_offsets.iter().copied() {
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
                        let alpha = ((coverage * 255) / sample_count) as u8;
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
                    for sample_y in sample_offsets.iter().copied() {
                        for sample_x in sample_offsets.iter().copied() {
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
                        let alpha = ((coverage * 255) / sample_count) as u8;
                        self.draw_pixel_alpha(px, py, color, alpha);
                    }
                }
            }
        }
    }

    pub(super) fn draw_text(&mut self, x: usize, y: usize, text: &str, color: u32, scale: usize) {
        let base_size_index = usize::from(scale >= 2);
        let size_index = base_size_index + if self.render_scale > 1 { 2 } else { 0 };
        let ascent = font::ascent(size_index) as isize;
        let render_scale = self.render_scale;
        let mut pen_x = x.saturating_mul(render_scale) as isize;
        let origin_y = y.saturating_mul(render_scale) as isize + ascent;

        for character in text.chars() {
            if let Some(glyph) = font::glyph(character, size_index) {
                let glyph_x = pen_x + isize::from(glyph.offset_x);
                let glyph_y = origin_y + isize::from(glyph.offset_y);

                for row in 0..usize::from(glyph.height) {
                    for column in 0..usize::from(glyph.width) {
                        let coverage = glyph.coverage[row * font::GLYPH_STRIDE + column];
                        if coverage == 0 {
                            continue;
                        }

                        let pixel_x = glyph_x + column as isize;
                        let pixel_y = glyph_y + row as isize;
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

                pen_x = pen_x.saturating_add(isize::from(glyph.advance));
            } else {
                pen_x = pen_x.saturating_add((7 * scale * render_scale) as isize);
            }

            if pen_x >= self.render_width as isize {
                break;
            }
        }
    }

    fn draw_pixel_alpha(&mut self, x: usize, y: usize, color: u32, alpha: u8) {
        if alpha == 0 || x >= self.render_width || y >= self.render_height {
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
        if x >= self.render_width || y >= self.render_height {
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
