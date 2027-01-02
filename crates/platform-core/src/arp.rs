//! Bounded Ethernet ARP request and reply handling for IPv4 neighbours.

const ETH_HEADER: usize = 14;
const ARP_PACKET: usize = 28;

/// Parsed ARP IPv4 reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpReply {
    /// Hardware address of the sender.
    pub sender_mac: [u8; 6],
    /// Protocol address of the sender.
    pub sender_ip: [u8; 4],
}

/// ARP packet validation errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpError {
    /// Caller output buffer is too small.
    BufferTooSmall,
    /// Ethernet frame does not contain a supported Ethernet/IPv4 ARP packet.
    InvalidPacket,
    /// Reply is not addressed to this interface or queried IPv4 address.
    NotForInterface,
}

/// Build an Ethernet broadcast ARP request for an IPv4 neighbour.
pub fn build_request(
    local_mac: [u8; 6],
    local_ip: [u8; 4],
    target_ip: [u8; 4],
    output: &mut [u8],
) -> Result<usize, ArpError> {
    if output.len() < ETH_HEADER + ARP_PACKET {
        return Err(ArpError::BufferTooSmall);
    }
    output[..ETH_HEADER + ARP_PACKET].fill(0);
    output[..6].fill(0xff);
    output[6..12].copy_from_slice(&local_mac);
    output[12..14].copy_from_slice(&0x0806u16.to_be_bytes());

    let arp = &mut output[ETH_HEADER..ETH_HEADER + ARP_PACKET];
    arp[0..2].copy_from_slice(&1u16.to_be_bytes());
    arp[2..4].copy_from_slice(&0x0800u16.to_be_bytes());
    arp[4] = 6;
    arp[5] = 4;
    arp[6..8].copy_from_slice(&1u16.to_be_bytes());
    arp[8..14].copy_from_slice(&local_mac);
    arp[14..18].copy_from_slice(&local_ip);
    arp[24..28].copy_from_slice(&target_ip);
    Ok(ETH_HEADER + ARP_PACKET)
}

/// Parse an ARP reply for the specified local interface and target address.
pub fn parse_reply(
    frame: &[u8],
    local_mac: [u8; 6],
    local_ip: [u8; 4],
    target_ip: [u8; 4],
) -> Result<ArpReply, ArpError> {
    if frame.len() < ETH_HEADER + ARP_PACKET
        || u16::from_be_bytes([frame[12], frame[13]]) != 0x0806
    {
        return Err(ArpError::InvalidPacket);
    }
    let arp = &frame[ETH_HEADER..ETH_HEADER + ARP_PACKET];
    if u16::from_be_bytes([arp[0], arp[1]]) != 1
        || u16::from_be_bytes([arp[2], arp[3]]) != 0x0800
        || arp[4] != 6
        || arp[5] != 4
        || u16::from_be_bytes([arp[6], arp[7]]) != 2
    {
        return Err(ArpError::InvalidPacket);
    }
    if arp[18..24] != local_mac || arp[24..28] != local_ip || arp[14..18] != target_ip {
        return Err(ArpError::NotForInterface);
    }
    let mut sender_mac = [0u8; 6];
    let mut sender_ip = [0u8; 4];
    sender_mac.copy_from_slice(&arp[8..14]);
    sender_ip.copy_from_slice(&arp[14..18]);
    if sender_mac == [0; 6] || sender_mac == [0xff; 6] {
        return Err(ArpError::InvalidPacket);
    }
    Ok(ArpReply {
        sender_mac,
        sender_ip,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_arp_request_reply() {
        let local_mac = [0x52, 0x54, 0, 0x12, 0x34, 0x56];
        let local_ip = [10, 0, 2, 15];
        let target_ip = [10, 0, 2, 3];
        let mut request = [0u8; 64];
        let length = build_request(local_mac, local_ip, target_ip, &mut request).unwrap();
        assert_eq!(request[0..6], [0xff; 6]);
        assert_eq!(&request[12..14], &0x0806u16.to_be_bytes());
        assert_eq!(&request[20..22], &1u16.to_be_bytes());

        let mut reply = [0u8; 42];
        reply[..6].copy_from_slice(&local_mac);
        reply[6..12].copy_from_slice(&[0x52, 0x55, 0, 0x12, 0x34, 0x56]);
        reply[12..14].copy_from_slice(&0x0806u16.to_be_bytes());
        let arp = &mut reply[14..];
        arp[0..2].copy_from_slice(&1u16.to_be_bytes());
        arp[2..4].copy_from_slice(&0x0800u16.to_be_bytes());
        arp[4] = 6;
        arp[5] = 4;
        arp[6..8].copy_from_slice(&2u16.to_be_bytes());
        arp[8..14].copy_from_slice(&[0x52, 0x55, 0, 0x12, 0x34, 0x56]);
        arp[14..18].copy_from_slice(&target_ip);
        arp[18..24].copy_from_slice(&local_mac);
        arp[24..28].copy_from_slice(&local_ip);

        let parsed = parse_reply(&reply, local_mac, local_ip, target_ip).unwrap();
        assert_eq!(parsed.sender_ip, target_ip);
        assert_eq!(parsed.sender_mac, [0x52, 0x55, 0, 0x12, 0x34, 0x56]);
        assert_eq!(length, 42);
    }

    #[test]
    fn rejects_an_arp_reply_for_another_interface() {
        let mut output = [0u8; 64];
        assert_eq!(
            parse_reply(&output, [1; 6], [10, 0, 2, 15], [10, 0, 2, 3]),
            Err(ArpError::InvalidPacket)
        );
    }
}
