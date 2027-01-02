//! Redundant, checksum-validated records on a dedicated FAT32 data volume.
//!
//! Only a FAT32 volume whose on-disk label is exactly "YVANO DATA" is accepted.
//! Two fixed-size root files are alternated so an interrupted update leaves
//! the previous valid generation available. This is not a general-purpose VFS.

use crate::fat32::Fat32Volume;
use crate::storage::{BlockDevice, StorageError, crc32};

/// Required 11-byte FAT volume label. Other disks are never written.
pub const DATA_VOLUME_LABEL: [u8; 11] = *b"YVANO DATA ";
/// Fixed size of each journal bank, in bytes.
pub const BANK_FILE_SIZE: usize = 32 * 1024;
/// Maximum payload bytes in one persistent record.
pub const MAX_RECORD_SIZE: usize = BANK_FILE_SIZE - 24;

const HEADER_SIZE: usize = 20;
const MAGIC: &[u8; 8] = b"YVANOD01";
/// Maximum number of independent journal slots.
pub const MAX_SLOTS: u8 = 16;

fn bank_name(slot: u8, bank: u8) -> [u8; 11] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut name = *b"YV00A   DAT";
    name[2] = HEX[(slot >> 4) as usize];
    name[3] = HEX[(slot & 0x0f) as usize];
    name[4] = if bank == 0 { b'A' } else { b'B' };
    name
}

/// Errors returned by the persistent record store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistenceError {
    /// A lower-level block or FAT32 operation failed.
    Storage(StorageError),
    /// The mounted volume does not have the exact YVANO DATA label.
    WrongVolumeLabel,
    /// The caller-provided scratch buffer is smaller than one journal bank.
    ScratchBufferTooSmall,
    /// The caller-provided output buffer cannot hold the selected payload.
    OutputBufferTooSmall,
    /// The payload exceeds the fixed journal-bank capacity.
    RecordTooLarge,
    /// The journal generation counter is exhausted.
    GenerationExhausted,
    /// The requested record slot is outside the supported range.
    InvalidSlot,
}

impl From<StorageError> for PersistenceError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Redundant record store backed by a dedicated FAT32 volume.
pub struct PersistentStore<D> {
    volume: Fat32Volume<D>,
}

impl<D: BlockDevice> PersistentStore<D> {
    /// Mount a dedicated YVANO DATA FAT32 volume at the given device LBA.
    ///
    /// Mounting validates the volume label and performs no writes.
    pub fn mount(device: D, volume_start_lba: u64) -> Result<Self, PersistenceError> {
        let volume = Fat32Volume::mount(device, volume_start_lba)?;
        if volume.volume_label() != DATA_VOLUME_LABEL {
            return Err(PersistenceError::WrongVolumeLabel);
        }
        Ok(Self { volume })
    }

    /// Load the newest valid record into output.
    ///
    /// Scratch must be at least BANK_FILE_SIZE bytes. Returns None when neither
    /// bank contains a valid record.
    pub fn load_latest(
        &mut self,
        slot: u8,
        output: &mut [u8],
        scratch: &mut [u8],
    ) -> Result<Option<(u64, usize)>, PersistenceError> {
        if slot >= MAX_SLOTS {
            return Err(PersistenceError::InvalidSlot);
        }
        if scratch.len() < BANK_FILE_SIZE {
            return Err(PersistenceError::ScratchBufferTooSmall);
        }

        let mut best: Option<(u64, usize)> = None;
        for bank in [bank_name(slot, 0), bank_name(slot, 1)] {
            let Some((generation, payload_len)) = self.read_bank(&bank, scratch)? else {
                continue;
            };
            if best.is_none_or(|(best_generation, _)| generation > best_generation) {
                if payload_len <= output.len() {
                    output[..payload_len]
                        .copy_from_slice(&scratch[HEADER_SIZE..HEADER_SIZE + payload_len]);
                }
                best = Some((generation, payload_len));
            }
        }

        if let Some((_, payload_len)) = best
            && payload_len > output.len()
        {
            return Err(PersistenceError::OutputBufferTooSmall);
        }
        Ok(best)
    }

    /// Store a new record using the inactive or older journal bank.
    ///
    /// The new bank is read back and checksum-validated before success. The
    /// previous bank is left untouched.
    pub fn save(
        &mut self,
        slot: u8,
        payload: &[u8],
        scratch: &mut [u8],
    ) -> Result<u64, PersistenceError> {
        if slot >= MAX_SLOTS {
            return Err(PersistenceError::InvalidSlot);
        }
        if scratch.len() < BANK_FILE_SIZE {
            return Err(PersistenceError::ScratchBufferTooSmall);
        }
        if payload.len() > MAX_RECORD_SIZE {
            return Err(PersistenceError::RecordTooLarge);
        }

        let bank_a_name = bank_name(slot, 0);
        let bank_b_name = bank_name(slot, 1);
        let a = self.read_bank(&bank_a_name, scratch)?;
        let b = self.read_bank(&bank_b_name, scratch)?;
        let highest_generation = match (a, b) {
            (Some((left, _)), Some((right, _))) => left.max(right),
            (Some((generation, _)), None) | (None, Some((generation, _))) => generation,
            (None, None) => 0,
        };
        let generation = highest_generation
            .checked_add(1)
            .ok_or(PersistenceError::GenerationExhausted)?;
        let target = match (a, b) {
            (None, _) => bank_a_name,
            (_, None) => bank_b_name,
            (Some((left, _)), Some((right, _))) if left <= right => bank_a_name,
            (Some(_), Some(_)) => bank_b_name,
        };

        let bank = &mut scratch[..BANK_FILE_SIZE];
        bank.fill(0);
        bank[..8].copy_from_slice(MAGIC);
        bank[8..16].copy_from_slice(&generation.to_le_bytes());
        bank[16..20].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        bank[HEADER_SIZE..HEADER_SIZE + payload.len()].copy_from_slice(payload);
        let checksum_offset = HEADER_SIZE + payload.len();
        let checksum = crc32(&bank[..checksum_offset]);
        bank[checksum_offset..checksum_offset + 4].copy_from_slice(&checksum.to_le_bytes());

        match self.volume.root_file_size(&target)? {
            Some(size) if size as usize == BANK_FILE_SIZE => {
                self.volume.write_root_file(&target, bank)?;
            }
            Some(_) => {
                return Err(PersistenceError::Storage(
                    StorageError::BufferLengthMismatch,
                ));
            }
            None => self.volume.create_root_file(&target, bank)?,
        }

        let Some((verified_generation, verified_len)) = self.read_bank(&target, scratch)? else {
            return Err(PersistenceError::Storage(StorageError::DeviceIo));
        };
        if verified_generation != generation || verified_len != payload.len() {
            return Err(PersistenceError::Storage(StorageError::DeviceIo));
        }
        Ok(generation)
    }

    /// Return the underlying block device, primarily for controlled tests.
    pub fn into_device(self) -> D {
        self.volume.into_device()
    }

    fn read_bank(
        &mut self,
        name: &[u8; 11],
        scratch: &mut [u8],
    ) -> Result<Option<(u64, usize)>, PersistenceError> {
        let length = match self.volume.read_root_file(name, scratch) {
            Ok(length) => length,
            Err(StorageError::DirectoryEntryNotFound) => return Ok(None),
            Err(StorageError::OutputBufferTooSmall) => return Ok(None),
            Err(error) => return Err(PersistenceError::Storage(error)),
        };
        if length != BANK_FILE_SIZE || scratch.len() < BANK_FILE_SIZE {
            return Ok(None);
        }

        let bank = &scratch[..BANK_FILE_SIZE];
        if &bank[..8] != MAGIC {
            return Ok(None);
        }
        let generation = u64::from_le_bytes(
            bank[8..16]
                .try_into()
                .map_err(|_| PersistenceError::Storage(StorageError::DeviceIo))?,
        );
        let payload_len = u32::from_le_bytes(
            bank[16..20]
                .try_into()
                .map_err(|_| PersistenceError::Storage(StorageError::DeviceIo))?,
        ) as usize;
        if payload_len > MAX_RECORD_SIZE {
            return Ok(None);
        }
        let checksum_offset = HEADER_SIZE + payload_len;
        let stored_checksum = u32::from_le_bytes(
            bank[checksum_offset..checksum_offset + 4]
                .try_into()
                .map_err(|_| PersistenceError::Storage(StorageError::DeviceIo))?,
        );
        if crc32(&bank[..checksum_offset]) != stored_checksum {
            return Ok(None);
        }
        Ok(Some((generation, payload_len)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{BlockGeometry, DEFAULT_SECTOR_SIZE};
    use std::collections::BTreeMap;

    struct MemoryDisk {
        sectors: BTreeMap<u64, [u8; DEFAULT_SECTOR_SIZE]>,
        block_count: u64,
    }

    impl MemoryDisk {
        fn yvano_data_volume() -> Self {
            let mut disk = Self {
                sectors: BTreeMap::new(),
                block_count: 131_072,
            };
            let mut boot = [0u8; DEFAULT_SECTOR_SIZE];
            boot[11..13].copy_from_slice(&512u16.to_le_bytes());
            boot[13] = 1;
            boot[14..16].copy_from_slice(&32u16.to_le_bytes());
            boot[16] = 2;
            boot[32..36].copy_from_slice(&131_072u32.to_le_bytes());
            boot[36..40].copy_from_slice(&512u32.to_le_bytes());
            boot[44..48].copy_from_slice(&2u32.to_le_bytes());
            boot[71..82].copy_from_slice(&DATA_VOLUME_LABEL);
            boot[510..512].copy_from_slice(&[0x55, 0xaa]);
            disk.sectors.insert(0, boot);

            let mut fat = [0u8; DEFAULT_SECTOR_SIZE];
            fat[8..12].copy_from_slice(&0x0fff_ffffu32.to_le_bytes());
            disk.sectors.insert(32, fat);
            disk.sectors.insert(544, fat);
            disk.sectors.insert(1056, [0; DEFAULT_SECTOR_SIZE]);
            disk
        }
    }

    impl BlockDevice for MemoryDisk {
        fn geometry(&self) -> BlockGeometry {
            BlockGeometry {
                block_size: DEFAULT_SECTOR_SIZE as u32,
                block_count: self.block_count,
            }
        }

        fn read_blocks(
            &mut self,
            lba: u64,
            blocks: u32,
            output: &mut [u8],
        ) -> Result<(), StorageError> {
            for index in 0..blocks as usize {
                let sector = self
                    .sectors
                    .get(&(lba + index as u64))
                    .copied()
                    .unwrap_or([0; DEFAULT_SECTOR_SIZE]);
                let start = index * DEFAULT_SECTOR_SIZE;
                output[start..start + DEFAULT_SECTOR_SIZE].copy_from_slice(&sector);
            }
            Ok(())
        }

        fn write_blocks(
            &mut self,
            lba: u64,
            blocks: u32,
            input: &[u8],
        ) -> Result<(), StorageError> {
            if input.len() != blocks as usize * DEFAULT_SECTOR_SIZE {
                return Err(StorageError::BufferLengthMismatch);
            }
            for index in 0..blocks as usize {
                let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
                let start = index * DEFAULT_SECTOR_SIZE;
                sector.copy_from_slice(&input[start..start + DEFAULT_SECTOR_SIZE]);
                self.sectors.insert(lba + index as u64, sector);
            }
            Ok(())
        }
    }

    #[test]
    fn two_bank_records_survive_a_volume_remount() {
        let mut store = PersistentStore::mount(MemoryDisk::yvano_data_volume(), 0).unwrap();
        let mut scratch = [0u8; BANK_FILE_SIZE];
        assert_eq!(store.save(1, b"first profile", &mut scratch), Ok(1));
        assert_eq!(
            store.save(1, b"updated profile and settings", &mut scratch),
            Ok(2)
        );
        assert_eq!(store.save(2, b"separate avatar data", &mut scratch), Ok(1));
        // Fill the first root-directory cluster and force FAT32 root-chain growth.
        for slot in 3..10 {
            assert_eq!(store.save(slot, b"first", &mut scratch), Ok(1));
            assert_eq!(store.save(slot, b"second", &mut scratch), Ok(2));
        }

        let disk = store.into_device();
        let mut rebooted = PersistentStore::mount(disk, 0).unwrap();
        let mut output = [0u8; MAX_RECORD_SIZE];
        let mut scratch = [0u8; BANK_FILE_SIZE];
        let loaded = rebooted.load_latest(1, &mut output, &mut scratch).unwrap();
        assert_eq!(loaded, Some((2, b"updated profile and settings".len())));
        assert_eq!(
            &output[..b"updated profile and settings".len()],
            b"updated profile and settings"
        );
        let avatar = rebooted.load_latest(2, &mut output, &mut scratch).unwrap();
        assert_eq!(avatar, Some((1, b"separate avatar data".len())));
        assert_eq!(
            &output[..b"separate avatar data".len()],
            b"separate avatar data"
        );
        let extended = rebooted.load_latest(9, &mut output, &mut scratch).unwrap();
        assert_eq!(extended, Some((2, b"second".len())));
        assert_eq!(&output[..b"second".len()], b"second");
    }

    #[test]
    fn rejects_a_volume_that_is_not_explicitly_labelled_for_yvano() {
        let mut disk = MemoryDisk::yvano_data_volume();
        let mut boot = disk.sectors.get(&0).copied().unwrap();
        boot[71..82].copy_from_slice(b"OTHER      ");
        disk.sectors.insert(0, boot);
        assert_eq!(
            PersistentStore::mount(disk, 0).err(),
            Some(PersistenceError::WrongVolumeLabel)
        );
    }
}
