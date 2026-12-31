//! What the window can ask for.

use crate::cards::Card;
use crate::hub::Hub;
use crate::scenes::{self, Scene};
use crate::store::{lock, Entry, Settings};
use crate::volume::{self, SpeakerVolumeDto as Volume};
use crate::{group, shell, system};
use aura_link::advert::Role;
use aura_link::audio;
use aura_link::control::{Mode, Outcome};
use aura_link::headsets::Headset;
use serde::Serialize;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::Arc;
use tauri::{ipc::Channel, AppHandle, State};

type Reply<T> = Result<T, String>;
type TheHub<'a> = State<'a, Arc<Hub>>;

#[derive(Serialize)]
pub struct Snapshot {
    speakers: Vec<Card>,
    others: Vec<Headset>,
    hidden: usize,
    bluetooth: bool,
    /// The PC's sound output.
    output: Option<String>,
    log: Vec<Entry>,
}

#[tauri::command]
pub async fn snapshot(hub: TheHub<'_>) -> Reply<Snapshot> {
    Ok(Snapshot {
        speakers: hub.cards(),
        others: lock(&hub.headsets).clone(),
        hidden: hub.store.speakers().values().filter(|s| s.hidden).count(),
        bluetooth: hub.bluetooth_is_on(),
        output: volume::default_output_name(),
        log: hub.store.recent_log(),
    })
}

/// Connects to a speaker and reads it. False: it does not allow that now.
#[tauri::command]
pub async fn open_speaker(hub: TheHub<'_>, id: u16) -> Reply<bool> {
    let card = hub.card(id)?;
    hub.note(id, |n| n.released = false);
    if !card.open && !(card.online && card.reachable) {
        return Ok(false);
    }
    let mut speaker = hub.control(id).await?;
    let read = if speaker.complete { speaker.read_status().await } else { speaker.read_all().await };
    match read {
        Err(_) if speaker.is_broken() => Err(format!("{} connected but did not answer. Try again.", card.name)),
        _ => Ok(true),
    }
}

#[tauri::command]
pub async fn release_speaker(hub: TheHub<'_>, id: u16) -> Reply<()> {
    hub.note(id, |n| n.released = true);
    hub.release(id);
    Ok(())
}

#[tauri::command]
pub async fn hide_speaker(hub: TheHub<'_>, id: u16) -> Reply<()> {
    hub.hide(id);
    Ok(())
}

#[tauri::command]
pub async fn show_hidden(hub: TheHub<'_>) -> Reply<()> {
    hub.store.change_speakers(|list| list.values_mut().for_each(|s| s.hidden = false));
    Ok(())
}

#[tauri::command]
pub async fn link(hub: TheHub<'_>, id: u16) -> Reply<String> {
    let card = hub.card(id)?;
    if !card.audio {
        return Err(format!("{} is not connected to this PC. Use \"Connect audio\" on its card first.", card.name));
    }
    let plan = group::plan_with(&hub.cards(), id).ok_or("Two Auracast speakers need to be on to link them.")?;
    let done = hub.link(&plan, true).await;
    hub.user_linked.store(true, SeqCst);
    done
}

#[tauri::command]
pub async fn unlink(hub: TheHub<'_>) -> Reply<String> {
    hub.unlink().await
}

#[tauri::command]
pub async fn set_mode(hub: TheHub<'_>, id: u16, mode: Mode) -> Reply<Outcome> {
    let _turn = hub.linking.lock().await;
    hub.user_unlinked.store(true, SeqCst);
    hub.set_mode(id, mode).await
}

#[tauri::command]
pub async fn scenes(hub: TheHub<'_>) -> Reply<Vec<Scene>> {
    Ok(hub.store.scenes())
}

#[tauri::command]
pub async fn save_scene(hub: TheHub<'_>, name: String) -> Reply<Vec<Scene>> {
    let hub = hub.inner().clone();
    aside(move || {
        let level = |name: &str| volume::get(name).ok().map(|v| (v.level, v.muted));
        let scene = scenes::capture(&name, &hub.cards(), level, |id| hub.note(id, |n| n.waiting_eq.clone()))?;
        hub.store.change_scenes(|list| scenes::put(list, scene))
    })
    .await
}

#[tauri::command]
pub async fn delete_scene(hub: TheHub<'_>, name: String) -> Reply<Vec<Scene>> {
    hub.store.change_scenes(|list| {
        list.retain(|s| s.name != name);
        Ok(())
    })
}

#[tauri::command]
pub async fn play_scene(hub: TheHub<'_>, name: String) -> Reply<Vec<String>> {
    let scene = hub.store.scenes().into_iter().find(|s| s.name == name).ok_or("This mode is no longer in the list.")?;
    Ok(hub.play_scene(&scene).await)
}

/// Beeps on one speaker. A receiver only plays what its sender passes on, so there the sender beeps.
/// Returns the name of the speaker that got the sound.
#[tauri::command]
pub async fn locate(hub: TheHub<'_>, id: u16) -> Reply<String> {
    let cards = hub.cards();
    let card = hub.card(id)?;
    let sender = cards.iter().find(|c| card.role == Role::Receiver && c.role == Role::Sender && c.audio);
    let name = sender.map_or(card.name, |c| c.name.clone());
    aside(move || volume::beep(&name).map(|()| name)).await
}

#[tauri::command]
pub async fn set_preset(hub: TheHub<'_>, id: u16, preset: String) -> Reply<()> {
    hub.set_preset(id, &preset).await
}

#[tauri::command]
pub async fn set_bands(hub: TheHub<'_>, id: u16, bands: Vec<f32>) -> Reply<()> {
    hub.set_bands(id, &bands).await
}

#[tauri::command]
pub async fn set_tone(hub: TheHub<'_>, id: u16, on: bool) -> Reply<()> {
    let mut speaker = hub.control(id).await?;
    let result = speaker.set_tone(on).await;
    hub.report(&speaker.name, "Feedback sounds", result)
}

#[tauri::command]
pub async fn rename(hub: TheHub<'_>, id: u16, name: String) -> Reply<()> {
    let mut speaker = hub.control(id).await?;
    let result = speaker.rename(&name).await;
    hub.report(&speaker.name, "New name", result)
}

/// Sound calls to Windows can block, so they stay away from the threads that talk to speakers.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> Reply<T> + Send + 'static) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_volume(name: String) -> Reply<Volume> {
    aside(move || volume::get(&name)).await
}

#[tauri::command]
pub async fn set_volume(name: String, level: f32) -> Reply<Volume> {
    aside(move || volume::set_level(&name, level)).await
}

#[tauri::command]
pub async fn set_mute(name: String, muted: bool) -> Reply<Volume> {
    aside(move || volume::set_muted(&name, muted)).await
}

#[tauri::command]
pub async fn watch_sound(name: String, levels: Channel<f32>) -> Reply<()> {
    aside(move || volume::watch(&name, |level| levels.send(level).is_ok())).await
}

#[tauri::command]
pub async fn connect_audio(hub: TheHub<'_>, id: u16, connect: bool) -> Reply<()> {
    let name = hub.card(id)?.name;
    hub.note(id, |n| n.audio_off = !connect);
    let result = aside({
        let name = name.clone();
        move || audio::set_audio_connected(&name, connect).map(drop)
    });
    hub.report(&name, if connect { "Connect audio" } else { "Disconnect audio" }, result.await)
}

#[tauri::command]
pub fn media_key(action: String) -> Reply<()> {
    system::press_media_key(&action)
}

#[tauri::command]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
pub fn settings(hub: TheHub) -> Settings {
    Settings { start_with_windows: system::starts_with_windows(), ..hub.store.settings() }
}

#[tauri::command]
pub fn change_settings(app: AppHandle, hub: TheHub, mut settings: Settings) -> Reply<Settings> {
    settings.battery_alert_threshold = settings.battery_alert_threshold.clamp(5, 50);
    system::start_with_windows(settings.start_with_windows)?;
    hub.store.change_settings(settings.clone())?;
    shell::label_tray(&app, &settings.language).map_err(|e| e.to_string())?;
    Ok(settings)
}

#[tauri::command]
pub async fn test_alert(app: AppHandle) -> Reply<()> {
    shell::show_test_alert(&app);
    Ok(())
}

#[tauri::command]
pub async fn close_alert(app: AppHandle, open: bool) -> Reply<()> {
    shell::close_alert(&app);
    if open {
        shell::open_window(&app);
    }
    Ok(())
}

#[tauri::command]
pub async fn to_tray(app: AppHandle) -> Reply<()> {
    shell::to_tray(&app);
    Ok(())
}
