//! Block-device contracts, GPT partition discovery and FAT32 BPB validation.

/// Standard logical sector size used by the first YVANO storage drivers.
pub const DEFAULT_SECTOR_SIZE: usize = 512;
/// Maximum number of GPT entries retained by the bounded kernel table.
pub const MAX_PARTITIONS: usize = 128;
const GPT_HEADER_MIN_SIZE: usize = 92;
const GPT_ENTRY_MIN_SIZE: u32 = 128;

/// Errors returned by storage parsers and block-device implementations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    /// Block size or device capacity is unsupported.
    InvalidGeometry,
    /// Buffer length does not match the exact block request.
    BufferLengthMismatch,
    /// Requested logical blocks extend past the device.
    OutOfRange,
    /// The block device is absent or not ready.
    DeviceNotReady,
    /// The block device reported a transfer or command error.
    DeviceIo,
    /// The device uses an unsupported interface or addressing mode.
    UnsupportedDevice,
    /// GPT signature is absent or invalid.
    InvalidGptSignature,
    /// GPT header fields or bounds are invalid.
    InvalidGptHeader,
    /// GPT header CRC does not match.
    InvalidGptHeaderCrc,
    /// GPT partition-entry-array CRC does not match.
    InvalidGptEntryCrc,
    /// GPT entry size is outside the supported bounds.
    UnsupportedGptEntrySize,
    /// GPT contains more entries than the bounded table can store.
    TooManyPartitions,
    /// A partition lies outside the usable GPT range.
    InvalidPartitionBounds,
    /// FAT32 boot sector is missing or malformed.
    InvalidFat32BootSector,
    /// FAT32 geometry is unsupported or describes another FAT variant.
    UnsupportedFat32Geometry,
    /// Arithmetic overflow occurred while validating disk metadata.
    ArithmeticOverflow,
    /// The MBR signature or partition table is invalid.
    InvalidMbr,
    /// MBR partition bounds or status byte is invalid.
    InvalidMbrPartition,
    /// Extended MBR partitions are not supported by the first parser.
    UnsupportedMbrPartitionType,
    /// FAT32 cluster number or entry encoding is invalid.
    InvalidFat32Cluster,
    /// Caller output buffer is smaller than the requested file.
    OutputBufferTooSmall,
    /// A file chain ended before its directory-declared size was read.
    Fat32ChainEndedEarly,
    /// The requested root-directory file does not exist.
    DirectoryEntryNotFound,
    /// The entry is a directory or otherwise unsupported.
    UnsupportedDirectoryEntry,
    /// A file with the requested 8.3 name already exists.
    DuplicateFileName,
    /// No free data clusters remain.
    NoSpace,
    /// The FAT32 root directory has no free entry.
    DirectoryFull,
    /// The supplied 11-byte 8.3 name is invalid.
    InvalidShortFileName,
}

/// Geometry advertised by a block device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockGeometry {
    /// Bytes in one logical block.
    pub block_size: u32,
    /// Number of addressable logical blocks.
    pub block_count: u64,
}

impl BlockGeometry {
    /// Validate geometry and return the byte length of a request.
    pub fn request_bytes(self, blocks: u32) -> Result<usize, StorageError> {
        if blocks == 0
            || self.block_size < 512
            || !self.block_size.is_power_of_two()
            || self.block_count == 0
        {
            return Err(StorageError::InvalidGeometry);
        }
        (self.block_size as usize)
            .checked_mul(blocks as usize)
            .ok_or(StorageError::ArithmeticOverflow)
    }
}

/// Minimal driver contract. Implementations must not return success until all
/// requested blocks have been transferred.
pub trait BlockDevice {
    /// Return the device's immutable geometry.
    fn geometry(&self) -> BlockGeometry;

    /// Read blocks beginning at logical block LBA.
    fn read_blocks(&mut self, lba: u64, blocks: u32, output: &mut [u8])
    -> Result<(), StorageError>;

    /// Write blocks beginning at logical block LBA.
    fn write_blocks(&mut self, lba: u64, blocks: u32, input: &[u8]) -> Result<(), StorageError>;
}

/// Validate and execute an exact block read.
pub fn read_exact<D: BlockDevice>(
    device: &mut D,
    lba: u64,
    blocks: u32,
    output: &mut [u8],
) -> Result<(), StorageError> {
    let geometry = device.geometry();
    let expected = geometry.request_bytes(blocks)?;
    if output.len() != expected {
        return Err(StorageError::BufferLengthMismatch);
    }
    let end = lba
        .checked_add(blocks as u64)
        .ok_or(StorageError::ArithmeticOverflow)?;
    if end > geometry.block_count {
        return Err(StorageError::OutOfRange);
    }
    device.read_blocks(lba, blocks, output)
}

/// Validate and execute an exact block write.
pub fn write_exact<D: BlockDevice>(
    device: &mut D,
    lba: u64,
    blocks: u32,
    input: &[u8],
) -> Result<(), StorageError> {
    let geometry = device.geometry();
    let expected = geometry.request_bytes(blocks)?;
    if input.len() != expected {
        return Err(StorageError::BufferLengthMismatch);
    }
    let end = lba
        .checked_add(blocks as u64)
        .ok_or(StorageError::ArithmeticOverflow)?;
    if end > geometry.block_count {
        return Err(StorageError::OutOfRange);
    }
    device.write_blocks(lba, blocks, input)
}

/// Parsed, CRC-validated GPT header fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GptHeader {
    /// Current header LBA (normally 1).
    pub current_lba: u64,
    /// Backup header LBA.
    pub backup_lba: u64,
    /// First usable partition LBA.
    pub first_usable_lba: u64,
    /// Last usable partition LBA.
    pub last_usable_lba: u64,
    /// Starting LBA of the partition-entry array.
    pub entries_lba: u64,
    /// Number of entries in the array.
    pub entry_count: u32,
    /// Bytes per entry.
    pub entry_size: u32,
    /// CRC-32 of the partition-entry array.
    pub entries_crc32: u32,
}

/// A validated GPT partition record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partition {
    /// GPT type GUID in on-disk byte order.
    pub type_guid: [u8; 16],
    /// GPT unique partition GUID in on-disk byte order.
    pub unique_guid: [u8; 16],
    /// First logical block, inclusive.
    pub first_lba: u64,
    /// Last logical block, inclusive.
    pub last_lba: u64,
    /// GPT attribute bits.
    pub attributes: u64,
}

/// Fixed-capacity GPT partition list suitable for a no-allocator kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GptTable {
    /// Retained partitions in on-disk order.
    pub entries: [Option<Partition>; MAX_PARTITIONS],
    /// Number of non-empty entries.
    pub len: usize,
}

impl GptTable {
    /// Create an empty table.
    pub const fn empty() -> Self {
        Self {
            entries: [None; MAX_PARTITIONS],
            len: 0,
        }
    }
}

/// Parse and CRC-validate the primary GPT header from logical block 1.
pub fn parse_gpt_header(sector: &[u8], device_blocks: u64) -> Result<GptHeader, StorageError> {
    if sector.len() < DEFAULT_SECTOR_SIZE || device_blocks < 3 {
        return Err(StorageError::InvalidGeometry);
    }
    if &sector[0..8] != b"EFI PART" {
        return Err(StorageError::InvalidGptSignature);
    }

    let revision = read_u32(sector, 8)?;
    let header_size = read_u32(sector, 12)? as usize;
    let stored_crc = read_u32(sector, 16)?;
    if revision < 0x0001_0000
        || !(GPT_HEADER_MIN_SIZE..=DEFAULT_SECTOR_SIZE).contains(&header_size)
        || read_u32(sector, 20)? != 0
    {
        return Err(StorageError::InvalidGptHeader);
    }

    let mut header_copy = [0u8; DEFAULT_SECTOR_SIZE];
    header_copy[..header_size].copy_from_slice(&sector[..header_size]);
    header_copy[16..20].fill(0);
    if crc32(&header_copy[..header_size]) != stored_crc {
        return Err(StorageError::InvalidGptHeaderCrc);
    }

    let header = GptHeader {
        current_lba: read_u64(sector, 24)?,
        backup_lba: read_u64(sector, 32)?,
        first_usable_lba: read_u64(sector, 40)?,
        last_usable_lba: read_u64(sector, 48)?,
        entries_lba: read_u64(sector, 72)?,
        entry_count: read_u32(sector, 80)?,
        entry_size: read_u32(sector, 84)?,
        entries_crc32: read_u32(sector, 88)?,
    };

    if header.current_lba != 1
        || header.backup_lba >= device_blocks
        || header.backup_lba == header.current_lba
        || header.first_usable_lba > header.last_usable_lba
        || header.last_usable_lba >= device_blocks
        || header.entries_lba < 2
        || header.entry_count == 0
    {
        return Err(StorageError::InvalidGptHeader);
    }
    if header.entry_count as usize > MAX_PARTITIONS {
        return Err(StorageError::TooManyPartitions);
    }
    if header.entry_size < GPT_ENTRY_MIN_SIZE
        || header.entry_size > DEFAULT_SECTOR_SIZE as u32
        || !header.entry_size.is_multiple_of(8)
    {
        return Err(StorageError::UnsupportedGptEntrySize);
    }

    let entry_bytes = (header.entry_count as u64)
        .checked_mul(header.entry_size as u64)
        .ok_or(StorageError::ArithmeticOverflow)?;
    let entry_blocks = entry_bytes
        .checked_add(DEFAULT_SECTOR_SIZE as u64 - 1)
        .ok_or(StorageError::ArithmeticOverflow)?
        / DEFAULT_SECTOR_SIZE as u64;
    let entries_end = header
        .entries_lba
        .checked_add(entry_blocks)
        .ok_or(StorageError::ArithmeticOverflow)?;
    if entries_end > device_blocks || entries_end > header.first_usable_lba {
        return Err(StorageError::InvalidGptHeader);
    }

    Ok(header)
}

/// Parse an already-read GPT entry array after verifying its CRC.
pub fn parse_gpt_entries(bytes: &[u8], header: GptHeader) -> Result<GptTable, StorageError> {
    let required = (header.entry_count as usize)
        .checked_mul(header.entry_size as usize)
        .ok_or(StorageError::ArithmeticOverflow)?;
    if bytes.len() < required {
        return Err(StorageError::BufferLengthMismatch);
    }
    if crc32(&bytes[..required]) != header.entries_crc32 {
        return Err(StorageError::InvalidGptEntryCrc);
    }

    let mut table = GptTable::empty();
    for index in 0..header.entry_count as usize {
        let offset = index
            .checked_mul(header.entry_size as usize)
            .ok_or(StorageError::ArithmeticOverflow)?;
        let entry = &bytes[offset..offset + header.entry_size as usize];
        if entry[..16].iter().all(|byte| *byte == 0) {
            continue;
        }

        let mut type_guid = [0u8; 16];
        let mut unique_guid = [0u8; 16];
        type_guid.copy_from_slice(&entry[..16]);
        unique_guid.copy_from_slice(&entry[16..32]);
        let first_lba = read_u64(entry, 32)?;
        let last_lba = read_u64(entry, 40)?;
        let attributes = read_u64(entry, 48)?;

        if first_lba > last_lba
            || first_lba < header.first_usable_lba
            || last_lba > header.last_usable_lba
        {
            return Err(StorageError::InvalidPartitionBounds);
        }
        table.entries[table.len] = Some(Partition {
            type_guid,
            unique_guid,
            first_lba,
            last_lba,
            attributes,
        });
        table.len += 1;
    }
    Ok(table)
}

/// A validated primary MBR partition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MbrPartition {
    /// Boot indicator (0x80 means active, 0 means inactive).
    pub bootable: bool,
    /// MBR partition type byte.
    pub partition_type: u8,
    /// First logical block, inclusive.
    pub first_lba: u32,
    /// Number of logical blocks.
    pub block_count: u32,
}

/// Four-entry primary MBR table. A protective MBR points to GPT metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MbrTable {
    /// Non-empty primary partitions in on-disk order.
    pub entries: [Option<MbrPartition>; 4],
    /// Number of non-empty primary entries.
    pub len: usize,
    /// True when a protective 0xEE entry indicates GPT.
    pub protective_gpt: bool,
}

/// Parse a legacy MBR and reject invalid or out-of-range primary partitions.
/// Extended partitions are reported as unsupported rather than partially parsed.
pub fn parse_mbr(sector: &[u8], device_blocks: u64) -> Result<MbrTable, StorageError> {
    if sector.len() < DEFAULT_SECTOR_SIZE || sector[510..512] != [0x55, 0xaa] || device_blocks < 2 {
        return Err(StorageError::InvalidMbr);
    }

    let mut table = MbrTable {
        entries: [None; 4],
        len: 0,
        protective_gpt: false,
    };

    for index in 0..4 {
        let offset = 446 + index * 16;
        let entry = &sector[offset..offset + 16];
        let status = entry[0];
        let partition_type = entry[4];
        let first_lba = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]);
        let block_count = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]);

        if partition_type == 0 && first_lba == 0 && block_count == 0 {
            continue;
        }
        if status != 0 && status != 0x80 {
            return Err(StorageError::InvalidMbrPartition);
        }
        if partition_type == 0 || block_count == 0 || first_lba == 0 {
            return Err(StorageError::InvalidMbrPartition);
        }
        if matches!(partition_type, 0x05 | 0x0f | 0x85) {
            return Err(StorageError::UnsupportedMbrPartitionType);
        }

        let end = (first_lba as u64)
            .checked_add(block_count as u64)
            .ok_or(StorageError::ArithmeticOverflow)?;
        if end > device_blocks {
            return Err(StorageError::InvalidMbrPartition);
        }

        if partition_type == 0xee {
            table.protective_gpt = true;
            continue;
        }

        let current = MbrPartition {
            bootable: status == 0x80,
            partition_type,
            first_lba,
            block_count,
        };
        for previous in table.entries.iter().flatten() {
            let previous_start = previous.first_lba as u64;
            let previous_end = previous_start + previous.block_count as u64;
            if (first_lba as u64) < previous_end && previous_start < end {
                return Err(StorageError::InvalidMbrPartition);
            }
        }
        table.entries[table.len] = Some(current);
        table.len += 1;
    }

    Ok(table)
}

/// Validated FAT32 volume geometry read from a BIOS Parameter Block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fat32Geometry {
    /// Bytes in each filesystem sector.
    pub bytes_per_sector: u16,
    /// Sectors in one allocation cluster.
    pub sectors_per_cluster: u8,
    /// Reserved sectors before the first FAT.
    pub reserved_sectors: u16,
    /// Number of FAT copies.
    pub fat_count: u8,
    /// Sectors in each FAT copy.
    pub sectors_per_fat: u32,
    /// Root directory's first cluster.
    pub root_cluster: u32,
    /// Total filesystem sectors.
    pub total_sectors: u32,
    /// First data sector relative to the volume.
    pub first_data_sector: u32,
    /// Number of addressable data clusters.
    pub cluster_count: u32,
}

/// Parse a FAT32 BPB. FAT12/16 and malformed/undersized volumes are rejected.
pub fn parse_fat32_bpb(sector: &[u8]) -> Result<Fat32Geometry, StorageError> {
    if sector.len() < DEFAULT_SECTOR_SIZE {
        return Err(StorageError::InvalidFat32BootSector);
    }

    let bytes_per_sector = read_u16(sector, 11)?;
    // The current BlockDevice contract uses 512-byte logical blocks. Larger
    // FAT sectors require a driver that advertises matching block geometry.
    if bytes_per_sector != DEFAULT_SECTOR_SIZE as u16
        || sector[bytes_per_sector as usize - 2..bytes_per_sector as usize] != [0x55, 0xaa]
    {
        return Err(StorageError::UnsupportedFat32Geometry);
    }
    let sectors_per_cluster = sector[13];
    let reserved_sectors = read_u16(sector, 14)?;
    let fat_count = sector[16];
    let root_entries = read_u16(sector, 17)?;
    let total_16 = read_u16(sector, 19)?;
    let fat_size_16 = read_u16(sector, 22)?;
    let total_32 = read_u32(sector, 32)?;
    let sectors_per_fat = read_u32(sector, 36)?;
    let root_cluster = read_u32(sector, 44)?;
    let total_sectors = if total_16 != 0 {
        total_16 as u32
    } else {
        total_32
    };

    if !matches!(bytes_per_sector, 512 | 1024 | 2048 | 4096)
        || sectors_per_cluster == 0
        || !sectors_per_cluster.is_power_of_two()
        || sectors_per_cluster > 128
        || reserved_sectors == 0
        || !(fat_count == 1 || fat_count == 2)
        || root_entries != 0
        || fat_size_16 != 0
        || sectors_per_fat == 0
        || total_sectors == 0
        || !(2..0x0fff_fff7).contains(&root_cluster)
    {
        return Err(StorageError::UnsupportedFat32Geometry);
    }

    let fats_sectors = (fat_count as u32)
        .checked_mul(sectors_per_fat)
        .ok_or(StorageError::ArithmeticOverflow)?;
    let first_data_sector = (reserved_sectors as u32)
        .checked_add(fats_sectors)
        .ok_or(StorageError::ArithmeticOverflow)?;
    if first_data_sector >= total_sectors {
        return Err(StorageError::InvalidFat32BootSector);
    }
    let cluster_count = (total_sectors - first_data_sector) / sectors_per_cluster as u32;
    if !(65_525..0x0fff_fff5).contains(&cluster_count) || root_cluster - 2 >= cluster_count {
        return Err(StorageError::UnsupportedFat32Geometry);
    }

    Ok(Fat32Geometry {
        bytes_per_sector,
        sectors_per_cluster,
        reserved_sectors,
        fat_count,
        sectors_per_fat,
        root_cluster,
        total_sectors,
        first_data_sector,
        cluster_count,
    })
}

/// Interpreted FAT32 cluster-chain entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fat32ClusterLink {
    /// Cluster is free.
    Free,
    /// Next cluster in the file or directory chain.
    Next(u32),
    /// Reserved cluster marker.
    Reserved,
    /// Bad cluster marker.
    Bad,
    /// End-of-chain marker.
    EndOfChain,
}

/// Decode a raw FAT32 entry using its low 28 bits.
pub fn decode_fat32_cluster(value: u32) -> Fat32ClusterLink {
    match value & 0x0fff_ffff {
        0 => Fat32ClusterLink::Free,
        1 | 0x0fff_fff0..=0x0fff_fff6 => Fat32ClusterLink::Reserved,
        0x0fff_fff7 => Fat32ClusterLink::Bad,
        0x0fff_fff8..=0x0fff_ffff => Fat32ClusterLink::EndOfChain,
        next => Fat32ClusterLink::Next(next),
    }
}

/// Convert a data-cluster number to its first logical block.
pub fn fat32_cluster_lba(
    volume_start_lba: u64,
    geometry: Fat32Geometry,
    cluster: u32,
) -> Result<u64, StorageError> {
    if cluster < 2 || cluster - 2 >= geometry.cluster_count {
        return Err(StorageError::InvalidFat32Cluster);
    }
    let relative = (cluster - 2)
        .checked_mul(geometry.sectors_per_cluster as u32)
        .and_then(|value| value.checked_add(geometry.first_data_sector))
        .ok_or(StorageError::ArithmeticOverflow)?;
    volume_start_lba
        .checked_add(relative as u64)
        .ok_or(StorageError::ArithmeticOverflow)
}

/// Locate the sector and byte offset of a FAT32 cluster entry.
pub fn fat32_entry_location(
    volume_start_lba: u64,
    geometry: Fat32Geometry,
    cluster: u32,
) -> Result<(u64, usize), StorageError> {
    if cluster < 2 || cluster - 2 >= geometry.cluster_count {
        return Err(StorageError::InvalidFat32Cluster);
    }
    let fat_bytes = (cluster as u64)
        .checked_mul(4)
        .ok_or(StorageError::ArithmeticOverflow)?;
    let sector_index = fat_bytes / geometry.bytes_per_sector as u64;
    let byte_offset = (fat_bytes % geometry.bytes_per_sector as u64) as usize;
    if sector_index >= geometry.sectors_per_fat as u64 {
        return Err(StorageError::InvalidFat32Cluster);
    }
    let fat_start = volume_start_lba
        .checked_add(geometry.reserved_sectors as u64)
        .ok_or(StorageError::ArithmeticOverflow)?;
    let sector_lba = fat_start
        .checked_add(sector_index)
        .ok_or(StorageError::ArithmeticOverflow)?;
    Ok((sector_lba, byte_offset))
}

/// IEEE CRC-32 used by GPT headers and entry arrays.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, StorageError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(StorageError::InvalidGptHeader)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, StorageError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(StorageError::InvalidGptHeader)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, StorageError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(StorageError::InvalidGptHeader)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_ieee_vector() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn rejects_out_of_range_block_read_before_driver_call() {
        struct MemoryDisk;
        impl BlockDevice for MemoryDisk {
            fn geometry(&self) -> BlockGeometry {
                BlockGeometry {
                    block_size: 512,
                    block_count: 8,
                }
            }
            fn read_blocks(&mut self, _: u64, _: u32, _: &mut [u8]) -> Result<(), StorageError> {
                panic!("out-of-range request must not reach the driver");
            }
            fn write_blocks(&mut self, _: u64, _: u32, _: &[u8]) -> Result<(), StorageError> {
                panic!("out-of-range request must not reach the driver");
            }
        }
        let mut disk = MemoryDisk;
        assert_eq!(
            read_exact(&mut disk, 7, 2, &mut [0; 1024]),
            Err(StorageError::OutOfRange)
        );
    }

    #[test]
    fn parses_mbr_and_rejects_out_of_range_partitions() {
        let mut sector = [0u8; 512];
        sector[510] = 0x55;
        sector[511] = 0xaa;
        sector[446 + 4] = 0x0c;
        sector[446 + 8..446 + 12].copy_from_slice(&2048u32.to_le_bytes());
        sector[446 + 12..446 + 16].copy_from_slice(&4096u32.to_le_bytes());
        let parsed = parse_mbr(&sector, 8192).unwrap();
        assert_eq!(parsed.len, 1);
        assert_eq!(parsed.entries[0].unwrap().first_lba, 2048);

        assert_eq!(
            parse_mbr(&sector, 3000),
            Err(StorageError::InvalidMbrPartition)
        );
    }

    #[test]
    fn decodes_fat32_cluster_markers() {
        assert_eq!(decode_fat32_cluster(0), Fat32ClusterLink::Free);
        assert_eq!(decode_fat32_cluster(0x0fff_fff7), Fat32ClusterLink::Bad);
        assert_eq!(
            decode_fat32_cluster(0x0fff_ffff),
            Fat32ClusterLink::EndOfChain
        );
        assert_eq!(decode_fat32_cluster(17), Fat32ClusterLink::Next(17));
    }

    #[test]
    fn validates_gpt_header_and_partition_array_crc() {
        let mut entries = [0u8; 128];
        entries[..16].fill(0x11);
        entries[16..32].fill(0x22);
        entries[32..40].copy_from_slice(&40u64.to_le_bytes());
        entries[40..48].copy_from_slice(&100u64.to_le_bytes());
        let entries_crc = crc32(&entries);

        let mut header = [0u8; 512];
        header[..8].copy_from_slice(b"EFI PART");
        header[8..12].copy_from_slice(&0x0001_0000u32.to_le_bytes());
        header[12..16].copy_from_slice(&92u32.to_le_bytes());
        header[24..32].copy_from_slice(&1u64.to_le_bytes());
        header[32..40].copy_from_slice(&999u64.to_le_bytes());
        header[40..48].copy_from_slice(&34u64.to_le_bytes());
        header[48..56].copy_from_slice(&966u64.to_le_bytes());
        header[72..80].copy_from_slice(&2u64.to_le_bytes());
        header[80..84].copy_from_slice(&1u32.to_le_bytes());
        header[84..88].copy_from_slice(&128u32.to_le_bytes());
        header[88..92].copy_from_slice(&entries_crc.to_le_bytes());
        let header_crc = crc32(&header[..92]);
        header[16..20].copy_from_slice(&header_crc.to_le_bytes());

        let parsed = parse_gpt_header(&header, 1000).unwrap();
        let table = parse_gpt_entries(&entries, parsed).unwrap();
        assert_eq!(table.len, 1);
        assert_eq!(table.entries[0].unwrap().first_lba, 40);

        header[48] ^= 1;
        assert_eq!(
            parse_gpt_header(&header, 1000),
            Err(StorageError::InvalidGptHeaderCrc)
        );
    }

    #[test]
    fn validates_fat32_geometry_and_cluster_locations() {
        let mut sector = [0u8; 512];
        sector[11..13].copy_from_slice(&512u16.to_le_bytes());
        sector[13] = 1;
        sector[14..16].copy_from_slice(&32u16.to_le_bytes());
        sector[16] = 2;
        sector[17..19].copy_from_slice(&0u16.to_le_bytes());
        sector[19..21].copy_from_slice(&0u16.to_le_bytes());
        sector[22..24].copy_from_slice(&0u16.to_le_bytes());
        sector[32..36].copy_from_slice(&131_072u32.to_le_bytes());
        sector[36..40].copy_from_slice(&512u32.to_le_bytes());
        sector[44..48].copy_from_slice(&2u32.to_le_bytes());
        sector[510..512].copy_from_slice(&[0x55, 0xaa]);

        let geometry = parse_fat32_bpb(&sector).unwrap();
        assert_eq!(geometry.bytes_per_sector, 512);
        assert_eq!(geometry.cluster_count, 130_016);
        assert_eq!(fat32_cluster_lba(2048, geometry, 2), Ok(2048 + 1056));
        assert_eq!(
            fat32_cluster_lba(2048, geometry, 1),
            Err(StorageError::InvalidFat32Cluster)
        );
        assert_eq!(fat32_entry_location(2048, geometry, 2), Ok((2080, 8)));
    }

    #[test]
    fn rejects_non_fat32_boot_sector() {
        let mut sector = [0u8; 512];
        sector[510] = 0x55;
        sector[511] = 0xaa;
        assert_eq!(
            parse_fat32_bpb(&sector),
            Err(StorageError::UnsupportedFat32Geometry)
        );
    }
}
