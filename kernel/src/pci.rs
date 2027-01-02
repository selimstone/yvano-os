//! PCI configuration-space discovery using x86 Configuration Mechanism #1.
//!
//! This module only enumerates and classifies devices. It never enables bus
//! mastering or changes BARs, command registers, or interrupt routing.

use core::arch::asm;

const CONFIG_ADDRESS: u16 = 0x0cf8;
const CONFIG_DATA: u16 = 0x0cfc;
const MAX_DEVICES: usize = yvano_platform_core::hardware::MAX_PCI_FUNCTIONS;

/// Shared PCI function identity used by discovery, inventory and drivers.
pub use yvano_platform_core::hardware::PciFunction as PciDevice;

/// Bounded PCI inventory collected during kernel startup.
#[derive(Debug, Clone, Copy)]
pub struct PciInventory {
    /// Discovered functions, in enumeration order.
    pub devices: [Option<PciDevice>; MAX_DEVICES],
    /// Number of stored functions.
    pub len: usize,
    /// True if additional devices existed beyond the fixed inventory.
    pub truncated: bool,
}

impl PciInventory {
    /// Scan all 256 buses and retain up to 128 PCI functions.
    ///
    /// Configuration mechanism #1 is supported by x86 PC-compatible systems.
    pub fn scan() -> Self {
        let mut inventory = Self {
            devices: [None; MAX_DEVICES],
            len: 0,
            truncated: false,
        };

        for bus in 0..=u8::MAX {
            for device in 0..32u8 {
                let id = unsafe { read_config_dword(bus, device, 0, 0x00) };
                if id as u16 == 0xffff {
                    continue;
                }

                let header = unsafe { read_config_dword(bus, device, 0, 0x0c) };
                let header_type = ((header >> 16) & 0xff) as u8;
                let functions = if header_type & 0x80 != 0 { 8 } else { 1 };

                for function in 0..functions {
                    let id = if function == 0 {
                        id
                    } else {
                        unsafe { read_config_dword(bus, device, function, 0x00) }
                    };
                    let vendor_id = id as u16;
                    if vendor_id == 0xffff {
                        continue;
                    }

                    let class = unsafe { read_config_dword(bus, device, function, 0x08) };
                    let function_header = unsafe { read_config_dword(bus, device, function, 0x0c) };
                    let entry = PciDevice {
                        bus,
                        device,
                        function,
                        vendor_id,
                        device_id: (id >> 16) as u16,
                        class_code: (class >> 24) as u8,
                        subclass: (class >> 16) as u8,
                        programming_interface: (class >> 8) as u8,
                        header_type: ((function_header >> 16) & 0x7f) as u8,
                    };

                    if inventory.len < MAX_DEVICES {
                        inventory.devices[inventory.len] = Some(entry);
                        inventory.len += 1;
                    } else {
                        inventory.truncated = true;
                    }
                }
            }
        }

        inventory
    }

    /// Count devices matching a predicate.
    pub fn count_matching(&self, predicate: fn(PciDevice) -> bool) -> usize {
        self.devices[..self.len]
            .iter()
            .flatten()
            .filter(|device| predicate(**device))
            .count()
    }

    /// Number of network-class controllers.
    pub fn network_controller_count(&self) -> usize {
        self.count_matching(PciDevice::is_network_controller)
    }

    /// Number of mass-storage controllers.
    pub fn mass_storage_controller_count(&self) -> usize {
        self.count_matching(PciDevice::is_mass_storage_controller)
    }

    /// Number of USB host controllers.
    pub fn usb_host_controller_count(&self) -> usize {
        self.count_matching(PciDevice::is_usb_host_controller)
    }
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
