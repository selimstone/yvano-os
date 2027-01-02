#![no_std]

//! Hardware-independent core primitives shared by the kernel and host tests.
//! Device drivers provide physical I/O; this crate validates and interprets bytes.

pub mod manifest;
pub mod network;
pub mod storage;
pub mod update;

/// Version of the platform-core interfaces consumed by the kernel.
pub const CORE_ABI_VERSION: u32 = 1;

/// Run deterministic checks for algorithms also exercised by the host test suite.
pub fn self_check() -> bool {
    storage::crc32(b"123456789") == 0xcbf4_3926
        && update::Version::parse("0.3.2") == Some(update::Version::new(0, 3, 2))
        && update::Version::parse("0.3.2-rc1").is_none()
}
