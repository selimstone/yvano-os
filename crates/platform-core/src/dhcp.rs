//! Minimal DHCPv4 client packet construction and reply validation for early
//! network bring-up. It supports one IPv4 lease on one Ethernet interface.

use crate::network::{internet_checksum, parse_ethernet, parse_ipv4, parse_udp};

const ETH_HEADER: usize = 14;
const IPV4_HEADER: usize = 20;
const UDP_HEADER: usize = 8;
const BOOTP_FIXED: usize = 236;
const DHCP_COOKIE: [u8; 4] = [99, 130, 83, 99];
const DHCP_PORT_SERVER: u16 = 67;
const DHCP_PORT_CLIENT: u16 = 68;
const BROADCAST_MAC: [u8; 6] = [0xff; 6];
const BROADCAST_IP: [u8; 4] = [255; 4];

/// DHCP client state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DhcpState {
    /// No discover packet has been sent.
    Init,
    /// DHCP Discover was transmitted.
    DiscoverSent,
    /// A valid DHCP Offer was received.
    Offered,
    /// DHCP Request was transmitted.
    RequestSent,
    /// A valid DHCP ACK was received.
    Bound,
    /// DHCP server rejected the request.
    Failed,
}

/// Errors returned by DHCP packet generation or reply parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DhcpError {
    /// Caller-provided frame buffer is too small.
    BufferTooSmall,
    /// Client is not in the state required for this operation.
    InvalidState,
    /// Reply is truncated or not a supported DHCP/IPv4/UDP frame.
    InvalidPacket,
    /// Reply transaction ID or client hardware address does not match.
    TransactionMismatch,
    /// Required DHCP options are missing or malformed.
    InvalidOptions,
}

/// A valid DHCP lease returned by a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DhcpLease {
    /// Assigned client IPv4 address.
    pub address: [u8; 4],
    /// Subnet mask (all zero when not supplied).
    pub subnet_mask: [u8; 4],
    /// First router address (all zero when not supplied).
    pub router: [u8; 4],
    /// First DNS server address (all zero when not supplied).
    pub dns_server: [u8; 4],
    /// Lease duration in seconds (zero when not supplied).
    pub lease_seconds: u32,
    /// DHCP server identifier.
    pub server: [u8; 4],
}

/// One bounded DHCP client.
pub struct DhcpClient {
    transaction_id: u32,
    mac_address: [u8; 6],
    state: DhcpState,
    offered: Option<DhcpLease>,
}

impl DhcpClient {
    /// Create a client. The transaction ID is mixed from the MAC and a
    /// caller-provided boot nonce; it must be unique among concurrent clients.
    pub const fn new(mac_address: [u8; 6], boot_nonce: u32) -> Self {
        let mac_mix = ((mac_address[0] as u32) << 24)
            ^ ((mac_address[1] as u32) << 16)
            ^ ((mac_address[4] as u32) << 8)
            ^ mac_address[5] as u32;
        Self {
            transaction_id: boot_nonce ^ mac_mix ^ 0x5941_564f,
            mac_address,
            state: DhcpState::Init,
            offered: None,
        }
    }

    /// Current DHCP state.
    pub const fn state(&self) -> DhcpState {
        self.state
    }

    /// Create and queue a DHCP Discover Ethernet frame.
    pub fn build_discover(&mut self, output: &mut [u8]) -> Result<usize, DhcpError> {
        if self.state != DhcpState::Init {
            return Err(DhcpError::InvalidState);
        }
        let mut options = [0u8; 32];
        let mut length = 0usize;
        push_option(&mut options, &mut length, 53, &[1])?;
        push_option(&mut options, &mut length, 55, &[1, 3, 6, 51, 54])?;
        options[length] = 255;
        length += 1;

        let frame_len = build_frame(
            output,
            self.transaction_id,
            self.mac_address,
            [0; 4],
            &options[..length],
        )?;
        self.state = DhcpState::DiscoverSent;
        Ok(frame_len)
    }

    /// Parse a server Offer or ACK received as a complete Ethernet frame.
    ///
    /// The reply transaction ID and client hardware address must match.
    pub fn receive(&mut self, frame: &[u8]) -> Result<Option<DhcpLease>, DhcpError> {
        if !matches!(self.state, DhcpState::DiscoverSent | DhcpState::RequestSent) {
            return Err(DhcpError::InvalidState);
        }
        let ethernet = parse_ethernet(frame).map_err(|_| DhcpError::InvalidPacket)?;
        if ethernet.ether_type != 0x0800 {
            return Err(DhcpError::InvalidPacket);
        }
        let ipv4 = parse_ipv4(ethernet.payload).map_err(|_| DhcpError::InvalidPacket)?;
        if ipv4.protocol != 17 {
            return Err(DhcpError::InvalidPacket);
        }
        let udp = parse_udp(ipv4.payload, ipv4.source, ipv4.destination)
            .map_err(|_| DhcpError::InvalidPacket)?;
        if udp.source_port != DHCP_PORT_SERVER || udp.destination_port != DHCP_PORT_CLIENT {
            return Err(DhcpError::InvalidPacket);
        }
        let message = udp.payload;
        if message.len() < BOOTP_FIXED + 4
            || message[0] != 2
            || message[1] != 1
            || message[2] != 6
            || message[236..240] != DHCP_COOKIE
        {
            return Err(DhcpError::InvalidPacket);
        }

        let xid = u32::from_be_bytes([message[4], message[5], message[6], message[7]]);
        if xid != self.transaction_id || message[28..34] != self.mac_address {
            return Err(DhcpError::TransactionMismatch);
        }

        let mut address = [0u8; 4];
        address.copy_from_slice(&message[16..20]);
        let options = parse_options(&message[240..])?;
        let message_type = options.message_type.ok_or(DhcpError::InvalidOptions)?;

        match (self.state, message_type) {
            (DhcpState::DiscoverSent, 2) => {
                let server = options.server.ok_or(DhcpError::InvalidOptions)?;
                if address == [0; 4] {
                    return Err(DhcpError::InvalidOptions);
                }
                let lease = DhcpLease {
                    address,
                    subnet_mask: options.subnet_mask.unwrap_or([0; 4]),
                    router: options.router.unwrap_or([0; 4]),
                    dns_server: options.dns_server.unwrap_or([0; 4]),
                    lease_seconds: options.lease_seconds.unwrap_or(0),
                    server,
                };
                self.offered = Some(lease);
                self.state = DhcpState::Offered;
                Ok(Some(lease))
            }
            (DhcpState::RequestSent, 5) => {
                let server = options.server.ok_or(DhcpError::InvalidOptions)?;
                if address == [0; 4] {
                    return Err(DhcpError::InvalidOptions);
                }
                let lease = DhcpLease {
                    address,
                    subnet_mask: options.subnet_mask.unwrap_or([0; 4]),
                    router: options.router.unwrap_or([0; 4]),
                    dns_server: options.dns_server.unwrap_or([0; 4]),
                    lease_seconds: options.lease_seconds.unwrap_or(0),
                    server,
                };
                self.state = DhcpState::Bound;
                self.offered = Some(lease);
                Ok(Some(lease))
            }
            (DhcpState::RequestSent, 6) => {
                self.state = DhcpState::Failed;
                Err(DhcpError::InvalidOptions)
            }
            _ => Err(DhcpError::InvalidOptions),
        }
    }

    /// Create the DHCP Request for the previously received Offer.
    pub fn build_request(&mut self, output: &mut [u8]) -> Result<usize, DhcpError> {
        if self.state != DhcpState::Offered {
            return Err(DhcpError::InvalidState);
        }
        let offer = self.offered.ok_or(DhcpError::InvalidState)?;
        let mut options = [0u8; 48];
        let mut length = 0usize;
        push_option(&mut options, &mut length, 53, &[3])?;
        push_option(&mut options, &mut length, 50, &offer.address)?;
        push_option(&mut options, &mut length, 54, &offer.server)?;
        push_option(&mut options, &mut length, 55, &[1, 3, 6, 51, 54])?;
        options[length] = 255;
        length += 1;

        let frame_len = build_frame(
            output,
            self.transaction_id,
            self.mac_address,
            offer.server,
            &options[..length],
        )?;
        self.state = DhcpState::RequestSent;
        Ok(frame_len)
    }

    /// Return the lease only after a valid DHCP ACK.
    pub const fn lease(&self) -> Option<DhcpLease> {
        if matches!(self.state, DhcpState::Bound) {
            self.offered
        } else {
            None
        }
    }
}

struct ParsedOptions {
    message_type: Option<u8>,
    subnet_mask: Option<[u8; 4]>,
    router: Option<[u8; 4]>,
    dns_server: Option<[u8; 4]>,
    lease_seconds: Option<u32>,
    server: Option<[u8; 4]>,
}

fn parse_options(options: &[u8]) -> Result<ParsedOptions, DhcpError> {
    let mut parsed = ParsedOptions {
        message_type: None,
        subnet_mask: None,
        router: None,
        dns_server: None,
        lease_seconds: None,
        server: None,
    };
    let mut cursor = 0usize;
    let mut ended = false;
    while cursor < options.len() {
        let code = options[cursor];
        cursor += 1;
        match code {
            0 => continue,
            255 => {
                ended = true;
                break;
            }
            _ => {}
        }
        let length = *options.get(cursor).ok_or(DhcpError::InvalidOptions)? as usize;
        cursor += 1;
        let end = cursor.checked_add(length).ok_or(DhcpError::InvalidOptions)?;
        let value = options.get(cursor..end).ok_or(DhcpError::InvalidOptions)?;
        match code {
            53 if length == 1 => parsed.message_type = Some(value[0]),
            1 if length == 4 => {
                let mut address = [0u8; 4];
                address.copy_from_slice(value);
                parsed.subnet_mask = Some(address);
            }
            3 if length >= 4 && length % 4 == 0 => {
                let mut address = [0u8; 4];
                address.copy_from_slice(&value[..4]);
                parsed.router = Some(address);
            }
            6 if length >= 4 && length % 4 == 0 => {
                let mut address = [0u8; 4];
                address.copy_from_slice(&value[..4]);
                parsed.dns_server = Some(address);
            }
            51 if length == 4 => {
                parsed.lease_seconds =
                    Some(u32::from_be_bytes([value[0], value[1], value[2], value[3]]));
            }
            54 if length == 4 => {
                let mut address = [0u8; 4];
                address.copy_from_slice(value);
                parsed.server = Some(address);
            }
            _ => {}
        }
        cursor = end;
    }
    if !ended {
        return Err(DhcpError::InvalidOptions);
    }
    Ok(parsed)
}

fn push_option(
    output: &mut [u8],
    cursor: &mut usize,
    code: u8,
    value: &[u8],
) -> Result<(), DhcpError> {
    let end = (*cursor)
        .checked_add(value.len() + 2)
        .ok_or(DhcpError::BufferTooSmall)?;
    if end > output.len() || value.len() > u8::MAX as usize {
        return Err(DhcpError::BufferTooSmall);
    }
    output[*cursor] = code;
    output[*cursor + 1] = value.len() as u8;
    output[*cursor + 2..end].copy_from_slice(value);
    *cursor = end;
    Ok(())
}

fn build_frame(
    output: &mut [u8],
    xid: u32,
    mac: [u8; 6],
    server_ip: [u8; 4],
    options: &[u8],
) -> Result<usize, DhcpError> {
    let dhcp_len = BOOTP_FIXED + 4 + options.len();
    let udp_len = UDP_HEADER + dhcp_len;
    let ip_len = IPV4_HEADER + udp_len;
    let frame_len = ETH_HEADER + ip_len;
    if frame_len > output.len() || ip_len > u16::MAX as usize || udp_len > u16::MAX as usize {
        return Err(DhcpError::BufferTooSmall);
    }
    output[..frame_len].fill(0);

    output[..6].copy_from_slice(&BROADCAST_MAC);
    output[6..12].copy_from_slice(&mac);
    output[12..14].copy_from_slice(&0x0800u16.to_be_bytes());

    let ip = &mut output[ETH_HEADER..ETH_HEADER + ip_len];
    ip[0] = 0x45;
    ip[2..4].copy_from_slice(&(ip_len as u16).to_be_bytes());
    ip[4..6].copy_from_slice(&(xid as u16).to_be_bytes());
    ip[8] = 64;
    ip[9] = 17;
    ip[12..16].copy_from_slice(&[0; 4]);
    ip[16..20].copy_from_slice(&BROADCAST_IP);
    let ip_checksum = internet_checksum(&ip[..IPV4_HEADER]);
    ip[10..12].copy_from_slice(&ip_checksum.to_be_bytes());

    let udp = &mut ip[IPV4_HEADER..];
    udp[..2].copy_from_slice(&DHCP_PORT_CLIENT.to_be_bytes());
    udp[2..4].copy_from_slice(&DHCP_PORT_SERVER.to_be_bytes());
    udp[4..6].copy_from_slice(&(udp_len as u16).to_be_bytes());
    udp[6..8].fill(0);

    let message = &mut udp[UDP_HEADER..];
    message[0] = 1;
    message[1] = 1;
    message[2] = 6;
    message[4..8].copy_from_slice(&xid.to_be_bytes());
    message[10..12].copy_from_slice(&0x8000u16.to_be_bytes());
    message[12..16].copy_from_slice(&[0; 4]);
    message[16..20].copy_from_slice(&server_ip);
    message[28..34].copy_from_slice(&mac);
    message[236..240].copy_from_slice(&DHCP_COOKIE);
    message[240..240 + options.len()].copy_from_slice(options);
    Ok(frame_len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(
        xid: u32,
        mac: [u8; 6],
        message_type: u8,
        address: [u8; 4],
        output: &mut [u8],
    ) -> usize {
        let mut options = [0u8; 64];
        let mut cursor = 0usize;
        push_option(&mut options, &mut cursor, 53, &[message_type]).unwrap();
        push_option(&mut options, &mut cursor, 54, &[10, 0, 2, 2]).unwrap();
        push_option(&mut options, &mut cursor, 1, &[255, 255, 255, 0]).unwrap();
        push_option(&mut options, &mut cursor, 3, &[10, 0, 2, 2]).unwrap();
        push_option(&mut options, &mut cursor, 6, &[10, 0, 2, 3]).unwrap();
        push_option(&mut options, &mut cursor, 51, &[0, 0, 0x0e, 0x10]).unwrap();
        options[cursor] = 255;
        cursor += 1;

        let dhcp_len = BOOTP_FIXED + 4 + cursor;
        let udp_len = UDP_HEADER + dhcp_len;
        let ip_len = IPV4_HEADER + udp_len;
        let frame_len = ETH_HEADER + ip_len;
        output[..frame_len].fill(0);
        output[..6].copy_from_slice(&BROADCAST_MAC);
        output[6..12].copy_from_slice(&[2, 0, 0, 0, 0, 2]);
        output[12..14].copy_from_slice(&0x0800u16.to_be_bytes());

        let ip = &mut output[ETH_HEADER..ETH_HEADER + ip_len];
        ip[0] = 0x45;
        ip[2..4].copy_from_slice(&(ip_len as u16).to_be_bytes());
        ip[8] = 64;
        ip[9] = 17;
        ip[12..16].copy_from_slice(&[10, 0, 2, 2]);
        ip[16..20].copy_from_slice(&BROADCAST_IP);
        let checksum = internet_checksum(&ip[..IPV4_HEADER]);
        ip[10..12].copy_from_slice(&checksum.to_be_bytes());

        let udp = &mut ip[IPV4_HEADER..];
        udp[..2].copy_from_slice(&DHCP_PORT_SERVER.to_be_bytes());
        udp[2..4].copy_from_slice(&DHCP_PORT_CLIENT.to_be_bytes());
        udp[4..6].copy_from_slice(&(udp_len as u16).to_be_bytes());

        let message = &mut udp[UDP_HEADER..];
        message[0] = 2;
        message[1] = 1;
        message[2] = 6;
        message[4..8].copy_from_slice(&xid.to_be_bytes());
        message[16..20].copy_from_slice(&address);
        message[28..34].copy_from_slice(&mac);
        message[236..240].copy_from_slice(&DHCP_COOKIE);
        message[240..240 + cursor].copy_from_slice(&options[..cursor]);
        frame_len
    }

    #[test]
    fn discover_offer_request_ack_binds_a_lease() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let mut client = DhcpClient::new(mac, 0x1234_5678);
        let mut frame = [0u8; 600];

        let discover_len = client.build_discover(&mut frame).unwrap();
        assert_eq!(client.state(), DhcpState::DiscoverSent);
        let discover = parse_ethernet(&frame[..discover_len]).unwrap();
        let ip = crate::network::parse_ipv4(discover.payload).unwrap();
        assert_eq!(ip.destination, BROADCAST_IP);

        let offer_len = response(
            client.transaction_id,
            mac,
            2,
            [10, 0, 2, 15],
            &mut frame,
        );
        let offer = client.receive(&frame[..offer_len]).unwrap().unwrap();
        assert_eq!(offer.address, [10, 0, 2, 15]);
        assert_eq!(client.state(), DhcpState::Offered);

        let request_len = client.build_request(&mut frame).unwrap();
        assert_eq!(client.state(), DhcpState::RequestSent);
        assert!(request_len > discover_len);

        let ack_len = response(
            client.transaction_id,
            mac,
            5,
            [10, 0, 2, 15],
            &mut frame,
        );
        let lease = client.receive(&frame[..ack_len]).unwrap().unwrap();
        assert_eq!(lease.router, [10, 0, 2, 2]);
        assert_eq!(lease.dns_server, [10, 0, 2, 3]);
        assert_eq!(lease.lease_seconds, 3600);
        assert_eq!(client.state(), DhcpState::Bound);
        assert_eq!(client.lease(), Some(lease));
    }

    #[test]
    fn rejects_a_reply_with_the_wrong_transaction_id() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let mut client = DhcpClient::new(mac, 1);
        let mut frame = [0u8; 600];
        client.build_discover(&mut frame).unwrap();
        let length = response(2, mac, 2, [10, 0, 2, 15], &mut frame);
        assert_eq!(
            client.receive(&frame[..length]),
            Err(DhcpError::TransactionMismatch)
        );
    }
}
