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

#[cfg(test)]
mod tests {
    use super::*;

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
