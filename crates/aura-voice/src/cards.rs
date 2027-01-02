//! The state of every speaker, put together from what Windows, the radio, the speaker itself and the
//! last visit say.

use crate::store::{now_ms, Saved};
use aura_link::advert::Role;
use aura_link::control::{Eq, Facts};
use aura_link::models::{self, EqKind, Protocol};
use aura_link::radar::{Paired, Sighting};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// What the app remembers about a speaker while it runs.
#[derive(Default, Clone)]
pub struct Note {
    pub facts: Facts,
    /// A control connection is open.
    pub open: bool,
    /// The user let go of the control connection.
    pub released: bool,
    /// The user disconnected the audio.
    pub audio_off: bool,
    /// An equalizer preset chosen while the speaker could not take it.
    pub waiting_eq: Option<String>,
    pub failures: u32,
    pub not_before: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Charge {
    pub percent: u8,
    pub charging: bool,
    /// From an advert, in eight steps.
    pub rough: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub id: u16,
    pub name: String,
    pub model: &'static str,
    pub color: Option<&'static str>,
    pub address: Option<String>,
    /// Switched on and near.
    pub online: bool,
    /// Plays sound of this PC.
    pub audio: bool,
    pub paired: bool,
    /// Accepts a control connection.
    pub reachable: bool,
    pub open: bool,
    /// Its Bluetooth LE address is known, so it can be connected to.
    pub located: bool,
    pub role: Role,
    pub auracast: bool,
    pub can_auracast: bool,
    pub can_partyboost: bool,
    /// Sends the PC's sound to its group, but there is no sound at the moment.
    pub silent: bool,
    /// Whether a receiver hears its sender, if known.
    pub hears: Option<bool>,
    /// Its Auracast broadcast is heard by this PC, whatever it says about its role.
    pub on_air: bool,
    pub battery: Option<Charge>,
    pub firmware: Option<String>,
    pub tone: Option<bool>,
    pub eq_kind: EqKind,
    pub eq: Option<Eq>,
    /// A speaker of the Go 5 generation.
    pub newer: bool,
}

impl Card {
    /// On and able to be part of an Auracast group.
    pub fn is_member(&self) -> bool {
        self.online && self.can_auracast
    }

    pub fn is_grouped(&self) -> bool {
        self.auracast || self.role != Role::Alone
    }

    /// A Go 4 ignores a new equalizer while Auracast is on, whatever connection is open.
    pub fn eq_must_wait(&self) -> bool {
        self.eq_kind == EqKind::Presets5 && self.is_grouped()
    }
}

/// An advert repeats several times a second: silence for this long means that the speaker is off.
const FRESH: Duration = Duration::from_secs(15);

pub struct Sources<'a> {
    pub heard: &'a HashMap<u16, Sighting>,
    pub paired: &'a HashMap<u16, Paired>,
    pub saved: &'a BTreeMap<u16, Saved>,
    pub notes: &'a HashMap<u16, Note>,
}

pub fn build(from: &Sources) -> Vec<Card> {
    let jbl = |p: &Paired| models::by_name(&p.name).is_some();
    let mut ids: BTreeSet<u16> = from.heard.keys().chain(from.saved.keys()).copied().collect();
    ids.extend(from.paired.iter().filter(|(_, p)| jbl(p)).map(|(id, _)| *id));
    ids.retain(|id| !from.saved.get(id).is_some_and(|s| s.hidden));
    let mut cards: Vec<Card> = ids.into_iter().map(|id| card(id, from)).collect();
    cards.sort_by(|a, b| a.name.cmp(&b.name));
    cards
}

fn card(id: u16, from: &Sources) -> Card {
    let (saved, paired) = (from.saved.get(&id), from.paired.get(&id));
    let blank = Note::default();
    let note = from.notes.get(&id).unwrap_or(&blank);
    let facts = &note.facts;
    let sighting = from.heard.get(&id);
    let fresh = sighting.filter(|s| s.last_heard().elapsed() < FRESH);

    let model = sighting.map(|s| s.advert.model).or(saved.map(|s| s.model)).map(models::by_id);
    let model = model.or(paired.and_then(|p| models::by_name(&p.name))).unwrap_or(models::by_id(0));
    let finish = sighting.map(|s| s.advert.finish).or(saved.map(|s| s.finish));

    let audio = paired.is_some_and(|p| p.connected);
    let online = audio || note.open || fresh.is_some();
    let (role, auracast) = if online { group_state(facts, fresh.and_then(Sighting::role)) } else { (Role::Alone, false) };
    let saved_name = saved.map(|s| s.name.clone()).filter(|n| !n.is_empty());
    let name = paired.map(|p| p.name.clone()).or(facts.name.clone()).or(saved_name);

    Card {
        id,
        name: name.unwrap_or_else(|| model.name.to_string()),
        model: model.name,
        color: finish.and_then(|f| models::color(model.id, f)),
        address: paired.map(|p| p.address).or(saved.and_then(|s| s.address)).map(|a| a.to_string()),
        online,
        audio,
        paired: paired.is_some(),
        reachable: fresh.is_some_and(|s| s.reachable),
        open: note.open,
        located: sighting.is_some(),
        role,
        auracast,
        can_auracast: model.auracast(),
        can_partyboost: model.partyboost(),
        silent: false,
        hears: fresh.filter(|_| role == Role::Receiver).and_then(|s| s.advert.hears),
        on_air: fresh.is_some_and(Sighting::on_air),
        battery: charge(note, fresh.and_then(|s| s.advert.battery), saved),
        firmware: facts.firmware.clone().or(saved.and_then(|s| s.firmware.clone())),
        tone: facts.tone.or(saved.and_then(|s| s.tone)),
        eq_kind: model.eq,
        eq: facts.eq.clone().or(saved.and_then(|s| s.eq.clone())),
        newer: model.protocol == Protocol::P4,
    }
}

/// Role and "Auracast on", from the speaker's last answer or its last advert, whichever is newer.
fn group_state(facts: &Facts, advert: Option<(Role, bool, Instant)>) -> (Role, bool) {
    let answer = facts.role.zip(facts.role_at).filter(|(_, at)| at.elapsed() < Duration::from_secs(600));
    let Some((role, at)) = answer else {
        return advert.map_or((Role::Alone, false), |(role, on, _)| (role, on));
    };
    let on = facts.auracast.unwrap_or(false);
    match advert {
        // Adverts lag behind a command: a little after "off", and longer while a group forms.
        Some((r, o, heard)) if heard > at + Duration::from_secs(if on && r == Role::Alone { 12 } else { 2 }) => (r, o),
        _ => (role, on),
    }
}

fn charge(note: &Note, rough: Option<u8>, saved: Option<&Saved>) -> Option<Charge> {
    if let (true, Some(b)) = (note.open, note.facts.battery) {
        return Some(Charge { percent: b.percent, charging: b.charging, rough: false });
    }
    let recent = saved.and_then(|s| s.battery).filter(|b| now_ms().saturating_sub(b.at) < 15 * 60_000);
    match (recent, rough) {
        (Some(b), Some(r)) if b.percent.abs_diff(r) > 20 => Some(Charge { percent: r, charging: false, rough: true }),
        (Some(b), _) => Some(Charge { percent: b.percent, charging: b.charging, rough: false }),
        (None, r) => r.map(|percent| Charge { percent, charging: false, rough: true }),
    }
}

/// A Go 4 goes off the air ten seconds after the PC falls silent, and then reports itself as a
/// receiver. The group is still there: it plays on as soon as there is sound.
#[derive(Debug, Default)]
pub struct QuietGroup {
    sender: Option<u16>,
    audible_since: Option<Instant>,
}

impl QuietGroup {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn keep(&mut self, cards: &mut [Card], now: Instant, audible: impl Fn(&str) -> bool) {
        let receivers = cards.iter().filter(|c| c.is_member() && c.role == Role::Receiver).count();
        if let Some(sender) = cards.iter().find(|c| c.is_member() && c.audio && c.role == Role::Sender) {
            *self = Self { sender: (receivers > 0).then_some(sender.id), audible_since: None };
            return;
        }
        let quiet = cards.iter_mut().find(|c| c.is_member() && c.audio && c.role == Role::Receiver && Some(c.id) == self.sender);
        let Some(card) = quiet.filter(|_| receivers > 1) else { return self.forget() };
        self.audible_since = audible(&card.name).then(|| self.audible_since.unwrap_or(now));
        if self.audible_since.is_some_and(|since| now.duration_since(since) >= Duration::from_secs(8)) {
            // It gets sound and still does not send: the group is really gone.
            return self.forget();
        }
        card.role = Role::Sender;
        card.silent = true;
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use aura_link::address::Address;
    use aura_link::advert::Advert;

    pub const GO4: u16 = 4;
    pub const GO5: u16 = 5;

    /// The two speakers, on, connected to the PC and not grouped.
    pub fn pair() -> Vec<Card> {
        [(GO4, 0x20E4), (GO5, 0x2168)].map(|(id, model)| here(id, model)).into()
    }

    pub fn here(id: u16, model: u16) -> Card {
        let (heard, paired) = (HashMap::from([(id, sighting(model))]), HashMap::from([(id, windows(model, true))]));
        build(&Sources { heard: &heard, paired: &paired, saved: &BTreeMap::new(), notes: &HashMap::new() }).remove(0)
    }

    pub fn linked() -> Vec<Card> {
        let mut cards = pair();
        for (card, role) in cards.iter_mut().zip([Role::Sender, Role::Receiver]) {
            (card.role, card.auracast) = (role, true);
        }
        cards
    }

    fn windows(model: u16, connected: bool) -> Paired {
        Paired { address: Address(1), name: models::by_id(model).name.into(), connected }
    }

    fn sighting(model: u16) -> Sighting {
        let role = (model == 0x20E4).then_some(Role::Alone);
        let advert = Advert { model, finish: 0, tag: 1, role, auracast_on: false, battery: Some(75), hears: None };
        Sighting { address: Address(2), random: true, reachable: true, at: Instant::now(), advert, broadcast_at: None }
    }

    fn ago(seconds: u64) -> Instant {
        Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap()
    }

    #[test]
    fn a_speaker_is_here_while_windows_or_the_radio_says_so() {
        let state = |connected, heard_ago: Option<u64>, open| {
            let heard = heard_ago.map(|s| (GO4, Sighting { at: ago(s), ..sighting(0x20E4) })).into_iter().collect();
            let note = Note { open, ..Default::default() };
            let paired = HashMap::from([(GO4, windows(0x20E4, connected))]);
            build(&Sources { heard: &heard, paired: &paired, saved: &BTreeMap::new(), notes: &HashMap::from([(GO4, note)]) })[0].online
        };
        assert!(state(true, None, false) && state(false, Some(3), false) && state(false, None, true));
        assert!(!state(false, Some(60), false) && !state(false, None, false));
    }

    #[test]
    fn each_speaker_has_one_card_and_a_hidden_one_has_none() {
        let mouse = Paired { address: Address(9), name: "Wireless Mouse".into(), connected: true };
        let paired = HashMap::from([(GO4, windows(0x20E4, true)), (9, mouse)]);
        let heard = HashMap::from([(GO4, sighting(0x20E4))]);
        let mut saved = BTreeMap::from([(GO4, Saved { tag: GO4, model: 0x20E4, ..Default::default() })]);
        let count = |saved: &_| build(&Sources { heard: &heard, paired: &paired, saved, notes: &HashMap::new() }).len();
        assert_eq!(count(&saved), 1);
        saved.get_mut(&GO4).unwrap().hidden = true;
        assert_eq!(count(&saved), 0);
    }

    #[test]
    fn every_model_gets_a_sensible_card() {
        for m in models::MODELS {
            let card = here(1, m.id);
            assert_eq!((card.model, card.name.as_str()), (m.name, m.name));
            assert!(card.online && card.audio && card.battery.is_some(), "{}", m.name);
            // Nothing is offered that the speaker does not have.
            assert_eq!((card.can_auracast, card.can_partyboost), (m.auracast(), m.partyboost()), "{}", m.name);
            assert_eq!(card.is_member(), m.auracast(), "{}", m.name);
            let twin = Card { role: Role::Receiver, auracast: true, ..card };
            assert_eq!(twin.eq_must_wait(), m.name == "JBL Go 4", "{}", m.name);
        }
        let unknown = here(1, 0x7777);
        assert!(!unknown.can_auracast && unknown.eq_kind == EqKind::Unknown && unknown.battery.is_some());
    }

    #[test]
    fn a_renamed_speaker_keeps_its_model_and_gets_the_new_name() {
        let renamed = Paired { name: "Loa phòng khách".into(), ..windows(0x2107, true) };
        let (heard, paired) = (HashMap::from([(1, sighting(0x2107))]), HashMap::from([(1, renamed)]));
        let card = build(&Sources { heard: &heard, paired: &paired, saved: &BTreeMap::new(), notes: &HashMap::new() }).remove(0);
        assert_eq!((card.name.as_str(), card.model, card.audio), ("Loa phòng khách", "JBL Flip 7", true));
    }

    #[test]
    fn two_speakers_of_one_model_keep_their_own_cards() {
        let (heard, paired) = ([1, 2].map(|id| (id, sighting(0x20E4))).into(), [1, 2].map(|id| (id, windows(0x20E4, true))).into());
        let cards = build(&Sources { heard: &heard, paired: &paired, saved: &BTreeMap::new(), notes: &HashMap::new() });
        assert_eq!(cards.len(), 2);
    }

    #[test]
    fn the_newest_word_decides_the_role() {
        let facts = |role, on, at| Facts { role: Some(role), auracast: Some(on), role_at: Some(at), ..Default::default() };
        // Turned off; the last advert is from before that.
        let off = facts(Role::Alone, false, ago(20));
        assert_eq!(group_state(&off, Some((Role::Sender, true, ago(19)))), (Role::Alone, false));
        // Its button was pressed since.
        assert_eq!(group_state(&off, Some((Role::Sender, true, ago(1)))), (Role::Sender, true));
        // Just turned on; adverts need a moment to follow.
        let on = facts(Role::Receiver, true, ago(8));
        assert_eq!(group_state(&on, Some((Role::Alone, false, ago(0)))), (Role::Receiver, true));
        assert_eq!(group_state(&Facts::default(), Some((Role::Receiver, true, ago(0)))), (Role::Receiver, true));
    }

    #[test]
    fn a_silent_pc_does_not_end_the_group() {
        let (now, mut group) = (Instant::now(), QuietGroup::default());
        group.keep(&mut linked(), now, |_| false);
        let mut cards = linked();
        cards[0].role = Role::Receiver;
        group.keep(&mut cards, now + Duration::from_secs(60), |_| false);
        assert_eq!((cards[0].role, cards[0].silent, cards[1].role), (Role::Sender, true, Role::Receiver));
        // With sound, it has eight seconds to go on the air again.
        for (after, silent) in [(61, true), (65, true), (70, false), (71, false)] {
            let mut cards = linked();
            cards[0].role = Role::Receiver;
            group.keep(&mut cards, now + Duration::from_secs(after), |_| true);
            assert_eq!(cards[0].silent, silent, "after {after} s");
        }
    }

    #[test]
    fn the_group_ends_when_a_speaker_leaves() {
        let leave: [fn(&mut Vec<Card>); 3] = [|c| c[0].role = Role::Alone, |c| c[1].role = Role::Alone, |c| c[0].audio = false];
        for (i, change) in leave.iter().enumerate() {
            let mut group = QuietGroup::default();
            group.keep(&mut linked(), Instant::now(), |_| false);
            let mut cards = linked();
            cards[0].role = Role::Receiver;
            change(&mut cards);
            group.keep(&mut cards, Instant::now(), |_| false);
            assert!(group.sender.is_none() && !cards[0].silent, "change {i}");
        }
    }

    #[test]
    fn an_exact_level_beats_a_rough_one_unless_it_is_outdated() {
        let saved = |percent| Saved { battery: Some(crate::store::Level { percent, charging: false, at: now_ms() }), ..Default::default() };
        assert_eq!(charge(&Note::default(), Some(75), Some(&saved(80))).unwrap().percent, 80);
        let rough = charge(&Note::default(), Some(45), Some(&saved(100))).unwrap();
        assert!(rough.rough && rough.percent == 45);
        assert_eq!(charge(&Note::default(), None, None), None);
    }
}
