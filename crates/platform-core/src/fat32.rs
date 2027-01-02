//! Bounded FAT32 volume access layered over a block device.
//!
//! The first implementation supports 512-byte logical sectors and root
//! directory short (8.3) filenames. It supports bounded root-file creation and overwrite but
//! does not provide journaling, power-loss atomicity, subdirectories or LFN.

use crate::storage::{
    BlockDevice, DEFAULT_SECTOR_SIZE, Fat32ClusterLink, Fat32Geometry, StorageError,
    decode_fat32_cluster, fat32_cluster_lba, parse_fat32_bpb, read_exact,
};

/// A mounted FAT32 volume backed by a block-device implementation.
pub struct Fat32Volume<D> {
    device: D,
    volume_start_lba: u64,
    geometry: Fat32Geometry,
    volume_label: [u8; 11],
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
        let mut volume_label = [b' '; 11];
        volume_label.copy_from_slice(&boot_sector[71..82]);
        Ok(Self {
            device,
            volume_start_lba,
            geometry,
            volume_label,
        })
    }

    /// Return parsed filesystem geometry.
    pub const fn geometry(&self) -> Fat32Geometry {
        self.geometry
    }

    /// Return the FAT32 volume-label bytes from the boot sector.
    pub const fn volume_label(&self) -> [u8; 11] {
        self.volume_label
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


    /// Return the byte length of a root-directory file with an uppercase 8.3 name.
    pub fn root_file_size(
        &mut self,
        short_name: &[u8; 11],
    ) -> Result<Option<u32>, StorageError> {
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
                let (entries, _) = sector.as_chunks::<32>();
                for entry in entries {
                    if entry[0] == 0x00 {
                        return Ok(None);
                    }
                    if entry[0] == 0xe5 || entry[11] == 0x0f || entry[11] & 0x08 != 0 {
                        continue;
                    }
                    if &entry[..11] == short_name {
                        if entry[11] & 0x10 != 0 {
                            return Err(StorageError::UnsupportedDirectoryEntry);
                        }
                        return Ok(Some(u32::from_le_bytes([
                            entry[28], entry[29], entry[30], entry[31],
                        ])));
                    }
                }
            }
            cluster = match self.read_fat_entry(cluster)? {
                Fat32ClusterLink::Next(next) => next,
                Fat32ClusterLink::EndOfChain => return Ok(None),
                _ => return Err(StorageError::InvalidFat32Cluster),
            };
        }
    }

    /// Overwrite an existing root file without changing its allocation or size.
    ///
    /// The input length must exactly match the directory entry's file size. This
    /// avoids reallocation and keeps the operation bounded.
    pub fn write_root_file(
        &mut self,
        short_name: &[u8; 11],
        contents: &[u8],
    ) -> Result<(), StorageError> {
        let file_size = self
            .root_file_size(short_name)?
            .ok_or(StorageError::DirectoryEntryNotFound)? as usize;
        if contents.len() != file_size {
            return Err(StorageError::BufferLengthMismatch);
        }
        if file_size == 0 {
            return Ok(());
        }

        let mut remaining = file_size;
        let mut input_offset = 0usize;
        let mut cluster = self.find_root_file_cluster(short_name)?;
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
                let count = remaining.min(DEFAULT_SECTOR_SIZE);
                sector[..count].copy_from_slice(&contents[input_offset..input_offset + count]);
                self.write_sector(relative_lba, &sector)?;
                input_offset += count;
                remaining -= count;
            }
            if remaining > 0 {
                cluster = match self.read_fat_entry(cluster)? {
                    Fat32ClusterLink::Next(next) => next,
                    Fat32ClusterLink::EndOfChain => {
                        return Err(StorageError::Fat32ChainEndedEarly);
                    }
                    _ => return Err(StorageError::InvalidFat32Cluster),
                };
            }
        }
        Ok(())
    }

    fn find_root_file_cluster(&mut self, short_name: &[u8; 11]) -> Result<u32, StorageError> {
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
                let (entries, _) = sector.as_chunks::<32>();
                for entry in entries {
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
                        return Ok((high << 16) | low);
                    }
                }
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

    /// Write one logical sector relative to the mounted volume.
    pub fn write_sector(
        &mut self,
        relative_lba: u32,
        input: &[u8; DEFAULT_SECTOR_SIZE],
    ) -> Result<(), StorageError> {
        if relative_lba >= self.geometry.total_sectors {
            return Err(StorageError::OutOfRange);
        }
        let lba = self
            .volume_start_lba
            .checked_add(relative_lba as u64)
            .ok_or(StorageError::ArithmeticOverflow)?;
        self.device.write_blocks(lba, 1, input)
    }

    fn read_fat_entry_raw(&mut self, cluster: u32) -> Result<u32, StorageError> {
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
        let relative_lba = (self.geometry.reserved_sectors as u64)
            .checked_add(sector_index)
            .ok_or(StorageError::ArithmeticOverflow)?;
        let relative_lba = u32::try_from(relative_lba).map_err(|_| StorageError::OutOfRange)?;
        let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
        self.read_sector(relative_lba, &mut sector)?;
        let byte_offset = (offset % DEFAULT_SECTOR_SIZE as u64) as usize;
        Ok(u32::from_le_bytes([
            sector[byte_offset],
            sector[byte_offset + 1],
            sector[byte_offset + 2],
            sector[byte_offset + 3],
        ]))
    }

    fn write_fat_entry(&mut self, cluster: u32, value: u32) -> Result<(), StorageError> {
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
        let byte_offset = (offset % DEFAULT_SECTOR_SIZE as u64) as usize;

        // Keep every FAT copy consistent. The high reserved nibble is preserved.
        for copy in 0..self.geometry.fat_count as u64 {
            let relative_lba = (self.geometry.reserved_sectors as u64)
                .checked_add(copy * self.geometry.sectors_per_fat as u64)
                .and_then(|base| base.checked_add(sector_index))
                .ok_or(StorageError::ArithmeticOverflow)?;
            let relative_lba = u32::try_from(relative_lba).map_err(|_| StorageError::OutOfRange)?;
            let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
            self.read_sector(relative_lba, &mut sector)?;
            let previous = u32::from_le_bytes([
                sector[byte_offset],
                sector[byte_offset + 1],
                sector[byte_offset + 2],
                sector[byte_offset + 3],
            ]);
            let updated = (previous & 0xf000_0000) | (value & 0x0fff_ffff);
            sector[byte_offset..byte_offset + 4].copy_from_slice(&updated.to_le_bytes());
            self.write_sector(relative_lba, &sector)?;
        }
        Ok(())
    }

    fn find_free_cluster(&mut self, start: u32) -> Result<Option<u32>, StorageError> {
        let end = self
            .geometry
            .cluster_count
            .checked_add(2)
            .ok_or(StorageError::ArithmeticOverflow)?;
        for cluster in start.max(2)..end {
            if decode_fat32_cluster(self.read_fat_entry_raw(cluster)?) == Fat32ClusterLink::Free {
                return Ok(Some(cluster));
            }
        }
        Ok(None)
    }

    fn find_root_slot(&mut self, short_name: &[u8; 11]) -> Result<(u32, usize), StorageError> {
        let mut cluster = self.geometry.root_cluster;
        let mut visited = 0u32;
        let mut deleted_slot = None;
        loop {
            visited = visited
                .checked_add(1)
                .ok_or(StorageError::ArithmeticOverflow)?;
            if visited > self.geometry.cluster_count {
                return Err(StorageError::InvalidFat32Cluster);
            }

            let first_lba = fat32_cluster_lba(self.volume_start_lba, self.geometry, cluster)?;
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
                let (entries, _) = sector.as_chunks::<32>();
                for (index, entry) in entries.iter().enumerate() {
                    let location = (relative_lba, index * 32);
                    if entry[0] == 0x00 {
                        return Ok(deleted_slot.unwrap_or(location));
                    }
                    if entry[0] == 0xe5 {
                        if deleted_slot.is_none() {
                            deleted_slot = Some(location);
                        }
                        continue;
                    }
                    if entry[11] == 0x0f || entry[11] & 0x08 != 0 {
                        continue;
                    }
                    if &entry[..11] == short_name {
                        return Err(StorageError::DuplicateFileName);
                    }
                }
            }

            cluster = match self.read_fat_entry(cluster)? {
                Fat32ClusterLink::Next(next) => next,
                Fat32ClusterLink::EndOfChain => {
                    if let Some(location) = deleted_slot {
                        return Ok(location);
                    }
                    return self.append_root_directory_cluster(cluster);
                }
                _ => return Err(StorageError::InvalidFat32Cluster),
            };
        }
    }

    fn append_root_directory_cluster(
        &mut self,
        last_cluster: u32,
    ) -> Result<(u32, usize), StorageError> {
        let new_cluster = self.find_free_cluster(2)?.ok_or(StorageError::NoSpace)?;

        // Prepare the new directory cluster completely before linking it into
        // the root chain. An interrupted zero-fill can leak a cluster, but the
        // existing root directory remains reachable.
        self.write_fat_entry(new_cluster, 0x0fff_ffff)?;
        let first_lba = fat32_cluster_lba(self.volume_start_lba, self.geometry, new_cluster)?;
        for sector_index in 0..self.geometry.sectors_per_cluster as u32 {
            let lba = first_lba
                .checked_add(sector_index as u64)
                .ok_or(StorageError::ArithmeticOverflow)?;
            let relative_lba = u32::try_from(
                lba.checked_sub(self.volume_start_lba)
                    .ok_or(StorageError::OutOfRange)?,
            )
            .map_err(|_| StorageError::OutOfRange)?;
            self.write_sector(relative_lba, &[0; DEFAULT_SECTOR_SIZE])?;
        }
        self.write_fat_entry(last_cluster, new_cluster)?;

        let relative_lba = u32::try_from(
            first_lba
                .checked_sub(self.volume_start_lba)
                .ok_or(StorageError::OutOfRange)?,
        )
        .map_err(|_| StorageError::OutOfRange)?;
        Ok((relative_lba, 0))
    }

    /// Create a new file in the FAT32 root directory using an uppercase 8.3 name.
    ///
    /// Existing files are never overwritten. Data clusters are allocated and
    /// written before the directory entry is committed. Both FAT copies are
    /// updated. This is not a power-loss-atomic transaction; use it only on a
    /// disposable or inactive staging area while retaining a confirmed image.
    pub fn create_root_file(
        &mut self,
        short_name: &[u8; 11],
        contents: &[u8],
    ) -> Result<(), StorageError> {
        if !valid_short_name(short_name) {
            return Err(StorageError::InvalidShortFileName);
        }
        if contents.len() > u32::MAX as usize {
            return Err(StorageError::OutOfRange);
        }

        let (directory_lba, directory_offset) = self.find_root_slot(short_name)?;
        let cluster_bytes = (self.geometry.sectors_per_cluster as usize)
            .checked_mul(DEFAULT_SECTOR_SIZE)
            .ok_or(StorageError::ArithmeticOverflow)?;
        let required_clusters = contents.len().div_ceil(cluster_bytes);

        let mut first_cluster = 0u32;
        let mut previous_cluster = None;
        let mut scan_from = 2u32;
        let mut input_offset = 0usize;

        for _ in 0..required_clusters {
            let cluster = self
                .find_free_cluster(scan_from)?
                .ok_or(StorageError::NoSpace)?;
            scan_from = cluster
                .checked_add(1)
                .ok_or(StorageError::ArithmeticOverflow)?;

            // Mark the new cluster end-of-chain before linking it to its
            // predecessor. The directory entry remains the final commit step.
            self.write_fat_entry(cluster, 0x0fff_ffff)?;
            if let Some(previous) = previous_cluster {
                self.write_fat_entry(previous, cluster)?;
            } else {
                first_cluster = cluster;
            }

            let first_lba = fat32_cluster_lba(self.volume_start_lba, self.geometry, cluster)?;
            for sector_index in 0..self.geometry.sectors_per_cluster as u32 {
                let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
                let remaining = contents.len().saturating_sub(input_offset);
                let count = remaining.min(DEFAULT_SECTOR_SIZE);
                if count > 0 {
                    sector[..count].copy_from_slice(&contents[input_offset..input_offset + count]);
                    input_offset += count;
                }
                let lba = first_lba
                    .checked_add(sector_index as u64)
                    .ok_or(StorageError::ArithmeticOverflow)?;
                let relative_lba = u32::try_from(
                    lba.checked_sub(self.volume_start_lba)
                        .ok_or(StorageError::OutOfRange)?,
                )
                .map_err(|_| StorageError::OutOfRange)?;
                self.write_sector(relative_lba, &sector)?;
            }
            previous_cluster = Some(cluster);
        }

        let mut directory_sector = [0u8; DEFAULT_SECTOR_SIZE];
        self.read_sector(directory_lba, &mut directory_sector)?;
        let entry = &mut directory_sector[directory_offset..directory_offset + 32];
        entry.fill(0);
        entry[..11].copy_from_slice(short_name);
        entry[11] = 0x20;
        entry[20..22].copy_from_slice(&((first_cluster >> 16) as u16).to_le_bytes());
        entry[26..28].copy_from_slice(&(first_cluster as u16).to_le_bytes());
        entry[28..32].copy_from_slice(&(contents.len() as u32).to_le_bytes());
        self.write_sector(directory_lba, &directory_sector)?;
        Ok(())
    }

    /// Return the underlying block device.
    pub fn into_device(self) -> D {
        self.device
    }
}

fn valid_short_name(name: &[u8; 11]) -> bool {
    fn valid_field(field: &[u8]) -> bool {
        let mut padding_started = false;
        for byte in field {
            if *byte == b' ' {
                padding_started = true;
            } else if padding_started
                || !(byte.is_ascii_uppercase()
                    || byte.is_ascii_digit()
                    || b"!#$%&'()-@^_{}~".contains(byte))
            {
                return false;
            }
        }
        true
    }

    name[..8].iter().any(|byte| *byte != b' ') && valid_field(&name[..8]) && valid_field(&name[8..])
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
            lba: u64,
            blocks: u32,
            input: &[u8],
        ) -> Result<(), StorageError> {
            if blocks == 0 || input.len() != blocks as usize * DEFAULT_SECTOR_SIZE {
                return Err(StorageError::BufferLengthMismatch);
            }
            for index in 0..blocks as usize {
                let start = index * DEFAULT_SECTOR_SIZE;
                let mut sector = [0u8; DEFAULT_SECTOR_SIZE];
                sector.copy_from_slice(&input[start..start + DEFAULT_SECTOR_SIZE]);
                self.blocks.insert(lba + index as u64, sector);
            }
            Ok(())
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
        disk.put(544, fat);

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
    fn creates_a_root_file_and_reads_the_written_bytes_back() {
        let mut volume = Fat32Volume::mount(sample_disk(), 0).unwrap();
        volume
            .create_root_file(b"UPDATE  BIN", b"verified-update")
            .unwrap();

        let mut output = [0u8; 32];
        let length = volume.read_root_file(b"UPDATE  BIN", &mut output).unwrap();
        assert_eq!(length, b"verified-update".len());
        assert_eq!(&output[..length], b"verified-update");
        assert_eq!(volume.read_fat_entry(4), Ok(Fat32ClusterLink::EndOfChain));
    }

    #[test]
    fn refuses_to_overwrite_existing_root_file() {
        let mut volume = Fat32Volume::mount(sample_disk(), 0).unwrap();
        assert_eq!(
            volume.create_root_file(b"YVANO   EFI", b"replacement"),
            Err(StorageError::DuplicateFileName)
        );
    }

    #[test]
    fn rejects_invalid_short_file_names() {
        let mut volume = Fat32Volume::mount(sample_disk(), 0).unwrap();
        assert_eq!(
            volume.create_root_file(b"BAD NAMEBIN", b"x"),
            Err(StorageError::InvalidShortFileName)
        );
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
