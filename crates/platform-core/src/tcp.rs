//! Bounded stop-and-wait TCP client for IPv4.
//!
//! This is an early kernel transport primitive. It supports a single
//! outstanding payload segment, ordered in-order delivery, and basic FIN/RST.
//! Retransmission timers, congestion control, SACK, window scaling, IP
//! fragmentation/reassembly and concurrent connections are not implemented.

use crate::network::{internet_checksum, parse_ethernet, parse_ipv4};

const ETH_HEADER: usize = 14;
const IP_HEADER: usize = 20;
const TCP_HEADER: usize = 20;
const TCP_SYN: u8 = 0x02;
const TCP_RST: u8 = 0x04;
const TCP_PSH: u8 = 0x08;
const TCP_ACK: u8 = 0x10;
const TCP_FIN: u8 = 0x01;

/// TCP client state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpState {
    /// No connection has been started.
    Closed,
    /// SYN sent; waiting for SYN-ACK.
    SynSent,
    /// Three-way handshake completed.
    Established,
    /// Peer sent FIN.
    CloseWait,
    /// Local FIN was sent.
    FinWait,
    /// Both peers have closed the connection.
    ClosedComplete,
    /// Peer reset the connection.
    Failed,
}

/// TCP packet processing errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpError {
    /// Output or receive buffer is too small.
    BufferTooSmall,
    /// Packet is malformed or has an invalid checksum.
    InvalidPacket,
    /// Packet does not match the local/remote IP and port tuple.
    WrongEndpoint,
    /// Sequence number or ACK is outside the active send/receive range.
    SequenceMismatch,
    /// Operation is not valid in the current state.
    InvalidState,
    /// Remote peer sent RST.
    ResetByPeer,
}

/// Result of processing one TCP frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpEvent {
    /// Valid SYN-ACK completed the handshake; an ACK should be sent.
    Connected,
    /// ACK advanced the local send sequence.
    Acknowledged,
    /// In-order payload was copied into the supplied buffer.
    Data(usize),
    /// Peer closed its sending side; an ACK should be sent.
    PeerClosed,
    /// Valid packet did not advance state.
    NoChange,
}

/// One IPv4 TCP client with a single outstanding send segment.
#[derive(Debug, Clone, Copy)]
pub struct TcpClient {
    local_mac: [u8; 6],
    remote_mac: [u8; 6],
    local_ip: [u8; 4],
    remote_ip: [u8; 4],
    local_port: u16,
    remote_port: u16,
    state: TcpState,
    send_unacknowledged: u32,
    send_next: u32,
    receive_next: u32,
    remote_window: u16,
}

impl TcpClient {
    /// Construct a TCP endpoint. The caller supplies the initial sequence
    /// number; it should be unpredictable in production use.
    pub const fn new(
        local_mac: [u8; 6],
        remote_mac: [u8; 6],
        local_ip: [u8; 4],
        remote_ip: [u8; 4],
        local_port: u16,
        remote_port: u16,
        initial_sequence: u32,
    ) -> Self {
        Self {
            local_mac,
            remote_mac,
            local_ip,
            remote_ip,
            local_port,
            remote_port,
            state: TcpState::Closed,
            send_unacknowledged: initial_sequence,
            send_next: initial_sequence,
            receive_next: 0,
            remote_window: 0,
        }
    }

    /// Return the connection state.
    pub const fn state(&self) -> TcpState {
        self.state
    }

    /// Build the SYN frame and move to SynSent.
    pub fn connect(&mut self, output: &mut [u8]) -> Result<usize, TcpError> {
        if self.state != TcpState::Closed {
            return Err(TcpError::InvalidState);
        }
        let options = [2, 4, 0x05, 0xb4]; // MSS 1460
        let length = self.build_segment(self.send_next, 0, TCP_SYN, &options, &[], output)?;
        self.send_next = self.send_next.wrapping_add(1);
        self.state = TcpState::SynSent;
        Ok(length)
    }

    /// Validate and process one received Ethernet frame.
    pub fn receive(
        &mut self,
        frame: &[u8],
        receive_buffer: &mut [u8],
    ) -> Result<TcpEvent, TcpError> {
        let ethernet = parse_ethernet(frame).map_err(|_| TcpError::InvalidPacket)?;
        if ethernet.ether_type != 0x0800 {
            return Err(TcpError::WrongEndpoint);
        }
        let ip = parse_ipv4(ethernet.payload).map_err(|_| TcpError::InvalidPacket)?;
        if ip.protocol != 6 || ip.source != self.remote_ip || ip.destination != self.local_ip {
            return Err(TcpError::WrongEndpoint);
        }
        let segment = ip.payload;
        if segment.len() < TCP_HEADER {
            return Err(TcpError::InvalidPacket);
        }
        let header_len = ((segment[12] >> 4) as usize) * 4;
        if !(TCP_HEADER..=60).contains(&header_len) || header_len > segment.len() {
            return Err(TcpError::InvalidPacket);
        }
        if tcp_checksum(ip.source, ip.destination, segment) != 0 {
            return Err(TcpError::InvalidPacket);
        }

        let source_port = read_u16(segment, 0)?;
        let destination_port = read_u16(segment, 2)?;
        if source_port != self.remote_port || destination_port != self.local_port {
            return Err(TcpError::WrongEndpoint);
        }

        let sequence = read_u32(segment, 4)?;
        let acknowledgement = read_u32(segment, 8)?;
        let flags = segment[13];
        let window = read_u16(segment, 14)?;

        if flags & TCP_RST != 0 {
            self.state = TcpState::Failed;
            return Err(TcpError::ResetByPeer);
        }

        if self.state == TcpState::SynSent {
            if flags & (TCP_SYN | TCP_ACK) != (TCP_SYN | TCP_ACK)
                || acknowledgement != self.send_next
            {
                return Err(TcpError::SequenceMismatch);
            }
            self.receive_next = sequence.wrapping_add(1);
            self.send_unacknowledged = acknowledgement;
            self.remote_window = window;
            self.state = TcpState::Established;
            return Ok(TcpEvent::Connected);
        }

        if !matches!(
            self.state,
            TcpState::Established | TcpState::CloseWait | TcpState::FinWait
        ) {
            return Err(TcpError::InvalidState);
        }

        let mut event = TcpEvent::NoChange;
        if flags & TCP_ACK != 0 {
            if !sequence_between(
                acknowledgement,
                self.send_unacknowledged,
                self.send_next,
            ) {
                return Err(TcpError::SequenceMismatch);
            }
            if acknowledgement != self.send_unacknowledged {
                self.send_unacknowledged = acknowledgement;
                self.remote_window = window;
                event = TcpEvent::Acknowledged;
            }
        }

        let payload = &segment[header_len..];
        if !payload.is_empty() {
            if sequence != self.receive_next {
                return Err(TcpError::SequenceMismatch);
            }
            if payload.len() > receive_buffer.len() {
                return Err(TcpError::BufferTooSmall);
            }
            receive_buffer[..payload.len()].copy_from_slice(payload);
            self.receive_next = self.receive_next.wrapping_add(payload.len() as u32);
            event = TcpEvent::Data(payload.len());
        }

        if flags & TCP_FIN != 0 {
            let expected_fin_sequence =
                sequence.wrapping_add(payload.len() as u32);
            if expected_fin_sequence != self.receive_next {
                return Err(TcpError::SequenceMismatch);
            }
            self.receive_next = self.receive_next.wrapping_add(1);
            self.state = if self.state == TcpState::FinWait {
                TcpState::ClosedComplete
            } else {
                TcpState::CloseWait
            };
            event = TcpEvent::PeerClosed;
        }
        Ok(event)
    }

    /// Build an ACK for the last accepted remote sequence.
    pub fn acknowledge(&self, output: &mut [u8]) -> Result<usize, TcpError> {
        if !matches!(
            self.state,
            TcpState::Established | TcpState::CloseWait | TcpState::FinWait
        ) {
            return Err(TcpError::InvalidState);
        }
        self.build_segment(
            self.send_next,
            self.receive_next,
            TCP_ACK,
            &[],
            &[],
            output,
        )
    }

    /// Send one payload segment. A new segment may be sent after its previous
    /// segment has been acknowledged.
    pub fn send_payload(
        &mut self,
        payload: &[u8],
        output: &mut [u8],
    ) -> Result<usize, TcpError> {
        if self.state != TcpState::Established
            || self.send_unacknowledged != self.send_next
            || payload.is_empty()
        {
            return Err(TcpError::InvalidState);
        }
        if payload.len() > self.remote_window as usize {
            return Err(TcpError::BufferTooSmall);
        }
        let length = self.build_segment(
            self.send_next,
            self.receive_next,
            TCP_ACK | TCP_PSH,
            &[],
            payload,
            output,
        )?;
        self.send_next = self.send_next.wrapping_add(payload.len() as u32);
        Ok(length)
    }

    /// Send FIN after all sent bytes are acknowledged.
    pub fn close(&mut self, output: &mut [u8]) -> Result<usize, TcpError> {
        if !matches!(self.state, TcpState::Established | TcpState::CloseWait)
            || self.send_unacknowledged != self.send_next
        {
            return Err(TcpError::InvalidState);
        }
        let length = self.build_segment(
            self.send_next,
            self.receive_next,
            TCP_FIN | TCP_ACK,
            &[],
            &[],
            output,
        )?;
        self.send_next = self.send_next.wrapping_add(1);
        self.state = TcpState::FinWait;
        Ok(length)
    }

    fn build_segment(
        &self,
        sequence: u32,
        acknowledgement: u32,
        flags: u8,
        options: &[u8],
        payload: &[u8],
        output: &mut [u8],
    ) -> Result<usize, TcpError> {
        let header_len = TCP_HEADER + options.len();
        if header_len > 60 || header_len % 4 != 0 {
            return Err(TcpError::InvalidPacket);
        }
        let tcp_len = header_len
            .checked_add(payload.len())
            .ok_or(TcpError::BufferTooSmall)?;
        let ip_len = IP_HEADER
            .checked_add(tcp_len)
            .ok_or(TcpError::BufferTooSmall)?;
        let frame_len = ETH_HEADER
            .checked_add(ip_len)
            .ok_or(TcpError::BufferTooSmall)?;
        if ip_len > u16::MAX as usize || frame_len > output.len() {
            return Err(TcpError::BufferTooSmall);
        }

        output[..frame_len].fill(0);
        output[..6].copy_from_slice(&self.remote_mac);
        output[6..12].copy_from_slice(&self.local_mac);
        output[12..14].copy_from_slice(&0x0800u16.to_be_bytes());

        let ip = &mut output[ETH_HEADER..ETH_HEADER + ip_len];
        ip[0] = 0x45;
        ip[2..4].copy_from_slice(&(ip_len as u16).to_be_bytes());
        ip[6..8].copy_from_slice(&0x4000u16.to_be_bytes());
        ip[8] = 64;
        ip[9] = 6;
        ip[12..16].copy_from_slice(&self.local_ip);
        ip[16..20].copy_from_slice(&self.remote_ip);
        let ip_checksum = internet_checksum(&ip[..IP_HEADER]);
        ip[10..12].copy_from_slice(&ip_checksum.to_be_bytes());

        let tcp = &mut ip[IP_HEADER..];
        tcp[..2].copy_from_slice(&self.local_port.to_be_bytes());
        tcp[2..4].copy_from_slice(&self.remote_port.to_be_bytes());
        tcp[4..8].copy_from_slice(&sequence.to_be_bytes());
        tcp[8..12].copy_from_slice(&acknowledgement.to_be_bytes());
        tcp[12] = ((header_len / 4) as u8) << 4;
        tcp[13] = flags;
        tcp[14..16].copy_from_slice(&8192u16.to_be_bytes());
        tcp[TCP_HEADER..header_len].copy_from_slice(options);
        tcp[header_len..].copy_from_slice(payload);
        let checksum = tcp_checksum(self.local_ip, self.remote_ip, tcp);
        tcp[16..18].copy_from_slice(&checksum.to_be_bytes());
        Ok(frame_len)
    }
}

fn tcp_checksum(source: [u8; 4], destination: [u8; 4], segment: &[u8]) -> u16 {
    let mut sum = 0u32;
    for bytes in source.chunks_exact(2).chain(destination.chunks_exact(2)) {
        sum += u16::from_be_bytes([bytes[0], bytes[1]]) as u32;
    }
    sum += 6;
    sum += segment.len() as u32;
    let mut chunks = segment.chunks_exact(2);
    for bytes in &mut chunks {
        sum += u16::from_be_bytes([bytes[0], bytes[1]]) as u32;
    }
    if let Some(last) = chunks.remainder().first() {
        sum += (*last as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

fn sequence_between(value: u32, start: u32, end: u32) -> bool {
    value.wrapping_sub(start) <= end.wrapping_sub(start)
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, TcpError> {
    let value = bytes.get(offset..offset + 2).ok_or(TcpError::InvalidPacket)?;
    Ok(u16::from_be_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, TcpError> {
    let value = bytes.get(offset..offset + 4).ok_or(TcpError::InvalidPacket)?;
    Ok(u32::from_be_bytes([value[0], value[1], value[2], value[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{parse_ethernet, parse_ipv4};

    fn server_frame(
        local_mac: [u8; 6],
        remote_mac: [u8; 6],
        local_ip: [u8; 4],
        remote_ip: [u8; 4],
        local_port: u16,
        remote_port: u16,
        sequence: u32,
        acknowledgement: u32,
        flags: u8,
        payload: &[u8],
        output: &mut [u8],
    ) -> usize {
        let tcp_len = TCP_HEADER + payload.len();
        let ip_len = IP_HEADER + tcp_len;
        let frame_len = ETH_HEADER + ip_len;
        output[..frame_len].fill(0);
        output[..6].copy_from_slice(&local_mac);
        output[6..12].copy_from_slice(&remote_mac);
        output[12..14].copy_from_slice(&0x0800u16.to_be_bytes());

        let ip = &mut output[ETH_HEADER..ETH_HEADER + ip_len];
        ip[0] = 0x45;
        ip[2..4].copy_from_slice(&(ip_len as u16).to_be_bytes());
        ip[8] = 64;
        ip[9] = 6;
        ip[12..16].copy_from_slice(&remote_ip);
        ip[16..20].copy_from_slice(&local_ip);
        let ip_checksum = internet_checksum(&ip[..IP_HEADER]);
        ip[10..12].copy_from_slice(&ip_checksum.to_be_bytes());

        let tcp = &mut ip[IP_HEADER..];
        tcp[..2].copy_from_slice(&remote_port.to_be_bytes());
        tcp[2..4].copy_from_slice(&local_port.to_be_bytes());
        tcp[4..8].copy_from_slice(&sequence.to_be_bytes());
        tcp[8..12].copy_from_slice(&acknowledgement.to_be_bytes());
        tcp[12] = 5 << 4;
        tcp[13] = flags;
        tcp[14..16].copy_from_slice(&8192u16.to_be_bytes());
        tcp[TCP_HEADER..].copy_from_slice(payload);
        let checksum = tcp_checksum(remote_ip, local_ip, tcp);
        tcp[16..18].copy_from_slice(&checksum.to_be_bytes());
        frame_len
    }

    #[test]
    fn performs_handshake_and_sends_payload() {
        let local_mac = [2, 0, 0, 0, 0, 1];
        let remote_mac = [2, 0, 0, 0, 0, 2];
        let local_ip = [10, 0, 2, 15];
        let remote_ip = [140, 82, 112, 3];
        let local_port = 53001;
        let remote_port = 443;
        let mut client = TcpClient::new(
            local_mac,
            remote_mac,
            local_ip,
            remote_ip,
            local_port,
            remote_port,
            1000,
        );
        let mut output = [0u8; 1024];
        let mut receive = [0u8; 1024];
        let syn_len = client.connect(&mut output).unwrap();
        let ethernet = parse_ethernet(&output[..syn_len]).unwrap();
        let ip = parse_ipv4(ethernet.payload).unwrap();
        assert_eq!(ip.protocol, 6);
        assert_eq!(client.state(), TcpState::SynSent);

        let syn_ack_len = server_frame(
            local_mac,
            remote_mac,
            local_ip,
            remote_ip,
            local_port,
            remote_port,
            5000,
            1001,
            TCP_SYN | TCP_ACK,
            &[],
            &mut output,
        );
        assert_eq!(
            client.receive(&output[..syn_ack_len], &mut receive),
            Ok(TcpEvent::Connected)
        );
        assert_eq!(client.state(), TcpState::Established);

        let payload = b"GET / HTTP/1.1\r\nHost: api.github.com\r\n\r\n";
        let length = client.send_payload(payload, &mut output).unwrap();
        let ethernet = parse_ethernet(&output[..length]).unwrap();
        let ip = parse_ipv4(ethernet.payload).unwrap();
        assert_eq!(&ip.payload[TCP_HEADER..], payload);
    }

    #[test]
    fn validates_in_order_remote_payload() {
        let local_mac = [2, 0, 0, 0, 0, 1];
        let remote_mac = [2, 0, 0, 0, 0, 2];
        let local_ip = [10, 0, 2, 15];
        let remote_ip = [140, 82, 112, 3];
        let mut client = TcpClient::new(
            local_mac,
            remote_mac,
            local_ip,
            remote_ip,
            53001,
            443,
            1000,
        );
        let mut output = [0u8; 1024];
        let mut receive = [0u8; 128];
        client.connect(&mut output).unwrap();
        let syn_ack_len = server_frame(
            local_mac,
            remote_mac,
            local_ip,
            remote_ip,
            53001,
            443,
            5000,
            1001,
            TCP_SYN | TCP_ACK,
            &[],
            &mut output,
        );
        client.receive(&output[..syn_ack_len], &mut receive).unwrap();

        let payload = b"HTTP/1.1 200 OK";
        let data_len = server_frame(
            local_mac,
            remote_mac,
            local_ip,
            remote_ip,
            53001,
            443,
            5001,
            1001,
            TCP_ACK | TCP_PSH,
            payload,
            &mut output,
        );
        assert_eq!(
            client.receive(&output[..data_len], &mut receive),
            Ok(TcpEvent::Data(payload.len()))
        );
        assert_eq!(&receive[..payload.len()], payload);
    }
}
