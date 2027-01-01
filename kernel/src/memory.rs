//! Physical frame allocator bootstrap.
//!
//! This allocator only returns physical addresses from UEFI conventional
//! memory descriptors. It does not map or dereference those addresses; a
//! virtual-memory subsystem must be established before using allocated frames.

use uefi::{boot::MemoryType, mem::memory_map::MemoryMap};

pub(super) const PAGE_SIZE_FOR_DIAGNOSTICS: u64 = 4096;
const PAGE_SIZE: u64 = PAGE_SIZE_FOR_DIAGNOSTICS;
const MIN_ALLOCATABLE_ADDRESS: u64 = 0x10_0000;
const MAX_REGIONS: usize = 128;

#[derive(Clone, Copy)]
struct FrameRegion {
    next: u64,
    end: u64,
}

impl FrameRegion {
    const EMPTY: Self = Self { next: 0, end: 0 };
}

/// A bounded allocator for physical 4 KiB frames described as conventional RAM.
pub(super) struct PhysicalFrameAllocator {
    regions: [FrameRegion; MAX_REGIONS],
    region_count: usize,
    current_region: usize,
    total_frames: u64,
    available_frames: u64,
    allocated_frames: u64,
}

impl PhysicalFrameAllocator {
    /// Build an allocator from the final UEFI memory map.
    ///
    /// Only conventional memory above the first MiB is considered. Loader,
    /// runtime, ACPI, MMIO, and framebuffer ranges are deliberately excluded.
    pub(super) fn from_memory_map(map: &impl MemoryMap) -> Self {
        let mut allocator = Self {
            regions: [FrameRegion::EMPTY; MAX_REGIONS],
            region_count: 0,
            current_region: 0,
            total_frames: 0,
            available_frames: 0,
            allocated_frames: 0,
        };

        for descriptor in map.entries() {
            if descriptor.ty != MemoryType::CONVENTIONAL || allocator.region_count == MAX_REGIONS {
                continue;
            }

            let Some(byte_len) = descriptor.page_count.checked_mul(PAGE_SIZE) else {
                continue;
            };
            let Some(end) = descriptor.phys_start.checked_add(byte_len) else {
                continue;
            };
            let start = descriptor.phys_start.max(MIN_ALLOCATABLE_ADDRESS);
            let Some(aligned_start) = start.checked_add(PAGE_SIZE - 1) else {
                continue;
            };
            let aligned_start = aligned_start & !(PAGE_SIZE - 1);

            if aligned_start >= end {
                continue;
            }

            let frame_count = (end - aligned_start) / PAGE_SIZE;
            if frame_count == 0 {
                continue;
            }

            allocator.regions[allocator.region_count] = FrameRegion {
                next: aligned_start,
                end,
            };
            allocator.region_count += 1;
            allocator.total_frames = allocator.total_frames.saturating_add(frame_count);
        }

        allocator.available_frames = allocator.total_frames;
        allocator
    }

    /// Total number of conventional 4 KiB frames captured at initialization.
    pub(super) fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Number of conventional memory regions retained by the bounded allocator.
    pub(super) fn region_count(&self) -> usize {
        self.region_count
    }

    /// Number of frames not yet handed to a caller.
    pub(super) fn available_frames(&self) -> u64 {
        self.available_frames
    }

    /// Number of frames handed out since initialization.
    pub(super) fn allocated_frames(&self) -> u64 {
        self.allocated_frames
    }

    /// Return the next physical frame address, or None when exhausted.
    pub(super) fn allocate_frame(&mut self) -> Option<u64> {
        while self.current_region < self.region_count {
            let region = &mut self.regions[self.current_region];
            if region.next < region.end {
                let address = region.next;
                let next = address.checked_add(PAGE_SIZE)?;
                region.next = next;
                self.available_frames = self.available_frames.saturating_sub(1);
                self.allocated_frames = self.allocated_frames.saturating_add(1);
                return Some(address);
            }
            self.current_region += 1;
        }

        None
    }
}
