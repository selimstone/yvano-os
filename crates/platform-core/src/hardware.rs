//! Driver-independent hardware identity, classification and PCI driver matching.
//!
//! Discovery preserves raw identities even when no class description or driver
//! is known. Matching uses a strict allowlist and never accesses device registers.

/// Maximum number of PCI functions retained by the hardware inventory.
pub const MAX_PCI_FUNCTIONS: usize = 128;

/// Raw identity and location of one enumerated PCI function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciFunction {
    /// PCI bus number.
    pub bus: u8,
    /// Device number on the bus.
    pub device: u8,
    /// Function number on the device.
    pub function: u8,
    /// PCI vendor identifier.
    pub vendor_id: u16,
    /// PCI device identifier.
    pub device_id: u16,
    /// PCI base class code.
    pub class_code: u8,
    /// PCI subclass code.
    pub subclass: u8,
    /// PCI programming interface.
    pub programming_interface: u8,
    /// Header type with the multifunction flag removed.
    pub header_type: u8,
}

impl PciFunction {
    /// Return the broad category represented by the raw PCI class code.
    pub const fn category(self) -> DeviceCategory {
        match self.class_code {
            0x01 => DeviceCategory::MassStorage,
            0x02 => DeviceCategory::Network,
            0x03 => DeviceCategory::Display,
            0x04 => DeviceCategory::Multimedia,
            0x05 => DeviceCategory::Memory,
            0x06 => DeviceCategory::Bridge,
            0x07 => DeviceCategory::Communication,
            0x08 => DeviceCategory::SystemPeripheral,
            0x09 => DeviceCategory::Input,
            0x0a => DeviceCategory::DockingStation,
            0x0b => DeviceCategory::Processor,
            0x0c => DeviceCategory::SerialBus,
            0x0d => DeviceCategory::Wireless,
            0x0e => DeviceCategory::IntelligentIo,
            0x0f => DeviceCategory::SatelliteCommunication,
            0x10 => DeviceCategory::Encryption,
            0x11 => DeviceCategory::SignalProcessing,
            0xff => DeviceCategory::VendorSpecific,
            value => DeviceCategory::Other(value),
        }
    }

    /// True for PCI network-class controllers.
    pub const fn is_network_controller(self) -> bool {
        self.class_code == 0x02
    }

    /// True for PCI mass-storage controllers.
    pub const fn is_mass_storage_controller(self) -> bool {
        self.class_code == 0x01
    }

    /// True for PCI USB host controllers.
    pub const fn is_usb_host_controller(self) -> bool {
        self.class_code == 0x0c && self.subclass == 0x03
    }

    /// Return an approved driver candidate without touching the device.
    pub const fn driver_candidate(self) -> Option<DriverId> {
        match (
            self.vendor_id,
            self.device_id,
            self.class_code,
            self.subclass,
        ) {
            (0x8086, 0x100e, 0x02, 0x00) => Some(DriverId::Intel82540Em),
            _ => None,
        }
    }
}

/// Broad PCI device category. Unrecognized base-class values are preserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceCategory {
    /// Mass storage controller.
    MassStorage,
    /// Network controller.
    Network,
    /// Display controller.
    Display,
    /// Multimedia controller.
    Multimedia,
    /// Memory controller.
    Memory,
    /// Bridge device.
    Bridge,
    /// Communications controller.
    Communication,
    /// System peripheral.
    SystemPeripheral,
    /// Input controller.
    Input,
    /// Docking station.
    DockingStation,
    /// Processor-related device.
    Processor,
    /// Serial bus controller, including USB.
    SerialBus,
    /// Wireless controller class.
    Wireless,
    /// Intelligent I/O controller.
    IntelligentIo,
    /// Satellite communications controller.
    SatelliteCommunication,
    /// Encryption controller.
    Encryption,
    /// Signal processing controller.
    SignalProcessing,
    /// Vendor-specific class.
    VendorSpecific,
    /// Unknown PCI base-class code, preserved verbatim.
    Other(u8),
}

impl DeviceCategory {
    /// Human-readable class label for diagnostics.
    pub const fn name(self) -> &'static str {
        match self {
            Self::MassStorage => "mass-storage",
            Self::Network => "network",
            Self::Display => "display",
            Self::Multimedia => "multimedia",
            Self::Memory => "memory",
            Self::Bridge => "bridge",
            Self::Communication => "communication",
            Self::SystemPeripheral => "system-peripheral",
            Self::Input => "input",
            Self::DockingStation => "docking-station",
            Self::Processor => "processor",
            Self::SerialBus => "serial-bus",
            Self::Wireless => "wireless",
            Self::IntelligentIo => "intelligent-io",
            Self::SatelliteCommunication => "satellite-communication",
            Self::Encryption => "encryption",
            Self::SignalProcessing => "signal-processing",
            Self::VendorSpecific => "vendor-specific",
            Self::Other(_) => "other-unknown",
        }
    }
}

/// Driver identifiers permitted by the initial PCI allowlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverId {
    /// Intel 82540EM-compatible e1000 Ethernet driver.
    Intel82540Em,
}

impl DriverId {
    /// Stable diagnostic name for a matched driver candidate.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Intel82540Em => "Intel 82540EM / e1000",
        }
    }
}

/// Bus that exposed the hardware device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareBus {
    /// PCI configuration-space function.
    Pci,
    /// ACPI-described device, reserved for the ACPI discovery layer.
    Acpi,
    /// USB device, reserved for USB enumeration.
    Usb,
    /// Firmware-provided platform device.
    Platform,
    /// Device known only through firmware metadata.
    Firmware,
    /// Bus not yet identified.
    Unknown,
}

/// Discovered device with its driver-independent PCI identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareDevice {
    /// Bus that exposed the device.
    pub bus: HardwareBus,
    /// Original PCI function record.
    pub pci: PciFunction,
    /// Broad category derived from the PCI class code.
    pub category: DeviceCategory,
    /// Exact-match driver candidate; this does not mean the driver is loaded.
    pub driver_candidate: Option<DriverId>,
}

impl HardwareDevice {
    /// Build an inventory record without probing or modifying the device.
    pub const fn from_pci(pci: PciFunction) -> Self {
        Self {
            bus: HardwareBus::Pci,
            pci,
            category: pci.category(),
            driver_candidate: pci.driver_candidate(),
        }
    }
}

/// Bounded inventory built from raw bus-discovery results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareInventory {
    devices: [Option<HardwareDevice>; MAX_PCI_FUNCTIONS],
    len: usize,
    truncated: bool,
}

impl HardwareInventory {
    /// Build an inventory from PCI discovery slots without accessing hardware.
    ///
    /// The result remains bounded if the discovery layer reports more entries
    /// than the supplied slice or the supported inventory capacity.
    pub fn from_pci_slots(
        slots: &[Option<PciFunction>],
        reported_len: usize,
        discovery_truncated: bool,
    ) -> Self {
        let mut inventory = Self {
            devices: [None; MAX_PCI_FUNCTIONS],
            len: 0,
            truncated: discovery_truncated || reported_len > slots.len(),
        };
        for function in slots
            .iter()
            .take(reported_len.min(slots.len()))
            .flatten()
            .copied()
        {
            if inventory.len == MAX_PCI_FUNCTIONS {
                inventory.truncated = true;
                break;
            }
            inventory.devices[inventory.len] = Some(HardwareDevice::from_pci(function));
            inventory.len += 1;
        }
        inventory
    }

    /// Number of retained devices.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True when no devices were retained.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True when discovery or the inventory reached its fixed capacity.
    pub const fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Return a copied inventory record by retained index.
    pub fn device(&self, index: usize) -> Option<HardwareDevice> {
        self.devices.get(index).copied().flatten()
    }

    /// Count devices in a broad hardware category.
    pub fn count_category(&self, category: DeviceCategory) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| device.category == category)
            .count()
    }

    /// Number of network-class PCI controllers.
    pub fn network_controller_count(&self) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| device.pci.is_network_controller())
            .count()
    }

    /// Number of mass-storage PCI controllers.
    pub fn mass_storage_controller_count(&self) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| device.pci.is_mass_storage_controller())
            .count()
    }

    /// Number of USB host controllers.
    pub fn usb_host_controller_count(&self) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| device.pci.is_usb_host_controller())
            .count()
    }

    /// Number of devices with an approved driver candidate.
    pub fn driver_candidate_count(&self) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| device.driver_candidate.is_some())
            .count()
    }

    /// Number of devices whose PCI base class is not recognized.
    pub fn unknown_class_count(&self) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| matches!(device.category, DeviceCategory::Other(_)))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pci(vendor_id: u16, device_id: u16, class_code: u8, subclass: u8) -> PciFunction {
        PciFunction {
            bus: 0,
            device: 3,
            function: 0,
            vendor_id,
            device_id,
            class_code,
            subclass,
            programming_interface: 0,
            header_type: 0,
        }
    }

    #[test]
    fn exact_allowlist_matches_only_the_supported_e1000_function() {
        assert_eq!(
            pci(0x8086, 0x100e, 0x02, 0x00).driver_candidate(),
            Some(DriverId::Intel82540Em)
        );
        assert_eq!(pci(0x8086, 0x100f, 0x02, 0x00).driver_candidate(), None);
        assert_eq!(pci(0x8086, 0x100e, 0x01, 0x00).driver_candidate(), None);
        assert_eq!(pci(0x8086, 0x100e, 0x02, 0x80).driver_candidate(), None);
    }

    #[test]
    fn unknown_devices_keep_their_raw_identity_and_class_code() {
        let slots = [Some(pci(0x1234, 0xabcd, 0x42, 0x17))];
        let inventory = HardwareInventory::from_pci_slots(&slots, 1, false);
        let found = inventory.device(0).expect("device must be retained");

        assert_eq!(found.bus, HardwareBus::Pci);
        assert_eq!(found.pci.vendor_id, 0x1234);
        assert_eq!(found.pci.device_id, 0xabcd);
        assert_eq!(found.pci.class_code, 0x42);
        assert_eq!(found.pci.subclass, 0x17);
        assert_eq!(found.category, DeviceCategory::Other(0x42));
        assert_eq!(found.driver_candidate, None);
        assert_eq!(inventory.unknown_class_count(), 1);
    }

    #[test]
    fn controller_classes_are_found_without_starting_drivers() {
        let slots = [
            Some(pci(0x8086, 0x100e, 0x02, 0x00)),
            Some(pci(0x1af4, 0x1001, 0x01, 0x00)),
            Some(pci(0x1b36, 0x000d, 0x0c, 0x03)),
        ];
        let inventory = HardwareInventory::from_pci_slots(&slots, slots.len(), false);

        assert_eq!(inventory.len(), 3);
        assert_eq!(inventory.network_controller_count(), 1);
        assert_eq!(inventory.mass_storage_controller_count(), 1);
        assert_eq!(inventory.usb_host_controller_count(), 1);
        assert_eq!(inventory.driver_candidate_count(), 1);
    }

    #[test]
    fn inventory_is_bounded_and_reports_truncation() {
        let function = pci(0x1234, 0x5678, 0x02, 0x00);
        let slots = [Some(function); MAX_PCI_FUNCTIONS + 1];
        let inventory = HardwareInventory::from_pci_slots(&slots, slots.len(), false);

        assert_eq!(inventory.len(), MAX_PCI_FUNCTIONS);
        assert!(inventory.is_truncated());
        assert!(inventory.device(MAX_PCI_FUNCTIONS).is_none());
    }

    #[test]
    fn malformed_reported_count_never_reads_outside_the_slots() {
        let slots = [Some(pci(0x1234, 0x5678, 0x01, 0x00))];
        let inventory = HardwareInventory::from_pci_slots(&slots, usize::MAX, false);

        assert_eq!(inventory.len(), 1);
        assert!(inventory.is_truncated());
        assert_eq!(inventory.device(0).unwrap().pci.vendor_id, 0x1234);
    }
}
