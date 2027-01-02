//! Hardware Core entry point joining bus discovery to the generic inventory.
//!
//! PCI enumeration is completed before device-specific initialization. The
//! resulting records do not depend on whether a driver is available.

use crate::pci;
use yvano_platform_core::hardware::HardwareInventory;

/// Enumerate PCI functions and build the driver-independent hardware inventory.
pub fn discover() -> HardwareInventory {
    let pci_inventory = pci::PciInventory::scan();
    HardwareInventory::from_pci_slots(
        &pci_inventory.devices,
        pci_inventory.len,
        pci_inventory.truncated,
    )
}
