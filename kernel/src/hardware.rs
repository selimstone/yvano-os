//! Firmware ACPI discovery and the driver-independent Hardware Core entry point.
//!
//! ACPI structures are read before ExitBootServices while the firmware config
//! table is available. Only validated MCFG and MADT metadata is retained.

use crate::pci;
use core::ptr;
use uefi::table::cfg::ConfigTableEntry;
use yvano_platform_core::{
    acpi::{self, AcpiError, McfgInfo, MadtInfo, RsdpInfo, RootTable, SdtHeader, MAX_ACPI_TABLE_SIZE, SDT_HEADER_SIZE},
    hardware::{HardwareInventory, PciDiscoveryTransportPlaceholder},
};

/// Firmware tables retained for early PCI and platform discovery.
#[derive(Debug, Clone, Copy)]
pub struct FirmwareInventory {
    /// Validated RSDP revision, when firmware exposes an ACPI config table.
    pub rsdp_revision: Option<u8>,
    /// Signature of the validated RSDT or XSDT.
    pub root_signature: Option<[u8; 4]>,
    /// Number of entries in the root table.
    pub root_table_entries: usize,
    /// Validated PCIe ECAM regions from MCFG.
    pub mcfg: McfgInfo,
    /// Parsed APIC topology metadata, if MADT exists.
    pub madt: Option<MadtInfo>,
    /// Count of malformed or unreadable ACPI child tables skipped safely.
    pub table_errors: u8,
}

impl FirmwareInventory {
    /// Create an empty result for systems without ACPI or malformed firmware data.
    pub const fn empty() -> Self {
        Self {
            rsdp_revision: None,
            root_signature: None,
            root_table_entries: 0,
            mcfg: McfgInfo::empty(),
            madt: None,
            table_errors: 0,
        }
    }
}

/// Discover ACPI through the UEFI system configuration table.
///
/// The ACPI 2.0 GUID is preferred, then the ACPI 1.0 GUID. Firmware-owned
/// pointers are range/length/checksum validated before being retained.
pub fn discover_firmware() -> FirmwareInventory {
    let mut rsdp_address = 0usize;
    let mut rsdp_is_v2 = false;

    uefi::system::with_config_table(|entries| {
        if let Some(entry) = entries
            .iter()
            .find(|entry| entry.guid == ConfigTableEntry::ACPI2_GUID)
        {
            rsdp_address = entry.address as usize;
            rsdp_is_v2 = true;
            return;
        }
        if let Some(entry) = entries
            .iter()
            .find(|entry| entry.guid == ConfigTableEntry::ACPI_GUID)
        {
            rsdp_address = entry.address as usize;
        }
    });

    if rsdp_address == 0 {
        return FirmwareInventory::empty();
    }

    // SAFETY: UEFI owns the configuration-table pointer and guarantees that
    // the RSDP structure is available while boot services are active.
    let prefix_length = if rsdp_is_v2 {
        acpi::RSDP_V2_SIZE
    } else {
        acpi::RSDP_V1_SIZE
    };
    let rsdp_prefix =
        unsafe { core::slice::from_raw_parts(rsdp_address as *const u8, prefix_length) };
    let rsdp = match acpi::parse_rsdp(rsdp_prefix) {
        Ok(value) => value,
        Err(_) => return FirmwareInventory::empty(),
    };

    let root_address = match rsdp.root_table_address() {
        Some(value) => value,
        None => return FirmwareInventory::empty(),
    };
    let root_bytes = match unsafe { acpi_table_from_physical(root_address) } {
        Ok(value) => value,
        Err(_) => return FirmwareInventory::empty(),
    };
    let root = match acpi::parse_root_table(root_bytes) {
        Ok(value) if value.signature == *rsdp.root_signature() => value,
        _ => return FirmwareInventory::empty(),
    };

    let mut inventory = FirmwareInventory {
        rsdp_revision: Some(rsdp.revision),
        root_signature: Some(root.signature),
        root_table_entries: root.len(),
        mcfg: McfgInfo::empty(),
        madt: None,
        table_errors: 0,
    };

    for index in 0..root.len() {
        let Some(address) = root.address(index) else {
            continue;
        };
        let table = match unsafe { acpi_table_from_physical(address) } {
            Ok(value) => value,
            Err(_) => {
                inventory.table_errors = inventory.table_errors.saturating_add(1);
                continue;
            }
        };
        let header = match acpi::parse_sdt(table) {
            Ok(value) => value,
            Err(_) => {
                inventory.table_errors = inventory.table_errors.saturating_add(1);
                continue;
            }
        };

        match &header.signature {
            b"MCFG" => match acpi::parse_mcfg(table) {
                Ok(regions) => {
                    for region_index in 0..regions.len() {
                        if let Some(region) = regions.region(region_index) {
                            if inventory.mcfg.push(region).is_err() {
                                inventory.table_errors = inventory.table_errors.saturating_add(1);
                                break;
                            }
                        }
                    }
                }
                Err(_) => inventory.table_errors = inventory.table_errors.saturating_add(1),
            },
            b"APIC" => match acpi::parse_madt(table) {
                Ok(madt) => inventory.madt = Some(madt),
                Err(_) => inventory.table_errors = inventory.table_errors.saturating_add(1),
            },
            _ => {}
        }
    }

    inventory
}

/// Read one firmware ACPI SDT from its physical address.
///
/// # Safety
/// The caller must ensure the platform's early identity/direct mapping covers
/// firmware ACPI table memory. The current kernel has no general virtual-memory
/// mapper; an invalid physical mapping can still raise a CPU page fault.
unsafe fn acpi_table_from_physical(address: u64) -> Result<&'static [u8], AcpiError> {
    let address = usize::try_from(address).map_err(|_| AcpiError::AddressOverflow)?;
    if address < 0x1000 || address & 0x03 != 0 {
        return Err(AcpiError::InvalidTableLength);
    }

    // SAFETY: The firmware root table supplies this physical address. The
    // length is read only after checking the fixed-size header pointer.
    let header_bytes =
        unsafe { core::slice::from_raw_parts(address as *const u8, SDT_HEADER_SIZE) };
    let length = u32::from_le_bytes([
        header_bytes[4],
        header_bytes[5],
        header_bytes[6],
        header_bytes[7],
    ]) as usize;
    if !(SDT_HEADER_SIZE..=MAX_ACPI_TABLE_SIZE).contains(&length) {
        return Err(AcpiError::InvalidTableLength);
    }

    // SAFETY: ACPI header length is bounded to at most one MiB and the
    // firmware table pointer is retained only for this pre-EBS discovery pass.
    let table = unsafe { core::slice::from_raw_parts(address as *const u8, length) };
    acpi::parse_sdt(table)?;
    Ok(table)
}

/// PCI discovery result plus the selected read-only configuration transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciDiscoveryReport {
    /// Transport selected for the discovered bus topology.
    pub transport: pci::PciDiscoveryTransport,
    /// Number of MCFG ECAM regions scanned.
    pub ecam_regions: usize,
    /// Number of PCI buses scanned.
    pub buses_scanned: u32,
    /// Number of config-space reads rejected by a provider.
    pub access_errors: u32,
}

/// Enumerate PCI functions and build the driver-independent Hardware Core inventory.
pub fn discover(firmware: &FirmwareInventory) -> (HardwareInventory, PciDiscoveryReport) {
    let (pci_inventory, report) = pci::scan(&firmware.mcfg);
    (
        HardwareInventory::from_pci_inventory(&pci_inventory),
        PciDiscoveryReport {
            transport: report.transport,
            ecam_regions: report.ecam_regions,
            buses_scanned: report.buses_scanned,
            access_errors: report.access_errors,
        },
    )
}
