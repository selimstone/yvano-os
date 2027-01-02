//! Pre-rasterized Inter and DejaVu Sans Mono glyph caches.
//!
//! Fontdue allocates while parsing and rasterizing. This happens before
//! ExitBootServices; only fixed-size glyph coverage bitmaps remain in the
//! kernel after firmware memory services are gone.

use fontdue::{Font, FontSettings};

const ASCII_FIRST: u8 = 32;
const ASCII_COUNT: usize = 95;
const TURKISH: [char; 12] = ['ğ', 'Ğ', 'ü', 'Ü', 'ş', 'Ş', 'ı', 'İ', 'ö', 'Ö', 'ç', 'Ç'];
const CHARACTER_COUNT: usize = ASCII_COUNT + TURKISH.len();
const SIZE_COUNT: usize = 2;
const GLYPH_COUNT: usize = CHARACTER_COUNT * SIZE_COUNT;
const MONO_GLYPH_COUNT: usize = CHARACTER_COUNT;
const MONO_FONT_SIZE: f32 = 16.0;
pub(super) const GLYPH_STRIDE: usize = 32;
const GLYPH_AREA: usize = GLYPH_STRIDE * GLYPH_STRIDE;
const FONT_SIZES: [f32; SIZE_COUNT] = [12.0, 18.0];

static INTER_FONT: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
static MONO_FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");

#[derive(Clone, Copy)]
pub(super) struct CachedGlyph {
    pub(super) width: u8,
    pub(super) height: u8,
    pub(super) offset_x: i16,
    pub(super) offset_y: i16,
    pub(super) advance: u8,
    pub(super) coverage: [u8; GLYPH_AREA],
}

impl CachedGlyph {
    const EMPTY: Self = Self {
        width: 0,
        height: 0,
        offset_x: 0,
        offset_y: 0,
        advance: 0,
        coverage: [0; GLYPH_AREA],
    };
}

static mut ATLAS: [CachedGlyph; GLYPH_COUNT] = [CachedGlyph::EMPTY; GLYPH_COUNT];
static mut MONO_ATLAS: [CachedGlyph; MONO_GLYPH_COUNT] = [CachedGlyph::EMPTY; MONO_GLYPH_COUNT];
static mut ASCENTS: [u8; SIZE_COUNT] = [0; SIZE_COUNT];
static mut MONO_ASCENT: u8 = 0;
static mut READY: bool = false;

/// Parse both fonts and rasterize printable ASCII plus Turkish letters into
/// static grayscale caches before UEFI Boot Services are released.
pub(super) fn initialize() -> bool {
    let Ok(font) = Font::from_bytes(INTER_FONT, FontSettings::default()) else {
        return false;
    };

    let atlas = core::ptr::addr_of_mut!(ATLAS).cast::<CachedGlyph>();
    let ascents = core::ptr::addr_of_mut!(ASCENTS);
    let mut index = 0usize;

    for (size_index, px) in FONT_SIZES.iter().copied().enumerate() {
        let ascent = font
            .horizontal_line_metrics(px)
            .map(|metrics| metrics.ascent as i16)
            .unwrap_or(px as i16);

        // SAFETY: Initialization is single-threaded before ExitBootServices.
        unsafe {
            (*ascents)[size_index] = ascent.clamp(0, u8::MAX as i16) as u8;
        }

        for byte in ASCII_FIRST..=126 {
            if !cache_glyph(&font, byte as char, px, atlas, &mut index) {
                return false;
            }
        }

        let Ok(mono_font) = Font::from_bytes(MONO_FONT, FontSettings::default()) else {
            return false;
        };
        let mono_ascent = mono_font
            .horizontal_line_metrics(MONO_FONT_SIZE)
            .map(|metrics| metrics.ascent as i16)
            .unwrap_or(MONO_FONT_SIZE as i16);
        // SAFETY: Initialization is single-threaded before ExitBootServices.
        unsafe {
            core::ptr::addr_of_mut!(MONO_ASCENT).write(mono_ascent.clamp(0, u8::MAX as i16) as u8);
        }
        let mono_atlas = core::ptr::addr_of_mut!(MONO_ATLAS).cast::<CachedGlyph>();
        let mut mono_index = 0usize;
        for byte in ASCII_FIRST..=126 {
            if !cache_glyph(
                &mono_font,
                byte as char,
                MONO_FONT_SIZE,
                mono_atlas,
                &mut mono_index,
            ) {
                return false;
            }
        }
        for character in TURKISH {
            if !cache_glyph(
                &mono_font,
                character,
                MONO_FONT_SIZE,
                mono_atlas,
                &mut mono_index,
            ) {
                return false;
            }
        }

        for character in TURKISH {
            if !cache_glyph(&font, character, px, atlas, &mut index) {
                return false;
            }
        }
    }

    // SAFETY: The complete atlas has been written and is immutable afterwards.
    unsafe {
        core::ptr::addr_of_mut!(READY).write(true);
    }

    true
}

fn cache_glyph(
    font: &Font,
    character: char,
    px: f32,
    atlas: *mut CachedGlyph,
    index: &mut usize,
) -> bool {
    if *index >= GLYPH_COUNT {
        return false;
    }

    let (metrics, bitmap) = font.rasterize(character, px);
    if metrics.width > GLYPH_STRIDE || metrics.height > GLYPH_STRIDE || bitmap.len() > GLYPH_AREA {
        return false;
    }

    let mut glyph = CachedGlyph::EMPTY;
    glyph.width = metrics.width as u8;
    glyph.height = metrics.height as u8;
    glyph.offset_x = metrics.xmin.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    glyph.offset_y =
        (-metrics.ymin - metrics.height as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    glyph.advance = (metrics.advance_width + 0.5).clamp(1.0, u8::MAX as f32) as u8;
    // fontdue returns tightly packed rows (metrics.width stride), while the
    // framebuffer renderer reads each cached glyph using GLYPH_STRIDE.
    // Copy row-by-row so every row begins at the same offset in both paths.
    for row in 0..metrics.height {
        let source_start = row * metrics.width;
        let destination_start = row * GLYPH_STRIDE;
        let row_end = source_start + metrics.width;
        glyph.coverage[destination_start..destination_start + metrics.width]
            .copy_from_slice(&bitmap[source_start..row_end]);
    }

    // SAFETY: The caller supplies the atlas base and a checked index.
    unsafe {
        atlas.add(*index).write(glyph);
    }

    *index += 1;
    true
}

/// Retrieve an immutable glyph from the precomputed atlas.
pub(super) fn glyph(character: char, size_index: usize) -> Option<&'static CachedGlyph> {
    if size_index >= SIZE_COUNT || !unsafe { core::ptr::addr_of!(READY).read() } {
        return None;
    }

    let character_index = if (ASCII_FIRST as u32..=126).contains(&(character as u32)) {
        character as usize - ASCII_FIRST as usize
    } else {
        ASCII_COUNT
            + TURKISH
                .iter()
                .position(|candidate| *candidate == character)?
    };

    let index = size_index * CHARACTER_COUNT + character_index;

    // SAFETY: The atlas was fully initialized and is never mutated after READY.
    let pointer = unsafe { core::ptr::addr_of!(ATLAS).cast::<CachedGlyph>().add(index) };
    Some(unsafe { &*pointer })
}

pub(super) fn mono_glyph(character: char) -> Option<&'static CachedGlyph> {
    if !unsafe { core::ptr::addr_of!(READY).read() } {
        return None;
    }
    let character_index = if (ASCII_FIRST as u32..=126).contains(&(character as u32)) {
        character as usize - ASCII_FIRST as usize
    } else {
        ASCII_COUNT
            + TURKISH
                .iter()
                .position(|candidate| *candidate == character)?
    };
    let pointer = unsafe {
        core::ptr::addr_of!(MONO_ATLAS)
            .cast::<CachedGlyph>()
            .add(character_index)
    };
    Some(unsafe { &*pointer })
}

pub(super) fn mono_ascent() -> usize {
    if !unsafe { core::ptr::addr_of!(READY).read() } {
        return MONO_FONT_SIZE as usize;
    }
    unsafe { core::ptr::addr_of!(MONO_ASCENT).read() as usize }
}

pub(super) fn ascent(size_index: usize) -> usize {
    if size_index >= SIZE_COUNT || !unsafe { core::ptr::addr_of!(READY).read() } {
        return FONT_SIZES[size_index.min(SIZE_COUNT - 1)] as usize;
    }

    // SAFETY: The ascent table is immutable after initialization.
    unsafe {
        core::ptr::addr_of!(ASCENTS)
            .cast::<u8>()
            .add(size_index)
            .read() as usize
    }
}

pub(super) fn line_height(size_index: usize) -> usize {
    match size_index {
        0 => 16,
        1 => 22,
        _ => 22,
    }
}
