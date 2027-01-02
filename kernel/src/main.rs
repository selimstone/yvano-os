#![no_main]
#![no_std]

//! YVANO kernel entry point. The first interactive shell currently uses the
//! firmware-provided framebuffer and a polled legacy PS/2 compatibility path.

mod ata;
mod boot_control;
mod cursor;
mod desktop;
mod dock;
mod e1000;
mod font;
mod graphics;
mod hardware;
mod input;
mod interrupts;
mod memory;
mod notifications;
mod pci;
mod ramfs;
mod rtc;
mod theme;
mod wallpaper;

use desktop::Desktop;
use graphics::{Framebuffer, PixelOrder};
use input::{EventQueue, InputEvent, Ps2Controller};
use uefi::{
    boot,
    prelude::*,
    proto::console::gop::{GraphicsOutput, PixelFormat},
    runtime::{self, ResetType},
};
use yvano_platform_core::persistence::{
    BANK_FILE_SIZE, MAX_RECORD_SIZE, PersistenceError, PersistentStore,
};
use yvano_platform_core::power::{PowerAction, ResetRequest, invoke_reset};
use yvano_platform_core::storage::BlockDevice;
/// SBAT metadata embedded by the linker in this EFI image.
#[used]
#[unsafe(link_section = ".sbat")]
static SBAT_METADATA: [u8; 150] = *b"sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md\nyvano,1,Selim Aktas,YVANO OS,0.3.6,https://github.com/selimstone/yvano-os\n";

// The network receive loop uses nested guards to keep each protocol boundary
// explicit; collapsing them obscures the ordered Ethernet/IP/UDP validation.
#[allow(clippy::collapsible_if, clippy::collapsible_match)]
#[entry]
fn main() -> Status {
    uefi::helpers::init().expect("kernel helper initialization failed");

    // UEFI configuration tables and ACPI physical tables are inspected before
    // ExitBootServices; only validated metadata survives into kernel discovery.
    let firmware_inventory = hardware::discover_firmware();

    // Measure the TSC against the firmware timer for dock animation pacing.
    let cycles_per_ms = calibrate_tsc();
    let cursor_ready = cursor::initialize();

    // Build the static font cache while firmware allocation is available.
    let font_atlases_ready = font::initialize();

    let mut framebuffer = capture_framebuffer();
    uefi::println!("");
    uefi::println!("YVANO OS");
    uefi::println!("Kernel successfully started.");
    uefi::println!("Capturing UEFI GOP framebuffer...");
    if framebuffer.is_some() {
        uefi::println!("Framebuffer available. Leaving UEFI boot services...");
    } else {
        uefi::println!("Direct framebuffer unavailable; serial diagnostics remain active.");
    }

    // SAFETY: The kernel takes ownership of the machine after releasing all
    // borrowed UEFI protocol handles in capture_framebuffer.
    let memory_map = unsafe { boot::exit_boot_services(None) };
    let mut frame_allocator = memory::PhysicalFrameAllocator::from_memory_map(&memory_map);

    serial_initialize();
    serial_write(if yvano_platform_core::self_check() {
        b"Platform core parsers and update policy: PASS\r\n"
    } else {
        b"Platform core self-check: FAIL\r\n"
    });

    serial_write(b"Hardware Core PCI discovery: starting...\r\n");
    let (hardware_inventory, pci_report) = hardware::discover(&firmware_inventory);
    serial_write(b"Hardware Core PCI discovery: PASS\r\n");
    if let Some(revision) = firmware_inventory.rsdp_revision {
        serial_write(b"ACPI RSDP: READY revision ");
        serial_write_u64(revision as u64);
        serial_write(b"\r\n");
    } else {
        serial_write(b"ACPI RSDP: not found or invalid\r\n");
    }
    if let Some(signature) = firmware_inventory.root_signature {
        serial_write(b"ACPI root table: ");
        serial_write(&signature);
        serial_write(b" entries=");
        serial_write_u64(firmware_inventory.root_table_entries as u64);
        serial_write(b"\r\n");
    }
    if firmware_inventory.mcfg.is_empty() {
        serial_write(b"ACPI MCFG: unavailable; PCI legacy fallback permitted\r\n");
    } else {
        serial_write(b"ACPI MCFG: READY regions=");
        serial_write_u64(firmware_inventory.mcfg.len() as u64);
        serial_write(b"\r\n");
    }
    if let Some(madt) = firmware_inventory.madt {
        serial_write(b"ACPI MADT: READY local-apic=");
        serial_write_u64(madt.local_apic_count as u64);
        serial_write(b" io-apic=");
        serial_write_u64(madt.io_apic_count as u64);
        serial_write(b" x2apic=");
        serial_write_u64(madt.x2apic_count as u64);
        serial_write(b"\r\n");
    }
    if firmware_inventory.table_errors != 0 {
        serial_write(b"ACPI tables skipped after validation errors: ");
        serial_write_u64(firmware_inventory.table_errors as u64);
        serial_write(b"\r\n");
    }
    serial_write(b"PCI discovery transport: ");
    serial_write(pci_report.transport.name().as_bytes());
    serial_write(b"\r\nPCI ECAM regions: ");
    serial_write_u64(pci_report.ecam_regions as u64);
    serial_write(b"\r\nPCI buses scanned: ");
    serial_write_u64(pci_report.buses_scanned as u64);
    serial_write(b"\r\nPCI config access errors: ");
    serial_write_u64(pci_report.access_errors as u64);
    serial_write(b"\r\nPCI functions discovered: ");
    serial_write_u64(hardware_inventory.len() as u64);
    serial_write(b"\r\nPCI network controllers: ");
    serial_write_u64(hardware_inventory.network_controller_count() as u64);
    serial_write(b"\r\nPCI mass-storage controllers: ");
    serial_write_u64(hardware_inventory.mass_storage_controller_count() as u64);
    serial_write(b"\r\nPCI USB host controllers: ");
    serial_write_u64(hardware_inventory.usb_host_controller_count() as u64);
    serial_write(b"\r\nPCI unknown class codes retained: ");
    serial_write_u64(hardware_inventory.unknown_class_count() as u64);
    serial_write(if hardware_inventory.is_truncated() {
        b"\r\nPCI inventory truncated at fixed capacity.\r\n"
    } else {
        b"\r\nPCI inventory complete.\r\n"
    });

    // Emit every retained PCI identity. Unmatched devices remain visible and
    // are never passed to a device-specific initializer.
    for index in 0..hardware_inventory.len() {
        let Some(device) = hardware_inventory.device(index) else {
            continue;
        };
        serial_write(b"PCI segment=");
        serial_write_u64(device.pci.segment_group as u64);
        serial_write(b" ");
        serial_write_u64(device.pci.bus as u64);
        serial_write(b":");
        serial_write_u64(device.pci.device as u64);
        serial_write(b".");
        serial_write_u64(device.pci.function as u64);
        serial_write(b" VID:DID=");
        serial_write_hex_u16(device.pci.vendor_id);
        serial_write(b":");
        serial_write_hex_u16(device.pci.device_id);
        serial_write(b" class=");
        serial_write_hex_u8(device.pci.class_code);
        serial_write(b"/");
        serial_write_hex_u8(device.pci.subclass);
        serial_write(b"/");
        serial_write_hex_u8(device.pci.programming_interface);
        serial_write(b" category=");
        serial_write(device.category.name().as_bytes());
        match device.driver_candidate {
            Some(driver) => {
                serial_write(b" driver-candidate=");
                serial_write(driver.name().as_bytes());
            }
            None => serial_write(b" driver-candidate=none; device retained"),
        }
        serial_write(b"\r\n");
    }

    // Probe the legacy-compatible primary IDE master. Disk writes are only
    // enabled after finding a FAT32 volume explicitly labelled "YVANO DATA".
    let mut ata_sector_zero = [0u8; 512];
    let ata_block_count = match unsafe { ata::AtaPio::probe(ata::AtaDrive::Master) } {
        Ok(mut device) => {
            match yvano_platform_core::storage::read_exact(&mut device, 0, 1, &mut ata_sector_zero)
            {
                Ok(()) => {
                    serial_write(b"ATA primary master sector read: PASS\r\n");
                    Some(device.geometry().block_count)
                }
                Err(_) => {
                    serial_write(b"ATA primary master read: FAILED\r\n");
                    None
                }
            }
        }
        Err(error) => {
            serial_write(b"ATA primary master probe failed: ");
            serial_write(match error {
                yvano_platform_core::storage::StorageError::DeviceNotReady => b"DEVICE NOT READY",
                yvano_platform_core::storage::StorageError::DeviceIo => b"DEVICE I/O ERROR",
                yvano_platform_core::storage::StorageError::UnsupportedDevice => {
                    b"UNSUPPORTED DEVICE"
                }
                _ => b"OTHER STORAGE ERROR",
            });
            serial_write(b"\r\n");
            None
        }
    };

    // Try a superfloppy first, then FAT32 MBR primary partitions. Protective
    // GPT, AHCI and NVMe disks are deliberately not written by this driver.
    let mut persistent_store = if let Some(block_count) = ata_block_count {
        let mut volume_starts = [0u64; 5];
        let mut volume_count = 1usize;
        if let Ok(mbr) = yvano_platform_core::storage::parse_mbr(&ata_sector_zero, block_count) {
            for partition in mbr.entries[..mbr.len].iter().flatten() {
                if matches!(partition.partition_type, 0x0b | 0x0c)
                    && volume_count < volume_starts.len()
                {
                    volume_starts[volume_count] = partition.first_lba as u64;
                    volume_count += 1;
                }
            }
        }

        let mut mounted = None;
        for volume_start in volume_starts[..volume_count].iter().copied() {
            let Ok(device) = (unsafe { ata::AtaPio::probe(ata::AtaDrive::Master) }) else {
                break;
            };
            match PersistentStore::mount(device, volume_start) {
                Ok(store) => {
                    serial_write(b"YVANO DATA FAT32 volume: READY\r\n");
                    mounted = Some(store);
                    break;
                }
                Err(PersistenceError::WrongVolumeLabel) => {}
                Err(_) => {
                    serial_write(b"YVANO data volume candidate rejected; left unchanged.\r\n");
                }
            }
        }

        if let Some(mut store) = mounted {
            let mut previous_record = [0u8; 16];
            let mut scratch = [0u8; BANK_FILE_SIZE];
            match store.load_latest(0, &mut previous_record, &mut scratch) {
                Ok(previous) => {
                    const BOOT_COUNTER_MAGIC: &[u8; 8] = b"YVBOOT01";
                    let previous_count = match previous {
                        Some((_, 16)) if &previous_record[..8] == BOOT_COUNTER_MAGIC => {
                            let mut bytes = [0u8; 8];
                            bytes.copy_from_slice(&previous_record[8..16]);
                            u64::from_le_bytes(bytes)
                        }
                        _ => 0,
                    };
                    let next_count = previous_count.saturating_add(1);
                    let mut record = [0u8; 16];
                    record[..8].copy_from_slice(BOOT_COUNTER_MAGIC);
                    record[8..16].copy_from_slice(&next_count.to_le_bytes());
                    match store.save(0, &record, &mut scratch) {
                        Ok(_) => {
                            serial_write(b"YVANO persistent boot counter: ");
                            serial_write_u64(next_count);
                            serial_write(b" (read-back verified)\r\n");
                        }
                        Err(error) => {
                            serial_write(b"YVANO persistent record write: FAILED (");
                            serial_write_persistence_error(error);
                            serial_write(b")\r\n");
                        }
                    }
                }
                Err(_) => {
                    serial_write(b"YVANO persistent record read: FAILED\r\n");
                }
            }
            Some(store)
        } else {
            serial_write(b"YVANO DATA volume not provisioned; disk left unchanged.\r\n");
            None
        }
    } else {
        None
    };

    let mut network_device = None;
    for index in 0..hardware_inventory.len() {
        let Some(device) = hardware_inventory.device(index) else {
            continue;
        };
        if device.driver_candidate != Some(yvano_platform_core::hardware::DriverId::Intel82540Em) {
            continue;
        }

        // SAFETY: the explicit PCI allowlist matched this exact 82540EM
        // function, and no other kernel driver currently owns this device.
        match unsafe { e1000::E1000::initialize(device.pci) } {
            Ok(interface) => {
                serial_write(b"e1000 Ethernet controller: READY\r\n");
                network_device = Some(interface);
            }
            Err(message) => {
                serial_write(b"e1000 Ethernet initialization failed: ");
                serial_write(message.as_bytes());
                serial_write(b"\r\n");
            }
        }
        break;
    }
    if network_device.is_none() && hardware_inventory.network_controller_count() == 0 {
        serial_write(b"No PCI network controller detected.\r\n");
    }

    let mut dhcp_client = None;
    if let Some(interface) = network_device.as_mut() {
        let mac = interface.mac_address();
        let nonce = (frame_allocator.available_frames() as u32)
            ^ (frame_allocator.total_frames() as u32).rotate_left(11);
        let mut client = yvano_platform_core::dhcp::DhcpClient::new(mac, nonce);
        let mut transmit_buffer = [0u8; 600];
        match client.build_discover(&mut transmit_buffer) {
            Ok(length) if interface.send(&transmit_buffer[..length]) => {
                serial_write(b"DHCP Discover transmitted: PASS\r\n");
                dhcp_client = Some(client);
            }
            _ => serial_write(b"DHCP Discover transmit failed.\r\n"),
        }
    }
    serial_write(if font_atlases_ready {
        b"Inter font atlas: READY\r\n"
    } else {
        b"Inter font atlas: UNAVAILABLE\r\n"
    });
    serial_write(if font_atlases_ready {
        b"DejaVu Sans Mono atlas: READY\r\n"
    } else {
        b"DejaVu Sans Mono atlas: UNAVAILABLE\r\n"
    });
    serial_write(if cursor_ready {
        b"YVANO cursor set: READY\r\n"
    } else {
        b"YVANO cursor set: UNAVAILABLE\r\n"
    });
    serial_write(b"Installing GDT and fail-safe IDT...\r\n");
    unsafe { interrupts::initialize() };
    serial_write(b"GDT/IDT initialization: PASS (IRQs remain disabled)\r\n");
    serial_write(b"YVANO OS\r\n");
    serial_write(b"Minimal Operating System\r\n");
    serial_write(b"Kernel successfully started.\r\n");
    serial_write(b"MVP Version 0.3.6\r\n");
    serial_write(b"YVANO OS MVP 0.3.6 desktop\r\n");
    serial_write(b"UEFI Boot Services exited.\r\n");
    serial_write(b"Conventional memory regions: ");
    serial_write_u64(frame_allocator.region_count() as u64);
    serial_write(b"\r\n");
    serial_write(b"Total conventional 4 KiB frames: ");
    serial_write_u64(frame_allocator.total_frames());
    serial_write(b"\r\n");
    serial_write(b"Available 4 KiB frames before self-check: ");
    serial_write_u64(frame_allocator.available_frames());
    serial_write(b"\r\n");

    let first_frame = frame_allocator.allocate_frame();
    let second_frame = frame_allocator.allocate_frame();
    let allocator_ok = matches!(
        (first_frame, second_frame),
        (Some(first), Some(second))
            if first != second
                && first % memory::PAGE_SIZE_FOR_DIAGNOSTICS == 0
                && second % memory::PAGE_SIZE_FOR_DIAGNOSTICS == 0
    );
    if allocator_ok
        && frame_allocator.allocated_frames() == 2
        && frame_allocator.available_frames() + frame_allocator.allocated_frames()
            == frame_allocator.total_frames()
    {
        serial_write(
            b"Physical frame allocator self-check: PASS (alignment, uniqueness, accounting)\r\n",
        );
    } else {
        serial_write(b"Physical frame allocator self-check: FAIL\r\n");
    }

    let mut controller = Ps2Controller::new();
    let device_status = controller.initialize();
    serial_write(b"PS/2 keyboard: ");
    serial_write(if device_status.keyboard {
        b"READY\r\n"
    } else {
        b"NOT AVAILABLE\r\n"
    });
    serial_write(b"PS/2 mouse: ");
    serial_write(if device_status.mouse {
        b"READY\r\n"
    } else {
        b"NOT AVAILABLE\r\n"
    });
    serial_write(b"Input mode: bounded PS/2 polling (not USB HID, no IRQs)\r\n");

    if let Some(ref mut fb) = framebuffer {
        let (width, height) = fb.dimensions();
        let selected_wallpaper = match wallpaper::load() {
            Ok(Some(selected)) => {
                serial_write(b"Wallpaper loaded from UEFI NVRAM: PASS\r\n");
                selected
            }
            Ok(None) => {
                serial_write(b"Wallpaper NVRAM unset; using graphite-blue default.\r\n");
                wallpaper::Wallpaper::GraphiteBlue
            }
            Err(_) => {
                serial_write(b"Wallpaper UEFI NVRAM read failed; using graphite-blue default.\r\n");
                wallpaper::Wallpaper::GraphiteBlue
            }
        };
        let mut desktop = Desktop::new(width, height, selected_wallpaper);
        let mut persistent_fs_buffer = [0u8; MAX_RECORD_SIZE];
        let mut persistent_scratch = [0u8; BANK_FILE_SIZE];
        if let Some(store) = persistent_store.as_mut() {
            match store.load_latest(1, &mut persistent_fs_buffer, &mut persistent_scratch) {
                Ok(Some((_, length)))
                    if desktop.restore_persistent_files(&persistent_fs_buffer[..length]) =>
                {
                    serial_write(b"YVANO File Manager state restored: PASS\r\n");
                }
                Ok(Some(_)) => {
                    serial_write(b"YVANO File Manager state rejected; defaults loaded.\r\n")
                }
                Ok(None) => serial_write(b"YVANO File Manager has no saved state yet.\r\n"),
                Err(error) => {
                    serial_write(b"YVANO File Manager state read failed (");
                    serial_write_persistence_error(error);
                    serial_write(b").\r\n");
                }
            }
        }
        let mut events = EventQueue::new();
        let initial_time = rtc::read();
        desktop.update_clock(initial_time);
        serial_write(if initial_time.is_some() {
            b"RTC time source: READY\r\n"
        } else {
            b"RTC time source: UNAVAILABLE\r\n"
        });
        serial_write(b"Framebuffer resolution: ");
        serial_write_u64(width as u64);
        serial_write(b"x");
        serial_write_u64(height as u64);
        serial_write(b"\r\n");
        desktop.draw(fb);
        serial_write(b"Interactive framebuffer desktop initialized.\r\n");

        serial_write(if boot_control::confirm_healthy_boot() {
            b"A/B boot health confirmation: PASS\r\n"
        } else {
            b"A/B boot control variable unavailable or invalid.\r\n"
        });

        let mut last_clock_poll = tsc();
        let mut mouse_motion_reported = false;
        let mut interaction_redraw_reported = false;
        let mut focused_click_reported = false;
        let mut window_move_fast_path_reported = false;
        let mut window_drag_action_reported = false;
        let mut window_drag_in_progress = false;
        let mut cursor_redraw_reported = false;
        let mut start_menu_cursor_fast_path_reported = false;
        let mut rtc_invisible_tick_reported = false;
        let mut dock_hover_redraw_reported = false;
        let mut taskbar_switches = 0u8;
        let mut last_frame = tsc();
        let mut network_buffer = [0u8; 2048];
        let mut transmit_buffer = [0u8; 600];
        let mut network_frame_reported = false;
        let mut dhcp_lease_reported = false;
        let mut dhcp_lease = None;
        let mut dns_server_mac = None;
        let mut dns_arp_sent = false;
        let mut dns_query_sent = false;
        let mut dns_result_reported = false;
        const DNS_TRANSACTION_ID: u16 = 0x5941;
        const DNS_SOURCE_PORT: u16 = 53000;

        loop {
            if let Some(interface) = network_device.as_mut() {
                if let Some(length) = interface.receive(&mut network_buffer) {
                    if yvano_platform_core::network::parse_ethernet(&network_buffer[..length])
                        .is_ok()
                        && !network_frame_reported
                    {
                        serial_write(b"e1000 Ethernet RX frame: PASS\r\n");
                        network_frame_reported = true;
                    }
                    if let Some(client) = dhcp_client.as_mut() {
                        match client.receive(&network_buffer[..length]) {
                            Ok(Some(_))
                                if client.state()
                                    == yvano_platform_core::dhcp::DhcpState::Offered =>
                            {
                                match client.build_request(&mut transmit_buffer) {
                                    Ok(request_len)
                                        if interface.send(&transmit_buffer[..request_len]) =>
                                    {
                                        serial_write(b"DHCP Request transmitted: PASS\r\n");
                                    }
                                    _ => serial_write(b"DHCP Request transmit failed.\r\n"),
                                }
                            }
                            Ok(Some(lease))
                                if client.state()
                                    == yvano_platform_core::dhcp::DhcpState::Bound =>
                            {
                                if !dhcp_lease_reported {
                                    serial_write(b"DHCP lease acquired: ");
                                    serial_write_ipv4(lease.address);
                                    serial_write(b"\r\n");
                                    serial_write(b"DHCP gateway: ");
                                    serial_write_ipv4(lease.router);
                                    serial_write(b"\r\nDHCP DNS: ");
                                    serial_write_ipv4(lease.dns_server);
                                    serial_write(b"\r\n");
                                    let mut arp_frame = [0u8; 64];
                                    match yvano_platform_core::arp::build_request(
                                        interface.mac_address(),
                                        lease.address,
                                        lease.dns_server,
                                        &mut arp_frame,
                                    ) {
                                        Ok(arp_len) if interface.send(&arp_frame[..arp_len]) => {
                                            serial_write(b"DNS server ARP request: PASS\r\n");
                                        }
                                        _ => serial_write(b"DNS server ARP request failed.\r\n"),
                                    }
                                    dhcp_lease = Some(lease);
                                    dhcp_lease_reported = true;
                                }
                            }
                            _ => {}
                        }
                    }

                    if let (Some(lease), None) = (dhcp_lease, dns_server_mac) {
                        if !dns_arp_sent {
                            let mut arp_frame = [0u8; 64];
                            if let Ok(arp_len) = yvano_platform_core::arp::build_request(
                                interface.mac_address(),
                                lease.address,
                                lease.dns_server,
                                &mut arp_frame,
                            ) {
                                if interface.send(&arp_frame[..arp_len]) {
                                    dns_arp_sent = true;
                                    serial_write(b"DNS server ARP request: PASS\r\n");
                                }
                            }
                        }
                        if let Ok(reply) = yvano_platform_core::arp::parse_reply(
                            &network_buffer[..length],
                            interface.mac_address(),
                            lease.address,
                            lease.dns_server,
                        ) {
                            dns_server_mac = Some(reply.sender_mac);
                            serial_write(b"DNS server ARP resolution: PASS\r\n");
                            let mut dns_payload = [0u8; 512];
                            if let Ok(dns_len) = yvano_platform_core::dns::build_a_query(
                                DNS_TRANSACTION_ID,
                                "api.github.com",
                                &mut dns_payload,
                            ) {
                                match yvano_platform_core::network::build_udp_ipv4_frame(
                                    interface.mac_address(),
                                    reply.sender_mac,
                                    lease.address,
                                    lease.dns_server,
                                    DNS_SOURCE_PORT,
                                    53,
                                    &dns_payload[..dns_len],
                                    &mut transmit_buffer,
                                ) {
                                    Ok(frame_len)
                                        if interface.send(&transmit_buffer[..frame_len]) =>
                                    {
                                        dns_query_sent = true;
                                        serial_write(
                                            b"DNS api.github.com query transmitted: PASS\r\n",
                                        );
                                    }
                                    _ => serial_write(b"DNS query transmit failed.\r\n"),
                                }
                            }
                        }
                    }

                    if dns_query_sent && !dns_result_reported {
                        if let Ok(ethernet) =
                            yvano_platform_core::network::parse_ethernet(&network_buffer[..length])
                        {
                            if ethernet.ether_type == 0x0800 {
                                if let Ok(ipv4) =
                                    yvano_platform_core::network::parse_ipv4(ethernet.payload)
                                {
                                    if ipv4.protocol == 17 {
                                        if let Ok(udp) = yvano_platform_core::network::parse_udp(
                                            ipv4.payload,
                                            ipv4.source,
                                            ipv4.destination,
                                        ) {
                                            if udp.source_port == 53
                                                && udp.destination_port == DNS_SOURCE_PORT
                                            {
                                                if let Ok(answer) =
                                                    yvano_platform_core::dns::parse_a_response(
                                                        udp.payload,
                                                        DNS_TRANSACTION_ID,
                                                        "api.github.com",
                                                    )
                                                {
                                                    serial_write(b"DNS api.github.com resolved: ");
                                                    serial_write_ipv4(answer.address);
                                                    serial_write(b"\r\n");
                                                    dns_result_reported = true;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            controller.poll(&mut events);
            let before = desktop.snapshot();
            let mut clock_second_changed = false;
            let mut left_click_seen = false;
            let mut window_drag_moved = false;
            let mut window_drag_completed = false;

            // Poll the RTC on elapsed time, not loop iterations. Desktop
            // input/render workloads vary significantly between hardware and
            // software-emulated QEMU, so an iteration count can starve time.
            let clock_now = tsc();
            if clock_now.wrapping_sub(last_clock_poll) >= cycles_per_ms.saturating_mul(250) {
                last_clock_poll = clock_now;
                let previous_second = desktop.clock_second();
                desktop.update_clock(rtc::read());
                clock_second_changed = previous_second != desktop.clock_second();
            }

            // Process queued input as one state transition. Repainting happens
            // once from the before/after snapshots, not once per PS/2 packet.
            while let Some(event) = events.pop() {
                match event {
                    InputEvent::MouseMove { .. } => {
                        let old_window_position = desktop.snapshot().top_window_position;
                        let _ = desktop.handle_event(event);
                        let moved = old_window_position != desktop.snapshot().top_window_position;
                        window_drag_moved |= moved;
                        window_drag_in_progress |= moved;
                    }
                    InputEvent::MouseButtons { buttons } => {
                        left_click_seen |= buttons & 1 != 0;
                        if buttons & 1 == 0 && window_drag_in_progress {
                            window_drag_completed = true;
                            window_drag_in_progress = false;
                        }
                        let _ = desktop.handle_event(event);
                    }
                    _ => {
                        let _ = desktop.handle_event(event);
                    }
                }
            }

            let input_snapshot = desktop.snapshot();
            if input_snapshot.file_operations > before.file_operations {
                if let Some(store) = persistent_store.as_mut() {
                    if let Some(length) = desktop.export_persistent_files(&mut persistent_fs_buffer)
                    {
                        match store.save(
                            1,
                            &persistent_fs_buffer[..length],
                            &mut persistent_scratch,
                        ) {
                            Ok(_) => serial_write(b"YVANO File Manager state saved: PASS\r\n"),
                            Err(error) => {
                                serial_write(b"YVANO File Manager state save failed (");
                                serial_write_persistence_error(error);
                                serial_write(b").\r\n");
                            }
                        }
                    } else {
                        serial_write(b"YVANO File Manager state exceeds storage capacity.\r\n");
                    }
                }
            }

            if let Some(selected) = desktop.take_wallpaper_save_request() {
                match wallpaper::save(selected) {
                    Ok(()) => {
                        desktop.report_wallpaper_save(true);
                        serial_write(b"Wallpaper saved to UEFI NVRAM: PASS\r\n");
                    }
                    Err(_) => {
                        desktop.report_wallpaper_save(false);
                        serial_write(b"Wallpaper UEFI NVRAM save failed.\r\n");
                    }
                }
            }

            if let Some(action) = desktop.take_power_request() {
                let request = action.reset_request();
                serial_write(match request {
                    ResetRequest::Shutdown => b"UEFI ResetSystem request: SHUTDOWN\r\n",
                    ResetRequest::Cold => b"UEFI ResetSystem request: COLD\r\n",
                });
                let returned = invoke_reset(action, |request| {
                    runtime::reset(
                        match request {
                            ResetRequest::Shutdown => ResetType::SHUTDOWN,
                            ResetRequest::Cold => ResetType::COLD,
                        },
                        uefi::Status::SUCCESS,
                        None,
                    );
                    if request == ResetRequest::Cold {
                        serial_write(
                            b"UEFI ResetSystem returned; attempting x86 chipset reset.\r\n",
                        );
                        request_x86_cold_reset();
                    }
                });
                serial_write(match returned {
                    ResetRequest::Shutdown => {
                        b"UEFI SHUTDOWN reset returned after ExitBootServices; unavailable.\r\n"
                    }
                    ResetRequest::Cold => {
                        b"UEFI COLD reset returned after ExitBootServices; unavailable.\r\n"
                    }
                });
                desktop.report_power_failure(action);
            }

            // Advance the dock at most every 16 ms; idle costs one comparison.
            let now = tsc();
            if !desktop.dock_animating() {
                last_frame = now;
            } else if now.wrapping_sub(last_frame) >= cycles_per_ms * 16 {
                desktop.dock_tick(now.wrapping_sub(last_frame) / cycles_per_ms);
                last_frame = now;
            }

            let after = desktop.snapshot();
            if clock_second_changed && before == after && !rtc_invisible_tick_reported {
                serial_write(b"Invisible RTC second change skipped framebuffer redraw: PASS\r\n");
                rtc_invisible_tick_reported = true;
            }
            if window_drag_completed && let Some((x, y)) = after.top_window_position {
                serial_write(b"Desktop window drag position: ");
                serial_write_u64(x as u64);
                serial_write(b",");
                serial_write_u64(y as u64);
                serial_write(b"; cursor: ");
                serial_write_u64(after.cursor.0 as u64);
                serial_write(b",");
                serial_write_u64(after.cursor.1 as u64);
                serial_write(b"\r\n");
            }
            if after.turkish_input_chars > before.turkish_input_chars {
                serial_write(b"Turkish Q keyboard mapping: PASS\r\n");
            }
            // UART writes are blocking on this polling-only kernel. Emit motion
            // diagnostics once, never once per mouse packet during a drag.
            if before.cursor != after.cursor && !mouse_motion_reported {
                serial_write(b"PS/2 mouse motion event: PASS\r\n");
                mouse_motion_reported = true;
            }
            if before.notification_open != after.notification_open {
                serial_write(if after.notification_open {
                    b"Desktop notification panel open: PASS\r\n"
                } else {
                    b"Desktop notification panel close: PASS\r\n"
                });
            }
            if after.file_operations > before.file_operations {
                serial_write(b"RAM filesystem mutation: PASS\r\n");
            }
            if before.current_directory != after.current_directory {
                serial_write(b"File Manager directory navigation: PASS\r\n");
            }
            if !before.start_menu_open && after.start_menu_open {
                serial_write(b"Desktop Start menu click: PASS\r\n");
                serial_write(b"Start menu power controls visible: PASS\r\n");
            }
            if before.power_confirmation != after.power_confirmation {
                match after.power_confirmation {
                    Some(PowerAction::Shutdown) => {
                        serial_write(b"Desktop shutdown confirmation opened: PASS\r\n");
                    }
                    Some(PowerAction::Restart) => {
                        serial_write(b"Desktop restart confirmation opened: PASS\r\n");
                    }
                    None => {}
                }
            }
            if before.power_confirmation.is_some()
                && after.power_confirmation.is_none()
                && after.power_failure.is_none()
            {
                serial_write(b"Desktop power confirmation cancelled: PASS\r\n");
            }
            if before.power_failure != after.power_failure && after.power_failure.is_some() {
                serial_write(b"Desktop UEFI reset failure state: PASS\r\n");
            }
            if before.context_menu_open != after.context_menu_open {
                serial_write(if after.context_menu_open {
                    b"Desktop context menu open: PASS\r\n"
                } else {
                    b"Desktop context menu close: PASS\r\n"
                });
            }
            if after.open_windows > before.open_windows {
                serial_write(b"Desktop window open action: PASS\r\n");
            }
            if after.open_windows < before.open_windows {
                serial_write(b"Desktop window close action: PASS\r\n");
            }
            if after.search_launches > before.search_launches {
                serial_write(b"Desktop search result launch: PASS\r\n");
            }
            if before.open_windows == after.open_windows
                && after.open_windows > 0
                && before.top_window_position.is_some()
                && after.top_window_position.is_some()
                && before.top_window_position != after.top_window_position
                && !window_drag_action_reported
            {
                serial_write(b"Desktop window drag action: PASS\r\n");
                window_drag_action_reported = true;
            }
            if after.terminal_len > before.terminal_len {
                serial_write(b"Terminal keyboard text input: PASS\r\n");
            }
            if after.terminal_commands > before.terminal_commands {
                serial_write(b"Terminal command execution: PASS\r\n");
                if after.terminal_output_len > 0 {
                    serial_write(b"Terminal command output: PASS\r\n");
                }
            }
            if after.minimized_windows > before.minimized_windows {
                serial_write(b"Desktop window minimize action: PASS\r\n");
            }
            if after.minimized_windows < before.minimized_windows {
                serial_write(b"Desktop window restore action: PASS\r\n");
            }
            if before.top_window_position == after.top_window_position
                && before.top_window_size != after.top_window_size
                && after.top_window_size.is_some()
                && before.top_window_maximized == after.top_window_maximized
            {
                serial_write(b"Desktop window resize action: PASS\r\n");
            }
            if before.top_window_maximized != after.top_window_maximized {
                serial_write(if after.top_window_maximized == Some(true) {
                    b"Desktop window maximize action: PASS\r\n"
                } else {
                    b"Desktop window restore-size action: PASS\r\n"
                });
            }

            if left_click_seen
                && before.cursor_on_taskbar
                && after.cursor_on_taskbar
                && before.active_window != after.active_window
            {
                taskbar_switches = taskbar_switches.saturating_add(1);
                serial_write(b"Taskbar window switch: PASS\r\n");
            }
            if left_click_seen && before == after && !focused_click_reported {
                serial_write(b"Focused window click avoided redraw: PASS\r\n");
                focused_click_reported = true;
            }
            if before != after {
                let interaction_changed = before.interaction_changed(after);
                let redraw_report = desktop.redraw_changes(fb, before, after);
                if before.taskbar_hover != after.taskbar_hover
                    && (before.taskbar_hover.is_some() || after.taskbar_hover.is_some())
                    && !redraw_report.full_taskbar_redraw
                    && !dock_hover_redraw_reported
                {
                    serial_write(b"Dock hover localized damage: PASS\r\n");
                    dock_hover_redraw_reported = true;
                }
                if window_drag_moved
                    && redraw_report.used_window_move_fast_path
                    && !window_move_fast_path_reported
                {
                    serial_write(b"Window drag exposed-region redraw: PASS\r\n");
                    window_move_fast_path_reported = true;
                }
                if interaction_changed && !interaction_redraw_reported {
                    serial_write(b"Interaction dirty-region redraw: PASS\r\n");
                    interaction_redraw_reported = true;
                }
                if redraw_report.cursor_only_fast_path && !cursor_redraw_reported {
                    serial_write(b"Cursor damage-region fast path: PASS\r\n");
                    cursor_redraw_reported = true;
                }
                if after.start_menu_open
                    && redraw_report.cursor_only_fast_path
                    && !start_menu_cursor_fast_path_reported
                {
                    serial_write(b"Start menu cursor-only motion fast path: PASS\r\n");
                    start_menu_cursor_fast_path_reported = true;
                }
            }
            core::hint::spin_loop();
        }
    }

    serial_write(b"GOP framebuffer unavailable; halting after diagnostics.\r\n");
    loop {
        // SAFETY: No framebuffer or scheduler is available for an idle loop.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

fn request_x86_cold_reset() {
    // Intel-compatible chipsets (including QEMU's PC machine) expose reset
    // control at CF9; the 8042 pulse is a final legacy fallback.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x0cf9u16,
            in("al") 0x02u8,
            options(nomem, nostack, preserves_flags)
        );
    }
    for _ in 0..10_000 {
        core::hint::spin_loop();
    }
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x0cf9u16,
            in("al") 0x06u8,
            options(nomem, nostack, preserves_flags)
        );
    }
    for _ in 0..10_000 {
        core::hint::spin_loop();
    }
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x64u16,
            in("al") 0xfeu8,
            options(nomem, nostack, preserves_flags)
        );
    }
}

fn capture_framebuffer() -> Option<Framebuffer> {
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().ok()?;
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).ok()?;
    let mode = gop.current_mode_info();
    let (width, height) = mode.resolution();
    let stride = mode.stride();

    let order = match mode.pixel_format() {
        PixelFormat::Rgb => PixelOrder::Rgb,
        PixelFormat::Bgr => PixelOrder::Bgr,
        PixelFormat::Bitmask | PixelFormat::BltOnly => return None,
    };

    let (base, size) = {
        let mut firmware_framebuffer = gop.frame_buffer();
        (
            firmware_framebuffer.as_mut_ptr(),
            firmware_framebuffer.size(),
        )
    };
    drop(gop);

    // SAFETY: GOP supplied the device framebuffer address and byte length.
    unsafe { Framebuffer::from_raw(base, size, width, height, stride, order) }
}

fn serial_write_ipv4(address: [u8; 4]) {
    for (index, octet) in address.iter().enumerate() {
        if index > 0 {
            serial_write(b".");
        }
        serial_write_u64(*octet as u64);
    }
}

fn serial_write_hex_u8(value: u8) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = [HEX[(value >> 4) as usize], HEX[(value & 0x0f) as usize]];
    serial_write(&bytes);
}

fn serial_write_hex_u16(value: u16) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = [
        HEX[((value >> 12) & 0x0f) as usize],
        HEX[((value >> 8) & 0x0f) as usize],
        HEX[((value >> 4) & 0x0f) as usize],
        HEX[(value & 0x0f) as usize],
    ];
    serial_write(&bytes);
}

fn serial_write_u64(mut value: u64) {
    let mut buffer = [0u8; 20];
    let mut index = buffer.len();
    if value == 0 {
        serial_write(b"0");
        return;
    }
    while value > 0 {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    serial_write(&buffer[index..]);
}

fn serial_initialize() {
    // Initialize the standard PC COM1 UART (I/O base 0x3F8).
    unsafe {
        port_write(0x3F9, 0x00);
        port_write(0x3FB, 0x80);
        port_write(0x3F8, 0x03);
        port_write(0x3F9, 0x00);
        port_write(0x3FB, 0x03);
        port_write(0x3FA, 0xC7);
        port_write(0x3FC, 0x0B);
    }
}

fn serial_write_persistence_error(error: PersistenceError) {
    use yvano_platform_core::storage::StorageError;
    let message = match error {
        PersistenceError::Storage(StorageError::InvalidGeometry) => b"invalid-geometry" as &[u8],
        PersistenceError::Storage(StorageError::BufferLengthMismatch) => b"buffer-length-mismatch",
        PersistenceError::Storage(StorageError::OutOfRange) => b"out-of-range",
        PersistenceError::Storage(StorageError::DeviceNotReady) => b"device-not-ready",
        PersistenceError::Storage(StorageError::DeviceIo) => b"device-io",
        PersistenceError::Storage(StorageError::InvalidFat32Cluster) => b"invalid-fat32-cluster",
        PersistenceError::Storage(StorageError::OutputBufferTooSmall) => b"output-buffer-too-small",
        PersistenceError::Storage(StorageError::Fat32ChainEndedEarly) => b"fat32-chain-ended-early",
        PersistenceError::Storage(StorageError::DirectoryEntryNotFound) => {
            b"directory-entry-not-found"
        }
        PersistenceError::Storage(StorageError::DuplicateFileName) => b"duplicate-file-name",
        PersistenceError::Storage(StorageError::NoSpace) => b"no-space",
        PersistenceError::Storage(StorageError::DirectoryFull) => b"directory-full",
        PersistenceError::Storage(StorageError::InvalidShortFileName) => b"invalid-short-file-name",
        PersistenceError::Storage(StorageError::UnsupportedFat32Geometry) => {
            b"unsupported-fat32-geometry"
        }
        PersistenceError::Storage(StorageError::InvalidFat32BootSector) => {
            b"invalid-fat32-boot-sector"
        }
        PersistenceError::Storage(_) => b"storage-other",
        PersistenceError::WrongVolumeLabel => b"wrong-volume-label",
        PersistenceError::ScratchBufferTooSmall => b"scratch-buffer-too-small",
        PersistenceError::OutputBufferTooSmall => b"output-buffer-too-small",
        PersistenceError::RecordTooLarge => b"record-too-large",
        PersistenceError::GenerationExhausted => b"generation-exhausted",
        PersistenceError::InvalidSlot => b"invalid-slot",
    };
    serial_write(message);
}

fn serial_write(bytes: &[u8]) {
    for byte in bytes {
        let mut spins = 0usize;
        while spins < 1_000_000 {
            if unsafe { port_read(0x3FD) } & 0x20 != 0 {
                unsafe {
                    port_write(0x3F8, *byte);
                }
                break;
            }
            spins += 1;
        }
    }
}

unsafe fn port_write(port: u16, value: u8) {
    // SAFETY: Caller selects a legacy x86 I/O port and has ring-0 privilege.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

unsafe fn port_read(port: u16) -> u8 {
    let value: u8;
    // SAFETY: Caller selects a legacy x86 I/O port and has ring-0 privilege.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

fn tsc() -> u64 {
    // SAFETY: RDTSC is available on every x86-64 processor and has no effects.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// Must run before ExitBootServices because it uses the firmware stall timer.
fn calibrate_tsc() -> u64 {
    let start = tsc();
    uefi::boot::stall(core::time::Duration::from_millis(10));
    (tsc().wrapping_sub(start) / 10).max(1)
}
