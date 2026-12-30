//! Bluetooth addresses, and the 16-bit tag that names a speaker.
//!
//! A speaker hides behind changing Bluetooth LE addresses, but every advert carries a checksum of its
//! fixed address, the one Windows pairs with. That checksum is the speaker's identity in this app.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Address(pub u64);

impl Address {
    /// CRC-16/ARC over the six address bytes, as printed from left to right.
    pub fn tag(self) -> u16 {
        self.0.to_be_bytes()[2..].iter().fold(0, |sum, byte| {
            (0..8).fold(sum ^ u16::from(*byte), |s, _| if s & 1 == 1 { (s >> 1) ^ 0xA001 } else { s >> 1 })
        })
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [_, _, a, b, c, d, e, g] = self.0.to_be_bytes();
        write!(f, "{a:02X}:{b:02X}:{c:02X}:{d:02X}:{e:02X}:{g:02X}")
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Address {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let digits: String = text.chars().filter(|c| !":-".contains(*c)).collect();
        match u64::from_str_radix(&digits, 16) {
            Ok(n) if digits.len() == 12 => Ok(Self(n)),
            _ => Err(format!("{text} is not a Bluetooth address")),
        }
    }
}

impl Serialize for Address {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_is_the_checksum_speakers_advertise() {
        for (text, tag) in [("E8:26:CF:D5:38:74", 0xE423), ("20:18:5B:7B:C9:F9", 0x4DD2)] {
            let address: Address = text.parse().unwrap();
            assert_eq!((address.tag(), address.to_string()), (tag, text.to_string()));
        }
        assert!("12:34".parse::<Address>().is_err());
    }
}
