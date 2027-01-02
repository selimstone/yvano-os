//! UEFI-variable persistence for the A/B boot-control record.

use uefi::runtime::{self, VariableAttributes, VariableVendor};
use uefi::{CStr16, cstr16, guid};

use yvano_platform_core::update::{BootControlRecord, Version};

const VARIABLE_NAME: &CStr16 = cstr16!("YVANO_BOOT_CONTROL");
const VARIABLE_VENDOR: &VariableVendor =
    &VariableVendor(guid!("9baf21cf-e187-497e-ae77-5bd8b0e09703"));
const VARIABLE_ATTRIBUTES: VariableAttributes = VariableAttributes::NON_VOLATILE
    .union(VariableAttributes::BOOTSERVICE_ACCESS)
    .union(VariableAttributes::RUNTIME_ACCESS);

/// Read the checksummed boot-control record from UEFI NVRAM.
pub fn load() -> Option<BootControlRecord> {
    let mut bytes = [0u8; BootControlRecord::ENCODED_LEN];
    let (value, _attributes) =
        runtime::get_variable(VARIABLE_NAME, VARIABLE_VENDOR, &mut bytes).ok()?;
    BootControlRecord::decode(value)
}

/// Persist a boot-control record in a vendor-specific UEFI variable.
pub fn save(record: &BootControlRecord) -> bool {
    let bytes = record.encode();
    runtime::set_variable(
        VARIABLE_NAME,
        VARIABLE_VENDOR,
        VARIABLE_ATTRIBUTES,
        &bytes,
    )
    .is_ok()
}

/// Initialize missing state using the currently shipped image version.
///
/// An invalid or corrupt variable is not trusted. The caller continues in
/// legacy single-image mode if firmware refuses the variable write.
pub fn load_or_initialize() -> Option<BootControlRecord> {
    if let Some(record) = load() {
        return Some(record);
    }
    let initial = BootControlRecord::initial(Version::new(0, 3, 2));
    save(&initial).then_some(initial)
}

/// Promote the pending image only after the desktop has initialized.
pub fn confirm_healthy_boot() -> bool {
    let Some(mut record) = load() else {
        return false;
    };
    if record.pending_slot.is_none() {
        return true;
    }
    record.confirm_pending().is_ok() && save(&record)
}
