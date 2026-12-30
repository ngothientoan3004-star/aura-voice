//! "Protocol 4": the frame format of newer JBL speakers (Go 5, Grip, Xtreme 5, Boombox 4).
//!
//! Ported from JBLControl (MIT, github.com/ffrafat/JBLControl, `Protocol4.cs` / `EQCodec.cs`),
//! which took it from the JBL Portable app via openjbl. Not yet confirmed on hardware there either.
//!
//! Packet, little-endian: `00 DD | command:u16 | count:u8 | index:u8 | length:u16 | payload`.
//! SET payload: a list of `feature:u16le | length:u16le | value`.
//! Quantized 7-band EQ (feature `0x0E7F`): `C1 | 7 step indices`, bands 125/250/500/1k/2k/4k/8k Hz.

use crate::advert::Role;
use crate::control::Battery;

pub const COMMAND_SET: u16 = 0x0002;
pub const FEATURE_EQ_QUANTIZED: u16 = 0x0E7F;
pub const CUSTOM_CATEGORY: u8 = 0xC1;
const MAX_PACKET_PAYLOAD: usize = 490;

/// Band frequencies of the quantized custom EQ.
pub const QUANTIZED_FREQUENCIES: [f32; 7] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// Band 1: +6…0 in 0.5 dB steps, then −0.75…−9 in 0.75 dB steps (25 steps).
pub fn first_band_steps() -> Vec<f32> {
    (0..13)
        .map(|i| 6.0 - 0.5 * i as f32)
        .chain((1..=12).map(|i| -0.75 * i as f32))
        .collect()
}

/// Bands 2–7: +6…−6 in 0.5 dB steps (25 steps).
pub fn other_band_steps() -> Vec<f32> {
    (0..25).map(|i| 6.0 - 0.5 * i as f32).collect()
}

/// Nearest allowed step for a band, so any slider value can be sent.
pub fn snap_gain(band: usize, gain: f32) -> f32 {
    let table = if band == 0 { first_band_steps() } else { other_band_steps() };
    table
        .into_iter()
        .min_by(|a, b| (a - gain).abs().partial_cmp(&(b - gain).abs()).unwrap())
        .unwrap_or(0.0)
}

/// `C1 | 7 step indices`. Gains are snapped to the nearest allowed step first.
pub fn quantized_value(gains: &[f32; 7]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8);
    v.push(CUSTOM_CATEGORY);
    for (i, &g) in gains.iter().enumerate() {
        let table = if i == 0 { first_band_steps() } else { other_band_steps() };
        let snapped = snap_gain(i, g);
        let idx = table
            .iter()
            .position(|t| (t - snapped).abs() < 0.001)
            .unwrap_or(12); // index 12 = 0 dB in both step tables
        v.push(idx as u8);
    }
    v
}

/// One or more `00 DD` packets for a SET of the given features.
pub fn set_packets(features: &[(u16, Vec<u8>)]) -> Vec<Vec<u8>> {
    let mut payload = Vec::new();
    for (feature, value) in features {
        payload.extend_from_slice(&feature.to_le_bytes());
        payload.extend_from_slice(&(value.len() as u16).to_le_bytes());
        payload.extend_from_slice(value);
    }
    packets(COMMAND_SET, &payload)
}

fn packets(command: u16, payload: &[u8]) -> Vec<Vec<u8>> {
    let chunks: Vec<&[u8]> = if payload.is_empty() {
        vec![&[][..]]
    } else {
        payload.chunks(MAX_PACKET_PAYLOAD).collect()
    };
    let count = chunks.len() as u8;
    chunks
        .iter()
        .enumerate()
        .map(|(index, chunk)| {
            let mut p = vec![0x00, 0xDD];
            p.extend_from_slice(&command.to_le_bytes());
            p.push(count);
            p.push(index as u8);
            p.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
            p.extend_from_slice(chunk);
            p
        })
        .collect()
}

pub const COMMAND_GET: u16 = 0x0001;

/// One or more `00 DD` packets asking for the given features (read-only).
pub fn get_packets(features: &[u16]) -> Vec<Vec<u8>> {
    let payload: Vec<u8> = features.iter().flat_map(|f| f.to_le_bytes()).collect();
    packets(COMMAND_GET, &payload)
}

/// A received `00 DD` packet: (command, payload). None for anything else.
pub fn split_packet(raw: &[u8]) -> Option<(u16, &[u8])> {
    if raw.len() < 8 || raw[1] != 0xDD || raw[0] > 0x01 {
        return None;
    }
    let command = u16::from_le_bytes([raw[2], raw[3]]);
    let len = u16::from_le_bytes([raw[6], raw[7]]) as usize;
    Some((command, &raw[8..(8 + len).min(raw.len())]))
}

/// `feature:u16le | length:u16le | value` entries, after the 2-byte status the Go 5 puts first.
pub fn reply_features(payload: &[u8]) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    let mut o = 2;
    while o + 4 <= payload.len() {
        let f = u16::from_le_bytes([payload[o], payload[o + 1]]);
        let l = u16::from_le_bytes([payload[o + 2], payload[o + 3]]) as usize;
        if o + 4 + l > payload.len() {
            break;
        }
        out.push((f, payload[o + 4..o + 4 + l].to_vec()));
        o += 4 + l;
    }
    out
}

// Feature ids from the JBL Portable app (com.harman.sdk.protocol4.cmd.imp.DeviceFeature, v6.9.33).
pub const FEATURE_DEVICE_NAME: u16 = 0x0006;
pub const FEATURE_FIRMWARE_VERSION: u16 = 0x000C;
pub const FEATURE_BATTERY_STATUS: u16 = 0x000D; // LeftDeviceBatteryStatus
pub const FEATURE_AURACAST_MODE: u16 = 0x2004; // AuraCastMode
pub const FEATURE_PARTY_ROLE: u16 = 0x2C03; // PartyRole

/// PartyRole as the JBL app maps it (CommandProcessor): 1 = receiver, 2 = transmitter.
pub fn decode_party_role(raw: u8) -> Role {
    match raw {
        1 => Role::Receiver,
        2 => Role::Sender,
        _ => Role::Alone,
    }
}

/// SET AuraCastMode, as PortableControl.changeAuraCastMode does for Protocol 4 speakers.
pub fn auracast_mode_packets(on: bool) -> Vec<Vec<u8>> {
    set_packets(&[(FEATURE_AURACAST_MODE, vec![on as u8])])
}

/// Battery byte as the JBL app reads it (CommandProcessor): >= 128 means charging, level = value - 128.
pub fn decode_battery(raw: u8) -> Battery {
    Battery::from_byte(raw)
}

/// Status of a SET acknowledgement (0 = accepted), or None when the speaker sent none.
pub fn set_ack_status(chunks: &[Vec<u8>]) -> Option<u16> {
    chunks.iter().find_map(|c| match split_packet(c) {
        Some((COMMAND_SET, p)) if p.len() >= 2 => Some(u16::from_le_bytes([p[0], p[1]])),
        _ => None,
    })
}

#[derive(Debug, Default, Clone)]
pub struct P4Info {
    pub name: Option<String>,
    pub firmware: Option<String>,
    pub battery: Option<Battery>,
    pub auracast_on: Option<bool>,
    pub role: Option<Role>,
}

/// Device name, firmware and battery from GET replies.
pub fn parse_info(chunks: &[Vec<u8>]) -> P4Info {
    let mut info = P4Info::default();
    for c in chunks {
        let Some((_, payload)) = split_packet(c) else { continue };
        for (feature, v) in reply_features(payload) {
            match feature {
                FEATURE_DEVICE_NAME if !v.is_empty() => {
                    info.name = Some(String::from_utf8_lossy(&v).trim_end_matches('\0').to_string())
                }
                FEATURE_FIRMWARE_VERSION if !v.is_empty() => {
                    info.firmware = Some(v.iter().map(|b| b.to_string()).collect::<Vec<_>>().join("."))
                }
                FEATURE_BATTERY_STATUS if v.len() == 1 => info.battery = Some(decode_battery(v[0])),
                FEATURE_AURACAST_MODE if v.len() == 1 => info.auracast_on = Some(v[0] != 0),
                FEATURE_PARTY_ROLE if v.len() == 1 => info.role = Some(decode_party_role(v[0])),
                _ => {}
            }
        }
    }
    info
}

/// GET packets for name, firmware and battery.
pub fn info_request_packets() -> Vec<Vec<u8>> {
    get_packets(&[
        FEATURE_BATTERY_STATUS,
        FEATURE_FIRMWARE_VERSION,
        FEATURE_DEVICE_NAME,
        FEATURE_AURACAST_MODE,
        FEATURE_PARTY_ROLE,
    ])
}

/// SET DeviceName (0x0006) with the UTF-8 name, as PortableControl.changeName does.
/// Names are kept to 32 bytes, which fits what the speakers advertise.
pub fn rename_packets(name: &str) -> Result<Vec<Vec<u8>>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("The name cannot be empty.".to_string());
    }
    if name.len() > 32 {
        return Err("The name is too long (32 bytes at most).".to_string());
    }
    Ok(set_packets(&[(FEATURE_DEVICE_NAME, name.as_bytes().to_vec())]))
}

/// Packets that set the Go 5 style quantized custom EQ.
pub fn set_quantized_eq_packets(gains: &[f32; 7]) -> Vec<Vec<u8>> {
    set_packets(&[(FEATURE_EQ_QUANTIZED, quantized_value(gains))])
}

/// Preset curves for Protocol 4 quantized speakers, shaped after JBL's own presets
/// and mapped onto the fixed 125 Hz…8 kHz bands.
pub fn quantized_preset(name: &str) -> Option<[f32; 7]> {
    match name.trim().to_uppercase().as_str() {
        "JBL SIGNATURE" | "SIGNATURE" | "FLAT" => Some([0.0; 7]),
        // Low cut, presence lift at 1k and 4k, slight air trim: clear pop vocals.
        "VOCAL" | "POP VOCAL" => Some([-3.0, 0.0, 0.0, 3.0, 2.0, 3.0, -1.0]),
        "ENERGETIC" => Some([3.0, 4.0, 0.0, 1.5, 1.0, 1.0, 1.0]),
        "CHILL" => Some([-3.0, -2.0, 0.0, -1.0, -2.0, -1.5, -2.0]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auracast_mode_packet_matches_the_jbl_app() {
        // PortableControl.changeAuraCastMode: SET AuraCastMode (0x2004) = [status > 0 ? 1 : 0]
        assert_eq!(
            auracast_mode_packets(true)[0],
            vec![0x00, 0xDD, 0x02, 0x00, 0x01, 0x00, 0x05, 0x00, 0x04, 0x20, 0x01, 0x00, 0x01]
        );
        assert_eq!(*auracast_mode_packets(false)[0].last().unwrap(), 0x00);
    }

    #[test]
    fn battery_byte_decodes_like_the_jbl_app() {
        // CommandProcessor: >= 128 means charging, level = value - 128
        let full = decode_battery(0x64);
        assert_eq!((full.percent, full.charging), (100, false));
        let charging = decode_battery(0x80 + 42);
        assert_eq!((charging.percent, charging.charging), (42, true));
    }

    #[test]
    fn set_ack_from_go5_is_success() {
        // Captured from a Go 5: 00dd 0200 01 00 0200 | 0000
        let ack = vec![0x00, 0xDD, 0x02, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00];
        assert_eq!(set_ack_status(&[ack]), Some(0));
        assert_eq!(set_ack_status(&[]), None);
    }

    #[test]
    fn info_reply_gives_battery_firmware_and_name() {
        // GET reply: 2-byte status, then feature | len | value entries (captured layout)
        let mut p = vec![0x00, 0xDD, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00];
        for (f, v) in [(0x000Du16, vec![0x64u8]), (0x000C, vec![0x1a, 0x0b, 0x0a]), (0x0006, b"JBL Go 5".to_vec())] {
            p.extend_from_slice(&f.to_le_bytes());
            p.extend_from_slice(&(v.len() as u16).to_le_bytes());
            p.extend_from_slice(&v);
        }
        let len = (p.len() - 8) as u16;
        p[6..8].copy_from_slice(&len.to_le_bytes());
        let info = parse_info(&[p]);
        assert_eq!(info.battery.map(|b| b.percent), Some(100));
        assert_eq!(info.firmware.as_deref(), Some("26.11.10"));
        assert_eq!(info.name.as_deref(), Some("JBL Go 5"));
    }

    #[test]
    fn party_role_decodes_like_the_jbl_app() {
        // CommandProcessor case PartyRole: 1 -> role 2 (Slave), 2 -> role 1 (Master), else Normal
        use Role;
        assert_eq!(decode_party_role(1), Role::Receiver);
        assert_eq!(decode_party_role(2), Role::Sender);
        assert_eq!(decode_party_role(0), Role::Alone);
    }

    #[test]
    fn info_reply_gives_auracast_receiver_state() {
        // Read from a Go 5 receiving Auracast from a Go 4: AuraCastMode=1, PartyRole=1
        let mut p = vec![0x00, 0xDD, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00];
        for (f, v) in [(0x2004u16, vec![1u8]), (0x2C03, vec![1u8])] {
            p.extend_from_slice(&f.to_le_bytes());
            p.extend_from_slice(&(v.len() as u16).to_le_bytes());
            p.extend_from_slice(&v);
        }
        let len = (p.len() - 8) as u16;
        p[6..8].copy_from_slice(&len.to_le_bytes());
        let info = parse_info(&[p]);
        assert_eq!(info.auracast_on, Some(true));
        assert_eq!(info.role, Some(Role::Receiver));
    }

    #[test]
    fn rename_packet_matches_the_jbl_app() {
        // PortableControl.changeName: SET DeviceName (0x0006) = UTF-8 bytes
        let p = rename_packets("Go 5 Bếp").unwrap();
        let name = "Go 5 Bếp".as_bytes();
        assert_eq!(&p[0][8..12], &[0x06, 0x00, name.len() as u8, 0x00]);
        assert_eq!(&p[0][12..], name);
        assert!(rename_packets("").is_err());
        assert!(rename_packets(&"x".repeat(40)).is_err());
    }

    #[test]
    fn step_tables_match_jblcontrol() {
        let first = first_band_steps();
        assert_eq!(first.len(), 25);
        assert_eq!(first[0], 6.0);
        assert_eq!(first[12], 0.0);
        assert_eq!(first[13], -0.75);
        assert_eq!(first[24], -9.0);
        let other = other_band_steps();
        assert_eq!(other.len(), 25);
        assert_eq!(other[12], 0.0);
        assert_eq!(other[24], -6.0);
    }

    #[test]
    fn flat_eq_encodes_to_zero_db_indices() {
        assert_eq!(quantized_value(&[0.0; 7]), vec![0xC1, 12, 12, 12, 12, 12, 12, 12]);
    }

    #[test]
    fn quantized_value_uses_band_specific_tables() {
        // band 1: -3 dB = 4th 0.75 step below 0 -> index 16; band 2: +6 -> 0; band 7: -6 -> 24
        let v = quantized_value(&[-3.0, 6.0, 0.5, 0.0, 0.0, 0.0, -6.0]);
        assert_eq!(v, vec![0xC1, 16, 0, 11, 12, 12, 12, 24]);
    }

    #[test]
    fn off_grid_gains_are_snapped() {
        assert_eq!(snap_gain(0, -1.0), -0.75);
        assert_eq!(snap_gain(1, 1.2), 1.0);
        assert_eq!(snap_gain(3, 9.0), 6.0);
    }

    #[test]
    fn set_packet_layout() {
        let pkts = set_quantized_eq_packets(&[0.0; 7]);
        assert_eq!(pkts.len(), 1);
        assert_eq!(
            pkts[0],
            vec![
                0x00, 0xDD, // identifier
                0x02, 0x00, // SET
                0x01, 0x00, // count 1, index 0
                0x0C, 0x00, // payload length 12
                0x7F, 0x0E, // feature 0E7F
                0x08, 0x00, // value length 8
                0xC1, 12, 12, 12, 12, 12, 12, 12,
            ]
        );
    }

    #[test]
    fn presets_are_on_the_step_grid() {
        for name in ["SIGNATURE", "VOCAL", "ENERGETIC", "CHILL"] {
            let g = quantized_preset(name).unwrap();
            for (i, &x) in g.iter().enumerate() {
                assert_eq!(snap_gain(i, x), x, "{name} band {i} off grid");
            }
        }
        assert!(quantized_preset("nope").is_none());
    }
}
