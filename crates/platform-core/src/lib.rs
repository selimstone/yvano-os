#![no_std]

//! Hardware-independent core primitives shared by the kernel and host tests.
//! Device drivers provide physical I/O; this crate validates and interprets bytes.

#[cfg(test)]
extern crate std;

pub mod account;
pub mod acpi;
pub mod arp;
pub mod dhcp;
pub mod dns;
pub mod fat32;
pub mod hardware;
pub mod manifest;
pub mod network;
pub mod persistence;
pub mod power;
pub mod sha256;
pub mod storage;
pub mod tcp;
pub mod update;

/// Version of the platform-core interfaces consumed by the kernel.
pub const CORE_ABI_VERSION: u32 = 1;

/// Run deterministic checks for algorithms also exercised by the host test suite.
pub fn self_check() -> bool {
    storage::crc32(b"123456789") == 0xcbf4_3926
        && sha256::hex_lower(&sha256::digest(b"abc"))
            == *b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        && update::Version::parse("0.3.2") == Some(update::Version::new(0, 3, 2))
        && update::Version::parse("0.3.2-rc1").is_none()
}
