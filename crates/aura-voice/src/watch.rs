//! Everything that happens without a click.

use crate::cards::Card;
use crate::group::{advise, pause_after, repair, Advice, Gate, Hold, Patience, Plan, Repair};
use crate::hub::Hub;
use crate::store::lock;
use crate::{shell, volume};
use aura_link::advert::Role;
use aura_link::{audio, headsets};
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::time::sleep;

pub fn start(app: &AppHandle, hub: &Arc<Hub>) {
    tauri::async_runtime::spawn(tell_window(app.clone(), hub.clone()));
    tauri::async_runtime::spawn(keep_linked(app.clone(), hub.clone()));
    tauri::async_runtime::spawn(keep_on_air(hub.clone()));
    tauri::async_runtime::spawn(keep_control(app.clone(), hub.clone()));
    tauri::async_runtime::spawn(keep_audio(hub.clone()));
    tauri::async_runtime::spawn(follow_batteries(app.clone(), hub.clone()));
}

fn notice(app: &AppHandle, text: String, error: bool) {
    let _ = app.emit("app-notice", json!({ "text": text, "error": error }));
}

/// The window is only told when something changed, and nothing is worked out while it is closed.
async fn tell_window(app: AppHandle, hub: Arc<Hub>) {
    let mut shown = None;
    loop {
        sleep(Duration::from_secs(1)).await;
        if !shell::window_is_open(&app) {
            shown = None;
            continue;
        }
        let now = Some((hub.cards(), hub.bluetooth_is_on(), volume::default_output_name()));
        if now != shown {
            shown = now;
            let _ = app.emit("speakers-updated", ());
        }
    }
}

/// Links the speakers when they connect, and repairs the group when it falls apart.
async fn keep_linked(app: AppHandle, hub: Arc<Hub>) {
    let (mut gate, mut patience) = (Gate::default(), Patience::default());
    let (mut failures, mut not_before) = (0, Instant::now());
    loop {
        sleep(Duration::from_secs(1)).await;
        let (cards, now, settings) = (hub.cards(), Instant::now(), hub.store.settings());
        let connected = cards.iter().filter(|c| c.is_member() && c.audio).count();
        let back = gate.came_back(connected, now);
        if hub.user_unlinked.swap(false, SeqCst) {
            (gate.done, gate.hands_off) = (true, true);
        }
        if hub.user_linked.swap(false, SeqCst) {
            (gate.done, gate.hands_off) = (true, false);
        }
        let asked = hub.relink.swap(false, SeqCst);
        if back || asked {
            hub.store.log("INFO", "AUTO", "Both speakers are here: linking");
            (gate.done, failures, not_before, patience) = (false, 0, now, Patience::default());
        }
        let eq_first = cards.iter().any(|c| waiting_eq(&hub, c).is_some() && !c.eq_must_wait());
        if !settings.auto_auracast || connected < 2 || eq_first || hub.linking.try_lock().is_err() {
            continue;
        }
        let output = volume::default_output_name();
        if gate.done {
            let fix = repair(&cards, output.as_deref(), &settings.main_speaker).filter(|_| !gate.hands_off);
            if !patience.is_over(fix.is_some(), now) {
                continue;
            }
            hub.store.log("INFO", "AUTO", format!("The group fell apart: {fix:?}"));
            match fix {
                Some(Repair::Rejoin(deaf)) => {
                    let sender = cards.iter().find(|c| c.role == Role::Sender).map(|c| c.id);
                    if let Some(sender) = sender {
                        revive(&app, &hub, sender, &deaf, false).await;
                    }
                }
                Some(Repair::Restart(sender, deaf)) => revive(&app, &hub, sender, &deaf, true).await,
                Some(Repair::Link(plan)) => drop(link(&hub, &plan).await),
                None => {}
            }
        } else if now >= not_before {
            match advise(&cards, output.as_deref(), &settings.main_speaker) {
                Advice::NotYet => {}
                Advice::Fine => gate.done = true,
                Advice::Link(plan) => match (link(&hub, &plan).await, pause_after(failures)) {
                    (Ok(()), _) => gate.done = true,
                    (Err(_), Some(pause)) => {
                        failures += 1;
                        not_before = Instant::now() + pause;
                    }
                    (Err(why), None) => {
                        // The watch over the group goes on trying, at longer and longer intervals.
                        gate.done = true;
                        notice(&app, why, true);
                    }
                },
            }
        }
    }
}

async fn link(hub: &Arc<Hub>, plan: &Plan) -> Result<(), String> {
    let result = hub.link(plan, false).await.map(drop);
    if let Err(e) = &result {
        hub.store.log("ERR", "AUTO", e.clone());
    }
    result
}

async fn keep_on_air(hub: Arc<Hub>) {
    let mut hold = Hold::default();
    loop {
        sleep(Duration::from_secs(1)).await;
        // While speakers are being linked or taken apart, the old sender has to be able to stop.
        if let Ok(_turn) = hub.linking.try_lock() {
            hub.hold(hold.on(&hub.cards(), Instant::now(), volume::is_audible));
        }
    }
}

async fn revive(app: &AppHandle, hub: &Hub, sender: u16, deaf: &[u16], sender_first: bool) {
    if let Err(e) = hub.revive(sender, deaf, sender_first).await {
        hub.store.log("ERR", "AUTO", e.clone());
        notice(app, e, true);
    }
}

fn waiting_eq(hub: &Hub, card: &Card) -> Option<String> {
    hub.note(card.id, |n| n.waiting_eq.clone())
}

/// Takes control of a speaker as soon as it allows it, and sets the equalizer that was waiting.
async fn keep_control(app: AppHandle, hub: Arc<Hub>) {
    let mut down: HashMap<u16, Instant> = HashMap::new();
    loop {
        sleep(Duration::from_secs(2)).await;
        drop_lost(&hub, &mut down);
        let Ok(turn) = hub.linking.try_lock() else { continue };
        let cards = hub.cards();
        for card in &cards {
            if !card.online {
                hub.note(card.id, |n| (n.released, n.audio_off, n.failures, n.not_before) = (false, false, 0, None));
            }
        }
        let next = cards.iter().find(|c| waiting_eq(&hub, c).is_some() && c.online && (c.open || c.reachable) && !c.eq_must_wait());
        if let Some(card) = next {
            let preset = hub.note(card.id, |n| n.waiting_eq.take()).unwrap_or_default();
            let result = hub.set_preset(card.id, &preset).await;
            let text = result.as_ref().map_or_else(|e| format!("{}: {e}", card.name), |()| format!("{}: EQ {preset} is set", card.name));
            notice(&app, text, result.is_err());
            hub.relink.store(true, SeqCst);
            continue;
        }
        if let Some(card) = cards.iter().find(|c| wants_control(&hub, c)) {
            if hub.control(card.id).await.is_err() {
                hub.note(card.id, |n| {
                    n.failures += 1;
                    n.not_before = Some(Instant::now() + Duration::from_secs(5) * n.failures.min(12));
                });
            }
            continue;
        }
        drop(turn);
        // The slow part of getting to know a speaker, once nothing more urgent is waiting.
        for id in hub.open_ids() {
            let Some(mut speaker) = hub.idle_control(id).filter(|s| !s.complete) else { continue };
            if let Err(e) = speaker.read_all().await {
                hub.store.log("ERR", &speaker.name, format!("Reading: {e}"));
                speaker.complete = true;
            }
        }
        hub.remember(&hub.cards());
    }
}

fn wants_control(hub: &Hub, card: &Card) -> bool {
    let free = hub.note(card.id, |n| !n.released && n.not_before.is_none_or(|t| Instant::now() >= t));
    free && card.is_member() && card.audio && card.reachable && !card.open
}

/// Closes connections whose link has been down for eight seconds. Short gaps are normal.
fn drop_lost(hub: &Hub, down: &mut HashMap<u16, Instant>) {
    for id in hub.open_ids() {
        let Some(speaker) = hub.idle_control(id) else { continue };
        if speaker.is_up() {
            down.remove(&id);
        } else if down.entry(id).or_insert_with(Instant::now).elapsed() >= Duration::from_secs(8) {
            down.remove(&id);
            hub.store.log("INFO", &speaker.name, "Control connection lost");
            drop(speaker);
            hub.release(id);
        }
    }
}

/// Connects speakers that were switched on but did not come back to this PC.
async fn keep_audio(hub: Arc<Hub>) {
    let mut tried: HashMap<u16, Instant> = HashMap::new();
    loop {
        sleep(Duration::from_secs(5)).await;
        if !hub.store.settings().auto_reconnect {
            continue;
        }
        for card in hub.cards().iter().filter(|c| can_reconnect(c) && !hub.note(c.id, |n| n.audio_off)) {
            if tried.get(&card.id).is_some_and(|t| t.elapsed() < Duration::from_secs(45)) {
                continue;
            }
            tried.insert(card.id, Instant::now());
            let name = card.name.clone();
            let result = tauri::async_runtime::spawn_blocking(move || audio::set_audio_connected(&name, true)).await;
            let text = match result {
                Ok(Ok(_)) => "Asked Windows to connect it again".to_string(),
                Ok(Err(e)) => e,
                Err(e) => e.to_string(),
            };
            hub.store.log("INFO", &card.name, text);
        }
    }
}

/// A receiver ignores the PC until its Auracast button is pressed.
fn can_reconnect(card: &Card) -> bool {
    card.online && card.paired && !card.audio && card.role != Role::Receiver
}

/// Reads the batteries and warns when one runs low.
async fn follow_batteries(app: AppHandle, hub: Arc<Hub>) {
    let mut warned: HashMap<String, u8> = HashMap::new();
    loop {
        sleep(Duration::from_secs(20)).await;
        for id in hub.open_ids() {
            if let Some(mut speaker) = hub.idle_control(id).filter(|s| s.complete) {
                let _ = speaker.read_status().await;
            }
        }
        let settings = hub.store.settings();
        let skip = hub.speaker_addresses();
        let list = move || if settings.monitor_other_bt_peripherals { headsets::list(&skip) } else { Vec::new() };
        let others = tauri::async_runtime::spawn_blocking(list).await.unwrap_or_default();
        if *lock(&hub.headsets) != others {
            lock(&hub.headsets).clone_from(&others);
            let _ = app.emit("speakers-updated", ());
        }
        let exact = |c: Card| c.battery.filter(|b| c.online && !b.rough).map(|b| (c.name, b.percent, b.charging));
        let levels: Vec<_> =
            hub.cards().into_iter().filter_map(exact).chain(others.into_iter().map(|h| (h.name, h.percent, false))).collect();
        warned.retain(|name, _| levels.iter().any(|(n, ..)| n == name));
        for (name, percent, charging) in levels {
            if must_warn(&mut warned, &name, percent, charging, settings.battery_alert_threshold) && settings.battery_alert_enabled {
                hub.store.log("INFO", &name, format!("Battery alert at {percent}%"));
                shell::show_alert(&app, &name, percent, false);
            }
        }
    }
}

/// Once at the chosen level, and once more at 10 %.
fn must_warn(warned: &mut HashMap<String, u8>, name: &str, percent: u8, charging: bool, level: u8) -> bool {
    if charging || percent >= level.saturating_add(5) {
        warned.remove(name);
        return false;
    }
    let due = percent <= level && warned.get(name).is_none_or(|last| percent <= 10 && *last > 10);
    if due {
        warned.insert(name.into(), percent);
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::{linked, pair};

    #[test]
    fn a_low_battery_is_reported_twice_at_most() {
        let mut warned = HashMap::new();
        let mut at = |percent, charging| must_warn(&mut warned, "x", percent, charging, 20);
        assert_eq!([21, 20, 19, 10, 9].map(|p| at(p, false)), [false, true, false, true, false]);
        assert!(!at(9, true) && at(9, false), "again after charging");
    }

    #[test]
    fn only_a_speaker_that_can_come_back_is_reconnected() {
        let mut card = pair().remove(0);
        assert!(!can_reconnect(&card), "already connected");
        card.audio = false;
        assert!(can_reconnect(&card));
        assert!(!can_reconnect(&Card { role: Role::Receiver, ..card.clone() }));
        assert!(!can_reconnect(&Card { online: false, ..card.clone() }) && !can_reconnect(&Card { paired: false, ..card }));
    }

    #[test]
    fn a_grouped_go4_makes_an_equalizer_wait_and_a_go5_does_not() {
        let mut cards = linked();
        assert!(cards[0].eq_must_wait() && !cards[1].eq_must_wait());
        (cards[0].role, cards[0].auracast) = (Role::Alone, false);
        assert!(!cards[0].eq_must_wait());
    }
}
