//! Small CUR decoder and static cache for the desktop pointer theme.
//!
//! Cursor resources are decoded before UEFI Boot Services are released. The
//! desktop keeps only four bounded 32x32 sprites and performs no allocation.

use crate::graphics::Framebuffer;

const CURSOR_WIDTH: usize = 32;
const CURSOR_HEIGHT: usize = 32;
const CURSOR_PIXELS: usize = CURSOR_WIDTH * CURSOR_HEIGHT;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum CursorKind {
    Arrow,
    Hand,
    IBeam,
    ResizeDiagonal,
}

#[derive(Clone, Copy)]
struct Sprite {
    width: u8,
    height: u8,
    hotspot_x: u8,
    hotspot_y: u8,
    pixels: [u32; CURSOR_PIXELS],
}

impl Sprite {
    const EMPTY: Self = Self {
        width: 0,
        height: 0,
        hotspot_x: 0,
        hotspot_y: 0,
        pixels: [0; CURSOR_PIXELS],
    };
}

#[derive(Clone, Copy)]
struct SpriteView {
    width: usize,
    height: usize,
    hotspot_x: usize,
    hotspot_y: usize,
    pixels: *const u32,
}

static CURSOR_FILES: [&[u8]; 4] = [
    include_bytes!("../assets/cursors/w11-light/arrow.cur"),
    include_bytes!("../assets/cursors/w11-light/hand.cur"),
    include_bytes!("../assets/cursors/w11-light/ibeam.cur"),
    include_bytes!("../assets/cursors/w11-light/sizenwse.cur"),
];

static mut SPRITES: [Sprite; 4] = [Sprite::EMPTY; 4];
static mut READY: bool = false;

/// Decode the cursor theme while firmware allocation is still available.
pub(super) fn initialize() -> bool {
    let sprites = core::ptr::addr_of_mut!(SPRITES).cast::<Sprite>();
    for (index, bytes) in CURSOR_FILES.iter().enumerate() {
        let Some(sprite) = decode_cursor(bytes) else {
            return false;
        };
        // SAFETY: Initialization is single-threaded before ExitBootServices;
        // each bounded slot is written exactly once before READY is set.
        unsafe { sprites.add(index).write(sprite) };
    }

    // SAFETY: The desktop reads the cache only after initialization completes.
    unsafe { core::ptr::addr_of_mut!(READY).write(true) };
    true
}

pub(super) fn draw(framebuffer: &mut Framebuffer, x: usize, y: usize, kind: CursorKind) {
    let Some(sprite) = sprite(kind) else {
        return;
    };
    let left = x.saturating_sub(sprite.hotspot_x);
    let top = y.saturating_sub(sprite.hotspot_y);
    for row in 0..sprite.height {
        for column in 0..sprite.width {
            // SAFETY: sprite() exposes a fully initialized cache slot and
            // coordinates are bounded by the validated CUR dimensions.
            let pixel = unsafe { sprite.pixels.add(row * CURSOR_WIDTH + column).read() };
            framebuffer.draw_pixel_alpha(
                left + column,
                top + row,
                pixel & 0x00ff_ffff,
                (pixel >> 24) as u8,
            );
        }
    }
}

/// Screen rectangle covered by the sprite, clipped to the display.
pub(super) fn bounds(
    x: usize,
    y: usize,
    kind: CursorKind,
    screen_width: usize,
    screen_height: usize,
) -> (usize, usize, usize, usize) {
    let (hotspot_x, hotspot_y, width, height) = sprite(kind)
        .map_or((0, 0, CURSOR_WIDTH, CURSOR_HEIGHT), |s| {
            (s.hotspot_x, s.hotspot_y, s.width, s.height)
        });
    // Same origin as `draw`, which pins the sprite at the screen edge.
    let left = x.saturating_sub(hotspot_x).min(screen_width);
    let top = y.saturating_sub(hotspot_y).min(screen_height);
    (
        left,
        top,
        width.min(screen_width - left),
        height.min(screen_height - top),
    )
}

fn sprite(kind: CursorKind) -> Option<SpriteView> {
    let index = match kind {
        CursorKind::Arrow => 0,
        CursorKind::Hand => 1,
        CursorKind::IBeam => 2,
        CursorKind::ResizeDiagonal => 3,
    };
    // SAFETY: The atlas is immutable after READY becomes true. Its pointer and
    // dimensions remain valid for the lifetime of the kernel.
    unsafe {
        if !core::ptr::addr_of!(READY).read() {
            return None;
        }
        let sprite = core::ptr::addr_of!(SPRITES).cast::<Sprite>().add(index);
        let width = (*sprite).width;
        let height = (*sprite).height;
        (width != 0 && height != 0).then_some(SpriteView {
            width: usize::from(width),
            height: usize::from(height),
            hotspot_x: usize::from((*sprite).hotspot_x),
            hotspot_y: usize::from((*sprite).hotspot_y),
            pixels: sprite
                .cast::<u8>()
                .add(core::mem::offset_of!(Sprite, pixels))
                .cast::<u32>(),
        })
    }
}

fn decode_cursor(bytes: &[u8]) -> Option<Sprite> {
    if bytes.len() < 22 || read_u16(bytes, 0)? != 0 || read_u16(bytes, 2)? != 2 {
        return None;
    }
    let count = usize::from(read_u16(bytes, 4)?);
    if count == 0 {
        return None;
    }
    let directory = 6usize;
    let width = match *bytes.get(directory)? {
        0 => 256,
        value => usize::from(value),
    };
    let height = match *bytes.get(directory + 1)? {
        0 => 256,
        value => usize::from(value),
    };
    if width != CURSOR_WIDTH || height != CURSOR_HEIGHT {
        return None;
    }
    let hotspot_x = usize::from(read_u16(bytes, directory + 4)?);
    let hotspot_y = usize::from(read_u16(bytes, directory + 6)?);
    let data_size = usize::try_from(read_u32(bytes, directory + 8)?).ok()?;
    let data_offset = usize::try_from(read_u32(bytes, directory + 12)?).ok()?;
    let data_end = data_offset.checked_add(data_size)?;
    if hotspot_x >= width || hotspot_y >= height || data_end > bytes.len() {
        return None;
    }

    let header_size = usize::try_from(read_u32(bytes, data_offset)?).ok()?;
    if header_size < 40 || data_offset.checked_add(header_size)? > data_end {
        return None;
    }
    let dib_width = read_i32(bytes, data_offset + 4)?;
    let dib_height = read_i32(bytes, data_offset + 8)?;
    let planes = read_u16(bytes, data_offset + 12)?;
    let bits_per_pixel = read_u16(bytes, data_offset + 14)?;
    let compression = read_u32(bytes, data_offset + 16)?;
    if dib_width != width as i32
        || dib_height.unsigned_abs() != (height * 2) as u32
        || planes != 1
        || bits_per_pixel != 32
        || compression != 0
    {
        return None;
    }

    let xor_stride = width.checked_mul(4)?;
    let xor_size = xor_stride.checked_mul(height)?;
    let mask_stride = width.div_ceil(32).checked_mul(4)?;
    let mask_size = mask_stride.checked_mul(height)?;
    let xor_offset = data_offset.checked_add(header_size)?;
    let mask_offset = xor_offset.checked_add(xor_size)?;
    if mask_offset.checked_add(mask_size)? > data_end {
        return None;
    }

    let has_alpha = (0..height).any(|row| {
        (0..width).any(|column| bytes[xor_offset + row * xor_stride + column * 4 + 3] != 0)
    });
    let mut pixels = [0u32; CURSOR_PIXELS];
    for y in 0..height {
        let source_y = height - 1 - y;
        for x in 0..width {
            let pixel_offset = xor_offset + source_y * xor_stride + x * 4;
            let blue = bytes[pixel_offset];
            let green = bytes[pixel_offset + 1];
            let red = bytes[pixel_offset + 2];
            let alpha = if has_alpha {
                bytes[pixel_offset + 3]
            } else {
                let mask_byte = bytes[mask_offset + source_y * mask_stride + x / 8];
                if mask_byte & (0x80 >> (x % 8)) != 0 {
                    0
                } else {
                    u8::MAX
                }
            };
            pixels[y * CURSOR_WIDTH + x] = (u32::from(alpha) << 24)
                | (u32::from(red) << 16)
                | (u32::from(green) << 8)
                | u32::from(blue);
        }
    }

    Some(Sprite {
        width: width as u8,
        height: height as u8,
        hotspot_x: hotspot_x as u8,
        hotspot_y: hotspot_y as u8,
        pixels,
    })
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_i32(bytes: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}
