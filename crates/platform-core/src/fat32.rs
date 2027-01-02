//! Read-only FAT32 volume access layered over a bounded block device.
//!
//! The first implementation supports 512-byte logical sectors and root
//! directory short (8.3) filenames. It does not mutate filesystem metadata.

use crate::storage::{
    BlockDevice, DEFAULT_SECTOR_SIZE, Fat32ClusterLink, Fat32Geometry, StorageError,
    decode_fat32_cluster, fat32_cluster_lba, parse_fat32_bpb, read_exact,
};

/// A mounted FAT32 volume backed by a block-device implementation.
pub struct Fat32Volume<D> {
    device: D,
    volume_start_lba: u64,
    geometry: Fat32Geometry,
}

impl<D: BlockDevice> Fat32Volume<D> {
    /// Mount a FAT32 volume at a logical block offset.
    pub fn mount(mut device: D, volume_start_lba: u64) -> Result<Self, StorageError> {
        let device_geometry = device.geometry();
        if device_geometry.block_size as usize != DEFAULT_SECTOR_SIZE {
            return Err(StorageError::InvalidGeometry);
        }
        let mut boot_sector = [0u8; DEFAULT_SECTOR_SIZE];
        read_exact(&mut device, volume_start_lba, 1, &mut boot_sector)?;
        let geometry = parse_fat32_bpb(&boot_sector)?;
        let volume_end = volume_start_lba
            .checked_add(geometry.total_sectors as u64)
            .ok_or(StorageError::ArithmeticOverflow)?;
        if volume_end > device_geometry.block_count {
            return Err(StorageError::OutOfRange);
        }
        Ok(Self {
            device,
            volume_start_lba,
            geometry,
        })
    }

    /// Return parsed filesystem geometry.
    pub const fn geometry(&self) -> Fat32Geometry {
        self.geometry
    }

    /// Return the mounted volume's first logical block.
    pub const fn volume_start_lba(&self) -> u64 {
        self.volume_start_lba
    }

    /// Read one logical sector relative to the volume.
    pub fn read_sector(
        &mut self,
        relative_lba: u32,
        output: &mut [u8; DEFAULT_SECTOR_SIZE],
    ) -> Result<(), StorageError> {
        if relative_lba >= self.geometry.total_sectors {
            return Err(StorageError::OutOfRange);
        }
        let lba = self
            .volume_start_lba
            .checked_add(relative_lba as u64)
            .ok_or(StorageError::ArithmeticOverflow)?;
        read_exact(&mut self.device, lba, 1, output)
    }

    /// Read a FAT32 entry from the first FAT copy.
    pub fn read_fat_entry(&mut self, cluster: u32) -> Result<Fat32ClusterLink, StorageError> {
        if cluster < 2 || cluster - 2 >= self.geometry.cluster_count {
            return Err(StorageError::InvalidFat32Cluster);
        }
        let offset = (cluster as u64)
            .checked_mul(4)
            .ok_or(StorageError::ArithmeticOverflow)?;
        let sector_index = offset / DEFAULT_SECTOR_SIZE as u64;
        if sector_index >= self.geometry.sectors_per_fat as u64 {
            return Err(StorageError::InvalidFat32Cluster);
        }
        let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
        self.read_sector(
            self.geometry.reserved_sectors as u32 + sector_index as u32,
            &mut sector,
        )?;
        let byte_offset = (offset % DEFAULT_SECTOR_SIZE as u64) as usize;
        let raw = u32::from_le_bytes([
            sector[byte_offset],
            sector[byte_offset + 1],
            sector[byte_offset + 2],
            sector[byte_offset + 3],
        ]);
        let link = decode_fat32_cluster(raw);
        match link {
            Fat32ClusterLink::Next(next) if next < 2 || next - 2 >= self.geometry.cluster_count => {
                Err(StorageError::InvalidFat32Cluster)
            }
            Fat32ClusterLink::Free | Fat32ClusterLink::Reserved | Fat32ClusterLink::Bad => {
                Err(StorageError::InvalidFat32Cluster)
            }
            _ => Ok(link),
        }
    }

    /// Read a file from a known first cluster into a caller-owned buffer.
    ///
    /// The file size comes from its directory entry, so the final cluster may
    /// contain unused bytes. A short or corrupt cluster chain is rejected.
    pub fn read_file(
        &mut self,
        first_cluster: u32,
        file_size: u32,
        output: &mut [u8],
    ) -> Result<usize, StorageError> {
        let size = file_size as usize;
        if output.len() < size {
            return Err(StorageError::OutputBufferTooSmall);
        }
        if size == 0 {
            return Ok(0);
        }
        if first_cluster < 2 || first_cluster - 2 >= self.geometry.cluster_count {
            return Err(StorageError::InvalidFat32Cluster);
        }

        let mut remaining = size;
        let mut output_offset = 0usize;
        let mut cluster = first_cluster;
        let mut visited = 0u32;

        while remaining > 0 {
            visited = visited
                .checked_add(1)
                .ok_or(StorageError::ArithmeticOverflow)?;
            if visited > self.geometry.cluster_count {
                return Err(StorageError::InvalidFat32Cluster);
            }

            let first_lba = fat32_cluster_lba(self.volume_start_lba, self.geometry, cluster)?;
            for sector_index in 0..self.geometry.sectors_per_cluster as u32 {
                if remaining == 0 {
                    break;
                }
                let lba = first_lba
                    .checked_add(sector_index as u64)
                    .ok_or(StorageError::ArithmeticOverflow)?;
                let relative_lba = u32::try_from(
                    lba.checked_sub(self.volume_start_lba)
                        .ok_or(StorageError::OutOfRange)?,
                )
                .map_err(|_| StorageError::OutOfRange)?;
                let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
                self.read_sector(relative_lba, &mut sector)?;
                let count = remaining.min(DEFAULT_SECTOR_SIZE);
                output[output_offset..output_offset + count].copy_from_slice(&sector[..count]);
                output_offset += count;
                remaining -= count;
            }

            if remaining == 0 {
                break;
            }
            cluster = match self.read_fat_entry(cluster)? {
                Fat32ClusterLink::Next(next) => next,
                Fat32ClusterLink::EndOfChain => return Err(StorageError::Fat32ChainEndedEarly),
                _ => return Err(StorageError::InvalidFat32Cluster),
            };
        }
        Ok(size)
    }

    /// Find an 8.3 filename in the root directory and read its contents.
    ///
    /// The name must be exactly 11 uppercase ASCII bytes, padded with spaces.
    /// For example, YVANO followed by three spaces and then EFI.
    pub fn read_root_file(
        &mut self,
        short_name: &[u8; 11],
        output: &mut [u8],
    ) -> Result<usize, StorageError> {
        let mut cluster = self.geometry.root_cluster;
        let mut visited = 0u32;
        loop {
            visited = visited
                .checked_add(1)
                .ok_or(StorageError::ArithmeticOverflow)?;
            if visited > self.geometry.cluster_count {
                return Err(StorageError::InvalidFat32Cluster);
            }
            let first_lba = fat32_cluster_lba(self.volume_start_lba, self.geometry, cluster)?;
            let mut found = None;

            for sector_index in 0..self.geometry.sectors_per_cluster as u32 {
                let lba = first_lba
                    .checked_add(sector_index as u64)
                    .ok_or(StorageError::ArithmeticOverflow)?;
                let relative_lba = u32::try_from(
                    lba.checked_sub(self.volume_start_lba)
                        .ok_or(StorageError::OutOfRange)?,
                )
                .map_err(|_| StorageError::OutOfRange)?;
                let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
                self.read_sector(relative_lba, &mut sector)?;

                let (directory_entries, _) = sector.as_chunks::<32>();
                for entry in directory_entries {
                    if entry[0] == 0x00 {
                        return Err(StorageError::DirectoryEntryNotFound);
                    }
                    if entry[0] == 0xe5 || entry[11] == 0x0f || entry[11] & 0x08 != 0 {
                        continue;
                    }
                    if &entry[..11] == short_name {
                        if entry[11] & 0x10 != 0 {
                            return Err(StorageError::UnsupportedDirectoryEntry);
                        }
                        let high = u16::from_le_bytes([entry[20], entry[21]]) as u32;
                        let low = u16::from_le_bytes([entry[26], entry[27]]) as u32;
                        let first_cluster = (high << 16) | low;
                        let file_size =
                            u32::from_le_bytes([entry[28], entry[29], entry[30], entry[31]]);
                        found = Some((first_cluster, file_size));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }

            if let Some((first_cluster, file_size)) = found {
                return self.read_file(first_cluster, file_size, output);
            }
            cluster = match self.read_fat_entry(cluster)? {
                Fat32ClusterLink::Next(next) => next,
                Fat32ClusterLink::EndOfChain => {
                    return Err(StorageError::DirectoryEntryNotFound);
                }
                _ => return Err(StorageError::InvalidFat32Cluster),
            };
        }
    }

    /// Return the underlying block device.
    pub fn into_device(self) -> D {
        self.device
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::BlockGeometry;
    use std::collections::BTreeMap;

    struct MemoryDisk {
        blocks: BTreeMap<u64, [u8; DEFAULT_SECTOR_SIZE]>,
        block_count: u64,
    }

    impl MemoryDisk {
        fn new(block_count: u64) -> Self {
            Self {
                blocks: BTreeMap::new(),
                block_count,
            }
        }

        fn put(&mut self, lba: u64, bytes: [u8; DEFAULT_SECTOR_SIZE]) {
            self.blocks.insert(lba, bytes);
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
                    .blocks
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
            _lba: u64,
            _blocks: u32,
            _input: &[u8],
        ) -> Result<(), StorageError> {
            Err(StorageError::InvalidGeometry)
        }
    }

    fn sample_disk() -> MemoryDisk {
        let mut disk = MemoryDisk::new(140_000);
        let mut bpb = [0u8; DEFAULT_SECTOR_SIZE];
        bpb[11..13].copy_from_slice(&512u16.to_le_bytes());
        bpb[13] = 1;
        bpb[14..16].copy_from_slice(&32u16.to_le_bytes());
        bpb[16] = 2;
        bpb[32..36].copy_from_slice(&131_072u32.to_le_bytes());
        bpb[36..40].copy_from_slice(&512u32.to_le_bytes());
        bpb[44..48].copy_from_slice(&2u32.to_le_bytes());
        bpb[510..512].copy_from_slice(&[0x55, 0xaa]);
        disk.put(0, bpb);

        let mut fat = [0u8; DEFAULT_SECTOR_SIZE];
        fat[8..12].copy_from_slice(&0x0fff_ffffu32.to_le_bytes());
        fat[12..16].copy_from_slice(&0x0fff_ffffu32.to_le_bytes());
        disk.put(32, fat);

        let mut root = [0u8; DEFAULT_SECTOR_SIZE];
        root[..11].copy_from_slice(b"YVANO   EFI");
        root[11] = 0x20;
        root[20..22].copy_from_slice(&0u16.to_le_bytes());
        root[26..28].copy_from_slice(&3u16.to_le_bytes());
        root[28..32].copy_from_slice(&5u32.to_le_bytes());
        disk.put(1056, root);

        let mut data = [0u8; DEFAULT_SECTOR_SIZE];
        data[..5].copy_from_slice(b"hello");
        disk.put(1057, data);
        disk
    }

    #[test]
    fn mounts_and_reads_a_root_file_through_fat32() {
        let mut volume = Fat32Volume::mount(sample_disk(), 0).unwrap();
        let mut output = [0u8; 16];
        let read = volume.read_root_file(b"YVANO   EFI", &mut output).unwrap();
        assert_eq!(read, 5);
        assert_eq!(&output[..5], b"hello");
    }

    #[test]
    fn rejects_file_buffers_that_are_too_small() {
        let mut volume = Fat32Volume::mount(sample_disk(), 0).unwrap();
        assert!(matches!(
            volume.read_root_file(b"YVANO   EFI", &mut [0; 4]),
            Err(StorageError::OutputBufferTooSmall)
        ));
    }

    #[test]
    fn rejects_a_volume_that_exceeds_the_device() {
        let mut disk = sample_disk();
        let boot_sector = *disk.blocks.get(&0).unwrap();
        disk.put(10_000, boot_sector);
        assert!(matches!(
            Fat32Volume::mount(disk, 10_000),
            Err(StorageError::OutOfRange)
        ));
    }
}
