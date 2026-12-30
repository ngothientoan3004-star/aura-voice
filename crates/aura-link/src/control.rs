//! Talking to one speaker, whichever command language it speaks.

use crate::aa::{self, command, Assembler, Reply};
use crate::address::Address;
use crate::advert::Role;
use crate::gatt::{Fault, Link};
use crate::models::{EqKind, Model, Protocol};
use crate::{go4_presets, p4};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

impl Battery {
    /// The top bit says "charging", the rest is the level.
    pub fn from_byte(byte: u8) -> Self {
        Self { percent: (byte & 0x7F).min(100), charging: byte & 0x80 != 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Eq {
    /// Name of the preset, or "Custom".
    #[serde(alias = "active_name")]
    pub name: String,
    /// Gain per band in dB. Empty when the speaker names a preset without its shape.
    #[serde(alias = "custom_gains")]
    pub bands: Vec<f32>,
}

/// What a speaker has reported so far.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub name: Option<String>,
    pub battery: Option<Battery>,
    pub firmware: Option<String>,
    pub tone: Option<bool>,
    pub eq: Option<Eq>,
    pub role: Option<Role>,
    pub auracast: Option<bool>,
    /// When the role was reported.
    pub role_at: Option<Instant>,
}

impl Facts {
    fn set_role(&mut self, role: Role) {
        self.role = Some(role);
        self.role_at = Some(Instant::now());
        if role == Role::Alone {
            self.auracast = Some(false);
        }
    }

    /// Takes over the parts that a Protocol 4 reply contains.
    fn learn(&mut self, info: p4::P4Info) {
        let off = info.auracast_on == Some(false);
        self.name = info.name.or(self.name.take());
        self.firmware = info.firmware.or(self.firmware.take());
        self.battery = info.battery.or(self.battery);
        self.auracast = info.auracast_on.or(self.auracast);
        // The speaker remembers its last role; it only counts while Auracast is on.
        if let Some(role) = if off { Some(Role::Alone) } else { info.role } {
            self.set_role(role);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off = 0,
    PartyBoost = 1,
    Auracast = 2,
}

/// How a speaker answered a change of mode.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Outcome {
    pub confirmed: bool,
    pub role: Option<Role>,
}

const CUSTOM: u8 = 0xC1;
const REPLY: Duration = Duration::from_millis(1500);

pub struct Speaker {
    link: Link,
    pub model: &'static Model,
    pub facts: Facts,
    /// Name, firmware and equalizer have been read.
    pub complete: bool,
}

impl Speaker {
    pub async fn open(address: Address, random: bool, model: &'static Model) -> Result<Self, Fault> {
        let link = Link::open(address, random).await?;
        Ok(Self { link, model, facts: Facts::default(), complete: false })
    }

    pub fn is_up(&self) -> bool {
        self.link.is_up()
    }

    pub fn is_broken(&self) -> bool {
        self.link.is_broken()
    }

    /// Sends an `AA` command and collects replies until `last` is among them, or none come for `quiet`.
    async fn talk(&mut self, command: u8, data: &[u8], last: u8, quiet: u64) -> Result<Vec<Reply>, Fault> {
        self.link.send(aa::packet(command, data)).await?;
        let (mut assembler, mut replies) = (Assembler::default(), Vec::new());
        let end = Instant::now() + REPLY;
        let mut wait = REPLY;
        while let Some(part) = self.link.receive(wait).await {
            replies.extend(assembler.feed(&part));
            if replies.iter().any(|r| r.command == last && !r.data.is_empty()) {
                return Ok(replies);
            }
            wait = Duration::from_millis(quiet).min(end.saturating_duration_since(Instant::now()));
        }
        replies.extend(assembler.rest());
        Ok(replies)
    }

    /// Asks one question with a one-packet answer.
    async fn ask(&mut self, command: u8, data: &[u8], answer: u8, what: &'static str) -> Result<Vec<u8>, Fault> {
        let replies = self.talk(command, data, answer, 400).await?;
        let found = replies.into_iter().find(|r| r.command == answer && !r.data.is_empty());
        found.map(|r| r.data).ok_or(Fault::Silent(what))
    }

    async fn talk_p4(&mut self, packets: Vec<Vec<u8>>, quiet: u64) -> Result<Vec<Vec<u8>>, Fault> {
        let mut parts = Vec::new();
        for packet in packets {
            self.link.send(packet).await?;
            let mut wait = REPLY;
            while let Some(part) = self.link.receive(wait).await {
                parts.push(part);
                wait = Duration::from_millis(quiet);
            }
        }
        Ok(parts)
    }

    async fn change_p4(&mut self, packets: Vec<Vec<u8>>, what: &'static str) -> Result<(), Fault> {
        match p4::set_ack_status(&self.talk_p4(packets, 150).await?) {
            Some(0) => Ok(()),
            Some(_) => Err(Fault::Refused(what)),
            None => Err(Fault::Silent(what)),
        }
    }

    /// Reads everything there is to show.
    pub async fn read_all(&mut self) -> Result<(), Fault> {
        if self.model.protocol == Protocol::Aa {
            // The answer is a series of packets, one per item.
            let items = self.talk(command::INFO, &[], 0, 350).await?;
            self.take_items(&items);
            if let Ok(version) = self.ask(command::FIRMWARE, &[], command::FIRMWARE_REPLY, "its version").await {
                self.facts.firmware = Some(version.iter().map(u8::to_string).collect::<Vec<_>>().join("."));
            }
            let _ = self.read_tone().await;
            if self.model.eq == EqKind::Presets5 {
                let _ = self.read_eq().await;
            }
        }
        self.read_status().await?;
        self.complete = true;
        Ok(())
    }

    /// Reads what changes by itself: battery and role.
    pub async fn read_status(&mut self) -> Result<(), Fault> {
        if self.model.protocol == Protocol::P4 {
            let parts = self.talk_p4(p4::info_request_packets(), 400).await?;
            let info = p4::parse_info(&parts);
            if info.battery.is_none() && info.name.is_none() {
                return Err(Fault::Silent("a status request"));
            }
            self.facts.learn(info);
            return Ok(());
        }
        let items = self.talk(command::INFO_ITEM, &[0, aa::ITEM_BATTERY], command::INFO_REPLY, 300).await?;
        self.take_items(&items);
        self.ask_role().await
    }

    async fn ask_role(&mut self) -> Result<(), Fault> {
        let answer = self.ask(command::ROLE, &[], command::ROLE_REPLY, "its role").await?;
        if let Some(role) = aa::role(answer[0]) {
            self.facts.set_role(role);
        }
        Ok(())
    }

    fn take_items(&mut self, replies: &[Reply]) {
        for reply in replies.iter().filter(|r| r.command == command::INFO_REPLY) {
            match reply.data.as_slice() {
                [_, aa::ITEM_BATTERY, level, ..] => self.facts.battery = Some(Battery::from_byte(*level)),
                [_, aa::ITEM_NAME, len, name @ ..] => {
                    let name = &name[..name.len().min(usize::from(*len))];
                    self.facts.name = Some(String::from_utf8_lossy(name).trim().to_string());
                }
                _ => {}
            }
        }
    }

    pub async fn read_role(&mut self) -> Result<Option<Role>, Fault> {
        match self.model.protocol {
            Protocol::P4 => self.read_status().await?,
            Protocol::Aa => self.ask_role().await?,
        }
        Ok(self.facts.role)
    }

    async fn read_tone(&mut self) -> Result<bool, Fault> {
        let on = self.ask(command::TONE, &[], command::TONE_REPLY, "the sound setting").await?[0] != 0;
        self.facts.tone = Some(on);
        Ok(on)
    }

    async fn read_eq(&mut self) -> Result<u8, Fault> {
        let answer = self.ask(command::EQ, &[], command::EQ_REPLY, "the equalizer").await?;
        self.facts.eq = Some(eq_from_reply(&answer));
        Ok(answer[0])
    }

    /// Turns Auracast or PartyBoost on or off, and says what the speaker made of it.
    pub async fn set_mode(&mut self, mode: Mode) -> Result<Outcome, Fault> {
        let supported = match mode {
            Mode::Off => true,
            Mode::PartyBoost => self.model.partyboost(),
            Mode::Auracast => self.model.auracast(),
        };
        if !supported {
            return Err(Fault::Unsupported(format!("the {} does not have {mode:?}", self.model.name)));
        }
        if self.model.protocol == Protocol::P4 {
            self.change_p4(p4::auracast_mode_packets(mode == Mode::Auracast), "Auracast").await?;
            tokio::time::sleep(Duration::from_millis(400)).await;
            let _ = self.read_status().await;
            return Ok(Outcome { confirmed: true, role: self.facts.role });
        }

        let mut replies = self.talk(command::SET_LINK, &[mode as u8], 0, 450).await?;
        if replies.is_empty() {
            tokio::time::sleep(Duration::from_millis(300)).await;
            replies = self.talk(command::SET_LINK, &[mode as u8], 0, 450).await?;
        }
        if replies.iter().any(|r| r.command == command::REFUSED) {
            return Err(Fault::Refused("the change of mode"));
        }
        let (echoed, mut role) = read_mode_replies(&replies, mode);
        if mode != Mode::Off && !matches!(role, Some(Role::Sender | Role::Receiver)) {
            // The role can follow the mode a moment later.
            tokio::time::sleep(Duration::from_millis(300)).await;
            role = self.read_role().await.unwrap_or(role);
        }
        let confirmed = echoed || role.is_some_and(|r| (r == Role::Alone) == (mode == Mode::Off));
        if let Some(role) = role {
            self.facts.set_role(role);
        }
        if confirmed {
            self.facts.auracast = Some(mode == Mode::Auracast);
            self.facts.role_at = Some(Instant::now());
        }
        Ok(Outcome { confirmed, role })
    }

    pub async fn set_preset(&mut self, name: &str) -> Result<(), Fault> {
        match self.model.eq {
            EqKind::Steps7 => {
                let bands = p4::quantized_preset(name).ok_or_else(|| no_preset(name))?;
                self.set_steps(bands, name.trim().to_uppercase()).await
            }
            EqKind::Presets5 => {
                let data = go4_presets::go4_preset_payload(name).ok_or_else(|| no_preset(name))?;
                self.set_eq_checked(data).await
            }
            EqKind::Unknown => Err(no_preset(name)),
        }
    }

    pub async fn set_bands(&mut self, bands: &[f32]) -> Result<(), Fault> {
        match (self.model.eq, bands.len()) {
            (EqKind::Steps7, 7) => {
                let steps = std::array::from_fn(|i| p4::snap_gain(i, bands[i]));
                self.set_steps(steps, "Custom".into()).await
            }
            (EqKind::Presets5, 5) => {
                self.set_eq_checked(five_bands(bands)).await?;
                if let Some(eq) = self.facts.eq.as_mut().filter(|eq| eq.bands.is_empty()) {
                    eq.bands = bands.to_vec();
                }
                Ok(())
            }
            _ => Err(Fault::Unsupported("this equalizer does not fit the speaker".into())),
        }
    }

    /// The Go 5 acknowledges a curve but never reports it, so what was sent is remembered.
    async fn set_steps(&mut self, bands: [f32; 7], name: String) -> Result<(), Fault> {
        self.change_p4(p4::set_quantized_eq_packets(&bands), "the equalizer").await?;
        self.facts.eq = Some(Eq { name, bands: bands.to_vec() });
        Ok(())
    }

    /// A Go 4 can ignore an equalizer without a word, so it is asked what it plays afterwards.
    async fn set_eq_checked(&mut self, data: Vec<u8>) -> Result<(), Fault> {
        self.talk(command::SET_EQ, &data, 0, 450).await?;
        if self.read_eq().await? == data[0] { Ok(()) } else { Err(Fault::Refused("the equalizer")) }
    }

    pub async fn set_tone(&mut self, on: bool) -> Result<(), Fault> {
        if self.model.protocol == Protocol::P4 {
            return Err(Fault::Unsupported("its feedback sounds cannot be changed yet".into()));
        }
        self.talk(command::SET_TONE, &[u8::from(on)], 0, 300).await?;
        if self.read_tone().await? == on { Ok(()) } else { Err(Fault::Refused("the sound setting")) }
    }

    pub async fn rename(&mut self, name: &str) -> Result<(), Fault> {
        if self.model.protocol == Protocol::Aa {
            return Err(Fault::Unsupported("only newer speakers such as the Go 5 can be renamed".into()));
        }
        self.change_p4(p4::rename_packets(name).map_err(Fault::Unsupported)?, "the name").await?;
        self.read_status().await
    }
}

fn no_preset(name: &str) -> Fault {
    Fault::Unsupported(format!("it has no preset called {name}"))
}

/// Whether the speaker echoed the mode, and the last role it gave. The echo carries the mode, not a
/// role: "2" there means Auracast, not receiver.
fn read_mode_replies(replies: &[Reply], mode: Mode) -> (bool, Option<Role>) {
    let last = |command| replies.iter().rev().find(|r| r.command == command).and_then(|r| r.data.first().copied());
    let echoed = last(command::LINK_REPLY) == Some(mode as u8);
    let role = if echoed && mode == Mode::Off { Some(Role::Alone) } else { last(command::ROLE_REPLY).and_then(aa::role) };
    (echoed, role)
}

/// `active preset | custom id | range | band count | (band number, gain)...`
fn eq_from_reply(data: &[u8]) -> Eq {
    let name = match data[0] {
        CUSTOM => "Custom".to_string(),
        id => go4_presets::name_of(id).map(str::to_string).unwrap_or_else(|| format!("preset {id}")),
    };
    let count = data.get(3).copied().unwrap_or(0).into();
    let bands = data.get(4..).unwrap_or(&[]).chunks_exact(2).take(count).map(|b| f32::from(b[1] as i8)).collect();
    Eq { name, bands }
}

fn five_bands(gains: &[f32]) -> Vec<u8> {
    let mut data = vec![CUSTOM, CUSTOM, 6, gains.len() as u8];
    data.extend((1..).zip(gains).flat_map(|(n, g)| [n, g.round().clamp(-6.0, 6.0) as i8 as u8]));
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replies(list: &[(u8, u8)]) -> Vec<Reply> {
        list.iter().map(|(command, value)| Reply { command: *command, data: vec![*value] }).collect()
    }

    #[test]
    fn the_role_comes_from_the_role_reply_not_from_the_mode() {
        // Captured from a Go 4 that was switched to Auracast while it was playing, and while it was not.
        assert_eq!(read_mode_replies(&replies(&[(0x16, 1), (0x16, 1), (0x6B, 2)]), Mode::Auracast), (true, Some(Role::Sender)));
        assert_eq!(read_mode_replies(&replies(&[(0x16, 2), (0x6B, 2)]), Mode::Auracast), (true, Some(Role::Receiver)));
        assert_eq!(read_mode_replies(&replies(&[(0x6B, 0)]), Mode::Off), (true, Some(Role::Alone)));
        assert_eq!(read_mode_replies(&[], Mode::Auracast), (false, None));
    }

    #[test]
    fn five_bands_go_out_and_come_back() {
        let data = five_bands(&[-6.0, 0.0, 3.0, 9.0, -1.0]);
        assert_eq!(data, [0xC1, 0xC1, 6, 5, 1, 0xFA, 2, 0, 3, 3, 4, 6, 5, 0xFF]);
        assert_eq!(eq_from_reply(&data), Eq { name: "Custom".into(), bands: vec![-6.0, 0.0, 3.0, 6.0, -1.0] });
        // A Go 4 on a preset gives no bands.
        assert_eq!(eq_from_reply(&[0x08, 0xC1, 6, 0]), Eq { name: "ENERGETIC".into(), bands: vec![] });
    }

    #[test]
    fn a_remembered_role_does_not_count_while_auracast_is_off() {
        let mut facts = Facts::default();
        let info = |on, role| p4::P4Info { auracast_on: Some(on), role: Some(role), ..Default::default() };
        facts.learn(info(true, Role::Receiver));
        assert_eq!((facts.role, facts.auracast), (Some(Role::Receiver), Some(true)));
        facts.learn(info(false, Role::Receiver));
        assert_eq!((facts.role, facts.auracast), (Some(Role::Alone), Some(false)));
    }

    #[test]
    fn battery_byte() {
        assert_eq!(Battery::from_byte(0xE4), Battery { percent: 100, charging: true });
        assert_eq!(Battery::from_byte(42), Battery { percent: 42, charging: false });
    }
}
