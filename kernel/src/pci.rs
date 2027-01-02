//! PCI configuration-space access and driver-independent function enumeration.
//!
//! Read-only enumeration prefers validated ACPI MCFG ECAM regions and falls
//! back to x86 Configuration Mechanism #1 when ECAM is not described.

use core::arch::asm;
use yvano_platform_core::{
    acpi::{EcamRegion, McfgInfo},
    hardware::{
        PciBusRange, PciConfigAccess, PciFunctionInventory, PciScanStats, scan_pci_region,
    },
};

const CONFIG_ADDRESS: u16 = 0x0cf8;
const CONFIG_DATA: u16 = 0x0cfc;

/// Shared PCI function identity used by discovery, inventory and drivers.
pub use yvano_platform_core::hardware::PciFunction as PciDevice;

/// Shared fixed-capacity result of PCI function enumeration.
pub type PciInventory = PciFunctionInventory;

/// Configuration transport used by the current PCI scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PciDiscoveryTransport {
    /// PCIe Enhanced Configuration Access Mechanism based on ACPI MCFG.
    PcieEcam,
    /// Legacy x86 PCI Configuration Mechanism #1 via ports 0xcf8/0xcfc.
    LegacyMechanismOne,
    /// ECAM regions plus legacy segment-zero scanning.
    Mixed,
}

impl PciDiscoveryTransport {
    /// Stable serial-log label.
    pub const fn name(self) -> &'static str {
        match self {
            Self::PcieEcam => "pcie-ecam",
            Self::LegacyMechanismOne => "legacy-mechanism-1",
            Self::Mixed => "mixed-ecam-and-legacy",
        }
    }
}

/// Aggregate statistics from all bus ranges visited by the scanner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciScanReport {
    /// Selected configuration transport.
    pub transport: PciDiscoveryTransport,
    /// Number of MCFG regions visited.
    pub ecam_regions: usize,
    /// Number of PCI buses walked.
    pub buses_scanned: u32,
    /// Number of config-space reads rejected by a provider.
    pub access_errors: u32,
}

struct EcamAccess {
    region: EcamRegion,
}

impl PciConfigAccess for EcamAccess {
    fn read_config_dword(
        &mut self,
        segment_group: u16,
        bus: u8,
        device: u8,
        function: u8,
        register_offset: u16,
    ) -> Option<u32> {
        if segment_group != self.region.segment_group {
            return None;
        }
        let physical = self
            .region
            .config_address(bus, device, function, register_offset)?;
        let address = usize::try_from(physical).ok()?;
        if address & 3 != 0 {
            return None;
        }

        // SAFETY: MCFG was checksum-validated and bounds-checked. This early
        // driver path relies on the same direct/identity MMIO mapping used by
        // the existing framebuffer and e1000 driver. A full virtual-memory
        // mapper is still required for firmware with non-identity MMIO maps.
        Some(unsafe { core::ptr::read_volatile(address as *const u32) })
    }
}

struct LegacyMechanismOne;

impl PciConfigAccess for LegacyMechanismOne {
    fn read_config_dword(
        &mut self,
        segment_group: u16,
        bus: u8,
        device: u8,
        function: u8,
        register_offset: u16,
    ) -> Option<u32> {
        if segment_group != 0 || register_offset > 0x00fc || !register_offset.is_multiple_of(4) {
            return None;
        }
        // SAFETY: The kernel runs at ring 0 on x86-64 PC-compatible hardware.
        Some(unsafe {
            read_config_dword(
                bus,
                device,
                function,
                register_offset as u8,
            )
        })
    }
}

/// Scan all validated ACPI MCFG regions, or use legacy mechanism #1 as fallback.
///
/// If MCFG does not describe segment zero, legacy configuration access is also
/// used for segment zero. No BAR, command register or interrupt state is changed.
pub fn scan(mcfg: &McfgInfo) -> (PciInventory, PciScanReport) {
    let mut inventory = PciInventory::empty();
    let mut buses_scanned = 0u32;
    let mut access_errors = 0u32;
    let mut has_segment_zero = false;

    for index in 0..mcfg.len() {
        let Some(region) = mcfg.region(index) else {
            continue;
        };
        has_segment_zero |= region.segment_group == 0;
        let mut access = EcamAccess { region };
        let stats = scan_pci_region(
            &mut access,
            PciBusRange {
                segment_group: region.segment_group,
                start_bus: region.start_bus,
                end_bus: region.end_bus,
            },
            &mut inventory,
        );
        accumulate_stats(&mut buses_scanned, &mut access_errors, stats);
        if inventory.truncated {
            break;
        }
    }

    let mut used_legacy = false;
    if mcfg.is_empty() || !has_segment_zero {
        used_legacy = true;
        let mut access = LegacyMechanismOne;
        let stats = scan_pci_region(
            &mut access,
            PciBusRange {
                segment_group: 0,
                start_bus: 0,
                end_bus: u8::MAX,
            },
            &mut inventory,
        );
        accumulate_stats(&mut buses_scanned, &mut access_errors, stats);
    }

    let transport = match (mcfg.is_empty(), used_legacy) {
        (true, _) => PciDiscoveryTransport::LegacyMechanismOne,
        (false, false) => PciDiscoveryTransport::PcieEcam,
        (false, true) => PciDiscoveryTransport::Mixed,
    };

    (
        inventory,
        PciScanReport {
            transport,
            ecam_regions: mcfg.len(),
            buses_scanned,
            access_errors,
        },
    )
}

fn accumulate_stats(buses: &mut u32, errors: &mut u32, stats: PciScanStats) {
    *buses = buses.saturating_add(stats.buses_scanned as u32);
    *errors = errors.saturating_add(stats.access_errors);
}

/// Read one 32-bit PCI configuration register through mechanism #1.
///
/// # Safety
/// Must execute at ring 0 on an x86/x86-64 platform where ports 0xcf8/0xcfc
/// implement PCI Configuration Mechanism #1. The caller must serialize access
/// with any other PCI configuration-space reader.
pub(crate) unsafe fn read_config_dword(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    let address = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xfc);
    let value: u32;

    // SAFETY: The kernel executes at ring 0 and the ports are the standard
    // PCI Configuration Mechanism #1 address/data registers.
    unsafe {
        asm!(
            "out dx, eax",
            in("dx") CONFIG_ADDRESS,
            in("eax") address,
            options(nostack, preserves_flags)
        );
        asm!(
            "in eax, dx",
            in("dx") CONFIG_DATA,
            out("eax") value,
            options(nostack, preserves_flags)
        );
    }

    value
}

/// Write one 32-bit PCI configuration register through mechanism #1.
///
/// # Safety
/// Must execute at ring 0 on an x86/x86-64 platform where ports 0xcf8/0xcfc
/// implement PCI Configuration Mechanism #1. The caller must serialize access
/// with any other PCI configuration-space reader or writer.
pub(crate) unsafe fn write_config_dword(bus: u8, device: u8, function: u8, offset: u8, value: u32) {
    let address = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xfc);

    // SAFETY: The kernel executes at ring 0 and the ports are the standard
    // PCI Configuration Mechanism #1 address/data registers.
    unsafe {
        asm!(
            "out dx, eax",
            in("dx") CONFIG_ADDRESS,
            in("eax") address,
            options(nostack, preserves_flags)
        );
        asm!(
            "out dx, eax",
            in("dx") CONFIG_DATA,
            in("eax") value,
            options(nostack, preserves_flags)
        );
    }
}
