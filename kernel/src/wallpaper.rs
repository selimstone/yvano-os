use uefi::runtime::{self, VariableAttributes, VariableVendor};
use uefi::{CStr16, Status, cstr16, guid};

const VARIABLE_NAME: &CStr16 = cstr16!("YVANO_DESKTOP_WALLPAPER");
const VARIABLE_VENDOR: &VariableVendor =
    &VariableVendor(guid!("9baf21cf-e187-497e-ae77-5bd8b0e09703"));
const VARIABLE_ATTRIBUTES: VariableAttributes = VariableAttributes::NON_VOLATILE
    .union(VariableAttributes::BOOTSERVICE_ACCESS)
    .union(VariableAttributes::RUNTIME_ACCESS);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Wallpaper {
    GraphiteBlue,
    NorthernLights,
    Sunset,
    PineForest,
}

impl Wallpaper {
    pub(super) const ALL: [Self; 4] = [
        Self::GraphiteBlue,
        Self::NorthernLights,
        Self::Sunset,
        Self::PineForest,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::GraphiteBlue => "Grafit Mavi",
            Self::NorthernLights => "Kuzey Isiklari",
            Self::Sunset => "Gun Batimi",
            Self::PineForest => "Cam Ormani",
        }
    }

    pub(super) const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::GraphiteBlue),
            1 => Some(Self::NorthernLights),
            2 => Some(Self::Sunset),
            3 => Some(Self::PineForest),
            _ => None,
        }
    }

    pub(super) const fn id(self) -> u8 {
        match self {
            Self::GraphiteBlue => 0,
            Self::NorthernLights => 1,
            Self::Sunset => 2,
            Self::PineForest => 3,
        }
    }

    pub(super) const fn swatch(self) -> (u32, u32) {
        match self {
            Self::GraphiteBlue => (0x203b5c, 0x0b182b),
            Self::NorthernLights => (0x168d83, 0x10233f),
            Self::Sunset => (0xd66a48, 0x351b3e),
            Self::PineForest => (0x47835a, 0x102a2a),
        }
    }

    pub(super) const fn ridge_colors(self) -> [u32; 4] {
        match self {
            Self::GraphiteBlue => [0x203b5c, 0x172e4a, 0x10223a, 0x0b182b],
            Self::NorthernLights => [0x1d665e, 0x164c50, 0x123642, 0x0b202e],
            Self::Sunset => [0x814458, 0x60344f, 0x432744, 0x2d1d37],
            Self::PineForest => [0x315e4b, 0x264b40, 0x1d3938, 0x14282e],
        }
    }

    pub(super) const fn gradient_rgb(self, progress: usize, glow: usize) -> (usize, usize, usize) {
        match self {
            Self::GraphiteBlue => (
                7 + progress / 24,
                13 + progress / 7 + glow / 3,
                25 + progress / 3 + glow * 2,
            ),
            Self::NorthernLights => (
                5 + progress / 18 + glow / 2,
                13 + progress / 5 + glow * 2,
                23 + progress / 4 + glow * 2,
            ),
            Self::Sunset => (
                17 + progress / 5 + glow,
                8 + progress / 12 + glow / 2,
                23 + progress / 7 + glow,
            ),
            Self::PineForest => (
                6 + progress / 18 + glow / 2,
                14 + progress / 5 + glow,
                16 + progress / 6 + glow / 2,
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SaveStatus {
    Ready,
    Saved,
    Failed,
}

pub(super) fn load() -> Result<Option<Wallpaper>, Status> {
    let mut bytes = [0u8; 1];
    match runtime::get_variable(VARIABLE_NAME, VARIABLE_VENDOR, &mut bytes) {
        Ok((value, _)) => {
            let [id] = value else {
                return Err(Status::COMPROMISED_DATA);
            };
            Wallpaper::from_id(*id)
                .map(Some)
                .ok_or(Status::COMPROMISED_DATA)
        }
        Err(error) if error.status() == Status::NOT_FOUND => Ok(None),
        Err(error) => Err(error.status()),
    }
}

pub(super) fn save(wallpaper: Wallpaper) -> Result<(), Status> {
    runtime::set_variable(
        VARIABLE_NAME,
        VARIABLE_VENDOR,
        VARIABLE_ATTRIBUTES,
        &[wallpaper.id()],
    )
    .map_err(|error| error.status())
}
