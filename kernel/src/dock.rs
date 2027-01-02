//! Dock geometry and magnification. Pure integer math, no allocation.
//!
//! Hit testing uses the *rest* layout, so targets never overlap or move while
//! icons grow. The magnified layout is shifted so the rest position under the
//! pointer stays under the pointer.

pub(super) const SLOTS: usize = 5;
/// Fixed-point steps per pixel for animated icon sizes.
const SUB: u32 = 16;
const PADDING: usize = 12;
/// Extra space that holds the divider after the Start mark.
const DIVIDER: usize = 8;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Dock {
    width: usize,
    height: usize,
    pub(super) base: usize,
    max: usize,
    gap: usize,
    /// Current icon sizes in 1/16 px.
    sizes: [u32; SLOTS],
    /// Last pointer column seen over the dock.
    anchor: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layout {
    pub(super) x: [usize; SLOTS],
    pub(super) size: [usize; SLOTS],
}

impl Dock {
    pub(super) fn new(width: usize, height: usize) -> Self {
        let base = (width.min(height) / 19).clamp(28, 38);
        Self {
            width,
            height,
            base,
            max: base * 27 / 19,
            gap: base * 6 / 19,
            sizes: [base as u32 * SUB; SLOTS],
            anchor: width / 2,
        }
    }

    fn rest_width(&self) -> usize {
        SLOTS * self.base + (SLOTS - 1) * self.gap + DIVIDER + 2 * PADDING
    }

    fn rest_left(&self) -> usize {
        self.width.saturating_sub(self.rest_width()) / 2
    }

    pub(super) fn rest_x(&self, slot: usize) -> usize {
        self.rest_left()
            + PADDING
            + slot * (self.base + self.gap)
            + if slot > 0 { DIVIDER } else { 0 }
    }

    /// Bottom edge shared by all icons.
    pub(super) fn baseline(&self) -> usize {
        self.height.saturating_sub(13)
    }

    /// Area repainted when the dock animates (covers the widest layout).
    pub(super) fn band(&self) -> (usize, usize, usize, usize) {
        let spread = (self.max - self.base) * 3;
        let x = self.rest_left().saturating_sub(spread);
        let y = self.height.saturating_sub(68);
        (x, y, self.rest_width() + 2 * spread, self.height - y)
    }

    pub(super) fn slot_at(&self, x: usize, y: usize) -> Option<usize> {
        if y < self.height.saturating_sub(66) || y + 4 >= self.height {
            return None;
        }
        let half = self.gap / 2;
        (0..SLOTS).find(|&slot| {
            let left = self.rest_x(slot).saturating_sub(half);
            (left..self.rest_x(slot) + self.base + half).contains(&x)
        })
    }

    fn targets(&self, pointer: Option<(usize, usize)>) -> [u32; SLOTS] {
        let rest = self.base as u32 * SUB;
        let mut targets = [rest; SLOTS];
        let Some((x, y)) = pointer else {
            return targets;
        };
        if self.slot_at(x, y).is_none() {
            return targets;
        }
        let radius = (self.base + self.gap) * 5 / 2;
        for (slot, target) in targets.iter_mut().enumerate() {
            let distance = x.abs_diff(self.rest_x(slot) + self.base / 2);
            if distance < radius {
                // Smooth bell: (1 - (d/r)^2)^2 in 10-bit fixed point.
                let q = 1024 - (distance * distance * 1024 / (radius * radius)) as u32;
                *target = rest + (((self.max - self.base) as u32 * SUB * q / 1024) * q / 1024);
            }
        }
        targets
    }

    /// Remember the pointer so the shrinking dock stays where it was left.
    pub(super) fn follow(&mut self, x: usize, y: usize) {
        if self.slot_at(x, y).is_some() {
            self.anchor = x;
        }
    }

    pub(super) fn animating(&self, pointer: Option<(usize, usize)>) -> bool {
        self.sizes != self.targets(pointer)
    }

    /// Ease every icon towards its target; `elapsed_ms` keeps speed steady.
    pub(super) fn step(&mut self, pointer: Option<(usize, usize)>, elapsed_ms: u64) {
        let factor = (elapsed_ms.min(60) as i32 * 256 / 60).max(32);
        let targets = self.targets(pointer);
        for (size, target) in self.sizes.iter_mut().zip(targets) {
            let difference = target as i32 - *size as i32;
            let mut delta = difference * factor / 256;
            if delta.abs() < 8 {
                delta = difference.clamp(-8, 8);
            }
            *size = (*size as i32 + delta) as u32;
        }
    }

    pub(super) fn layout(&self) -> Layout {
        let size: [usize; SLOTS] =
            core::array::from_fn(|slot| ((self.sizes[slot] + SUB / 2) / SUB) as usize);
        let total: usize = size.iter().sum::<usize>() + (SLOTS - 1) * self.gap + DIVIDER;
        let mut x = [0; SLOTS];
        let mut next = (self.width.saturating_sub(total)) / 2;
        for slot in 0..SLOTS {
            x[slot] = next;
            next += size[slot] + self.gap + if slot == 0 { DIVIDER } else { 0 };
        }
        if size.iter().any(|&s| s != self.base) {
            // Map the anchor from rest space into magnified space, then shift.
            let mut previous = (self.rest_x(0), x[0]);
            let mut mapped = previous.1;
            'search: for slot in 0..SLOTS {
                for point in [
                    (self.rest_x(slot), x[slot]),
                    (self.rest_x(slot) + self.base, x[slot] + size[slot]),
                ] {
                    if self.anchor <= point.0 {
                        let span = point.0.saturating_sub(previous.0).max(1);
                        let part = self.anchor.saturating_sub(previous.0);
                        mapped = previous.1 + part * (point.1 - previous.1) / span;
                        break 'search;
                    }
                    previous = point;
                    mapped = point.1;
                }
            }
            let anchor = self
                .anchor
                .clamp(self.rest_x(0), self.rest_x(SLOTS - 1) + self.base);
            let shift = anchor as isize - mapped as isize;
            for value in &mut x {
                *value = value.saturating_add_signed(shift);
            }
        }
        Layout { x, size }
    }
}
