//! The `AA` command language of speakers up to 2024: `AA <command> <length> <data>`. Equalizer commands
//! have a two-byte length.

use crate::advert::Role;

pub mod command {
    pub const INFO: u8 = 0x11;
    pub const INFO_REPLY: u8 = 0x12;
    pub const INFO_ITEM: u8 = 0x13;
    pub const ROLE_REPLY: u8 = 0x16;
    pub const ROLE: u8 = 0x17;
    pub const FIRMWARE: u8 = 0x41;
    pub const FIRMWARE_REPLY: u8 = 0x42;
    pub const TONE: u8 = 0x65;
    pub const TONE_REPLY: u8 = 0x66;
    pub const SET_TONE: u8 = 0x67;
    pub const SET_LINK: u8 = 0x6A;
    pub const LINK_REPLY: u8 = 0x6B;
    pub const SET_EQ: u8 = 0x97;
    pub const EQ: u8 = 0x98;
    pub const EQ_REPLY: u8 = 0x99;
    pub const REFUSED: u8 = 0xEE;
}

/// Items inside an INFO reply.
pub const ITEM_NAME: u8 = 0xC1;
pub const ITEM_BATTERY: u8 = 0x44;

fn has_long_length(command: u8) -> bool {
    matches!(command, 0x94 | 0x96..=0x99)
}

pub fn packet(command: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xAA, command];
    if has_long_length(command) {
        out.push((data.len() >> 8) as u8);
    }
    out.push(data.len() as u8);
    out.extend(data);
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub command: u8,
    pub data: Vec<u8>,
}

/// Puts replies back together: one can span several notifications, and one notification can hold several.
#[derive(Default)]
pub struct Assembler(Vec<u8>);

impl Assembler {
    pub fn feed(&mut self, part: &[u8]) -> Vec<Reply> {
        let mut out = Vec::new();
        // A new reply after half a short one means that the rest of the old one is never coming.
        if part.first() == Some(&0xAA) && self.0.get(1).is_some_and(|c| !has_long_length(*c)) {
            out.extend(self.rest());
        }
        self.0.extend(part);
        while let Some((data_at, end)) = self.next_reply() {
            if end > self.0.len() {
                break;
            }
            let bytes: Vec<u8> = self.0.drain(..end).collect();
            out.push(Reply { command: bytes[1], data: bytes[data_at..].to_vec() });
        }
        out
    }

    /// What has arrived of an unfinished reply.
    pub fn rest(&mut self) -> Option<Reply> {
        let (data_at, _) = self.next_reply()?;
        let bytes = std::mem::take(&mut self.0);
        Some(Reply { command: bytes[1], data: bytes[data_at..].to_vec() })
    }

    /// Skips filler, then gives the start of the data and the end of the reply once its length is known.
    fn next_reply(&mut self) -> Option<(usize, usize)> {
        let start = self.0.iter().position(|b| *b == 0xAA).unwrap_or(self.0.len());
        self.0.drain(..start);
        let command = *self.0.get(1)?;
        let (data_at, len) = if has_long_length(command) {
            (4, usize::from(*self.0.get(2)?) << 8 | usize::from(*self.0.get(3)?))
        } else {
            (3, usize::from(*self.0.get(2)?))
        };
        Some((data_at, data_at + len))
    }
}

pub fn role(byte: u8) -> Option<Role> {
    [Role::Alone, Role::Sender, Role::Receiver].get(usize::from(byte)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_split_joined_and_padded() {
        let mut a = Assembler::default();
        assert_eq!(a.feed(&[0xAA, 0x16, 0x01]), []);
        assert_eq!(a.feed(&[0x02, 0x00, 0x00, 0xAA, 0x6B, 0x01, 0x02]), [
            Reply { command: 0x16, data: vec![2] },
            Reply { command: 0x6B, data: vec![2] },
        ]);
        // The end of a short reply got lost: what came is still used, and the next one is not spoiled.
        a.feed(&[0xAA, 0x12, 0x05, 0x00, 0x44]);
        assert_eq!(a.feed(&[0xAA, 0x42, 0x02, 0x06, 0x04]), [
            Reply { command: 0x12, data: vec![0x00, 0x44] },
            Reply { command: 0x42, data: vec![6, 4] },
        ]);
    }

    #[test]
    fn a_long_reply_may_contain_the_start_byte() {
        let mut a = Assembler::default();
        assert_eq!(a.feed(&[0xAA, 0x99, 0x00, 0x04, 0x03]), []);
        assert_eq!(a.feed(&[0xAA, 0x01, 0x02]), [Reply { command: 0x99, data: vec![3, 0xAA, 1, 2] }]);
    }

    #[test]
    fn equalizer_packets_have_a_long_length() {
        assert_eq!(packet(command::EQ, &[]), [0xAA, 0x98, 0, 0]);
        assert_eq!(packet(command::SET_LINK, &[2]), [0xAA, 0x6A, 1, 2]);
        assert_eq!(packet(command::SET_EQ, &[0; 300])[..4], [0xAA, 0x97, 1, 44]);
    }
}
