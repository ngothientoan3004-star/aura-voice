//! Owns the connections to the speakers and carries out what the user or the watchers ask for.

use crate::cards::{self, Card, Note, QuietGroup, Sources};
use crate::group::{plan_with, Plan};
use crate::store::{lock, now_ms, Level, Saved, Store};
use crate::scenes::{self, Scene};
use crate::volume;
use aura_link::advert::Role;
use aura_link::control::{Mode, Outcome, Speaker};
use aura_link::headsets::Headset;
use aura_link::models::{self, Protocol};
use aura_link::radar::{Paired, Radar};
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex as Turn, OwnedMutexGuard};
use tokio::time::{sleep, timeout};

/// One speaker's place in the app: commands take turns on `line`, the window only reads `note`.
#[derive(Default)]
struct Desk {
    line: Arc<Turn<Option<Speaker>>>,
    note: Mutex<Note>,
}

pub struct Hub {
    pub store: Store,
    radar: Radar,
    desks: Mutex<HashMap<u16, Arc<Desk>>>,
    quiet: Mutex<QuietGroup>,
    /// The sender that is kept on the air, see `group::Hold`.
    held: Mutex<Option<(String, volume::KeepAudioRunning)>>,
    pub headsets: Mutex<Vec<Headset>>,
    /// Held while speakers are being linked or taken apart.
    pub linking: Turn<()>,
    /// What the user did since the watcher last looked.
    pub user_unlinked: AtomicBool,
    pub user_linked: AtomicBool,
    /// A speaker left the group to take an equalizer: link again.
    pub relink: AtomicBool,
}

/// Exclusive use of a speaker's open connection. What the speaker said is noted when this ends.
pub struct Control {
    desk: Arc<Desk>,
    line: OwnedMutexGuard<Option<Speaker>>,
    pub name: String,
}

impl Deref for Control {
    type Target = Speaker;
    fn deref(&self) -> &Speaker {
        self.line.as_ref().expect("open while in use")
    }
}

impl DerefMut for Control {
    fn deref_mut(&mut self) -> &mut Speaker {
        self.line.as_mut().expect("open while in use")
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        let Some(speaker) = self.line.as_ref() else { return };
        let broken = speaker.is_broken();
        {
            let mut note = lock(&self.desk.note);
            note.facts = speaker.facts.clone();
            note.open = !broken;
        }
        if broken {
            hang_up(self.line.take());
        }
    }
}

/// Closing talks to Windows for up to a second, so it gets a thread of its own.
fn hang_up(speaker: Option<Speaker>) {
    if speaker.is_some() {
        std::thread::spawn(move || drop(speaker));
    }
}

impl Hub {
    pub fn start(store: Store) -> Result<Self, String> {
        let radar = Radar::start().map_err(|e| format!("Bluetooth is not available: {}", e.message()))?;
        Ok(Self {
            store,
            radar,
            desks: Mutex::default(),
            quiet: Mutex::default(),
            held: Mutex::default(),
            headsets: Mutex::default(),
            linking: Turn::new(()),
            user_unlinked: AtomicBool::new(false),
            user_linked: AtomicBool::new(false),
            relink: AtomicBool::new(false),
        })
    }

    // ---------- what is known ----------

    pub fn bluetooth_is_on(&self) -> bool {
        self.radar.listens()
    }

    pub fn cards(&self) -> Vec<Card> {
        let (heard, paired, saved) = (self.radar.heard(), self.radar.paired(), self.store.speakers());
        let notes = lock(&self.desks).iter().map(|(id, desk)| (*id, lock(&desk.note).clone())).collect();
        let mut cards = cards::build(&Sources { heard: &heard, paired: &paired, saved: &saved, notes: &notes });
        lock(&self.quiet).keep(&mut cards, Instant::now(), volume::is_audible);
        cards
    }

    pub fn card(&self, id: u16) -> Result<Card, String> {
        self.cards().into_iter().find(|c| c.id == id).ok_or("This speaker is no longer in the list.".into())
    }

    fn desk(&self, id: u16) -> Arc<Desk> {
        lock(&self.desks).entry(id).or_default().clone()
    }

    pub fn note<R>(&self, id: u16, change: impl FnOnce(&mut Note) -> R) -> R {
        change(&mut lock(&self.desk(id).note))
    }

    /// Bluetooth addresses of the speakers, which are not "other devices".
    pub fn speaker_addresses(&self) -> Vec<u64> {
        let known = self.store.speakers();
        // A renamed speaker is known by its tag.
        let speaker = |id: &u16, p: &Paired| known.contains_key(id) || models::by_name(&p.name).is_some();
        self.radar.paired().iter().filter(|(id, p)| speaker(id, p)).map(|(_, p)| p.address.0).collect()
    }

    /// Keeps what was learned for the next start.
    pub fn remember(&self, cards: &[Card]) {
        let (heard, paired) = (self.radar.heard(), self.radar.paired());
        self.store.change_speakers(|list| {
            for card in cards.iter().filter(|c| c.online) {
                let saved = list.entry(card.id).or_insert_with(|| Saved { tag: card.id, ..Default::default() });
                if let Some(s) = heard.get(&card.id) {
                    (saved.model, saved.finish) = (s.advert.model, s.advert.finish);
                } else if let Some(model) = models::by_name(card.model) {
                    saved.model = model.id;
                }
                saved.name.clone_from(&card.name);
                saved.address = paired.get(&card.id).map(|p| p.address).or(saved.address);
                saved.firmware.clone_from(&card.firmware);
                saved.tone = card.tone;
                saved.eq.clone_from(&card.eq);
                let Some(b) = card.battery.as_ref().filter(|b| card.open && !b.rough) else { continue };
                let old = saved.battery.filter(|l| (l.percent, l.charging) == (b.percent, b.charging));
                // The same level again: a new time every five minutes is enough.
                if !old.is_some_and(|l| now_ms() - l.at < 300_000) {
                    saved.battery = Some(Level { percent: b.percent, charging: b.charging, at: now_ms() });
                }
            }
        });
    }

    pub fn hide(&self, id: u16) {
        self.release(id);
        self.radar.forget(id);
        self.store.change_speakers(|list| {
            list.entry(id).or_insert_with(|| Saved { tag: id, ..Default::default() }).hidden = true;
        });
    }

    // ---------- connections ----------

    /// The open connection to a speaker, opened now if needed.
    pub async fn control(&self, id: u16) -> Result<Control, String> {
        let name = self.card(id)?.name;
        let desk = self.desk(id);
        let mut line = timeout(Duration::from_secs(25), desk.line.clone().lock_owned())
            .await
            .map_err(|_| format!("{name} is still busy with the previous command. Try again in a moment."))?;
        if let Some(speaker) = line.as_ref() {
            for _ in 0..6 {
                if speaker.is_up() {
                    return Ok(Control { desk: desk.clone(), line, name });
                }
                sleep(Duration::from_millis(250)).await;
            }
            let old = line.take();
            lock(&desk.note).open = false;
            let _ = tauri::async_runtime::spawn_blocking(move || drop(old)).await;
        }

        let refusal = || {
            format!("{name} is not accepting control right now. Press its Auracast button once (or switch it off and on), then try again.")
        };
        let seen = self.radar.heard().remove(&id).ok_or_else(refusal)?;
        let started = Instant::now();
        let opening = Speaker::open(seen.address, seen.random, models::by_id(seen.advert.model));
        let mut speaker = match timeout(Duration::from_secs(18), opening).await {
            Ok(Ok(speaker)) => speaker,
            failed => {
                let why = failed.map_or("it took too long".into(), |r| r.err().map_or(String::new(), |e| e.to_string()));
                self.store.log("ERR", &name, format!("No control connection: {why}"));
                return Err(refusal());
            }
        };
        self.store.log("INFO", &name, format!("Control connection open after {:.1} s", started.elapsed().as_secs_f32()));
        speaker.facts = lock(&desk.note).facts.clone();
        *line = Some(speaker);
        {
            let mut note = lock(&desk.note);
            (note.open, note.failures, note.not_before) = (true, 0, None);
        }
        Ok(Control { desk, line, name })
    }

    /// The connection if it is open and nobody else is using it.
    pub fn idle_control(&self, id: u16) -> Option<Control> {
        let desk = self.desk(id);
        let line = desk.line.clone().try_lock_owned().ok()?;
        let speaker = line.as_ref()?;
        let name = speaker.facts.name.clone().unwrap_or_else(|| speaker.model.name.to_string());
        Some(Control { desk, line, name })
    }

    pub fn open_ids(&self) -> Vec<u16> {
        lock(&self.desks).iter().filter(|(_, d)| lock(&d.note).open).map(|(id, _)| *id).collect()
    }

    /// Lets go of the connection when nobody is using it.
    pub fn release(&self, id: u16) {
        let desk = self.desk(id);
        let Ok(mut line) = desk.line.try_lock() else { return };
        hang_up(line.take());
        lock(&desk.note).open = false;
    }

    /// Hangs up everywhere and waits for it. Speakers refuse control for a while otherwise.
    pub fn close_all(&self) {
        let desks: Vec<_> = lock(&self.desks).drain().map(|(_, d)| d).collect();
        let closing = desks.into_iter().filter_map(|d| d.line.try_lock().ok()?.take());
        let threads: Vec<_> = closing.map(|s| std::thread::spawn(move || drop(s))).collect();
        threads.into_iter().for_each(|t| drop(t.join()));
    }

    // ---------- commands ----------

    /// Turns a mode on or off. When the connection turns out to be gone, a new one gets one try.
    pub async fn set_mode(&self, id: u16, mode: Mode) -> Result<Outcome, String> {
        let mut again = true;
        loop {
            let mut speaker = self.control(id).await?;
            let result = speaker.set_mode(mode).await;
            let (name, broken) = (speaker.name.clone(), speaker.is_broken());
            drop(speaker);
            match result {
                Ok(o) => {
                    let how = if o.confirmed { "confirmed" } else { "not confirmed" };
                    self.store.log("RX", &name, format!("{mode:?}: {how}, role {:?}", o.role));
                    return Ok(o);
                }
                Err(e) => {
                    self.store.log("ERR", &name, format!("{mode:?}: {e}"));
                    if !(broken && std::mem::take(&mut again)) {
                        return Err(format!("{name}: {e}"));
                    }
                }
            }
        }
    }

    pub async fn set_preset(&self, id: u16, preset: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if card.eq_must_wait() {
            self.note(id, |n| n.waiting_eq = Some(preset.into()));
            self.store.log("INFO", &card.name, format!("EQ {preset} waits until it leaves Auracast"));
            // The window shows this prefix as information, not as an error.
            return Err(format!(
                "WAITING:{preset} saved. Press the Auracast button on {} once: Aura Voice then sets it and links the speakers again.",
                card.name
            ));
        }
        self.note(id, |n| n.waiting_eq = None);
        let mut speaker = self.control(id).await?;
        let result = speaker.set_preset(preset).await;
        self.report(&speaker.name, &format!("EQ {preset}"), result)
    }

    pub async fn set_bands(&self, id: u16, bands: &[f32]) -> Result<(), String> {
        let mut speaker = self.control(id).await?;
        let result = speaker.set_bands(bands).await;
        self.report(&speaker.name, &format!("EQ {bands:?}"), result)
    }

    pub fn report<E: ToString>(&self, name: &str, what: &str, result: Result<(), E>) -> Result<(), String> {
        let result = result.map_err(|e| e.to_string());
        match &result {
            Ok(()) => self.store.log("RX", name, format!("{what}: accepted")),
            Err(e) => self.store.log("ERR", name, format!("{what}: {e}")),
        }
        result
    }

    /// The role as the speaker itself reports it now, or as it advertises it when it cannot be asked.
    async fn role(&self, id: u16) -> Role {
        if let Some(mut speaker) = self.idle_control(id) {
            if let Ok(Some(role)) = speaker.read_role().await {
                return role;
            }
        }
        self.card(id).map_or(Role::Alone, |c| if c.silent { Role::Receiver } else { c.role })
    }

    async fn becomes(&self, id: u16, role: Role, within: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(within);
        loop {
            if self.role(id).await == role {
                return true;
            }
            if Instant::now() > end {
                return false;
            }
            sleep(Duration::from_millis(400)).await;
        }
    }

    /// Whether a receiver really plays along. Only the Go 5 generation tells.
    async fn hears(&self, id: u16, within: u64) -> bool {
        let start = Instant::now();
        loop {
            let seen = self.radar.heard().remove(&id);
            let says = seen.as_ref().filter(|s| s.at > start + Duration::from_millis(500)).and_then(|s| s.advert.hears);
            if says == Some(true) || seen.is_some_and(|s| models::by_id(s.advert.model).protocol == Protocol::Aa) {
                return true;
            }
            if start.elapsed() > Duration::from_secs(within) {
                return says != Some(false);
            }
            sleep(Duration::from_millis(250)).await;
        }
    }

    /// Keeps this speaker on the air, and lets any other one go.
    pub fn hold(&self, sender: Option<String>) {
        let mut held = lock(&self.held);
        if held.as_ref().map(|(name, _)| name) != sender.as_ref() {
            *held = sender.map(|name| {
                let stream = volume::KeepAudioRunning::start(&name);
                (name, stream)
            });
        }
    }

    fn is_on_air(&self, id: u16) -> bool {
        self.radar.heard().get(&id).is_some_and(|s| s.on_air())
    }

    /// Off and on again, with the pause the speakers need to notice.
    pub async fn restart_auracast(&self, id: u16) -> Result<Outcome, String> {
        self.set_mode(id, Mode::Off).await?;
        sleep(Duration::from_millis(900)).await;
        self.set_mode(id, Mode::Auracast).await
    }

    /// Makes deaf receivers hear their sender again. What is most likely stuck is restarted first, and
    /// the other side only when that did not help.
    pub async fn revive(&self, sender: u16, deaf: &[u16], sender_first: bool) -> Result<(), String> {
        let _turn = self.linking.lock().await;
        let name = self.card(sender)?.name;
        // Turned on without sound, it would look for another sender.
        let _sound = volume::KeepAudioRunning::start(&name);
        let mut result = Ok(());
        for restart_sender in [sender_first, !sender_first] {
            // The user took the speakers apart in the meantime.
            if self.user_unlinked.load(SeqCst) {
                return Ok(());
            }
            result = if restart_sender {
                self.store.log("INFO", "AUTO", format!("Starting the broadcast of {name} again"));
                self.restart_auracast(sender).await.map(drop)
            } else {
                let mut joined = Ok(());
                for id in deaf {
                    joined = joined.and(self.restart_auracast(*id).await.map(drop));
                }
                joined
            };
            let mut all_hear = true;
            for id in deaf {
                all_hear &= self.hears(*id, 8).await;
            }
            if all_hear && result.is_ok() {
                self.store.log("INFO", "AUTO", "Everybody hears the sender again");
                return Ok(());
            }
        }
        result.and(Err(format!("The other speaker still does not hear {name}. Press the Auracast button on {name} once.")))
    }

    pub async fn link(self: &Arc<Self>, plan: &Plan, by_user: bool) -> Result<String, String> {
        let _turn = self.linking.lock().await;
        let started = Instant::now();
        // From here on only what the speakers report counts.
        lock(&self.quiet).forget();
        self.hold(None);
        let cards = self.cards();
        let name = |id| cards.iter().find(|c| c.id == id).map_or("The speaker", |c| c.name.as_str());
        let sender = plan.sender;
        let sender_name = name(sender);
        let others: Vec<&str> = plan.receivers.iter().map(|id| name(*id)).collect();
        self.store.log("INFO", "LINK", format!("{sender_name} transmits to {}", others.join(", ")));
        self.move_sound(&cards, sender_name, by_user);
        // A speaker that gets sound when Auracast is turned on sends it; an idle one goes looking for
        // somebody else's. Silence is enough.
        let _sound = volume::KeepAudioRunning::start(sender_name);

        // A Go 4 that is on refuses control, but goes back on the air by itself as soon as it gets sound.
        let on_its_own = cards.iter().any(|c| c.id == sender && c.is_grouped() && !c.open);
        let mut sending = on_its_own && self.becomes(sender, Role::Sender, 5).await;

        // Connecting takes longest, so everybody is connected at once.
        let mut needed: Vec<u16> = plan.receivers.iter().chain(&plan.silence).copied().collect();
        if plan.start_sender && !sending {
            needed.push(sender);
        }
        needed.sort();
        needed.dedup();
        let opening: Vec<_> = needed
            .into_iter()
            .map(|id| {
                let hub = self.clone();
                (id, tauri::async_runtime::spawn(async move { hub.control(id).await.map(drop) }))
            })
            .collect();
        // A sender that refuses control goes off the air by itself ten seconds after it lost the PC's
        // sound, and then looks for the new sender.
        let needs_command = |id| cards.iter().any(|c| c.id == id && c.newer);
        let mut follows = Vec::new();
        for (id, connection) in opening {
            match connection.await.map_err(|e| e.to_string())? {
                Err(_) if plan.silence.contains(&id) && !needs_command(id) => follows.push(id),
                result => result?,
            }
        }

        for id in &plan.silence {
            if follows.contains(id) {
                self.store.log("INFO", "LINK", format!("Waiting for {} to stop by itself", name(*id)));
                if !self.becomes(*id, Role::Receiver, 20).await {
                    return Err(format!("{} keeps transmitting. Press its Auracast button once, then link again.", name(*id)));
                }
            } else {
                self.set_mode(*id, Mode::Off).await?;
            }
        }
        // It seemed to be sending already, but that may be old news.
        sending = sending || (!plan.start_sender && self.becomes(sender, Role::Sender, 3).await);
        for round in 0..3 {
            if sending {
                break;
            }
            let searching = round > 0 || cards.iter().any(|c| c.id == sender && c.role == Role::Receiver);
            let outcome =
                if searching { self.restart_auracast(sender).await? } else { self.set_mode(sender, Mode::Auracast).await? };
            sending = outcome.role == Some(Role::Sender) || self.becomes(sender, Role::Sender, 3).await;
        }
        if !sending {
            return Err(format!(
                "{sender_name} keeps looking for another speaker instead of transmitting. Press its Auracast button once, then link again."
            ));
        }

        for id in plan.receivers.iter().filter(|id| !follows.contains(id)) {
            self.join(*id, name(*id), sender, sender_name).await?;
        }
        let done = format!("Speakers linked: {sender_name} transmits");
        self.store.log("INFO", "LINK", format!("{done} (confirmed in {:.1} s)", started.elapsed().as_secs_f32()));
        Ok(done)
    }

    async fn join(&self, id: u16, name: &str, sender_id: u16, sender: &str) -> Result<(), String> {
        let mut outcome = self.set_mode(id, Mode::Auracast).await?;
        for last in [false, false, true] {
            let joined = outcome.role == Some(Role::Receiver) || self.becomes(id, Role::Receiver, 6).await;
            // A Go 5 that was still on ignores "on" and stays silent: only off and on again helps.
            if joined && self.hears(id, 5).await {
                return Ok(());
            }
            // A Go 4 can say that it sends without being on the air. The receiver is not to blame then.
            if joined && !last && !self.is_on_air(sender_id) {
                self.store.log("INFO", "LINK", format!("{sender} is not on the air: starting it again"));
                if self.restart_auracast(sender_id).await.is_ok() {
                    continue;
                }
            }
            if !last {
                self.store.log("INFO", "LINK", format!("{name} does not play along yet: joining again"));
                outcome = self.restart_auracast(id).await?;
            }
        }
        Err(format!("{name} did not join {sender}. Press its Auracast button once."))
    }

    /// The group plays what the sender gets from this PC. Headphones and monitors keep the sound unless
    /// the user picked the sender by hand.
    fn move_sound(&self, cards: &[Card], sender: &str, by_user: bool) {
        let output = volume::default_output_name().unwrap_or_default();
        let on_speaker = cards.iter().any(|c| c.can_auracast && volume::endpoint_matches(&output, &c.name));
        if volume::endpoint_matches(&output, sender) || !(by_user || on_speaker) {
            return;
        }
        match volume::set_default_output(sender) {
            Ok(to) => self.store.log("INFO", "LINK", format!("PC sound moved to {to}")),
            Err(e) => self.store.log("ERR", "LINK", format!("The PC sound stays where it is: {e}")),
        }
    }

    /// Brings a scene back. What could not be done is returned; the rest is done all the same.
    /// Texts starting with WAITING: are not errors.
    pub async fn play_scene(self: &Arc<Self>, scene: &Scene) -> Vec<String> {
        let steps = scenes::steps(scene, &self.cards());
        self.store.log("INFO", "MODE", format!("{} was chosen", scene.name));
        let mut left: Vec<String> = steps.missing.iter().map(|name| format!("{name} is off")).collect();
        if steps.unlink {
            left.extend(self.unlink().await.err());
        }
        // Before linking, because a linked Go 4 takes no equalizer.
        for (id, eq) in &steps.equalizers {
            let done = match self.card(*id) {
                Ok(card) if scenes::is_custom(eq) && card.eq_must_wait() => {
                    Err(format!("{} takes its own equalizer only while the speakers are apart", card.name))
                }
                Ok(_) if scenes::is_custom(eq) => self.set_bands(*id, &eq.bands).await,
                Ok(_) => self.set_preset(*id, &eq.name).await,
                Err(e) => Err(e),
            };
            left.extend(done.err());
        }
        if let Some(sender) = steps.sender {
            let done = match self.card(sender) {
                Ok(card) if !card.audio => Err(format!("{} is not connected to this PC", card.name)),
                Ok(_) => match plan_with(&self.cards(), sender) {
                    Some(plan) => {
                        let linked = self.link(&plan, true).await.map(drop);
                        self.user_linked.store(true, SeqCst);
                        linked
                    }
                    None => Err("Two Auracast speakers need to be on to link them.".into()),
                },
                Err(e) => Err(e),
            };
            left.extend(done.err());
        }
        let cards = self.cards();
        for voice in &scene.voices {
            let Some(level) = voice.volume else { continue };
            if !cards.iter().any(|c| c.id == voice.id && c.audio) {
                continue;
            }
            let (name, muted) = (voice.name.clone(), voice.muted);
            let set = move || volume::set_level(&name, level).and_then(|_| volume::set_muted(&name, muted)).err();
            left.extend(tauri::async_runtime::spawn_blocking(set).await.unwrap_or_else(|e| Some(e.to_string())));
        }
        left
    }

    pub async fn unlink(&self) -> Result<String, String> {
        self.user_unlinked.store(true, SeqCst);
        let _turn = self.linking.lock().await;
        self.hold(None);
        let mut group: Vec<Card> = self.cards().into_iter().filter(|c| c.is_member() && c.located && c.is_grouped()).collect();
        // The sender last: receivers that lose it start searching.
        group.sort_by_key(|c| c.role == Role::Sender);
        let mut failed = Vec::new();
        for card in group {
            match self.set_mode(card.id, Mode::Off).await {
                Ok(o) if o.confirmed => {}
                Ok(_) => failed.push(format!("{} did not confirm", card.name)),
                Err(e) => failed.push(e),
            }
        }
        lock(&self.quiet).forget();
        if failed.is_empty() { Ok("Auracast is off on all speakers".into()) } else { Err(failed.join(" ")) }
    }

}
