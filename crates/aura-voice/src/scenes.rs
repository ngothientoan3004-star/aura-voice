//! Scenes: volume, equalizer and transmitting speaker, kept under a name and brought back with one click.

use crate::cards::Card;
use aura_link::advert::Role;
use aura_link::control::Eq;
use aura_link::models::EqKind;
use serde::{Deserialize, Serialize};

pub const MOST: usize = 12;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    /// The speaker that transmits. None: the speakers are apart.
    pub sender: Option<u16>,
    pub voices: Vec<Voice>,
}

/// One speaker in a scene.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice {
    pub id: u16,
    pub name: String,
    /// None for a receiver: its volume is not the PC's to set.
    pub volume: Option<f32>,
    pub muted: bool,
    pub eq: Option<Eq>,
}

/// What has to change to get to a scene.
#[derive(Debug, Default, PartialEq)]
pub struct Steps {
    /// Names of speakers that are off.
    pub missing: Vec<String>,
    pub unlink: bool,
    pub equalizers: Vec<(u16, Eq)>,
    pub sender: Option<u16>,
}

/// The state of the speakers that are on. `volume` gives level and mute, `waiting` a preset not set yet.
pub fn capture(
    name: &str,
    cards: &[Card],
    volume: impl Fn(&str) -> Option<(f32, bool)>,
    waiting: impl Fn(u16) -> Option<String>,
) -> Result<Scene, String> {
    let name: String = name.trim().chars().take(30).collect();
    if name.is_empty() {
        return Err("Give the mode a name first.".into());
    }
    let voices: Vec<Voice> = cards
        .iter()
        .filter(|c| c.online)
        .map(|c| {
            let now = Some(c).filter(|c| c.audio && c.role != Role::Receiver).and_then(|c| volume(&c.name));
            let eq = waiting(c.id).map(|name| Eq { name, bands: Vec::new() }).or(c.eq.clone());
            Voice { id: c.id, name: c.name.clone(), volume: now.map(|v| v.0), muted: now.is_some_and(|v| v.1), eq }
        })
        .collect();
    if voices.is_empty() {
        return Err("Turn on a speaker first: a mode keeps what the speakers do now.".into());
    }
    let grouped = cards.iter().any(|c| c.is_member() && c.role == Role::Receiver);
    let sender = cards.iter().find(|c| grouped && c.is_member() && c.role == Role::Sender).map(|c| c.id);
    Ok(Scene { name, sender, voices })
}

/// Puts a scene in the list, in place of one with the same name.
pub fn put(list: &mut Vec<Scene>, scene: Scene) -> Result<(), String> {
    match list.iter().position(|s| s.name.to_lowercase() == scene.name.to_lowercase()) {
        Some(i) => list[i] = scene,
        None if list.len() >= MOST => return Err(format!("There is room for {MOST} modes. Delete one first.")),
        None => list.push(scene),
    }
    Ok(())
}

pub fn steps(scene: &Scene, cards: &[Card]) -> Steps {
    let here = |id: u16| cards.iter().find(|c| c.id == id && c.online);
    let members: Vec<&Card> = cards.iter().filter(|c| c.is_member()).collect();
    let mut steps = Steps::default();
    for voice in &scene.voices {
        let Some(card) = here(voice.id) else {
            steps.missing.push(voice.name.clone());
            continue;
        };
        if let Some(eq) = voice.eq.as_ref().filter(|eq| card.eq_kind != EqKind::Unknown && !same_eq(card.eq.as_ref(), eq)) {
            steps.equalizers.push((voice.id, eq.clone()));
        }
    }
    match scene.sender {
        Some(id) => {
            let done = members.iter().all(|c| c.role == if c.id == id { Role::Sender } else { Role::Receiver });
            steps.sender = Some(id).filter(|id| here(*id).is_some() && members.len() > 1 && !done);
        }
        // Kept with one speaker on, a scene says nothing about linking.
        None => steps.unlink = scene.voices.len() > 1 && members.iter().any(|c| c.is_grouped()),
    }
    steps
}

fn same_eq(now: Option<&Eq>, wanted: &Eq) -> bool {
    let plain = |name: &str| name.to_uppercase().trim_start_matches("JBL ").to_string();
    now.is_some_and(|now| plain(&now.name) == plain(&wanted.name) && (!is_custom(wanted) || now.bands == wanted.bands))
}

pub fn is_custom(eq: &Eq) -> bool {
    eq.name == "Custom"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::{linked, pair, GO4, GO5};

    fn eq(name: &str, bands: &[f32]) -> Eq {
        Eq { name: name.into(), bands: bands.into() }
    }

    fn keep(cards: &[Card]) -> Scene {
        capture(" Film ", cards, |_| Some((0.4, false)), |_| None).unwrap()
    }

    #[test]
    fn a_scene_keeps_who_sends_and_skips_a_receivers_volume() {
        let mut cards = linked();
        cards[1].eq = Some(eq("VOCAL", &[]));
        let scene = keep(&cards);
        assert_eq!((scene.name.as_str(), scene.sender), ("Film", Some(GO4)));
        assert_eq!((scene.voices[0].volume, scene.voices[1].volume), (Some(0.4), None));
        assert_eq!(steps(&scene, &cards), Steps::default(), "nothing to do right after saving");
        let waiting = capture("x", &cards, |_| None, |id| (id == GO4).then(|| "CHILL".into())).unwrap();
        assert_eq!(waiting.voices[0].eq.as_ref().unwrap().name, "CHILL");
    }

    #[test]
    fn only_what_differs_is_changed() {
        let mut cards = linked();
        (cards[0].eq, cards[1].eq) = (Some(eq("SIGNATURE", &[])), Some(eq("Custom", &[1.0; 7])));
        let scene = keep(&cards);
        let mut now = pair();
        (now[0].eq, now[1].eq) = (Some(eq("JBL SIGNATURE", &[])), Some(eq("Custom", &[2.0; 7])));
        let todo = steps(&scene, &now);
        assert_eq!((todo.sender, todo.unlink), (Some(GO4), false));
        assert_eq!(todo.equalizers, [(GO5, eq("Custom", &[1.0; 7]))]);
        let apart = keep(&pair());
        assert!(steps(&apart, &linked()).unlink && !steps(&apart, &pair()).unlink);
        // The other speaker sends now.
        let mut swapped = linked();
        (swapped[0].role, swapped[1].role) = (Role::Receiver, Role::Sender);
        assert_eq!(steps(&scene, &swapped).sender, Some(GO4));
    }

    #[test]
    fn speakers_that_are_off_are_named_and_the_rest_goes_on() {
        let scene = keep(&linked());
        let mut cards = linked();
        cards[0].online = false;
        let todo = steps(&scene, &cards);
        assert_eq!((todo.missing, todo.sender), (vec!["JBL Go 4".to_string()], None));
        let alone = keep(&pair()[..1]);
        assert!(!steps(&alone, &linked()).unlink, "one speaker says nothing about the group");
    }

    #[test]
    fn names_are_unique_and_room_is_limited() {
        assert!(capture("  ", &pair(), |_| None, |_| None).is_err());
        assert!(capture("x", &[], |_| None, |_| None).is_err());
        let mut list = Vec::new();
        for i in 0..MOST {
            put(&mut list, Scene { name: format!("Đêm {i}"), ..Default::default() }).unwrap();
        }
        put(&mut list, Scene { name: "ĐÊM 3".into(), sender: Some(1), ..Default::default() }).unwrap();
        assert_eq!((list.len(), list[3].sender), (MOST, Some(1)));
        assert!(put(&mut list, Scene { name: "new".into(), ..Default::default() }).is_err());
    }
}
