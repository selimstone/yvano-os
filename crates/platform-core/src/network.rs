//! Bounded Ethernet, IPv4, UDP and TCP packet decoders.
//!
//! These parsers do not claim to be a complete network stack. A NIC driver,
//! DHCP/DNS clients and a TCP connection state machine must provide I/O.

/// Errors produced by packet decoders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketError {
    /// Packet ended before the requested header was complete.
    Truncated,
    /// IP version is not IPv4.
    InvalidIpv4Version,
    /// IPv4 header length is outside the supported range.
    InvalidIpv4HeaderLength,
    /// IPv4 total length is inconsistent with the provided buffer.
    InvalidIpv4TotalLength,
    /// IPv4 header checksum is invalid.
    InvalidIpv4Checksum,
    /// Fragmented IPv4 packets are not reassembled by this parser.
    FragmentationUnsupported,
    /// UDP length is smaller than its header or beyond the IPv4 payload.
    InvalidUdpLength,
    /// Non-zero UDP checksum does not validate.
    InvalidUdpChecksum,
    /// TCP data offset is invalid or exceeds the segment.
    InvalidTcpHeaderLength,
}

/// Borrowed Ethernet frame with its validated payload range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EthernetFrame<'a> {
    /// Destination MAC address.
    pub destination: [u8; 6],
    /// Source MAC address.
    pub source: [u8; 6],
    /// EtherType.
    pub ether_type: u16,
    /// Frame payload, excluding the Ethernet header.
    pub payload: &'a [u8],
}

/// Decode an Ethernet II frame.
pub fn parse_ethernet(frame: &[u8]) -> Result<EthernetFrame<'_>, PacketError> {
    if frame.len() < 14 {
        return Err(PacketError::Truncated);
    }
    let mut destination = [0u8; 6];
    let mut source = [0u8; 6];
    destination.copy_from_slice(&frame[..6]);
    source.copy_from_slice(&frame[6..12]);
    Ok(EthernetFrame {
        destination,
        source,
        ether_type: u16::from_be_bytes([frame[12], frame[13]]),
        payload: &frame[14..],
    })
}

/// Borrowed IPv4 packet after validating its header and total length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4Packet<'a> {
    /// Source IPv4 address.
    pub source: [u8; 4],
    /// Destination IPv4 address.
    pub destination: [u8; 4],
    /// IP protocol number.
    pub protocol: u8,
    /// Time to live.
    pub ttl: u8,
    /// IPv4 payload.
    pub payload: &'a [u8],
}

/// Parse an unfragmented IPv4 packet and verify its header checksum.
pub fn parse_ipv4(packet: &[u8]) -> Result<Ipv4Packet<'_>, PacketError> {
    if packet.len() < 20 {
        return Err(PacketError::Truncated);
    }
    if packet[0] >> 4 != 4 {
        return Err(PacketError::InvalidIpv4Version);
    }
    let header_len = ((packet[0] & 0x0f) as usize) * 4;
    if !(20..=60).contains(&header_len) || packet.len() < header_len {
        return Err(PacketError::InvalidIpv4HeaderLength);
    }
    let total_len = u16::from_be_bytes([packet[2], packet[3]]) as usize;
    if total_len < header_len || total_len > packet.len() {
        return Err(PacketError::InvalidIpv4TotalLength);
    }
    if internet_checksum(&packet[..header_len]) != 0 {
        return Err(PacketError::InvalidIpv4Checksum);
    }
    let fragment = u16::from_be_bytes([packet[6], packet[7]]);
    if fragment & 0x3fff != 0 {
        return Err(PacketError::FragmentationUnsupported);
    }

    let mut source = [0u8; 4];
    let mut destination = [0u8; 4];
    source.copy_from_slice(&packet[12..16]);
    destination.copy_from_slice(&packet[16..20]);
    Ok(Ipv4Packet {
        source,
        destination,
        protocol: packet[9],
        ttl: packet[8],
        payload: &packet[header_len..total_len],
    })
}

/// Borrowed UDP datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpDatagram<'a> {
    /// Source port.
    pub source_port: u16,
    /// Destination port.
    pub destination_port: u16,
    /// Datagram payload.
    pub payload: &'a [u8],
}

/// Parse UDP and validate a non-zero IPv4 UDP checksum.
pub fn parse_udp(
    segment: &[u8],
    source_ip: [u8; 4],
    destination_ip: [u8; 4],
) -> Result<UdpDatagram<'_>, PacketError> {
    if segment.len() < 8 {
        return Err(PacketError::Truncated);
    }
    let length = u16::from_be_bytes([segment[4], segment[5]]) as usize;
    if length < 8 || length > segment.len() {
        return Err(PacketError::InvalidUdpLength);
    }
    let checksum = u16::from_be_bytes([segment[6], segment[7]]);
    if checksum != 0 && udp_checksum(source_ip, destination_ip, &segment[..length]) != 0 {
        return Err(PacketError::InvalidUdpChecksum);
    }
    Ok(UdpDatagram {
        source_port: u16::from_be_bytes([segment[0], segment[1]]),
        destination_port: u16::from_be_bytes([segment[2], segment[3]]),
        payload: &segment[8..length],
    })
}

/// Borrowed TCP segment header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpSegment<'a> {
    /// Source port.
    pub source_port: u16,
    /// Destination port.
    pub destination_port: u16,
    /// Sequence number.
    pub sequence: u32,
    /// Acknowledgement number.
    pub acknowledgement: u32,
    /// Nine TCP control bits, including NS.
    pub flags: u16,
    /// Advertised receive window.
    pub window: u16,
    /// TCP payload.
    pub payload: &'a [u8],
}

/// Parse a TCP segment's bounded header. Checksum and connection state are handled
/// by the transport layer, not this structural decoder.
pub fn parse_tcp(segment: &[u8]) -> Result<TcpSegment<'_>, PacketError> {
    if segment.len() < 20 {
        return Err(PacketError::Truncated);
    }
    let header_len = ((segment[12] >> 4) as usize) * 4;
    if !(20..=60).contains(&header_len) || header_len > segment.len() {
        return Err(PacketError::InvalidTcpHeaderLength);
    }
    Ok(TcpSegment {
        source_port: u16::from_be_bytes([segment[0], segment[1]]),
        destination_port: u16::from_be_bytes([segment[2], segment[3]]),
        sequence: u32::from_be_bytes([segment[4], segment[5], segment[6], segment[7]]),
        acknowledgement: u32::from_be_bytes([segment[8], segment[9], segment[10], segment[11]]),
        flags: (((segment[12] & 1) as u16) << 8) | segment[13] as u16,
        window: u16::from_be_bytes([segment[14], segment[15]]),
        payload: &segment[header_len..],
    })
}

/// Build an Ethernet II / IPv4 / UDP frame with valid IPv4 and UDP checksums.
#[allow(clippy::too_many_arguments)]
pub fn build_udp_ipv4_frame(
    source_mac: [u8; 6],
    destination_mac: [u8; 6],
    source_ip: [u8; 4],
    destination_ip: [u8; 4],
    source_port: u16,
    destination_port: u16,
    payload: &[u8],
    output: &mut [u8],
) -> Result<usize, PacketError> {
    let udp_length = 8usize
        .checked_add(payload.len())
        .ok_or(PacketError::InvalidUdpLength)?;
    let ip_length = 20usize
        .checked_add(udp_length)
        .ok_or(PacketError::InvalidIpv4TotalLength)?;
    let frame_length = 14usize
        .checked_add(ip_length)
        .ok_or(PacketError::InvalidIpv4TotalLength)?;
    if udp_length > u16::MAX as usize
        || ip_length > u16::MAX as usize
        || frame_length > output.len()
    {
        return Err(PacketError::Truncated);
    }

    output[..frame_length].fill(0);
    output[..6].copy_from_slice(&destination_mac);
    output[6..12].copy_from_slice(&source_mac);
    output[12..14].copy_from_slice(&0x0800u16.to_be_bytes());

    let ip = &mut output[14..14 + ip_length];
    ip[0] = 0x45;
    ip[2..4].copy_from_slice(&(ip_length as u16).to_be_bytes());
    ip[6..8].copy_from_slice(&0x4000u16.to_be_bytes());
    ip[8] = 64;
    ip[9] = 17;
    ip[12..16].copy_from_slice(&source_ip);
    ip[16..20].copy_from_slice(&destination_ip);
    let ip_checksum = internet_checksum(&ip[..20]);
    ip[10..12].copy_from_slice(&ip_checksum.to_be_bytes());

    let udp = &mut ip[20..];
    udp[..2].copy_from_slice(&source_port.to_be_bytes());
    udp[2..4].copy_from_slice(&destination_port.to_be_bytes());
    udp[4..6].copy_from_slice(&(udp_length as u16).to_be_bytes());
    udp[8..].copy_from_slice(payload);
    let mut checksum = udp_checksum(source_ip, destination_ip, udp);
    if checksum == 0 {
        checksum = 0xffff;
    }
    udp[6..8].copy_from_slice(&checksum.to_be_bytes());
    Ok(frame_length)
}

/// Internet checksum (RFC 1071).
pub fn internet_checksum(bytes: &[u8]) -> u16 {
    let mut sum = 0u32;
    let (pairs, remainder) = bytes.as_chunks::<2>();
    for pair in pairs {
        sum += u16::from_be_bytes([pair[0], pair[1]]) as u32;
    }
    if let Some(last) = remainder.first() {
        sum += (*last as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Compute the IPv4 UDP pseudo-header checksum. A valid packet returns zero.
pub fn udp_checksum(source: [u8; 4], destination: [u8; 4], segment: &[u8]) -> u16 {
    let mut sum = 0u32;
    for pair in source
        .as_chunks::<2>()
        .0
        .iter()
        .chain(destination.as_chunks::<2>().0.iter())
    {
        sum += u16::from_be_bytes([pair[0], pair[1]]) as u32;
    }
    sum += 17;
    sum += segment.len() as u32;
    let (pairs, remainder) = segment.as_chunks::<2>();
    for pair in pairs {
        sum += u16::from_be_bytes([pair[0], pair[1]]) as u32;
    }
    if let Some(last) = remainder.first() {
        sum += (*last as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ethernet_and_ipv4() {
        let mut frame = [0u8; 34];
        frame[12..14].copy_from_slice(&0x0800u16.to_be_bytes());
        let ip = &mut frame[14..];
        ip[0] = 0x45;
        ip[2..4].copy_from_slice(&20u16.to_be_bytes());
        ip[8] = 64;
        ip[9] = 17;
        ip[12..16].copy_from_slice(&[192, 0, 2, 1]);
        ip[16..20].copy_from_slice(&[198, 51, 100, 2]);
        let sum = internet_checksum(&ip[..20]);
        ip[10..12].copy_from_slice(&sum.to_be_bytes());

        let ethernet = parse_ethernet(&frame).unwrap();
        assert_eq!(ethernet.ether_type, 0x0800);
        let ipv4 = parse_ipv4(ethernet.payload).unwrap();
        assert_eq!(ipv4.source, [192, 0, 2, 1]);
        assert_eq!(ipv4.protocol, 17);
    }

    #[test]
    fn builds_udp_frame_with_valid_checksums() {
        let mut frame = [0u8; 128];
        let length = build_udp_ipv4_frame(
            [2, 0, 0, 0, 0, 1],
            [2, 0, 0, 0, 0, 2],
            [10, 0, 2, 15],
            [10, 0, 2, 3],
            53000,
            53,
            b"dns-query",
            &mut frame,
        )
        .unwrap();
        let ethernet = parse_ethernet(&frame[..length]).unwrap();
        let ipv4 = parse_ipv4(ethernet.payload).unwrap();
        let udp = parse_udp(ipv4.payload, ipv4.source, ipv4.destination).unwrap();
        assert_eq!(udp.source_port, 53000);
        assert_eq!(udp.destination_port, 53);
        assert_eq!(udp.payload, b"dns-query");
    }

    #[test]
    fn rejects_bad_ipv4_checksum() {
        let mut packet = [0u8; 20];
        packet[0] = 0x45;
        packet[2..4].copy_from_slice(&20u16.to_be_bytes());
        assert_eq!(parse_ipv4(&packet), Err(PacketError::InvalidIpv4Checksum));
    }

    #[test]
    fn rejects_truncated_tcp_header() {
        assert_eq!(parse_tcp(&[0; 19]), Err(PacketError::Truncated));
    }
}
