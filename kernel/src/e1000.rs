//! Polling driver for the QEMU/Intel 82540EM (e1000) Ethernet controller.
//!
//! The first implementation uses the legacy I/O BAR and fixed, statically
//! allocated DMA rings. It deliberately disables interrupts and limits frames
//! to 2048 bytes; it is intended for early bring-up, not high-throughput use.

use crate::pci::{self, PciDevice};
use core::{arch::asm, cell::UnsafeCell};

const RX_COUNT: usize = 64;
const TX_COUNT: usize = 16;
const BUFFER_SIZE: usize = 2048;

const REG_CTRL: u16 = 0x0000;
const REG_EERD: u16 = 0x0014;
const REG_IMC: u16 = 0x00d8;
const REG_RCTL: u16 = 0x0100;
const REG_TCTL: u16 = 0x0400;
const REG_TIPG: u16 = 0x0410;
const REG_RDBAL: u16 = 0x2800;
const REG_RDBAH: u16 = 0x2804;
const REG_RDLEN: u16 = 0x2808;
const REG_RDH: u16 = 0x2810;
const REG_RDT: u16 = 0x2818;
const REG_TDBAL: u16 = 0x3800;
const REG_TDBAH: u16 = 0x3804;
const REG_TDLEN: u16 = 0x3808;
const REG_TDH: u16 = 0x3810;
const REG_TDT: u16 = 0x3818;
const REG_RAL: u16 = 0x5400;
const REG_RAH: u16 = 0x5404;

const CTRL_RST: u32 = 1 << 26;
const EERD_START: u32 = 1;
const EERD_DONE: u32 = 1 << 1;
const RCTL_EN: u32 = 1 << 1;
const RCTL_BAM: u32 = 1 << 15;
const RCTL_SECRC: u32 = 1 << 26;
const TCTL_EN: u32 = 1 << 1;
const TCTL_PSP: u32 = 1 << 3;
const TX_CMD_EOP: u8 = 1;
const TX_CMD_IFCS: u8 = 1 << 1;
const TX_CMD_RS: u8 = 1 << 3;

/// Receive descriptor used by the 82540EM legacy descriptor format.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct RxDescriptor {
    buffer_address: u64,
    length: u16,
    checksum: u16,
    status: u8,
    errors: u8,
    special: u16,
}

impl RxDescriptor {
    const EMPTY: Self = Self {
        buffer_address: 0,
        length: 0,
        checksum: 0,
        status: 0,
        errors: 0,
        special: 0,
    };
}

/// Transmit descriptor used by the 82540EM legacy descriptor format.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct TxDescriptor {
    buffer_address: u64,
    length: u16,
    checksum_offset: u8,
    command: u8,
    status: u8,
    checksum_start: u8,
    special: u16,
}

impl TxDescriptor {
    const EMPTY: Self = Self {
        buffer_address: 0,
        length: 0,
        checksum_offset: 0,
        command: 0,
        status: 1,
        checksum_start: 0,
        special: 0,
    };
}

struct Dma<T>(UnsafeCell<T>);

// One kernel driver instance owns these static DMA objects for the lifetime
// of the machine. The device is never allowed to access them before init.
unsafe impl<T> Sync for Dma<T> {}

static RX_RING: Dma<[RxDescriptor; RX_COUNT]> =
    Dma(UnsafeCell::new([RxDescriptor::EMPTY; RX_COUNT]));
static TX_RING: Dma<[TxDescriptor; TX_COUNT]> =
    Dma(UnsafeCell::new([TxDescriptor::EMPTY; TX_COUNT]));
static RX_BUFFERS: Dma<[[u8; BUFFER_SIZE]; RX_COUNT]> =
    Dma(UnsafeCell::new([[0; BUFFER_SIZE]; RX_COUNT]));
static TX_BUFFERS: Dma<[[u8; BUFFER_SIZE]; TX_COUNT]> =
    Dma(UnsafeCell::new([[0; BUFFER_SIZE]; TX_COUNT]));

/// A configured, interrupt-free e1000 network interface.
pub struct E1000 {
    io_base: u16,
    receive_index: usize,
    transmit_index: usize,
    mac_address: [u8; 6],
}

impl E1000 {
    /// Configure an Intel 82540EM-compatible PCI function.
    ///
    /// The caller must pass a discovered PCI device and ensure no other driver
    /// owns it. Only the I/O BAR, command register and e1000 registers are
    /// changed. Memory BAR mapping is not used.
    ///
    /// # Safety
    /// Requires ring-0 execution on x86-64, exclusive ownership of the PCI
    /// function and identity-mapped, DMA-capable kernel static memory.
    pub unsafe fn initialize(device: PciDevice) -> Result<Self, &'static str> {
        if device.vendor_id != 0x8086 || device.device_id != 0x100e {
            return Err("unsupported PCI network device");
        }

        // The emulated 82540EM exposes its legacy I/O register aperture in BAR1.
        let bar1 =
            unsafe { pci::read_config_dword(device.bus, device.device, device.function, 0x14) };
        if bar1 & 1 == 0 {
            return Err("e1000 I/O BAR is not available");
        }
        let io_base = (bar1 & 0xffff_fffc) as u16;
        if io_base == 0 || io_base > u16::MAX - 4 {
            return Err("e1000 I/O BAR is outside the supported port range");
        }

        // Enable I/O-space decoding and PCI bus mastering for DMA.
        let command_status =
            unsafe { pci::read_config_dword(device.bus, device.device, device.function, 0x04) };
        let command = (command_status as u16) | 0x0005;
        let updated = command as u32;
        unsafe {
            pci::write_config_dword(device.bus, device.device, device.function, 0x04, updated)
        };

        let mut nic = Self {
            io_base,
            receive_index: 0,
            transmit_index: 0,
            mac_address: [0; 6],
        };

        // Reset and disable interrupts. All register polling is bounded.
        nic.write_register(REG_IMC, u32::MAX);
        let control = nic.read_register(REG_CTRL);
        nic.write_register(REG_CTRL, control | CTRL_RST);
        let mut reset_complete = false;
        for _ in 0..1_000_000 {
            if nic.read_register(REG_CTRL) & CTRL_RST == 0 {
                reset_complete = true;
                break;
            }
            core::hint::spin_loop();
        }
        if !reset_complete {
            return Err("e1000 reset timed out");
        }
        nic.write_register(REG_IMC, u32::MAX);

        let rx_ring = unsafe { &mut *RX_RING.0.get() };
        let rx_buffers = unsafe { &mut *RX_BUFFERS.0.get() };
        for index in 0..RX_COUNT {
            rx_ring[index] = RxDescriptor {
                buffer_address: rx_buffers[index].as_mut_ptr() as u64,
                ..RxDescriptor::EMPTY
            };
        }
        let rx_address = rx_ring.as_ptr() as u64;
        nic.write_register(REG_RDBAL, rx_address as u32);
        nic.write_register(REG_RDBAH, (rx_address >> 32) as u32);
        nic.write_register(REG_RDLEN, (RX_COUNT * 16) as u32);
        nic.write_register(REG_RDH, 0);
        nic.write_register(REG_RDT, (RX_COUNT - 1) as u32);
        nic.write_register(REG_RCTL, RCTL_EN | RCTL_BAM | RCTL_SECRC);

        let tx_ring = unsafe { &mut *TX_RING.0.get() };
        let tx_buffers = unsafe { &mut *TX_BUFFERS.0.get() };
        for index in 0..TX_COUNT {
            tx_ring[index] = TxDescriptor {
                buffer_address: tx_buffers[index].as_mut_ptr() as u64,
                ..TxDescriptor::EMPTY
            };
        }
        let tx_address = tx_ring.as_ptr() as u64;
        nic.write_register(REG_TDBAL, tx_address as u32);
        nic.write_register(REG_TDBAH, (tx_address >> 32) as u32);
        nic.write_register(REG_TDLEN, (TX_COUNT * 16) as u32);
        nic.write_register(REG_TDH, 0);
        nic.write_register(REG_TDT, 0);
        nic.write_register(REG_TIPG, 0x0060_200a);
        nic.write_register(REG_TCTL, TCTL_EN | TCTL_PSP | 0x0004_0100);

        let low = nic.read_register(REG_RAL);
        let high = nic.read_register(REG_RAH);
        nic.mac_address = [
            low as u8,
            (low >> 8) as u8,
            (low >> 16) as u8,
            (low >> 24) as u8,
            high as u8,
            (high >> 8) as u8,
        ];

        // Some firmware leaves the receive-address registers unloaded after
        // reset. Read the permanent MAC address from the EEPROM as a fallback.
        if nic
            .mac_address
            .iter()
            .all(|byte| *byte == 0 || *byte == 0xff)
        {
            let word0 = nic.read_eeprom_word(0)?;
            let word1 = nic.read_eeprom_word(1)?;
            let word2 = nic.read_eeprom_word(2)?;
            nic.mac_address = [
                word0 as u8,
                (word0 >> 8) as u8,
                word1 as u8,
                (word1 >> 8) as u8,
                word2 as u8,
                (word2 >> 8) as u8,
            ];
        }
        if nic
            .mac_address
            .iter()
            .all(|byte| *byte == 0 || *byte == 0xff)
        {
            return Err("e1000 EEPROM reported an invalid MAC address");
        }

        Ok(nic)
    }

    /// Return the interface's burned-in MAC address.
    pub const fn mac_address(&self) -> [u8; 6] {
        self.mac_address
    }

    /// Queue and transmit one Ethernet frame. Returns false on a full ring or timeout.
    pub fn send(&mut self, frame: &[u8]) -> bool {
        if frame.is_empty() || frame.len() > BUFFER_SIZE {
            return false;
        }
        let index = self.transmit_index;
        let ring = unsafe { &mut *TX_RING.0.get() };
        if ring[index].status & 1 == 0 {
            return false;
        }

        let buffers = unsafe { &mut *TX_BUFFERS.0.get() };
        buffers[index][..frame.len()].copy_from_slice(frame);
        ring[index].length = frame.len() as u16;
        ring[index].command = TX_CMD_EOP | TX_CMD_IFCS | TX_CMD_RS;
        ring[index].status = 0;

        self.transmit_index = (index + 1) % TX_COUNT;
        self.write_register(REG_TDT, self.transmit_index as u32);

        for _ in 0..1_000_000 {
            if ring[index].status & 1 != 0 {
                return true;
            }
            core::hint::spin_loop();
        }
        false
    }

    /// Poll for one received Ethernet frame and copy it to the caller's buffer.
    pub fn receive(&mut self, output: &mut [u8]) -> Option<usize> {
        let index = self.receive_index;
        let ring = unsafe { &mut *RX_RING.0.get() };
        if ring[index].status & 1 == 0 {
            return None;
        }

        let length = ring[index].length as usize;
        let buffers = unsafe { &mut *RX_BUFFERS.0.get() };
        if length == 0 || length > BUFFER_SIZE || length > output.len() {
            ring[index].status = 0;
            self.release_receive_descriptor(index);
            return None;
        }

        output[..length].copy_from_slice(&buffers[index][..length]);
        ring[index].status = 0;
        self.release_receive_descriptor(index);
        Some(length)
    }

    fn release_receive_descriptor(&mut self, index: usize) {
        self.receive_index = (index + 1) % RX_COUNT;
        let tail = (self.receive_index + RX_COUNT - 1) % RX_COUNT;
        self.write_register(REG_RDT, tail as u32);
    }

    fn read_eeprom_word(&self, address: u8) -> Result<u16, &'static str> {
        self.write_register(REG_EERD, ((address as u32) << 8) | EERD_START);
        for _ in 0..1_000_000 {
            let value = self.read_register(REG_EERD);
            if value & EERD_DONE != 0 {
                return Ok((value >> 16) as u16);
            }
            core::hint::spin_loop();
        }
        Err("e1000 EEPROM read timed out")
    }

    fn read_register(&self, offset: u16) -> u32 {
        let value: u32;
        // SAFETY: The initialized PCI function owns the I/O BAR and the caller
        // executes at ring 0. The device uses the legacy I/O address/data pair.
        unsafe {
            asm!(
                "out dx, ax",
                in("dx") self.io_base,
                in("ax") offset,
                options(nostack, preserves_flags)
            );
            asm!(
                "in eax, dx",
                in("dx") self.io_base + 4,
                out("eax") value,
                options(nostack, preserves_flags)
            );
        }
        value
    }

    fn write_register(&self, offset: u16, value: u32) {
        // SAFETY: The initialized PCI function owns the I/O BAR and the caller
        // executes at ring 0. The device uses the legacy I/O address/data pair.
        unsafe {
            asm!(
                "out dx, ax",
                in("dx") self.io_base,
                in("ax") offset,
                options(nostack, preserves_flags)
            );
            asm!(
                "out dx, eax",
                in("dx") self.io_base + 4,
                in("eax") value,
                options(nostack, preserves_flags)
            );
        }
    }
}
