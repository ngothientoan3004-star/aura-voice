//! What a JBL speaker says about itself in its Bluetooth LE adverts.

use serde::Serialize;

/// A speaker's part in an Auracast or PartyBoost group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum Role {
    #[default]
    Alone,
    Sender,
    Receiver,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Advert {
    pub model: u16,
    /// Colour number, see `models::color`.
    pub finish: u8,
    /// Checksum of the speaker's fixed address.
    pub tag: u16,
    /// None when the advert does not say.
    pub role: Option<Role>,
    pub auracast_on: bool,
    /// Battery in percent, in eight steps.
    pub battery: Option<u8>,
    /// Whether a receiver hears its sender.
    pub hears: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Speaker(Advert),
    /// A running Auracast broadcast. It comes from the fixed address of the sending speaker.
    Broadcast,
}

pub const COMPANY: u16 = 0x0057;
pub const SERVICE: [u8; 2] = [0xDF, 0xFD];

fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// Manufacturer data of the older speakers: model, colour, flags, host tag, own tag, Auracast flags.
pub fn from_company_data(data: &[u8]) -> Option<Heard> {
    if data.strip_suffix(&SERVICE).is_some_and(|rest| !rest.is_empty() && rest.iter().all(|b| *b == 0)) {
        return Some(Heard::Broadcast);
    }
    let flags = *data.get(3)?;
    let cast = data.get(8).copied().unwrap_or(0);
    Some(Heard::Speaker(Advert {
        model: word(data, 0)?,
        finish: data[2],
        tag: word(data, 6).filter(|t| *t != 0)?,
        role: [Some(Role::Alone), Some(Role::Sender), Some(Role::Receiver), None][usize::from(flags & 3)],
        auracast_on: cast & 2 != 0,
        battery: Some([5, 15, 30, 45, 60, 75, 90, 100][usize::from(flags >> 2 & 7)]),
        hears: None,
    }))
}

/// Service data of the Go 5 generation. Two more bytes sit before the tag when flag 0x40 is set.
pub fn from_service_data(data: &[u8]) -> Option<Advert> {
    let tag_at = if data.get(3)? & 0x40 != 0 { 7 } else { 5 };
    Some(Advert {
        model: word(data, 0)?,
        finish: data[2],
        tag: word(data, tag_at).filter(|t| *t != 0)?,
        role: None,
        auracast_on: false,
        battery: None,
        // Watched on a Go 5 while a Go 4 went on and off the air.
        hears: match data.get(tag_at + 7) {
            Some(0xB2) => Some(true),
            Some(0xAA) => Some(false),
            _ => None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go5_adverts_with_and_without_the_extra_field() {
        // Both captured from one Go 5, the first while it was receiving.
        let mut long = [0x68, 0x21, 0xC0, 0xD7, 0x1C, 0x56, 0xEB, 0xF0, 0x57, 0x64, 0x80, 0x90, 0xC0, 0x40, 0xB2, 0x00];
        let a = from_service_data(&long).unwrap();
        assert_eq!((a.model, a.tag, a.hears, a.role), (0x2168, 0x57F0, Some(true), None));
        long[14] = 0xAA;
        assert_eq!(from_service_data(&long).unwrap().hears, Some(false));
        let short = [0x68, 0x21, 0xC0, 0x97, 0x1C, 0xF0, 0x57, 0x64, 0x80, 0x90, 0xC0, 0x40, 0x00, 0x00];
        let b = from_service_data(&short).unwrap();
        assert_eq!((b.tag, b.hears), (0x57F0, None));
        assert_eq!(from_service_data(&[0x68, 0x21]), None);
    }

    /// Adverts of every model, made up in the two known layouts, cut short and with odd values.
    #[test]
    fn adverts_of_every_model_are_read_and_broken_ones_do_no_harm() {
        for m in crate::models::MODELS {
            let [lo, hi] = m.id.to_le_bytes();
            for flags in 0..=255u8 {
                let old = [lo, hi, 0x01, flags, 0, 0, 0x34, 0x12, 0x02, 0];
                let Some(Heard::Speaker(a)) = from_company_data(&old) else { panic!("{}", m.name) };
                assert!(a.model == m.id && a.tag == 0x1234 && a.battery.is_some_and(|b| (5..=100).contains(&b)));
                let new = [lo, hi, 0x01, flags, 0, 0x34, 0x12, 0x34, 0x12, 0, 0, 0, 0, 0, 0xB2, 0];
                let b = from_service_data(&new).unwrap();
                assert!(b.model == m.id && b.tag == 0x1234 && b.battery.is_none());
                for cut in 0..old.len() {
                    let _ = (from_company_data(&old[..cut]), from_service_data(&new[..cut]));
                }
            }
        }
    }

    #[test]
    fn a_broadcast_is_not_a_speaker() {
        let mut data = vec![0; 16];
        data.extend(SERVICE);
        assert_eq!(from_company_data(&data), Some(Heard::Broadcast));
    }

    #[test]
    fn go4_advert_gives_role_battery_and_auracast() {
        // Captured from a Go 4 that was receiving Auracast.
        let data = [0xE4, 0x20, 0x16, 0xB6, 0x56, 0xEB, 0x30, 0x12, 0x0B, 0x00];
        let Some(Heard::Speaker(a)) = from_company_data(&data) else { panic!() };
        assert_eq!((a.model, a.finish, a.tag), (0x20E4, 0x16, 0x1230));
        assert_eq!((a.role, a.battery, a.auracast_on), (Some(Role::Receiver), Some(75), true));
        assert_eq!(from_company_data(&data[..5]), None);
    }
}
