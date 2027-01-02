//! Version policy and explicit update transaction state machine.

/// Three-component semantic version used by the first stable update channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Major version.
    pub major: u32,
    /// Minor version.
    pub minor: u32,
    /// Patch version.
    pub patch: u32,
}

impl Version {
    /// Construct a version.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parse MAJOR.MINOR.PATCH. Prerelease/build suffixes are rejected until
    /// the stable channel defines their ordering.
    pub fn parse(value: &str) -> Option<Self> {
        let mut parts = value.split('.');
        let major = parse_component(parts.next()?)?;
        let minor = parse_component(parts.next()?)?;
        let patch = parse_component(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

fn parse_component(value: &str) -> Option<u32> {
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        return None;
    }
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

/// Result of comparing an available release with the installed version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseDecision {
    /// Candidate is newer and satisfies the minimum-version requirement.
    UpdateAvailable,
    /// Installed build is already current or newer.
    NoUpdate,
    /// Release requires a newer installed boot/update protocol.
    UnsupportedInstalledVersion,
    /// Candidate architecture or boot protocol does not match this system.
    Incompatible,
}

/// Compatibility fields required before a release can be offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseCompatibility {
    /// Installed version.
    pub installed: Version,
    /// Candidate release version.
    pub candidate: Version,
    /// Minimum installed version supported by this release.
    pub minimum_supported: Version,
    /// Installed architecture identifier.
    pub installed_architecture: u8,
    /// Candidate architecture identifier.
    pub candidate_architecture: u8,
    /// Installed boot protocol.
    pub installed_boot_protocol: u32,
    /// Required boot protocol.
    pub required_boot_protocol: u32,
}

/// Decide whether a release can be installed. Downgrades are never offered.
pub fn evaluate_release(input: ReleaseCompatibility) -> ReleaseDecision {
    if input.installed_architecture != input.candidate_architecture
        || input.installed_boot_protocol != input.required_boot_protocol
    {
        return ReleaseDecision::Incompatible;
    }
    if input.installed < input.minimum_supported {
        return ReleaseDecision::UnsupportedInstalledVersion;
    }
    if input.candidate <= input.installed {
        return ReleaseDecision::NoUpdate;
    }
    ReleaseDecision::UpdateAvailable
}

/// Explicit stages of an update transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStage {
    /// No transaction is active.
    Idle,
    /// Checking the configured release source.
    Checking,
    /// A verified release is available.
    Available,
    /// Downloading into a non-bootable staging location.
    Downloading,
    /// Verifying provenance, signature and payload hashes.
    Verifying,
    /// Writing the inactive system slot.
    Staging,
    /// Staged image is ready for a reboot.
    RebootRequired,
    /// Bootloader selected the staged slot; health is not yet confirmed.
    BootPending,
    /// New system explicitly confirmed a healthy boot.
    Confirmed,
    /// Bootloader restored the last confirmed slot.
    RolledBack,
    /// Transaction failed before a confirmed boot.
    Failed,
}

/// Error returned for an illegal update-state transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition;

/// Check a state transition. Invalid transitions leave state unchanged.
pub fn transition(
    current: UpdateStage,
    next: UpdateStage,
) -> Result<UpdateStage, InvalidTransition> {
    let allowed = matches!(
        (current, next),
        (UpdateStage::Idle, UpdateStage::Checking)
            | (UpdateStage::Checking, UpdateStage::Available)
            | (UpdateStage::Checking, UpdateStage::Idle)
            | (UpdateStage::Checking, UpdateStage::Failed)
            | (UpdateStage::Available, UpdateStage::Downloading)
            | (UpdateStage::Available, UpdateStage::Idle)
            | (UpdateStage::Downloading, UpdateStage::Verifying)
            | (UpdateStage::Downloading, UpdateStage::Failed)
            | (UpdateStage::Verifying, UpdateStage::Staging)
            | (UpdateStage::Verifying, UpdateStage::Failed)
            | (UpdateStage::Staging, UpdateStage::RebootRequired)
            | (UpdateStage::Staging, UpdateStage::Failed)
            | (UpdateStage::RebootRequired, UpdateStage::BootPending)
            | (UpdateStage::BootPending, UpdateStage::Confirmed)
            | (UpdateStage::BootPending, UpdateStage::RolledBack)
            | (UpdateStage::RolledBack, UpdateStage::Idle)
            | (UpdateStage::Confirmed, UpdateStage::Idle)
            | (UpdateStage::Failed, UpdateStage::Idle)
    );
    if allowed {
        Ok(next)
    } else {
        Err(InvalidTransition)
    }
}


/// Stable boot slot identifier used by the A/B boot-control record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BootSlot {
    /// First bootable system image.
    A = 0,
    /// Second bootable system image.
    B = 1,
}

impl BootSlot {
    /// Return the other slot.
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::A),
            1 => Some(Self::B),
            _ => None,
        }
    }
}

/// Persistent boot control data for an A/B updater.
///
/// This is a fixed-width record intended to be stored in a firmware variable or
/// a checksummed disk record. It does not itself write NVRAM or switch files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootControlRecord {
    /// Last boot-confirmed slot.
    pub active_slot: BootSlot,
    /// Slot to try on the next boot, if an update is staged.
    pub pending_slot: Option<BootSlot>,
    /// Remaining pending-slot boot attempts.
    pub attempts_remaining: u8,
    /// Version of the last boot-confirmed slot.
    pub active_version: Version,
    /// Version staged in the pending slot.
    pub pending_version: Option<Version>,
}

impl BootControlRecord {
    /// Encoded record length including its CRC-32.
    pub const ENCODED_LEN: usize = 44;
    const MAGIC: [u8; 8] = *b"YVANOBC1";

    /// Create an initial single-slot record.
    pub const fn initial(version: Version) -> Self {
        Self {
            active_slot: BootSlot::A,
            pending_slot: None,
            attempts_remaining: 0,
            active_version: version,
            pending_version: None,
        }
    }

    /// Encode the record with a CRC-32 over all fields except the trailing CRC.
    pub fn encode(self) -> [u8; Self::ENCODED_LEN] {
        let mut bytes = [0u8; Self::ENCODED_LEN];
        bytes[..8].copy_from_slice(&Self::MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12] = self.active_slot as u8;
        bytes[13] = self.pending_slot.map_or(0xff, |slot| slot as u8);
        bytes[14] = self.attempts_remaining;
        bytes[15] = 0;
        write_version(&mut bytes[16..28], self.active_version);
        write_version(
            &mut bytes[28..40],
            self.pending_version.unwrap_or(Version::new(0, 0, 0)),
        );
        let checksum = crate::storage::crc32(&bytes[..40]);
        bytes[40..44].copy_from_slice(&checksum.to_le_bytes());
        bytes
    }

    /// Decode and validate a persistent record. Invalid records must not drive boot selection.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != Self::ENCODED_LEN
            || bytes[..8] != Self::MAGIC
            || u32::from_le_bytes(bytes[8..12].try_into().ok()?) != 1
            || bytes[15] != 0
        {
            return None;
        }
        let expected_crc = u32::from_le_bytes(bytes[40..44].try_into().ok()?);
        if crate::storage::crc32(&bytes[..40]) != expected_crc {
            return None;
        }

        let active_slot = BootSlot::from_byte(bytes[12])?;
        let pending_slot = match bytes[13] {
            0xff => None,
            value => Some(BootSlot::from_byte(value)?),
        };
        let attempts_remaining = bytes[14];
        let active_version = read_version(&bytes[16..28])?;
        let pending_version_raw = read_version(&bytes[28..40])?;
        let pending_version = pending_slot.map(|_| pending_version_raw);

        if let Some(slot) = pending_slot {
            if slot == active_slot
                || !(1..=3).contains(&attempts_remaining)
                || pending_version_raw <= active_version
            {
                return None;
            }
        } else if attempts_remaining != 0 || pending_version_raw != Version::new(0, 0, 0) {
            return None;
        }

        Some(Self {
            active_slot,
            pending_slot,
            attempts_remaining,
            active_version,
            pending_version,
        })
    }

    /// Stage a newer image in the inactive slot.
    pub fn stage(
        &mut self,
        slot: BootSlot,
        version: Version,
        attempts: u8,
    ) -> Result<(), BootControlError> {
        if self.pending_slot.is_some() {
            return Err(BootControlError::UpdateAlreadyPending);
        }
        if slot == self.active_slot
            || version <= self.active_version
            || !(1..=3).contains(&attempts)
        {
            return Err(BootControlError::InvalidStagingRequest);
        }
        self.pending_slot = Some(slot);
        self.pending_version = Some(version);
        self.attempts_remaining = attempts;
        Ok(())
    }

    /// Select the next slot and consume one pending attempt.
    ///
    /// Once attempts are exhausted, the pending slot is discarded and the
    /// last confirmed image is selected instead.
    pub fn select_next_boot(&mut self) -> BootSlot {
        match self.pending_slot {
            Some(slot) if self.attempts_remaining > 0 => {
                self.attempts_remaining -= 1;
                slot
            }
            Some(_) => {
                self.pending_slot = None;
                self.pending_version = None;
                self.attempts_remaining = 0;
                self.active_slot
            }
            None => self.active_slot,
        }
    }

    /// Confirm the pending slot after the new kernel has passed its health check.
    pub fn confirm_pending(&mut self) -> Result<(), BootControlError> {
        let slot = self.pending_slot.ok_or(BootControlError::NoPendingUpdate)?;
        let version = self
            .pending_version
            .ok_or(BootControlError::NoPendingUpdate)?;
        self.active_slot = slot;
        self.active_version = version;
        self.pending_slot = None;
        self.pending_version = None;
        self.attempts_remaining = 0;
        Ok(())
    }
}

/// Failure from an A/B boot-control operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootControlError {
    /// A previous update has not been confirmed or rolled back.
    UpdateAlreadyPending,
    /// Target slot, version or attempt count is invalid.
    InvalidStagingRequest,
    /// There is no pending slot to confirm.
    NoPendingUpdate,
}

fn write_version(output: &mut [u8], version: Version) {
    output[0..4].copy_from_slice(&version.major.to_le_bytes());
    output[4..8].copy_from_slice(&version.minor.to_le_bytes());
    output[8..12].copy_from_slice(&version.patch.to_le_bytes());
}

fn read_version(input: &[u8]) -> Option<Version> {
    if input.len() != 12 {
        return None;
    }
    Some(Version {
        major: u32::from_le_bytes(input[0..4].try_into().ok()?),
        minor: u32::from_le_bytes(input[4..8].try_into().ok()?),
        patch: u32::from_le_bytes(input[8..12].try_into().ok()?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_control_record_is_crc_checked_and_round_trips() {
        let mut record = BootControlRecord::initial(Version::new(0, 3, 2));
        record.stage(BootSlot::B, Version::new(0, 3, 4), 1).unwrap();
        let encoded = record.encode();
        assert_eq!(BootControlRecord::decode(&encoded), Some(record));

        let mut corrupted = encoded;
        corrupted[20] ^= 1;
        assert_eq!(BootControlRecord::decode(&corrupted), None);
    }

    #[test]
    fn failed_pending_boot_rolls_back_to_confirmed_slot() {
        let mut record = BootControlRecord::initial(Version::new(0, 3, 2));
        record
            .stage(BootSlot::B, Version::new(0, 3, 4), 1)
            .unwrap();
        assert_eq!(record.select_next_boot(), BootSlot::B);
        assert_eq!(record.attempts_remaining, 0);

        let mut persisted = BootControlRecord::decode(&record.encode()).unwrap();
        assert_eq!(persisted.select_next_boot(), BootSlot::A);
        assert_eq!(persisted.pending_slot, None);
        assert_eq!(persisted.active_version, Version::new(0, 3, 2));
    }

    #[test]
    fn healthy_pending_boot_promotes_new_slot() {
        let mut record = BootControlRecord::initial(Version::new(0, 3, 2));
        record.stage(BootSlot::B, Version::new(0, 3, 4), 2).unwrap();
        assert_eq!(record.select_next_boot(), BootSlot::B);
        record.confirm_pending().unwrap();
        assert_eq!(record.active_slot, BootSlot::B);
        assert_eq!(record.active_version, Version::new(0, 3, 4));
        assert_eq!(record.pending_slot, None);
        assert_eq!(record.attempts_remaining, 0);
    }

    #[test]
    fn parses_and_orders_versions() {
        let old = Version::parse("0.3.2").unwrap();
        let new = Version::parse("0.3.10").unwrap();
        assert!(new > old);
        assert_eq!(Version::parse("00.3.2"), None);
        assert_eq!(Version::parse("0.3.2-rc1"), None);
    }

    #[test]
    fn refuses_incompatible_releases_and_downgrades() {
        let baseline = ReleaseCompatibility {
            installed: Version::new(0, 3, 2),
            candidate: Version::new(0, 3, 4),
            minimum_supported: Version::new(0, 3, 0),
            installed_architecture: 1,
            candidate_architecture: 1,
            installed_boot_protocol: 1,
            required_boot_protocol: 1,
        };
        assert_eq!(evaluate_release(baseline), ReleaseDecision::UpdateAvailable);
        assert_eq!(
            evaluate_release(ReleaseCompatibility {
                candidate: Version::new(0, 2, 9),
                ..baseline
            }),
            ReleaseDecision::NoUpdate
        );
        assert_eq!(
            evaluate_release(ReleaseCompatibility {
                candidate_architecture: 2,
                ..baseline
            }),
            ReleaseDecision::Incompatible
        );
    }

    #[test]
    fn enforces_boot_health_before_confirming() {
        assert_eq!(
            transition(UpdateStage::BootPending, UpdateStage::Confirmed),
            Ok(UpdateStage::Confirmed)
        );
        assert!(transition(UpdateStage::Downloading, UpdateStage::Confirmed).is_err());
        assert!(transition(UpdateStage::BootPending, UpdateStage::Idle).is_err());
    }
}
