//! Bounded DNS A-record query construction and response parsing.

/// DNS-specific validation errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsError {
    /// Query output buffer is too small or the name is invalid.
    InvalidName,
    /// Packet is truncated or malformed.
    InvalidPacket,
    /// Response identifier does not match the outstanding query.
    TransactionMismatch,
    /// Server returned a DNS error or truncated response.
    ServerFailure,
    /// The response contains no supported A record.
    NoIpv4Address,
}

/// One parsed IPv4 answer record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ARecord {
    /// IPv4 address.
    pub address: [u8; 4],
    /// Time-to-live in seconds.
    pub ttl: u32,
}

/// Build a recursive DNS A query for an ASCII hostname.
pub fn build_a_query(
    transaction_id: u16,
    hostname: &str,
    output: &mut [u8],
) -> Result<usize, DnsError> {
    if hostname.is_empty() || hostname.len() > 253 || !hostname.is_ascii() {
        return Err(DnsError::InvalidName);
    }

    let mut encoded = [0u8; 255];
    let mut encoded_len = 0usize;
    for label in hostname.split('.') {
        if label.is_empty()
            || label.len() > 63
            || !label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || label.starts_with('-')
            || label.ends_with('-')
        {
            return Err(DnsError::InvalidName);
        }
        let next = encoded_len + label.len() + 1;
        if next >= encoded.len() {
            return Err(DnsError::InvalidName);
        }
        encoded[encoded_len] = label.len() as u8;
        encoded[encoded_len + 1..next].copy_from_slice(label.as_bytes());
        encoded_len = next;
    }
    encoded[encoded_len] = 0;
    encoded_len += 1;

    let total_len = 12 + encoded_len + 4;
    if total_len > output.len() {
        return Err(DnsError::InvalidName);
    }
    output[..total_len].fill(0);
    output[..2].copy_from_slice(&transaction_id.to_be_bytes());
    output[2..4].copy_from_slice(&0x0100u16.to_be_bytes());
    output[4..6].copy_from_slice(&1u16.to_be_bytes());
    output[12..12 + encoded_len].copy_from_slice(&encoded[..encoded_len]);
    output[12 + encoded_len..14 + encoded_len].copy_from_slice(&1u16.to_be_bytes());
    output[14 + encoded_len..16 + encoded_len].copy_from_slice(&1u16.to_be_bytes());
    Ok(total_len)
}

/// Parse the first IPv4 A answer for the expected hostname.
///
/// Compression pointers are bounds-checked and limited to avoid pointer loops.
/// The caller must still authenticate the resolved endpoint using TLS.
pub fn parse_a_response(
    packet: &[u8],
    expected_id: u16,
    expected_hostname: &str,
) -> Result<ARecord, DnsError> {
    if packet.len() < 12 || expected_hostname.is_empty() {
        return Err(DnsError::InvalidPacket);
    }
    let transaction_id = read_u16(packet, 0)?;
    if transaction_id != expected_id {
        return Err(DnsError::TransactionMismatch);
    }
    let flags = read_u16(packet, 2)?;
    if flags & 0x8000 == 0 || flags & 0x7800 != 0 || flags & 0x0200 != 0 || flags & 0x000f != 0 {
        return Err(DnsError::ServerFailure);
    }
    let question_count = read_u16(packet, 4)? as usize;
    let answer_count = read_u16(packet, 6)? as usize;
    if question_count != 1 || answer_count == 0 {
        return Err(DnsError::NoIpv4Address);
    }

    let mut cursor = 12usize;
    let question_name = read_name(packet, &mut cursor)?;
    if !name_equals(question_name, expected_hostname) {
        return Err(DnsError::InvalidPacket);
    }
    if read_u16(packet, cursor)? != 1 || read_u16(packet, cursor + 2)? != 1 {
        return Err(DnsError::InvalidPacket);
    }
    cursor += 4;

    for _ in 0..answer_count {
        let _owner_name = read_name(packet, &mut cursor)?;
        let record_type = read_u16(packet, cursor)?;
        let class = read_u16(packet, cursor + 2)?;
        let ttl = read_u32(packet, cursor + 4)?;
        let length = read_u16(packet, cursor + 8)? as usize;
        cursor = cursor.checked_add(10).ok_or(DnsError::InvalidPacket)?;
        let end = cursor.checked_add(length).ok_or(DnsError::InvalidPacket)?;
        let data = packet.get(cursor..end).ok_or(DnsError::InvalidPacket)?;

        if record_type == 1 && class == 1 && length == 4 {
            let mut address = [0u8; 4];
            address.copy_from_slice(data);
            return Ok(ARecord { address, ttl });
        }
        cursor = end;
    }
    Err(DnsError::NoIpv4Address)
}

fn read_name<'a>(packet: &'a [u8], cursor: &mut usize) -> Result<&'a [u8], DnsError> {
    let start = *cursor;
    let mut position = start;
    let mut consumed = false;
    let mut jumps = 0usize;
    loop {
        let length = *packet.get(position).ok_or(DnsError::InvalidPacket)?;
        if length & 0xc0 == 0xc0 {
            let second = *packet.get(position + 1).ok_or(DnsError::InvalidPacket)?;
            let pointer = (((length & 0x3f) as usize) << 8) | second as usize;
            if pointer >= packet.len() || pointer == position || jumps >= 16 {
                return Err(DnsError::InvalidPacket);
            }
            if !consumed {
                *cursor = position + 2;
                consumed = true;
            }
            position = pointer;
            jumps += 1;
            continue;
        }
        if length & 0xc0 != 0 || length > 63 {
            return Err(DnsError::InvalidPacket);
        }
        position += 1;
        if length == 0 {
            if !consumed {
                *cursor = position;
            }
            let end = if consumed { start } else { position };
            return Ok(&packet[start..end]);
        }
        let end = position
            .checked_add(length as usize)
            .ok_or(DnsError::InvalidPacket)?;
        packet.get(position..end).ok_or(DnsError::InvalidPacket)?;
        position = end;
    }
}

fn name_equals(encoded: &[u8], expected: &str) -> bool {
    let mut cursor = 0usize;
    let mut label_index = 0usize;
    while cursor < encoded.len() {
        let length = encoded[cursor] as usize;
        cursor += 1;
        if length == 0 {
            return cursor == encoded.len() && label_index == expected.split('.').count();
        }
        let Some(label) = encoded.get(cursor..cursor + length) else {
            return false;
        };
        let Some(expected_label) = expected.split('.').nth(label_index) else {
            return false;
        };
        if !label.eq_ignore_ascii_case(expected_label.as_bytes()) {
            return false;
        }
        label_index += 1;
        cursor += length;
    }
    false
}

fn read_u16(packet: &[u8], offset: usize) -> Result<u16, DnsError> {
    let bytes = packet
        .get(offset..offset + 2)
        .ok_or(DnsError::InvalidPacket)?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32(packet: &[u8], offset: usize) -> Result<u32, DnsError> {
    let bytes = packet
        .get(offset..offset + 4)
        .ok_or(DnsError::InvalidPacket)?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_recursive_a_query() {
        let mut output = [0u8; 512];
        let length = build_a_query(0x1234, "api.github.com", &mut output).unwrap();
        assert_eq!(&output[..2], &[0x12, 0x34]);
        assert_eq!(&output[2..4], &[0x01, 0x00]);
        assert_eq!(&output[4..6], &[0, 1]);
        assert_eq!(&output[length - 4..length], &[0, 1, 0, 1]);
    }

    #[test]
    fn parses_compressed_ipv4_answer() {
        let mut query = [0u8; 512];
        let query_len = build_a_query(0x1234, "api.github.com", &mut query).unwrap();
        let mut response = [0u8; 512];
        response[..query_len].copy_from_slice(&query[..query_len]);
        response[2..4].copy_from_slice(&0x8180u16.to_be_bytes());
        response[6..8].copy_from_slice(&1u16.to_be_bytes());
        let mut cursor = query_len;
        response[cursor..cursor + 2].copy_from_slice(&0xc00cu16.to_be_bytes());
        cursor += 2;
        response[cursor..cursor + 2].copy_from_slice(&1u16.to_be_bytes());
        response[cursor + 2..cursor + 4].copy_from_slice(&1u16.to_be_bytes());
        response[cursor + 4..cursor + 8].copy_from_slice(&60u32.to_be_bytes());
        response[cursor + 8..cursor + 10].copy_from_slice(&4u16.to_be_bytes());
        response[cursor + 10..cursor + 14].copy_from_slice(&[140, 82, 112, 3]);
        cursor += 14;

        let record = parse_a_response(&response[..cursor], 0x1234, "api.github.com").unwrap();
        assert_eq!(record.address, [140, 82, 112, 3]);
        assert_eq!(record.ttl, 60);
    }

    #[test]
    fn rejects_wrong_transaction_id_and_invalid_hostname() {
        let mut output = [0u8; 64];
        assert_eq!(
            build_a_query(1, "bad..name", &mut output),
            Err(DnsError::InvalidName)
        );
        assert_eq!(
            parse_a_response(&[0; 12], 2, "api.github.com"),
            Err(DnsError::TransactionMismatch)
        );
    }
}
