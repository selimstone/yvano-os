#![no_main]
#![no_std]

//! First-stage UEFI application for YVANO OS.

extern crate alloc;

use alloc::vec::Vec;
use log::info;
use uefi::runtime::{self, VariableAttributes, VariableVendor};
use uefi::{
    CStr16,
    boot::{self, LoadImageSource},
    cstr16,
    fs::FileSystem,
    guid,
    prelude::*,
};
use yvano_platform_core::update::{BootControlRecord, BootSlot, Version};

const BOOT_CONTROL_NAME: &CStr16 = cstr16!("YVANO_BOOT_CONTROL");
const BOOT_CONTROL_VENDOR: &VariableVendor =
    &VariableVendor(guid!("9baf21cf-e187-497e-ae77-5bd8b0e09703"));
const BOOT_CONTROL_ATTRIBUTES: VariableAttributes = VariableAttributes::NON_VOLATILE
    .union(VariableAttributes::BOOTSERVICE_ACCESS)
    .union(VariableAttributes::RUNTIME_ACCESS);

fn load_boot_control() -> BootControlRecord {
    let mut bytes = [0u8; BootControlRecord::ENCODED_LEN];
    if let Ok((value, _attributes)) =
        runtime::get_variable(BOOT_CONTROL_NAME, BOOT_CONTROL_VENDOR, &mut bytes)
    {
        if let Some(record) = BootControlRecord::decode(value) {
            return record;
        }
        info!("Boot-control NVRAM record failed validation; initializing legacy slot A.");
    }

    let initial = BootControlRecord::initial(Version::new(0, 3, 2));
    let _ = save_boot_control(&initial);
    initial
}

fn save_boot_control(record: &BootControlRecord) -> bool {
    let bytes = record.encode();
    runtime::set_variable(
        BOOT_CONTROL_NAME,
        BOOT_CONTROL_VENDOR,
        BOOT_CONTROL_ATTRIBUTES,
        &bytes,
    )
    .is_ok()
}

fn read_slot_kernel(filesystem: &mut FileSystem, slot: BootSlot) -> Option<Vec<u8>> {
    match slot {
        BootSlot::A => filesystem.read(cstr16!("\\EFI\\YVANO\\A\\YVANO.EFI")).ok(),
        BootSlot::B => filesystem.read(cstr16!("\\EFI\\YVANO\\B\\YVANO.EFI")).ok(),
    }
}

/// SBAT metadata embedded by the linker in this EFI image.
#[used]
#[unsafe(link_section = ".sbat")]
static SBAT_METADATA: [u8; 150] = *b"sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md\nyvano,1,Selim Aktas,YVANO OS,0.3.4,https://github.com/selimstone/yvano-os\n";
/// UEFI application entry point.
#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();

    info!("YVANO OS bootloader starting.");

    let filesystem = boot::get_image_file_system(boot::image_handle())
        .expect("unable to open the boot device filesystem");
    let mut filesystem = FileSystem::new(filesystem);

    let mut boot_control = load_boot_control();
    let was_pending = boot_control.pending_slot.is_some();
    let mut selected_slot = boot_control.select_next_boot();
    if was_pending && !save_boot_control(&boot_control) {
        // Never boot an unconfirmed slot when firmware cannot persist the
        // consumed attempt: otherwise a failed image could loop forever.
        boot_control.attempts_remaining = 0;
        selected_slot = boot_control.select_next_boot();
        let _ = save_boot_control(&boot_control);
        info!("Could not persist the pending attempt; using the confirmed slot.");
    }

    let mut kernel_bytes = read_slot_kernel(&mut filesystem, selected_slot);
    if kernel_bytes.is_none() && was_pending {
        boot_control.attempts_remaining = 0;
        let fallback_slot = boot_control.select_next_boot();
        let _ = save_boot_control(&boot_control);
        kernel_bytes = read_slot_kernel(&mut filesystem, fallback_slot);
        info!("Pending boot slot file is missing; falling back to the confirmed slot.");
    }
    let kernel_bytes = kernel_bytes.unwrap_or_else(|| {
        filesystem
            .read(cstr16!("\\EFI\\BOOT\\YVANO.EFI"))
            .expect("kernel image not found in an A/B slot or legacy EFI/BOOT path")
    });

    if kernel_bytes.is_empty() {
        panic!("kernel image is empty");
    }

    info!("Kernel image loaded from EFI system partition.");
    uefi::println!("YVANO OS bootloader");
    uefi::println!("Loading kernel...");

    let kernel_handle = match boot::load_image(
        boot::image_handle(),
        LoadImageSource::FromBuffer {
            buffer: &kernel_bytes,
            file_path: None,
        },
    ) {
        Ok(handle) => handle,
        Err(error) if was_pending => {
            info!("Pending slot failed UEFI image validation ({error}); rolling back.");
            boot_control.attempts_remaining = 0;
            let fallback_slot = boot_control.select_next_boot();
            let _ = save_boot_control(&boot_control);
            let fallback_bytes = read_slot_kernel(&mut filesystem, fallback_slot)
                .or_else(|| filesystem.read(cstr16!("\\EFI\\BOOT\\YVANO.EFI")).ok())
                .expect("confirmed kernel slot and legacy fallback are both unavailable");
            if fallback_bytes.is_empty() {
                panic!("confirmed kernel image is empty");
            }
            boot::load_image(
                boot::image_handle(),
                LoadImageSource::FromBuffer {
                    buffer: &fallback_bytes,
                    file_path: None,
                },
            )
            .expect("UEFI could not load the confirmed rollback image")
        }
        Err(error) => panic!("UEFI could not load the YVANO kernel image: {error}"),
    };

    uefi::println!("Starting YVANO kernel...");
    boot::start_image(kernel_handle).expect("YVANO kernel returned unexpectedly");

    // The kernel should never return: it exits boot services and halts.
    uefi::println!("FATAL: kernel returned to the bootloader.");
    Status::ABORTED
}
