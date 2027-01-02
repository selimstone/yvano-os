//! Bounded ACPI table parsing used by the early Hardware Core.
//!
//! This module validates table signatures, lengths and checksums before kernel
//! code trusts addresses found inside firmware-provided structures. It does not
//! execute AML or initialize interrupt/power-management hardware.

/// ACPI Root System Description Pointer v1 fixed size.
pub const RSDP_V1_SIZE: usize = 20;
/// ACPI 2.0+ Root System Description Pointer fixed size.
pub const RSDP_V2_SIZE: usize = 36;
/// Common ACPI System Description Table header size.
pub const SDT_HEADER_SIZE: usize = 36;
/// Fixed header size of the MCFG table including its reserved field.
pub const MCFG_HEADER_SIZE: usize = 44;
/// Maximum ACPI table length accepted by the early parser.
pub const MAX_ACPI_TABLE_SIZE: usize = 1024 * 1024;
/// Maximum MCFG regions retained by the bounded early inventory.
pub const MAX_MCFG_REGIONS: usize = 16;
/// Maximum root-table pointers retained while searching for known tables.
pub const MAX_ROOT_TABLE_ENTRIES: usize = 256;

/// Errors returned when firmware-provided ACPI data is malformed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiError {
    /// The input does not contain the minimum structure size.
    BufferTooSmall,
    /// The RSDP signature is not valid.
    InvalidRsdpSignature,
    /// An ACPI checksum did not sum to zero.
    InvalidChecksum,
    /// The RSDP length or revision is not supported.
    InvalidRsdpLength,
    /// The SDT signature is not the expected value.
    InvalidTableSignature,
    /// An SDT length is malformed or exceeds the parser limit.
    InvalidTableLength,
    /// An RSDT/XSDT entry array is malformed.
    InvalidRootTable,
    /// The root table contains too many pointers for the bounded parser.
    TooManyRootEntries,
    /// The MCFG reserved fields are not zero.
    InvalidReservedField,
    /// An MCFG region has invalid alignment, bus bounds or address range.
    InvalidEcamRegion,
    /// Two MCFG regions overlap in the same segment or physical address space.
    OverlappingEcamRegions,
    /// More MCFG regions exist than the fixed inventory can retain.
    TooManyMcfgRegions,
    /// A MADT subtable has an invalid type-specific or generic length.
    InvalidMadtEntry,
    /// A checked address calculation overflowed.
    AddressOverflow,
}

/// Parsed and checksum-validated RSDP fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RsdpInfo {
    /// ACPI revision declared by firmware.
    pub revision: u8,
    /// Physical address of the legacy RSDT, if supplied.
    pub rsdt_address: u32,
    /// Physical address of the extended XSDT, if supplied.
    pub xsdt_address: u64,
    /// Declared RSDP byte length.
    pub length: u32,
}

impl RsdpInfo {
    /// Select the XSDT for ACPI 2.0+ when present, otherwise the RSDT.
    pub const fn root_table_address(self) -> Option<u64> {
        if self.revision >= 2 && self.xsdt_address != 0 {
            Some(self.xsdt_address)
        } else if self.rsdt_address != 0 {
            Some(self.rsdt_address as u64)
        } else {
            None
        }
    }

    /// Return the expected root signature for the selected pointer.
    pub const fn root_signature(self) -> &'static [u8; 4] {
        if self.revision >= 2 && self.xsdt_address != 0 {
            b"XSDT"
        } else {
            b"RSDT"
        }
    }
}

/// Validate and parse an ACPI RSDP byte sequence.
pub fn parse_rsdp(bytes: &[u8]) -> Result<RsdpInfo, AcpiError> {
    if bytes.len() < RSDP_V1_SIZE {
        return Err(AcpiError::BufferTooSmall);
    }
    if &bytes[..8] != b"RSD PTR " {
        return Err(AcpiError::InvalidRsdpSignature);
    }
    if checksum(&bytes[..RSDP_V1_SIZE]) != 0 {
        return Err(AcpiError::InvalidChecksum);
    }

    let revision = bytes[15];
    let rsdt_address = read_u32(bytes, 16)?;

    if revision < 2 {
        return Ok(RsdpInfo {
            revision,
            rsdt_address,
            xsdt_address: 0,
            length: RSDP_V1_SIZE as u32,
        });
    }

    if bytes.len() < RSDP_V2_SIZE {
        return Err(AcpiError::BufferTooSmall);
    }
    let length = read_u32(bytes, 20)?;
    let length_usize = length as usize;
    if !(RSDP_V2_SIZE..=4096).contains(&length_usize) || length_usize > bytes.len() {
        return Err(AcpiError::InvalidRsdpLength);
    }
    if checksum(&bytes[..length_usize]) != 0 {
        return Err(AcpiError::InvalidChecksum);
    }

    let xsdt_address = read_u64(bytes, 24)?;
    if rsdt_address == 0 && xsdt_address == 0 {
        return Err(AcpiError::InvalidRsdpLength);
    }

    Ok(RsdpInfo {
        revision,
        rsdt_address,
        xsdt_address,
        length,
    })
}

/// Common, checksum-validated ACPI SDT header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdtHeader {
    /// Four-byte table signature.
    pub signature: [u8; 4],
    /// Total byte length, including the header.
    pub length: u32,
    /// Table revision.
    pub revision: u8,
}

/// Validate an entire ACPI SDT and return its common header.
pub fn parse_sdt(bytes: &[u8]) -> Result<SdtHeader, AcpiError> {
    if bytes.len() < SDT_HEADER_SIZE {
        return Err(AcpiError::BufferTooSmall);
    }
    let length = read_u32(bytes, 4)?;
    let length_usize = length as usize;
    if !(SDT_HEADER_SIZE..=MAX_ACPI_TABLE_SIZE).contains(&length_usize)
        || length_usize > bytes.len()
    {
        return Err(AcpiError::InvalidTableLength);
    }
    if checksum(&bytes[..length_usize]) != 0 {
        return Err(AcpiError::InvalidChecksum);
    }

    Ok(SdtHeader {
        signature: [bytes[0], bytes[1], bytes[2], bytes[3]],
        length,
        revision: bytes[8],
    })
}

/// Validated root-table entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootTable {
    /// Signature, either RSDT or XSDT.
    pub signature: [u8; 4],
    addresses: [u64; MAX_ROOT_TABLE_ENTRIES],
    len: usize,
}

impl RootTable {
    /// Number of root-table addresses.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True if the root table has no entries.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return a root-table address by index.
    pub fn address(&self, index: usize) -> Option<u64> {
        self.addresses
            .get(index)
            .copied()
            .filter(|address| *address != 0)
    }
}

/// Parse an already-read and checksum-valid RSDT or XSDT.
pub fn parse_root_table(bytes: &[u8]) -> Result<RootTable, AcpiError> {
    let header = parse_sdt(bytes)?;
    let entry_size = match &header.signature {
        b"RSDT" => 4,
        b"XSDT" => 8,
        _ => return Err(AcpiError::InvalidRootTable),
    };
    let payload_length = header.length as usize - SDT_HEADER_SIZE;
    if !payload_length.is_multiple_of(entry_size) {
        return Err(AcpiError::InvalidRootTable);
    }
    let count = payload_length / entry_size;
    if count > MAX_ROOT_TABLE_ENTRIES {
        return Err(AcpiError::TooManyRootEntries);
    }

    let mut table = RootTable {
        signature: header.signature,
        addresses: [0; MAX_ROOT_TABLE_ENTRIES],
        len: count,
    };
    for (index, address) in table.addresses.iter_mut().take(count).enumerate() {
        let offset = SDT_HEADER_SIZE + index * entry_size;
        *address = if entry_size == 8 {
            read_u64(bytes, offset)?
        } else {
            read_u32(bytes, offset)? as u64
        };
    }
    Ok(table)
}

/// One PCIe Enhanced Configuration Access Mechanism aperture from ACPI MCFG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EcamRegion {
    /// Physical base address of this region's first bus.
    pub base_address: u64,
    /// PCI segment group number.
    pub segment_group: u16,
    /// First bus number included in this region.
    pub start_bus: u8,
    /// Last bus number included in this region.
    pub end_bus: u8,
}

impl EcamRegion {
    /// Compute the physical configuration-space address for one PCI function.
    ///
    /// register_offset must be an aligned 32-bit register within the 4 KiB
    /// PCIe extended configuration-space page.
    pub fn config_address(
        self,
        bus: u8,
        device: u8,
        function: u8,
        register_offset: u16,
    ) -> Option<u64> {
        if self.base_address == 0
            || !self.base_address.is_multiple_of(1 << 20)
            || bus < self.start_bus
            || bus > self.end_bus
            || device >= 32
            || function >= 8
            || register_offset > 0x0ffc
            || !register_offset.is_multiple_of(4)
        {
            return None;
        }

        let bus_offset = (bus - self.start_bus) as u64 * (1 << 20);
        let device_offset = device as u64 * (1 << 15);
        let function_offset = function as u64 * (1 << 12);
        self.base_address
            .checked_add(bus_offset)?
            .checked_add(device_offset)?
            .checked_add(function_offset)?
            .checked_add(register_offset as u64)
    }

    /// Number of buses described by this region.
    pub const fn bus_count(self) -> u16 {
        self.end_bus as u16 - self.start_bus as u16 + 1
    }
}

/// Bounded list of MCFG ECAM regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McfgInfo {
    regions: [Option<EcamRegion>; MAX_MCFG_REGIONS],
    len: usize,
}

impl McfgInfo {
    /// Create an empty ECAM region list.
    pub const fn empty() -> Self {
        Self {
            regions: [None; MAX_MCFG_REGIONS],
            len: 0,
        }
    }

    /// Number of validated ECAM regions.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True if no ECAM regions were declared.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Get a validated ECAM region by index.
    pub fn region(&self, index: usize) -> Option<EcamRegion> {
        self.regions.get(index).copied().flatten()
    }

    /// Add one region while enforcing fixed bounds and overlap checks.
    pub fn push(&mut self, region: EcamRegion) -> Result<(), AcpiError> {
        validate_ecam_region(region)?;
        if self.len == MAX_MCFG_REGIONS {
            return Err(AcpiError::TooManyMcfgRegions);
        }

        let new_start = region.base_address;
        let new_end = ecam_region_end(region)?;
        for existing in self.regions[..self.len].iter().flatten().copied() {
            if existing.segment_group == region.segment_group
                && ranges_overlap(
                    existing.start_bus as u16,
                    existing.end_bus as u16,
                    region.start_bus as u16,
                    region.end_bus as u16,
                )
            {
                return Err(AcpiError::OverlappingEcamRegions);
            }

            let old_start = existing.base_address;
            let old_end = ecam_region_end(existing)?;
            if ranges_overlap_u64(old_start, old_end, new_start, new_end) {
                return Err(AcpiError::OverlappingEcamRegions);
            }
        }

        self.regions[self.len] = Some(region);
        self.len += 1;
        Ok(())
    }
}

/// Parse a checksum-valid MCFG table into a bounded ECAM region list.
pub fn parse_mcfg(bytes: &[u8]) -> Result<McfgInfo, AcpiError> {
    let header = parse_sdt(bytes)?;
    if &header.signature != b"MCFG" {
        return Err(AcpiError::InvalidTableSignature);
    }
    if (header.length as usize) < MCFG_HEADER_SIZE {
        return Err(AcpiError::InvalidTableLength);
    }
    if bytes[36..44].iter().any(|byte| *byte != 0) {
        return Err(AcpiError::InvalidReservedField);
    }

    let entries_length = header.length as usize - MCFG_HEADER_SIZE;
    if !entries_length.is_multiple_of(16) {
        return Err(AcpiError::InvalidTableLength);
    }
    let count = entries_length / 16;
    if count > MAX_MCFG_REGIONS {
        return Err(AcpiError::TooManyMcfgRegions);
    }

    let mut info = McfgInfo::empty();
    for index in 0..count {
        let offset = MCFG_HEADER_SIZE + index * 16;
        let base_address = read_u64(bytes, offset)?;
        let segment_group = read_u16(bytes, offset + 8)?;
        let start_bus = bytes[offset + 10];
        let end_bus = bytes[offset + 11];
        if bytes[offset + 12..offset + 16]
            .iter()
            .any(|byte| *byte != 0)
        {
            return Err(AcpiError::InvalidReservedField);
        }

        info.push(EcamRegion {
            base_address,
            segment_group,
            start_bus,
            end_bus,
        })?;
    }

    Ok(info)
}

/// Counts and address information parsed from the ACPI MADT table.
///
/// This is inventory metadata only. The kernel does not enable APICs or route
/// interrupts as part of this early discovery stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadtInfo {
    /// Local APIC MMIO base address.
    pub local_apic_address: u32,
    /// Fixed MADT flags.
    pub flags: u32,
    /// Processor Local APIC records.
    pub local_apic_count: u16,
    /// I/O APIC records.
    pub io_apic_count: u16,
    /// Interrupt source override records.
    pub interrupt_override_count: u16,
    /// Processor x2APIC records.
    pub x2apic_count: u16,
    /// Unknown MADT record types retained as a count.
    pub unknown_entry_count: u16,
}

/// Parse MADT records after validating the enclosing ACPI table checksum.
pub fn parse_madt(bytes: &[u8]) -> Result<MadtInfo, AcpiError> {
    let header = parse_sdt(bytes)?;
    if &header.signature != b"APIC" {
        return Err(AcpiError::InvalidTableSignature);
    }
    if (header.length as usize) < 44 {
        return Err(AcpiError::InvalidTableLength);
    }

    let mut info = MadtInfo {
        local_apic_address: read_u32(bytes, 36)?,
        flags: read_u32(bytes, 40)?,
        local_apic_count: 0,
        io_apic_count: 0,
        interrupt_override_count: 0,
        x2apic_count: 0,
        unknown_entry_count: 0,
    };

    let mut offset = 44usize;
    let table_end = header.length as usize;
    while offset < table_end {
        if table_end - offset < 2 {
            return Err(AcpiError::InvalidMadtEntry);
        }
        let entry_type = bytes[offset];
        let entry_length = bytes[offset + 1] as usize;
        if entry_length < 2 || entry_length > table_end - offset {
            return Err(AcpiError::InvalidMadtEntry);
        }

        match entry_type {
            0 => {
                if entry_length < 8 {
                    return Err(AcpiError::InvalidMadtEntry);
                }
                info.local_apic_count = info.local_apic_count.saturating_add(1);
            }
            1 => {
                if entry_length < 12 {
                    return Err(AcpiError::InvalidMadtEntry);
                }
                info.io_apic_count = info.io_apic_count.saturating_add(1);
            }
            2 => {
                if entry_length < 10 {
                    return Err(AcpiError::InvalidMadtEntry);
                }
                info.interrupt_override_count = info.interrupt_override_count.saturating_add(1);
            }
            9 => {
                if entry_length < 16 {
                    return Err(AcpiError::InvalidMadtEntry);
                }
                info.x2apic_count = info.x2apic_count.saturating_add(1);
            }
            _ => info.unknown_entry_count = info.unknown_entry_count.saturating_add(1),
        }
        offset += entry_length;
    }

    Ok(info)
}

/// Compute an ACPI checksum over a byte sequence.
pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte))
}

fn validate_ecam_region(region: EcamRegion) -> Result<(), AcpiError> {
    if region.base_address == 0
        || !region.base_address.is_multiple_of(1 << 20)
        || region.start_bus > region.end_bus
    {
        return Err(AcpiError::InvalidEcamRegion);
    }
    let _ = ecam_region_end(region)?;
    Ok(())
}

fn ecam_region_end(region: EcamRegion) -> Result<u64, AcpiError> {
    let bytes = (region.bus_count() as u64)
        .checked_mul(1 << 20)
        .ok_or(AcpiError::AddressOverflow)?;
    region
        .base_address
        .checked_add(bytes)
        .ok_or(AcpiError::AddressOverflow)
}

fn ranges_overlap(a_start: u16, a_end: u16, b_start: u16, b_end: u16) -> bool {
    a_start <= b_end && b_start <= a_end
}

fn ranges_overlap_u64(a_start: u64, a_end: u64, b_start: u64, b_end: u64) -> bool {
    a_start < b_end && b_start < a_end
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, AcpiError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(AcpiError::BufferTooSmall)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, AcpiError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(AcpiError::BufferTooSmall)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, AcpiError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(AcpiError::BufferTooSmall)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checksum_fix(bytes: &mut [u8], checksum_offset: usize) {
        bytes[checksum_offset] = 0;
        let sum = checksum(bytes);
        bytes[checksum_offset] = 0u8.wrapping_sub(sum);
    }

    fn make_sdt(signature: &[u8; 4], total_length: usize) -> std::vec::Vec<u8> {
        let mut bytes = std::vec![0u8; total_length];
        bytes[..4].copy_from_slice(signature);
        bytes[4..8].copy_from_slice(&(total_length as u32).to_le_bytes());
        bytes[8] = 1;
        checksum_fix(&mut bytes, 9);
        bytes
    }

    fn make_rsdp_v2() -> std::vec::Vec<u8> {
        let mut bytes = std::vec![0u8; RSDP_V2_SIZE];
        bytes[..8].copy_from_slice(b"RSD PTR ");
        bytes[15] = 2;
        bytes[16..20].copy_from_slice(&0x1234_5000u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&(RSDP_V2_SIZE as u32).to_le_bytes());
        bytes[24..32].copy_from_slice(&0x0000_0001_1234_0000u64.to_le_bytes());
        checksum_fix(&mut bytes[..20], 8);
        checksum_fix(&mut bytes, 32);
        bytes
    }

    fn make_mcfg(regions: &[EcamRegion]) -> std::vec::Vec<u8> {
        let length = MCFG_HEADER_SIZE + regions.len() * 16;
        let mut bytes = make_sdt(b"MCFG", length);
        for (index, region) in regions.iter().enumerate() {
            let offset = MCFG_HEADER_SIZE + index * 16;
            bytes[offset..offset + 8].copy_from_slice(&region.base_address.to_le_bytes());
            bytes[offset + 8..offset + 10].copy_from_slice(&region.segment_group.to_le_bytes());
            bytes[offset + 10] = region.start_bus;
            bytes[offset + 11] = region.end_bus;
        }
        checksum_fix(&mut bytes, 9);
        bytes
    }

    #[test]
    fn parses_and_selects_xsdt_from_valid_rsdp_v2() {
        let rsdp = make_rsdp_v2();
        let parsed = parse_rsdp(&rsdp).unwrap();
        assert_eq!(parsed.revision, 2);
        assert_eq!(parsed.root_table_address(), Some(0x0000_0001_1234_0000));
        assert_eq!(parsed.root_signature(), b"XSDT");
    }

    #[test]
    fn rejects_bad_rsdp_and_sdt_checksums() {
        let mut rsdp = make_rsdp_v2();
        rsdp[10] ^= 0x80;
        assert_eq!(parse_rsdp(&rsdp), Err(AcpiError::InvalidChecksum));

        let mut table = make_sdt(b"TEST", 36);
        table[10] ^= 1;
        assert_eq!(parse_sdt(&table), Err(AcpiError::InvalidChecksum));
    }

    #[test]
    fn parses_xsdt_entries_without_trusting_alignment_or_size() {
        let mut xsdt = make_sdt(b"XSDT", 52);
        xsdt[36..44].copy_from_slice(&0x1234_0000u64.to_le_bytes());
        checksum_fix(&mut xsdt, 9);
        let table = parse_root_table(&xsdt).unwrap();
        assert_eq!(table.signature, *b"XSDT");
        assert_eq!(table.len(), 2);
        assert_eq!(table.address(0), Some(0x1234_0000));
    }

    #[test]
    fn mcfg_regions_compute_ecam_addresses_and_reject_out_of_range_access() {
        let region = EcamRegion {
            base_address: 0xe000_0000,
            segment_group: 0,
            start_bus: 0,
            end_bus: 0xff,
        };
        let mcfg = parse_mcfg(&make_mcfg(&[region])).unwrap();
        assert_eq!(mcfg.len(), 1);
        assert_eq!(
            mcfg.region(0).unwrap().config_address(0, 0, 0, 0),
            Some(0xe000_0000)
        );
        assert_eq!(
            region.config_address(1, 2, 3, 0x10),
            Some(0xe000_0000 + (1 << 20) + (2 << 15) + (3 << 12) + 0x10)
        );
        assert_eq!(region.config_address(0xff, 32, 0, 0), None);
        assert_eq!(region.config_address(0xff, 0, 0, 0x1000), None);
        assert_eq!(region.config_address(0xff, 0, 0, 3), None);
    }

    #[test]
    fn mcfg_parser_rejects_overlap_and_bad_alignment() {
        let first = EcamRegion {
            base_address: 0xe000_0000,
            segment_group: 0,
            start_bus: 0,
            end_bus: 0x7f,
        };
        let second = EcamRegion {
            base_address: 0xe800_0000,
            segment_group: 0,
            start_bus: 0x40,
            end_bus: 0xff,
        };
        assert_eq!(
            parse_mcfg(&make_mcfg(&[first, second])),
            Err(AcpiError::OverlappingEcamRegions)
        );

        let bad_alignment = EcamRegion {
            base_address: 0xe000_1000,
            ..first
        };
        assert_eq!(
            parse_mcfg(&make_mcfg(&[bad_alignment])),
            Err(AcpiError::InvalidEcamRegion)
        );
    }

    #[test]
    fn parses_madt_counts_and_rejects_malformed_subtables() {
        let mut madt = make_sdt(b"APIC", 44 + 8 + 12 + 10);
        madt[36..40].copy_from_slice(&0xfee0_0000u32.to_le_bytes());
        let mut offset = 44;
        madt[offset] = 0;
        madt[offset + 1] = 8;
        offset += 8;
        madt[offset] = 1;
        madt[offset + 1] = 12;
        offset += 12;
        madt[offset] = 2;
        madt[offset + 1] = 10;
        checksum_fix(&mut madt, 9);

        let info = parse_madt(&madt).unwrap();
        assert_eq!(info.local_apic_address, 0xfee0_0000);
        assert_eq!(info.local_apic_count, 1);
        assert_eq!(info.io_apic_count, 1);
        assert_eq!(info.interrupt_override_count, 1);

        let mut bad = madt;
        bad[45] = 0;
        checksum_fix(&mut bad, 9);
        assert_eq!(parse_madt(&bad), Err(AcpiError::InvalidMadtEntry));
    }
}
