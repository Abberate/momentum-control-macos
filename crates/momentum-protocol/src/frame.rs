//! GAIA packets over RFCOMM.
//!
//! ```text
//! FF | version | flags | length | vendor (BE u16) | command (BE u16) | payload | [checksum]
//! ```
//!
//! * `version` is 3 for GAIA v3 (4 once a 16-bit length has been negotiated);
//! * `flags` bit 0: a checksum byte (XOR of every byte before it) ends the packet;
//!   bit 1: the length field is two bytes;
//! * `length` counts the payload only;
//! * the command is `feature (7 bits) | type (2 bits) | command (7 bits)`, the type being
//!   0 command, 1 notification, 2 response, 3 error.

pub const SOF: u8 = 0xFF;
/// Qualcomm (QTIL) vendor ID: core features (version, serial, variant…).
pub const VENDOR_QTIL: u16 = 0x001D;
/// Sennheiser vendor ID: every user-facing setting.
pub const VENDOR_SENNHEISER: u16 = 0x0495;

const FLAG_CHECKSUM: u8 = 0x01;
const FLAG_LONG_LENGTH: u8 = 0x02;
const TYPE_MASK: u16 = 0x0180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Notification,
    Response,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub vendor: u16,
    /// Full command field, type bits included.
    pub command: u16,
    pub payload: Vec<u8>,
}

impl Packet {
    /// A request (type 0).
    pub fn command(vendor: u16, command: u16, payload: &[u8]) -> Self {
        Self {
            vendor,
            command: command & !TYPE_MASK,
            payload: payload.to_vec(),
        }
    }

    pub fn kind(&self) -> Kind {
        match (self.command & TYPE_MASK) >> 7 {
            0 => Kind::Command,
            1 => Kind::Notification,
            2 => Kind::Response,
            _ => Kind::Error,
        }
    }

    /// The command with the type bits cleared (the request it answers).
    pub fn base(&self) -> u16 {
        self.command & !TYPE_MASK
    }

    /// Feature number (bits 9–15).
    pub fn feature(&self) -> u8 {
        (self.command >> 9) as u8
    }

    /// Bytes on the wire (GAIA v3, no checksum, one-byte length).
    pub fn encode(&self) -> Vec<u8> {
        let len = self.payload.len().min(0xFE);
        let mut out = Vec::with_capacity(8 + len);
        out.extend_from_slice(&[SOF, 0x03, 0x00, len as u8]);
        out.extend_from_slice(&self.vendor.to_be_bytes());
        out.extend_from_slice(&self.command.to_be_bytes());
        out.extend_from_slice(&self.payload[..len]);
        out
    }
}

/// Splits the RFCOMM byte stream into packets (several may arrive in one read, or one
/// across several reads).
#[derive(Default)]
pub struct Reassembler {
    buf: Vec<u8>,
}

impl Reassembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<Packet> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            // Resynchronise on the start byte.
            match self.buf.iter().position(|b| *b == SOF) {
                Some(0) => {}
                Some(i) => {
                    self.buf.drain(..i);
                }
                None => {
                    self.buf.clear();
                    return out;
                }
            }
            if self.buf.len() < 4 {
                return out;
            }
            let (version, flags) = (self.buf[1], self.buf[2]);
            if !(1..=4).contains(&version) || flags & !(FLAG_CHECKSUM | FLAG_LONG_LENGTH) != 0 {
                self.buf.drain(..1);
                continue;
            }
            let (len, header) = if flags & FLAG_LONG_LENGTH != 0 {
                if self.buf.len() < 5 {
                    return out;
                }
                (u16::from_be_bytes([self.buf[3], self.buf[4]]) as usize, 5)
            } else {
                (self.buf[3] as usize, 4)
            };
            let checksum = usize::from(flags & FLAG_CHECKSUM != 0);
            let total = header + 4 + len + checksum;
            if self.buf.len() < total {
                return out;
            }
            if checksum == 1 {
                let x = self.buf[..total - 1].iter().fold(0u8, |a, b| a ^ b);
                if x != self.buf[total - 1] {
                    self.buf.drain(..1);
                    continue;
                }
            }
            let b = &self.buf[header..];
            out.push(Packet {
                vendor: u16::from_be_bytes([b[0], b[1]]),
                command: u16::from_be_bytes([b[2], b[3]]),
                payload: b[4..4 + len].to_vec(),
            });
            self.buf.drain(..total);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_like_the_official_app() {
        let p = Packet::command(VENDOR_SENNHEISER, 0x0603, &[]);
        assert_eq!(p.encode(), [0xFF, 0x03, 0x00, 0x00, 0x04, 0x95, 0x06, 0x03]);
        let p = Packet::command(VENDOR_SENNHEISER, 0x1002, &[2]);
        assert_eq!(p.encode(), [0xFF, 0x03, 0x00, 0x01, 0x04, 0x95, 0x10, 0x02, 0x02]);
    }

    #[test]
    fn splits_a_real_burst() {
        // Two answers in one RFCOMM read, as captured on a MOMENTUM 4.
        let bytes = [
            0xFF, 0x03, 0x00, 0x01, 0x04, 0x95, 0x1B, 0x03, 0x00, // transparency 0
            0xFF, 0x03, 0x00, 0x05, 0x04, 0x95, 0x11, 0x00, 0x05, 0xC4, 0x3C, 0x00, 0x00, // EQ
        ];
        let mut r = Reassembler::new();
        let out = r.push(&bytes[..12]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].kind(), Kind::Response);
        assert_eq!(out[0].base(), 0x1A03);
        let out = r.push(&bytes[12..]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].base(), 0x1000);
        assert_eq!(out[0].payload, [0x05, 0xC4, 0x3C, 0x00, 0x00]);
        assert_eq!(out[0].feature(), 8);
    }

    #[test]
    fn kinds_and_resync() {
        let mut r = Reassembler::new();
        // Garbage, then a battery notification (0x0683) and a checksummed packet.
        let mut bytes = vec![0x00, 0x12, 0xFF, 0x99];
        bytes.extend_from_slice(&[0xFF, 0x03, 0x00, 0x01, 0x04, 0x95, 0x06, 0x83, 0x2A]);
        let mut ck = vec![0xFF, 0x03, 0x01, 0x00, 0x00, 0x1D, 0x01, 0x00];
        ck.push(ck.iter().fold(0, |a, b| a ^ b));
        bytes.extend_from_slice(&ck);
        let out = r.push(&bytes);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].kind(), Kind::Notification);
        assert_eq!(out[0].base(), 0x0603);
        assert_eq!(out[0].payload, [42]);
        assert_eq!(out[1].vendor, VENDOR_QTIL);
        assert_eq!(out[1].kind(), Kind::Response);
    }
}
