//! CMOS real-time clock reader for the x86 PC-compatible platform.
//!
//! The RTC is read in polling mode, so this module does not depend on IRQs or
//! a scheduler. Values are accepted only after two stable snapshots.

use super::{port_read, port_write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RtcTime {
    pub(super) second: u8,
    pub(super) minute: u8,
    pub(super) hour: u8,
    pub(super) day: u8,
    pub(super) month: u8,
    pub(super) year: u16,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RawTime {
    second: u8,
    minute: u8,
    hour: u8,
    day: u8,
    month: u8,
    year: u8,
    century: u8,
    status_b: u8,
}

pub(super) fn read() -> Option<RtcTime> {
    for _ in 0..8 {
        let first = read_raw()?;
        let second = read_raw()?;
        if first == second {
            return decode(second);
        }
    }
    None
}

fn read_raw() -> Option<RawTime> {
    // Wait for the RTC update-in-progress window to end.
    let mut ready = false;
    for _ in 0..100_000 {
        if read_register(0x0A) & 0x80 == 0 {
            ready = true;
            break;
        }
        core::hint::spin_loop();
    }
    if !ready {
        return None;
    }

    Some(RawTime {
        second: read_register(0x00),
        minute: read_register(0x02),
        hour: read_register(0x04),
        day: read_register(0x07),
        month: read_register(0x08),
        year: read_register(0x09),
        century: read_register(0x32),
        status_b: read_register(0x0B),
    })
}

fn read_register(index: u8) -> u8 {
    // SAFETY: CMOS index/data ports are accessed from ring 0 on x86 PCs.
    unsafe {
        port_write(0x70, index & 0x7F);
        port_read(0x71)
    }
}

fn decode(raw: RawTime) -> Option<RtcTime> {
    let binary_mode = raw.status_b & 0x04 != 0;
    let twenty_four_hour = raw.status_b & 0x02 != 0;
    let pm = raw.hour & 0x80 != 0;

    let second = decode_number(raw.second, binary_mode)?;
    let minute = decode_number(raw.minute, binary_mode)?;
    let mut hour = decode_number(raw.hour & 0x7F, binary_mode)?;
    let day = decode_number(raw.day, binary_mode)?;
    let month = decode_number(raw.month, binary_mode)?;
    let short_year = decode_number(raw.year, binary_mode)?;
    let century = decode_number(raw.century, binary_mode).unwrap_or(20);

    if !twenty_four_hour {
        hour %= 12;
        if pm {
            hour += 12;
        }
    }

    if second > 59 || minute > 59 || hour > 23 || day == 0 || day > 31 || month == 0 || month > 12 {
        return None;
    }

    let year = if (19..=99).contains(&century) {
        u16::from(century) * 100 + u16::from(short_year)
    } else {
        2000 + u16::from(short_year)
    };

    Some(RtcTime {
        second,
        minute,
        hour,
        day,
        month,
        year,
    })
}

fn decode_number(value: u8, binary_mode: bool) -> Option<u8> {
    if binary_mode {
        return Some(value);
    }
    let high = value >> 4;
    let low = value & 0x0F;
    if high > 9 || low > 9 {
        return None;
    }
    Some(high * 10 + low)
}
