//! Decides who sends, who receives, and when a group needs help. Nothing here talks to a speaker.

use crate::cards::Card;
use crate::volume::endpoint_matches;
use aura_link::advert::Role;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub sender: u16,
    /// The sender is not known to be sending yet.
    pub start_sender: bool,
    /// Speakers that send now but should not.
    pub silence: Vec<u16>,
    pub receivers: Vec<u16>,
}

#[derive(Debug, PartialEq)]
pub enum Advice {
    /// Fewer than two speakers are ready.
    NotYet,
    Fine,
    Link(Plan),
}

/// Speakers that can be linked now.
fn ready(cards: &[Card]) -> Vec<&Card> {
    cards.iter().filter(|c| c.is_member() && c.audio && c.located).collect()
}

pub fn advise(cards: &[Card], output: Option<&str>, main: &str) -> Advice {
    let members = ready(cards);
    if members.len() < 2 {
        return Advice::NotYet;
    }
    let count = |role| members.iter().filter(|c| c.role == role).count();
    // Everybody receiving means that everybody is searching and nobody sends.
    if members.iter().all(|c| c.is_grouped()) && count(Role::Receiver) < members.len() && count(Role::Sender) <= 1 {
        return Advice::Fine;
    }
    let named = |name: &str| members.iter().find(|c| c.name.eq_ignore_ascii_case(name));
    let playing = output.and_then(|o| members.iter().find(|c| endpoint_matches(o, &c.name)));
    // Speakers of the older generation start sending more reliably.
    let sender = named(main.trim()).or(playing).or(members.iter().find(|c| !c.newer)).unwrap_or(&members[0]);
    Advice::Link(plan_for(&members, sender))
}

/// The plan for a sender picked by the user.
pub fn plan_with(cards: &[Card], sender: u16) -> Option<Plan> {
    let members: Vec<&Card> = cards.iter().filter(|c| c.is_member() && c.located).collect();
    let sender = members.iter().find(|c| c.id == sender).filter(|_| members.len() > 1)?;
    Some(plan_for(&members, sender))
}

fn plan_for(members: &[&Card], sender: &Card) -> Plan {
    let others = || members.iter().filter(|c| c.id != sender.id);
    Plan {
        sender: sender.id,
        start_sender: sender.role != Role::Sender,
        silence: others().filter(|c| c.role == Role::Sender).map(|c| c.id).collect(),
        receivers: others().filter(|c| c.role != Role::Receiver).map(|c| c.id).collect(),
    }
}

#[derive(Debug, PartialEq)]
pub enum Repair {
    /// Somebody left the group, or nobody sends.
    Link(Plan),
    /// These receivers do not hear the sender although it is on the air.
    Rejoin(Vec<u16>),
    /// The sender says that it sends, but its broadcast has stopped, and these receivers hear nothing.
    Restart(u16, Vec<u16>),
}

pub fn repair(cards: &[Card], output: Option<&str>, main: &str) -> Option<Repair> {
    if let Advice::Link(plan) = advise(cards, output, main) {
        return Some(Repair::Link(plan));
    }
    let members = ready(cards);
    let sender = members.iter().find(|c| c.role == Role::Sender && !c.silent)?;
    let deaf: Vec<u16> = members.iter().filter(|c| c.hears == Some(false)).map(|c| c.id).collect();
    match (deaf.is_empty(), sender.on_air) {
        (true, _) => None,
        (false, true) => Some(Repair::Rejoin(deaf)),
        (false, false) => Some(Repair::Restart(sender.id, deaf)),
    }
}

/// Whether the speakers still have to be linked since they connected.
#[derive(Debug, Default)]
pub struct Gate {
    /// Linked, or given up for now.
    pub done: bool,
    /// The user took the speakers apart: they stay apart until one was away for ten seconds.
    pub hands_off: bool,
    gone_since: Option<Instant>,
}

impl Gate {
    /// True when the speakers are together again after a gap, however short.
    pub fn came_back(&mut self, connected: usize, now: Instant) -> bool {
        if connected < 2 {
            let since = *self.gone_since.get_or_insert(now);
            self.hands_off &= now.duration_since(since) < Duration::from_secs(10);
            return false;
        }
        let back = self.gone_since.take().is_some() && !self.hands_off;
        self.done &= !back;
        back
    }
}

/// How long to wait after the n-th failure. About two minutes in all, because a Go 4 can take one.
pub fn pause_after(failures: usize) -> Option<Duration> {
    [1, 2, 3, 5, 8, 10, 15, 20, 30, 30].get(failures).map(|s| Duration::from_secs(*s))
}

/// Holds repairs back: a group gets 12 seconds to recover by itself, and pauses grow with every repair.
#[derive(Debug, Default)]
pub struct Patience {
    broken_since: Option<Instant>,
    healthy_since: Option<Instant>,
    repairs: u32,
    not_before: Option<Instant>,
}

impl Patience {
    pub fn is_over(&mut self, broken: bool, now: Instant) -> bool {
        if !broken {
            self.broken_since = None;
            if now.duration_since(*self.healthy_since.get_or_insert(now)) >= Duration::from_secs(60) {
                (self.repairs, self.not_before) = (0, None);
            }
            return false;
        }
        self.healthy_since = None;
        let waited = now.duration_since(*self.broken_since.get_or_insert(now));
        if waited < Duration::from_secs(12) || self.not_before.is_some_and(|t| now < t) {
            return false;
        }
        self.repairs += 1;
        self.broken_since = None;
        self.not_before = Some(now + Duration::from_secs(30) * self.repairs.min(10));
        true
    }
}

/// A Go 4 goes off the air when its sound pauses, and now and then it does not come back. Silence sent
/// to it keeps the group together, for ten minutes after the last sound: it also keeps the PC awake.
#[derive(Debug, Default)]
pub struct Hold {
    sender: Option<u16>,
    last_sound: Option<Instant>,
}

impl Hold {
    /// The speaker to keep on the air now.
    pub fn on(&mut self, cards: &[Card], now: Instant, audible: impl Fn(&str) -> bool) -> Option<String> {
        let members = || cards.iter().filter(|c| c.is_member());
        let receivers = members().any(|c| c.role == Role::Receiver);
        let sender = members().find(|c| c.audio && c.role == Role::Sender && !c.silent).filter(|_| receivers);
        let Some(sender) = sender else {
            *self = Self::default();
            return None;
        };
        if self.sender.replace(sender.id) != Some(sender.id) || audible(&sender.name) {
            self.last_sound = Some(now);
        }
        let recent = self.last_sound.is_some_and(|at| now.duration_since(at) < Duration::from_secs(600));
        recent.then(|| sender.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::{here, linked, pair, GO4, GO5};

    fn plan(cards: &[Card], output: Option<&str>, main: &str) -> Plan {
        match advise(cards, output, main) {
            Advice::Link(plan) => plan,
            other => panic!("{other:?}"),
        }
    }

    /// Every two models somebody could own, on and connected: what would the app do with them?
    #[test]
    fn any_two_models_are_linked_only_when_both_have_auracast() {
        use aura_link::models::MODELS;
        let mut linked = 0;
        for a in MODELS {
            for b in MODELS {
                let cards = [here(1, a.id), here(2, b.id)];
                let both = a.auracast() && b.auracast();
                let advice = advise(&cards, None, "");
                assert_eq!(matches!(advice, Advice::Link(_)), both, "{} + {}", a.name, b.name);
                assert_eq!(plan_with(&cards, 1).is_some(), both, "{} + {}", a.name, b.name);
                if let Advice::Link(plan) = advice {
                    linked += 1;
                    let sender = if plan.sender == 1 { a } else { b };
                    let older = |m: &aura_link::models::Model| m.protocol == aura_link::models::Protocol::Aa;
                    assert!(older(sender) || !(older(a) || older(b)), "the older generation sends: {} + {}", a.name, b.name);
                    assert!(plan.receivers.len() == 1 && plan.silence.is_empty());
                }
            }
        }
        assert_eq!(linked, 15 * 15);
    }

    #[test]
    fn three_speakers_get_one_sender_and_a_late_one_joins() {
        let mut cards = vec![here(1, 0x20E4), here(2, 0x2107), here(3, 0x2168)];
        let first = plan(&cards, Some("Speakers (JBL Flip 7)"), "");
        assert_eq!((first.sender, first.receivers), (2, vec![1, 3]));
        for (card, role) in cards.iter_mut().zip([Role::Receiver, Role::Sender, Role::Alone]) {
            (card.role, card.auracast) = (role, role != Role::Alone);
        }
        let late = plan(&cards, None, "JBL Flip 7");
        assert_eq!(late, Plan { sender: 2, start_sender: false, silence: vec![], receivers: vec![3] });
    }

    #[test]
    fn who_sends() {
        let cards = pair();
        assert_eq!(plan(&cards, Some("Speakers (JBL Go 5)"), "").sender, GO5, "the PC's output");
        assert_eq!(plan(&cards, Some("Speakers (JBL Go 5)"), "JBL Go 4").sender, GO4, "the main speaker");
        assert_eq!(plan(&cards, None, "").sender, GO4, "the older generation");
        assert_eq!(plan(&cards, None, ""), Plan { sender: GO4, start_sender: true, silence: vec![], receivers: vec![GO5] });
    }

    #[test]
    fn two_connected_speakers_with_known_addresses_are_needed() {
        for change in [|c: &mut Card| c.audio = false, |c: &mut Card| c.located = false, |c: &mut Card| c.online = false] {
            let mut cards = pair();
            change(&mut cards[1]);
            assert_eq!(advise(&cards, None, ""), Advice::NotYet);
        }
    }

    #[test]
    fn a_working_group_is_left_alone_and_a_half_one_completed() {
        let mut cards = linked();
        assert_eq!(advise(&cards, None, "JBL Go 5"), Advice::Fine);
        (cards[1].role, cards[1].auracast) = (Role::Alone, false);
        assert_eq!(plan(&cards, None, ""), Plan { sender: GO4, start_sender: false, silence: vec![], receivers: vec![GO5] });
        let mut cards = linked();
        cards[0].role = Role::Receiver;
        assert!(plan(&cards, None, "").start_sender, "two receivers are not a group");
    }

    #[test]
    fn another_sender_is_silenced_first() {
        let mut cards = pair();
        (cards[1].role, cards[1].auracast) = (Role::Sender, true);
        let plan = plan(&cards, None, "JBL Go 4");
        assert_eq!((plan.silence, plan.receivers), (vec![GO5], vec![GO5]));
        assert_eq!(plan_with(&linked(), GO5).unwrap().silence, [GO4]);
        assert_eq!(plan_with(&linked()[..1], GO4), None);
    }

    #[test]
    fn a_receiver_that_hears_nothing_joins_again() {
        let mut cards = linked();
        assert_eq!(repair(&cards, None, ""), None, "unknown is not broken");
        cards[1].hears = Some(false);
        // Seen on a Go 4: it says "sending", but nothing is on the air. Restarting the Go 5 never helps.
        assert_eq!(repair(&cards, None, ""), Some(Repair::Restart(GO4, vec![GO5])));
        cards[0].on_air = true;
        assert_eq!(repair(&cards, None, ""), Some(Repair::Rejoin(vec![GO5])));
        cards[0].silent = true;
        assert_eq!(repair(&cards, None, ""), None, "nothing to hear while the PC is silent");
        (cards[1].role, cards[1].auracast) = (Role::Alone, false);
        assert!(matches!(repair(&cards, None, ""), Some(Repair::Link(_))));
    }

    #[test]
    fn any_gap_links_again_unless_the_user_took_them_apart() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut g = Gate { done: true, ..Default::default() };
        assert!(!g.came_back(2, s(0)) && !g.came_back(1, s(1)));
        assert!(g.came_back(2, s(4)) && !g.done);
        let mut g = Gate { done: true, hands_off: true, ..Default::default() };
        g.came_back(1, s(1));
        assert!(!g.came_back(2, s(4)) && g.done);
        g.came_back(1, s(5));
        g.came_back(1, s(16));
        assert!(g.came_back(2, s(17)));
    }

    #[test]
    fn a_group_is_held_through_pauses_but_not_all_night() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let (mut hold, go4) = (Hold::default(), Some("JBL Go 4".to_string()));
        assert_eq!(hold.on(&pair(), s(0), |_| true), None, "no group yet");
        assert_eq!(hold.on(&linked(), s(1), |_| false), go4, "a new group is held before the music starts");
        assert_eq!(hold.on(&linked(), s(500), |_| true), go4);
        assert_eq!(hold.on(&linked(), s(1099), |_| false), go4);
        assert_eq!(hold.on(&linked(), s(1101), |_| false), None, "ten minutes of silence");
        assert_eq!(hold.on(&linked(), s(1102), |_| true), go4, "the music is back");
        let mut cards = linked();
        cards[0].audio = false;
        assert_eq!(hold.on(&cards, s(1103), |_| true), None, "it lost the PC's sound");
        // The other speaker takes over: the old sender must be let go, or it never stops.
        let mut cards = linked();
        (cards[0].role, cards[1].role) = (Role::Receiver, Role::Sender);
        assert_eq!(hold.on(&cards, s(5000), |_| false), Some("JBL Go 5".into()));
    }

    #[test]
    fn repairs_wait_and_back_off() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut p = Patience::default();
        assert!(!p.is_over(true, s(0)) && !p.is_over(true, s(11)) && p.is_over(true, s(12)));
        assert!(!p.is_over(true, s(13)) && !p.is_over(true, s(41)) && p.is_over(true, s(43)));
        assert!(!p.is_over(true, s(44)) && !p.is_over(true, s(100)) && p.is_over(true, s(104)));
        p.is_over(false, s(110));
        p.is_over(false, s(171));
        assert_eq!(p.repairs, 0);
        assert!((0..).map_while(pause_after).sum::<Duration>() >= Duration::from_secs(120));
    }
}
