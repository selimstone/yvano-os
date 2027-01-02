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
    /// PCI segment group number.
    pub segment_group: u16,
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
        if self.segment_group != 0 {
            return None;
        }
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

/// PCI bus range selected by firmware discovery or legacy configuration access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciBusRange {
    /// PCI segment group.
    pub segment_group: u16,
    /// First bus included in this scan.
    pub start_bus: u8,
    /// Last bus included in this scan.
    pub end_bus: u8,
}

/// A fixed-capacity list of raw PCI functions, before driver classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciFunctionInventory {
    /// Discovered functions, in enumeration order.
    pub devices: [Option<PciFunction>; MAX_PCI_FUNCTIONS],
    /// Number of valid records.
    pub len: usize,
    /// True when the fixed capacity was exceeded.
    pub truncated: bool,
}

impl PciFunctionInventory {
    /// Create an empty PCI function inventory.
    pub const fn empty() -> Self {
        Self {
            devices: [None; MAX_PCI_FUNCTIONS],
            len: 0,
            truncated: false,
        }
    }

    /// Append a raw PCI function, retaining a truncation flag on overflow.
    pub fn push(&mut self, function: PciFunction) {
        if self.len == MAX_PCI_FUNCTIONS {
            self.truncated = true;
            return;
        }
        self.devices[self.len] = Some(function);
        self.len += 1;
    }
}

/// Read-only PCI configuration-space access used by the shared enumerator.
///
/// Implementations must return None when a configuration access cannot safely
/// be performed. A missing function should return Some(0xffff_ffff), matching
/// the PCI configuration-space convention.
pub trait PciConfigAccess {
    /// Read an aligned 32-bit configuration register.
    fn read_config_dword(
        &mut self,
        segment_group: u16,
        bus: u8,
        device: u8,
        function: u8,
        register_offset: u16,
    ) -> Option<u32>;
}

/// Counters produced by the generic PCI enumerator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PciScanStats {
    /// Number of buses walked.
    pub buses_scanned: u16,
    /// Number of configuration reads rejected by the access provider.
    pub access_errors: u32,
    /// Number of PCI functions appended to the inventory.
    pub functions_found: u16,
}

/// Enumerate one PCI segment/bus range through a read-only config-space provider.
///
/// The scanner only reads the standard identity/class/header registers. It
/// never changes BARs, command bits, bus mastering, or interrupt routing.
pub fn scan_pci_region<A: PciConfigAccess>(
    access: &mut A,
    range: PciBusRange,
    inventory: &mut PciFunctionInventory,
) -> PciScanStats {
    let mut stats = PciScanStats::default();
    if range.start_bus > range.end_bus {
        stats.access_errors = 1;
        return stats;
    }

    'buses: for bus in range.start_bus..=range.end_bus {
        stats.buses_scanned = stats.buses_scanned.saturating_add(1);
        for device in 0..32u8 {
            let Some(function_zero_id) =
                access.read_config_dword(range.segment_group, bus, device, 0, 0x00)
            else {
                stats.access_errors = stats.access_errors.saturating_add(1);
                continue;
            };
            if function_zero_id as u16 == 0xffff {
                continue;
            }

            let Some(function_zero_header) =
                access.read_config_dword(range.segment_group, bus, device, 0, 0x0c)
            else {
                stats.access_errors = stats.access_errors.saturating_add(1);
                continue;
            };
            let functions = if (function_zero_header >> 16) as u8 & 0x80 != 0 {
                8
            } else {
                1
            };

            for function in 0..functions {
                let id = if function == 0 {
                    function_zero_id
                } else {
                    match access.read_config_dword(range.segment_group, bus, device, function, 0x00)
                    {
                        Some(value) => value,
                        None => {
                            stats.access_errors = stats.access_errors.saturating_add(1);
                            continue;
                        }
                    }
                };
                let vendor_id = id as u16;
                if vendor_id == 0xffff {
                    continue;
                }

                let Some(class) =
                    access.read_config_dword(range.segment_group, bus, device, function, 0x08)
                else {
                    stats.access_errors = stats.access_errors.saturating_add(1);
                    continue;
                };
                let Some(function_header) =
                    access.read_config_dword(range.segment_group, bus, device, function, 0x0c)
                else {
                    stats.access_errors = stats.access_errors.saturating_add(1);
                    continue;
                };

                inventory.push(PciFunction {
                    bus,
                    device,
                    function,
                    segment_group: range.segment_group,
                    vendor_id,
                    device_id: (id >> 16) as u16,
                    class_code: (class >> 24) as u8,
                    subclass: (class >> 16) as u8,
                    programming_interface: (class >> 8) as u8,
                    header_type: ((function_header >> 16) & 0x7f) as u8,
                });
                stats.functions_found = stats.functions_found.saturating_add(1);
                if inventory.truncated {
                    break 'buses;
                }
            }
        }
    }
    stats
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

    /// Build an inventory from a raw PCI discovery result.
    pub fn from_pci_inventory(inventory: &PciFunctionInventory) -> Self {
        Self::from_pci_slots(&inventory.devices, inventory.len, inventory.truncated)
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
            segment_group: 0,
            vendor_id,
            device_id,
            class_code,
            subclass,
            programming_interface: 0,
            header_type: 0,
        }
    }

    struct FakePciAccess {
        functions: [Option<PciFunction>; 4],
        len: usize,
        fail_device: Option<u8>,
    }

    impl PciConfigAccess for FakePciAccess {
        fn read_config_dword(
            &mut self,
            segment_group: u16,
            bus: u8,
            device: u8,
            function: u8,
            register_offset: u16,
        ) -> Option<u32> {
            if segment_group != 0 || bus != 0 {
                return Some(u32::MAX);
            }
            if self.fail_device == Some(device) {
                return None;
            }

            let matched = self.functions[..self.len].iter().flatten().find(|entry| {
                entry.device == device && entry.function == function && entry.bus == bus
            });
            match register_offset {
                0x00 => Some(matched.map_or(u32::MAX, |entry| {
                    ((entry.device_id as u32) << 16) | entry.vendor_id as u32
                })),
                0x08 => Some(matched.map_or(u32::MAX, |entry| {
                    ((entry.class_code as u32) << 24)
                        | ((entry.subclass as u32) << 16)
                        | ((entry.programming_interface as u32) << 8)
                })),
                0x0c => {
                    let has_multiple = self.functions[..self.len].iter().flatten().any(|entry| {
                        entry.bus == bus && entry.device == device && entry.function > 0
                    });
                    Some(
                        ((matched.map_or(0, |entry| entry.header_type) as u32)
                            | if function == 0 && has_multiple {
                                0x80
                            } else {
                                0
                            })
                            << 16,
                    )
                }
                _ => Some(0),
            }
        }
    }

    #[test]
    fn shared_pci_scanner_enumerates_multifunction_and_unknown_devices() {
        let functions = [
            Some(pci(0x8086, 0x100e, 0x02, 0x00)),
            Some(PciFunction {
                bus: 0,
                device: 3,
                function: 1,
                segment_group: 0,
                vendor_id: 0x1234,
                device_id: 0xabcd,
                class_code: 0x42,
                subclass: 0x17,
                programming_interface: 0x09,
                header_type: 0,
            }),
            Some(PciFunction {
                bus: 0,
                device: 7,
                function: 0,
                segment_group: 0,
                vendor_id: 0x1af4,
                device_id: 0x1001,
                class_code: 0x01,
                subclass: 0x00,
                programming_interface: 0x00,
                header_type: 0,
            }),
            None,
        ];
        let mut access = FakePciAccess {
            functions,
            len: 3,
            fail_device: None,
        };
        let mut inventory = PciFunctionInventory::empty();
        let stats = scan_pci_region(
            &mut access,
            PciBusRange {
                segment_group: 0,
                start_bus: 0,
                end_bus: 0,
            },
            &mut inventory,
        );

        assert_eq!(inventory.len, 3);
        assert_eq!(stats.functions_found, 3);
        assert_eq!(inventory.devices[1].unwrap().function, 1);
        assert_eq!(inventory.devices[1].unwrap().vendor_id, 0x1234);
        assert_eq!(inventory.devices[1].unwrap().programming_interface, 0x09);
        assert_eq!(inventory.devices[2].unwrap().class_code, 0x01);
    }

    #[test]
    fn shared_pci_scanner_records_provider_errors_without_panicking() {
        let functions = [Some(pci(0x8086, 0x100e, 0x02, 0x00)), None, None, None];
        let mut access = FakePciAccess {
            functions,
            len: 1,
            fail_device: Some(5),
        };
        let mut inventory = PciFunctionInventory::empty();
        let stats = scan_pci_region(
            &mut access,
            PciBusRange {
                segment_group: 0,
                start_bus: 0,
                end_bus: 0,
            },
            &mut inventory,
        );

        assert_eq!(inventory.len, 1);
        assert!(stats.access_errors > 0);
        assert_eq!(inventory.devices[0].unwrap().vendor_id, 0x8086);
    }

    #[test]
    fn function_inventory_overflow_is_explicit() {
        let function = pci(0x1234, 0x5678, 0xff, 0xff);
        let mut inventory = PciFunctionInventory::empty();
        for _ in 0..=MAX_PCI_FUNCTIONS {
            inventory.push(function);
        }
        assert_eq!(inventory.len, MAX_PCI_FUNCTIONS);
        assert!(inventory.truncated);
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
