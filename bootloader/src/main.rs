#![no_main]
#![no_std]

//! First-stage UEFI application for YVANO OS.

use log::info;
use uefi::{
    boot::{self, LoadImageSource},
    fs::FileSystem,
    prelude::*,
};


/// SBAT metadata embedded by the linker in this EFI image.
#[used]
#[unsafe(link_section = ".sbat")]
static SBAT_METADATA: [u8; 150] = *b"sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md\nyvano,1,Selim Aktas,YVANO OS,0.3.0,https://github.com/selimstone/yvano-os\n";


/// UEFI application entry point.
#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();

    info!("YVANO OS bootloader starting.");

    let filesystem = boot::get_image_file_system(boot::image_handle())
        .expect("unable to open the boot device filesystem");
    let mut filesystem = FileSystem::new(filesystem);

    let kernel_bytes = filesystem
        .read(cstr16!("\\EFI\\BOOT\\YVANO.EFI"))
        .expect("kernel image not found at \\EFI\\BOOT\\YVANO.EFI");

    if kernel_bytes.is_empty() {
        panic!("kernel image is empty");
    }

    info!("Kernel image loaded from EFI system partition.");
    uefi::println!("YVANO OS bootloader");
    uefi::println!("Loading kernel...");

    let kernel_handle = boot::load_image(
        boot::image_handle(),
        LoadImageSource::FromBuffer {
            buffer: &kernel_bytes,
            file_path: None,
        },
    )
    .expect("UEFI could not load the YVANO kernel image");

    uefi::println!("Starting YVANO kernel...");
    boot::start_image(kernel_handle).expect("YVANO kernel returned unexpectedly");

    // The kernel should never return: it exits boot services and halts.
    uefi::println!("FATAL: kernel returned to the bootloader.");
    Status::ABORTED
}
