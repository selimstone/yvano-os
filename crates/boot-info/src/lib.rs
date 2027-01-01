#![no_std]

//! Shared, C-layout data structures passed from the UEFI boot application
//! to the YVANO kernel. Keep this crate free of platform-specific dependencies.

/// Magic value identifying a YVANO boot-information structure (`YVNO`).
pub const BOOT_INFO_MAGIC: u64 = 0x594_VA_4E4F;

/// Current boot-information structure version.
pub const BOOT_INFO_VERSION: u32 = 1;

/// Information required by the kernel immediately after handoff.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct BootInfo {
    /// Structure identification value.
    pub magic: u64,
    /// Structure version for compatibility checks.
    pub version: u32,
    /// Reserved for future flags; must be zero in version 1.
    pub flags: u32,
    /// Description of the firmware-provided framebuffer.
    pub framebuffer: FramebufferInfo,
    /// Location and layout of the final UEFI memory map.
    pub memory_map: MemoryMapInfo,
}

/// Framebuffer information obtained from UEFI Graphics Output Protocol.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FramebufferInfo {
    /// Physical base address of the framebuffer.
    pub base: u64,
    /// Framebuffer size in bytes.
    pub size: u64,
    /// Horizontal resolution in pixels.
    pub width: u32,
    /// Vertical resolution in pixels.
    pub height: u32,
    /// Number of pixels per scan line.
    pub pixels_per_scan_line: u32,
    /// Pixel format identifier defined by the boot protocol.
    pub pixel_format: u32,
}

/// UEFI memory-map buffer metadata.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MemoryMapInfo {
    /// Physical address of the memory-map buffer.
    pub buffer: u64,
    /// Number of descriptors in the buffer.
    pub descriptor_count: u64,
    /// Size in bytes of each descriptor (including any firmware extension).
    pub descriptor_size: u64,
    /// UEFI memory descriptor version.
    pub descriptor_version: u32,
    /// Reserved for future use; must be zero in version 1.
    pub reserved: u32,
}
