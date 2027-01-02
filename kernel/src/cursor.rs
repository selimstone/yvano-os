//! Original YVANO pointer artwork and bounded save-under overlay.
//!
//! Shapes are defined in source code and use no external cursor assets.

use crate::graphics::Framebuffer;

const MAX_CURSOR_WIDTH: usize = 24;
const MAX_CURSOR_HEIGHT: usize = 28;
const MAX_CURSOR_PIXELS: usize = MAX_CURSOR_WIDTH * MAX_CURSOR_HEIGHT;

const OUTLINE: u32 = 0x152238;
const FILL: u32 = 0xf5f8ff;
const ACCENT: u32 = 0x36b9ff;

const ARROW: [(i32, i32); 7] = [
    (1, 1),
    (1, 22),
    (6, 17),
    (11, 27),
    (16, 24),
    (11, 14),
    (21, 14),
];
const RESIZE_NW: [(i32, i32); 3] = [(1, 1), (10, 1), (1, 10)];
const RESIZE_SE: [(i32, i32); 3] = [(14, 14), (23, 14), (23, 23)];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum CursorKind {
    Arrow,
    Hand,
    IBeam,
    Resize,
}

/// Stores only the pixels under the previous pointer.
pub(super) struct Overlay {
    saved: [u32; MAX_CURSOR_PIXELS],
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    valid: bool,
}

impl Overlay {
    pub(super) const fn new() -> Self {
        Self {
            saved: [0; MAX_CURSOR_PIXELS],
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            valid: false,
        }
    }

    pub(super) fn restore(&mut self, framebuffer: &mut Framebuffer) {
        if !self.valid {
            return;
        }
        for row in 0..self.height {
            for column in 0..self.width {
                let pixel = self.saved[row * MAX_CURSOR_WIDTH + column];
                let _ = framebuffer.write_raw_pixel(self.left + column, self.top + row, pixel);
            }
        }
        self.valid = false;
    }

    pub(super) fn draw(
        &mut self,
        framebuffer: &mut Framebuffer,
        x: usize,
        y: usize,
        kind: CursorKind,
    ) {
        self.restore(framebuffer);
        let (width, height, hotspot_x, hotspot_y) = dimensions(kind);
        let left = x.saturating_sub(hotspot_x);
        let top = y.saturating_sub(hotspot_y);
        self.left = left;
        self.top = top;
        self.width = width;
        self.height = height;

        for row in 0..height {
            for column in 0..width {
                self.saved[row * MAX_CURSOR_WIDTH + column] = framebuffer
                    .read_raw_pixel(left + column, top + row)
                    .unwrap_or(0);
            }
        }
        self.valid = true;

        for row in 0..height {
            for column in 0..width {
                if let Some(color) = pixel_color(kind, column as i32, row as i32) {
                    let _ = framebuffer.write_rgb_pixel_unclipped(
                        left + column,
                        top + row,
                        color,
                    );
                }
            }
        }
    }
}

fn dimensions(kind: CursorKind) -> (usize, usize, usize, usize) {
    match kind {
        CursorKind::Arrow => (22, 28, 1, 1),
        CursorKind::Hand => (22, 27, 10, 2),
        CursorKind::IBeam => (20, 27, 10, 13),
        CursorKind::Resize => (24, 24, 12, 12),
    }
}

fn inside(kind: CursorKind, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 {
        return false;
    }
    match kind {
        CursorKind::Arrow => point_in_polygon(&ARROW, x, y),
        CursorKind::Hand => {
            let index_finger = (9..13).contains(&x) && (1..18).contains(&y);
            let middle_finger = (13..17).contains(&x) && (9..19).contains(&y);
            let ring_finger = (17..20).contains(&x) && (14..20).contains(&y);
            let palm = (4..20).contains(&x) && (17..26).contains(&y);
            let thumb = (1..9).contains(&x) && (14..21).contains(&y);
            index_finger || middle_finger || ring_finger || palm || thumb
        }
        CursorKind::IBeam => {
            ((9..12).contains(&x) && (2..25).contains(&y))
                || ((3..17).contains(&x) && (2..5).contains(&y))
                || ((3..17).contains(&x) && (22..25).contains(&y))
        }
        CursorKind::Resize => {
            ((x - y).abs() <= 1 && (5..19).contains(&x) && (5..19).contains(&y))
                || point_in_polygon(&RESIZE_NW, x, y)
                || point_in_polygon(&RESIZE_SE, x, y)
        }
    }
}

fn point_in_polygon(points: &[(i32, i32)], x: i32, y: i32) -> bool {
    let pixel_x = x * 2 + 1;
    let pixel_y = y * 2 + 1;
    let mut inside_polygon = false;
    let mut previous = points.len() - 1;
    for current in 0..points.len() {
        let (x1, y1) = points[previous];
        let (x2, y2) = points[current];
        let (x1, y1, x2, y2) = (x1 * 2, y1 * 2, x2 * 2, y2 * 2);
        if (y1 > pixel_y) != (y2 > pixel_y) {
            let left = (pixel_x - x1) * (y2 - y1);
            let right = (x2 - x1) * (pixel_y - y1);
            if (y2 > y1 && left < right) || (y2 < y1 && left > right) {
                inside_polygon = !inside_polygon;
            }
        }
        previous = current;
    }
    inside_polygon
}

fn pixel_color(kind: CursorKind, x: i32, y: i32) -> Option<u32> {
    if !inside(kind, x, y) {
        return None;
    }
    let border = !inside(kind, x - 1, y)
        || !inside(kind, x + 1, y)
        || !inside(kind, x, y - 1)
        || !inside(kind, x, y + 1);
    if border {
        return Some(OUTLINE);
    }
    let accent = match kind {
        CursorKind::Arrow => x == 2 && (4..15).contains(&y),
        CursorKind::Hand => x == 10 && (5..14).contains(&y),
        CursorKind::IBeam => x == 10 && (7..21).contains(&y),
        CursorKind::Resize => x == y && (6..19).contains(&x),
    };
    Some(if accent { ACCENT } else { FILL })
}
