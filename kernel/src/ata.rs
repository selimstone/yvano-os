//! Early polling ATA PIO driver for a legacy-compatible primary IDE channel.
//!
//! This supports LBA28 ATA disks on the primary compatibility-mode channel.
//! AHCI, NVMe, PCI native IDE mode, ATAPI and DMA are not implemented.

use core::arch::asm;
use yvano_platform_core::storage::{BlockDevice, BlockGeometry, StorageError};

const DATA: u16 = 0x1f0;
const ERROR_FEATURES: u16 = 0x1f1;
const SECTOR_COUNT: u16 = 0x1f2;
const LBA_LOW: u16 = 0x1f3;
const LBA_MID: u16 = 0x1f4;
const LBA_HIGH: u16 = 0x1f5;
const DRIVE_HEAD: u16 = 0x1f6;
const STATUS_COMMAND: u16 = 0x1f7;
const CONTROL_ALT_STATUS: u16 = 0x3f6;

const STATUS_ERR: u8 = 1;
const STATUS_DF: u8 = 1 << 5;
const STATUS_DRQ: u8 = 1 << 3;
const STATUS_BSY: u8 = 1 << 7;
const CMD_IDENTIFY: u8 = 0xec;
const CMD_READ_SECTORS: u8 = 0x20;
const CMD_WRITE_SECTORS: u8 = 0x30;
const CMD_CACHE_FLUSH: u8 = 0xe7;
const MAX_LBA28: u64 = 0x0fff_ffff;
const WORDS_PER_SECTOR: usize = 256;
const POLL_LIMIT: usize = 1_000_000;

/// Primary IDE device selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtaDrive {
    /// Primary channel master.
    Master,
    /// Primary channel slave.
    Slave,
}

/// Detected legacy ATA PIO block device.
pub struct AtaPio {
    drive: AtaDrive,
    block_count: u64,
}

impl AtaPio {
    /// Probe an ATA disk on the primary compatibility-mode channel.
    ///
    /// # Safety
    /// Requires ring-0 execution on x86/x86-64 and exclusive ownership of the
    /// legacy IDE ports 0x1f0-0x1f7 and control port 0x3f6.
    pub unsafe fn probe(drive: AtaDrive) -> Result<Self, StorageError> {
        let selector = match drive {
            AtaDrive::Master => 0xa0,
            AtaDrive::Slave => 0xb0,
        };
        // Disable legacy IDE interrupts. This driver is polling-only.
        unsafe { outb(CONTROL_ALT_STATUS, 0x02) };
        unsafe { outb(DRIVE_HEAD, selector) };
        delay_400ns();

        let status = unsafe { inb(STATUS_COMMAND) };
        if status == 0 || status == 0xff {
            return Err(StorageError::DeviceNotReady);
        }

        unsafe { outb(ERROR_FEATURES, 0) };
        unsafe { outb(SECTOR_COUNT, 0) };
        unsafe { outb(LBA_LOW, 0) };
        unsafe { outb(LBA_MID, 0) };
        unsafe { outb(LBA_HIGH, 0) };
        unsafe { outb(STATUS_COMMAND, CMD_IDENTIFY) };

        let status = wait_not_busy()?;
        if status == 0 || status == 0xff || status & (STATUS_ERR | STATUS_DF) != 0 {
            return Err(StorageError::DeviceNotReady);
        }
        wait_data_request()?;

        let mut identify = [0u16; WORDS_PER_SECTOR];
        for word in identify.iter_mut() {
            *word = unsafe { inw(DATA) };
        }

        if identify[49] & (1 << 9) == 0 {
            return Err(StorageError::UnsupportedDevice);
        }
        let block_count =
            ((identify[61] as u64) << 16) | identify[60] as u64;
        if block_count == 0 || block_count - 1 > MAX_LBA28 {
            return Err(StorageError::UnsupportedDevice);
        }

        Ok(Self { drive, block_count })
    }

    fn select_lba(&self, lba: u64) {
        let drive_bit = match self.drive {
            AtaDrive::Master => 0,
            AtaDrive::Slave => 0x10,
        };
        // SAFETY: The ATA controller is exclusively owned by this driver.
        unsafe {
            outb(DRIVE_HEAD, 0xe0 | drive_bit | ((lba >> 24) as u8 & 0x0f));
            delay_400ns();
            outb(ERROR_FEATURES, 0);
            outb(SECTOR_COUNT, 1);
            outb(LBA_LOW, lba as u8);
            outb(LBA_MID, (lba >> 8) as u8);
            outb(LBA_HIGH, (lba >> 16) as u8);
        }
    }

    fn read_sector(&mut self, lba: u64, output: &mut [u8]) -> Result<(), StorageError> {
        if output.len() != 512 || lba >= self.block_count || lba > MAX_LBA28 {
            return Err(StorageError::OutOfRange);
        }
        self.select_lba(lba);
        // SAFETY: The selected ATA device and command port are owned by this driver.
        unsafe { outb(STATUS_COMMAND, CMD_READ_SECTORS) };
        wait_data_request()?;

        for (index, bytes) in output.chunks_exact_mut(2).enumerate() {
            let word = unsafe { inw(DATA) };
            bytes.copy_from_slice(&word.to_le_bytes());
            if index >= WORDS_PER_SECTOR {
                return Err(StorageError::DeviceIo);
            }
        }
        wait_not_busy()?;
        Ok(())
    }

    fn write_sector(&mut self, lba: u64, input: &[u8]) -> Result<(), StorageError> {
        if input.len() != 512 || lba >= self.block_count || lba > MAX_LBA28 {
            return Err(StorageError::OutOfRange);
        }
        self.select_lba(lba);
        // SAFETY: The selected ATA device and command port are owned by this driver.
        unsafe { outb(STATUS_COMMAND, CMD_WRITE_SECTORS) };
        wait_data_request()?;

        for bytes in input.chunks_exact(2) {
            let word = u16::from_le_bytes([bytes[0], bytes[1]]);
            // SAFETY: The data register accepts a 16-bit word for the active PIO transfer.
            unsafe { outw(DATA, word) };
        }
        let status = wait_not_busy()?;
        if status & (STATUS_ERR | STATUS_DF) != 0 {
            return Err(StorageError::DeviceIo);
        }

        // Flush the drive's volatile write cache before reporting completion.
        // SAFETY: The selected ATA device and command port are owned by this driver.
        unsafe { outb(STATUS_COMMAND, CMD_CACHE_FLUSH) };
        let status = wait_not_busy()?;
        if status & (STATUS_ERR | STATUS_DF) != 0 {
            return Err(StorageError::DeviceIo);
        }
        Ok(())
    }
}

impl BlockDevice for AtaPio {
    fn geometry(&self) -> BlockGeometry {
        BlockGeometry {
            block_size: 512,
            block_count: self.block_count,
        }
    }

    fn read_blocks(
        &mut self,
        lba: u64,
        blocks: u32,
        output: &mut [u8],
    ) -> Result<(), StorageError> {
        let expected = 512usize
            .checked_mul(blocks as usize)
            .ok_or(StorageError::ArithmeticOverflow)?;
        if output.len() != expected {
            return Err(StorageError::BufferLengthMismatch);
        }
        let end = lba
            .checked_add(blocks as u64)
            .ok_or(StorageError::ArithmeticOverflow)?;
        if end > self.block_count || end == 0 || end - 1 > MAX_LBA28 {
            return Err(StorageError::OutOfRange);
        }
        for index in 0..blocks as usize {
            let start = index * 512;
            self.read_sector(lba + index as u64, &mut output[start..start + 512])?;
        }
        Ok(())
    }

    fn write_blocks(
        &mut self,
        lba: u64,
        blocks: u32,
        input: &[u8],
    ) -> Result<(), StorageError> {
        let expected = 512usize
            .checked_mul(blocks as usize)
            .ok_or(StorageError::ArithmeticOverflow)?;
        if input.len() != expected {
            return Err(StorageError::BufferLengthMismatch);
        }
        let end = lba
            .checked_add(blocks as u64)
            .ok_or(StorageError::ArithmeticOverflow)?;
        if end > self.block_count || end == 0 || end - 1 > MAX_LBA28 {
            return Err(StorageError::OutOfRange);
        }
        for index in 0..blocks as usize {
            let start = index * 512;
            self.write_sector(lba + index as u64, &input[start..start + 512])?;
        }
        Ok(())
    }
}

fn wait_not_busy() -> Result<u8, StorageError> {
    for _ in 0..POLL_LIMIT {
        let status = unsafe { inb(STATUS_COMMAND) };
        if status == 0 || status == 0xff {
            return Err(StorageError::DeviceNotReady);
        }
        if status & STATUS_BSY == 0 {
            return Ok(status);
        }
        core::hint::spin_loop();
    }
    Err(StorageError::DeviceIo)
}

fn wait_data_request() -> Result<(), StorageError> {
    for _ in 0..POLL_LIMIT {
        let status = unsafe { inb(STATUS_COMMAND) };
        if status == 0 || status == 0xff || status & (STATUS_ERR | STATUS_DF) != 0 {
            return Err(StorageError::DeviceIo);
        }
        if status & STATUS_BSY == 0 && status & STATUS_DRQ != 0 {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err(StorageError::DeviceIo)
}

fn delay_400ns() {
    for _ in 0..4 {
        // SAFETY: Alternate status reads are the standard ATA 400 ns delay.
        let _ = unsafe { inb(CONTROL_ALT_STATUS) };
    }
}

unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: Caller guarantees ring-0 access and exclusive ownership of port.
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nostack, preserves_flags));
    }
    value
}

unsafe fn outb(port: u16, value: u8) {
    // SAFETY: Caller guarantees ring-0 access and exclusive ownership of port.
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nostack, preserves_flags));
    }
}

unsafe fn inw(port: u16) -> u16 {
    let value: u16;
    // SAFETY: Caller guarantees ring-0 access and exclusive ownership of port.
    unsafe {
        asm!("in ax, dx", in("dx") port, out("ax") value, options(nostack, preserves_flags));
    }
    value
}

unsafe fn outw(port: u16, value: u16) {
    // SAFETY: Caller guarantees ring-0 access and exclusive ownership of port.
    unsafe {
        asm!("out dx, ax", in("dx") port, in("ax") value, options(nostack, preserves_flags));
    }
}
