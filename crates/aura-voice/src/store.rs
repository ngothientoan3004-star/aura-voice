//! What is kept between two starts (settings and known speakers), and the log.

use crate::scenes::Scene;
use aura_link::address::Address;
use aura_link::control::Eq;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub minimize_to_tray: bool,
    pub start_with_windows: bool,
    pub battery_alert_enabled: bool,
    pub battery_alert_threshold: u8,
    pub monitor_other_bt_peripherals: bool,
    pub auto_auracast: bool,
    pub auto_reconnect: bool,
    /// Name of the speaker that should transmit. Empty: the one that plays the PC's sound.
    pub main_speaker: String,
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            minimize_to_tray: true,
            start_with_windows: false,
            battery_alert_enabled: true,
            battery_alert_threshold: 20,
            monitor_other_bt_peripherals: true,
            auto_auracast: true,
            auto_reconnect: true,
            main_speaker: String::new(),
            language: "en".into(),
        }
    }
}

/// A speaker that was here before. The other names are those of versions up to 1.2.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    #[serde(alias = "classic_mac_crc")]
    pub tag: u16,
    #[serde(alias = "pid")]
    pub model: u16,
    #[serde(alias = "mid")]
    pub finish: u8,
    #[serde(alias = "classic_mac")]
    pub address: Option<Address>,
    pub name: String,
    pub hidden: bool,
    pub battery: Option<Level>,
    #[serde(alias = "last_firmware")]
    pub firmware: Option<String>,
    #[serde(alias = "last_feedback_tone")]
    pub tone: Option<bool>,
    #[serde(alias = "last_adv7_eq")]
    pub eq: Option<Eq>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub percent: u8,
    pub charging: bool,
    /// Milliseconds since 1970.
    pub at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub at: u64,
    pub kind: &'static str,
    pub who: String,
    pub text: String,
}

pub struct Store {
    dir: PathBuf,
    settings: Mutex<Settings>,
    speakers: Mutex<BTreeMap<u16, Saved>>,
    scenes: Mutex<Vec<Scene>>,
    log: Mutex<VecDeque<Entry>>,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|broken| broken.into_inner())
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

const SPEAKERS: &str = "speakers.json";
const SCENES: &str = "scenes.json";
const SPEAKERS_BEFORE_1_3: &str = "saved_devices.json";

impl Store {
    pub fn open(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        let list: Vec<serde_json::Value> =
            read(&dir.join(SPEAKERS)).or_else(|| read(&dir.join(SPEAKERS_BEFORE_1_3))).unwrap_or_default();
        let known = list.into_iter().filter_map(|v| serde_json::from_value::<Saved>(v).ok());
        let speakers = known.filter(|s| s.tag != 0).map(|s| (s.tag, s)).collect();
        let settings = read(&dir.join("settings.json")).unwrap_or_default();
        let scenes = read(&dir.join(SCENES)).unwrap_or_default();
        let log = dir.join("aura-voice.log");
        if std::fs::metadata(&log).is_ok_and(|m| m.len() > 512 * 1024) {
            let _ = std::fs::remove_file(&log);
        }
        Self { dir, settings: Mutex::new(settings), speakers: Mutex::new(speakers), scenes: Mutex::new(scenes), log: Mutex::default() }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn change_settings(&self, new: Settings) -> Result<(), String> {
        self.write("settings.json", &new)?;
        *lock(&self.settings) = new;
        Ok(())
    }

    pub fn scenes(&self) -> Vec<Scene> {
        lock(&self.scenes).clone()
    }

    pub fn change_scenes(&self, change: impl FnOnce(&mut Vec<Scene>) -> Result<(), String>) -> Result<Vec<Scene>, String> {
        let mut scenes = lock(&self.scenes);
        let mut new = scenes.clone();
        change(&mut new)?;
        self.write(SCENES, &new)?;
        scenes.clone_from(&new);
        Ok(new)
    }

    pub fn speakers(&self) -> BTreeMap<u16, Saved> {
        lock(&self.speakers).clone()
    }

    /// Changes the list of known speakers. The file is only written when something really changed.
    pub fn change_speakers(&self, change: impl FnOnce(&mut BTreeMap<u16, Saved>)) {
        let mut speakers = lock(&self.speakers);
        let before = speakers.clone();
        change(&mut speakers);
        if *speakers == before {
            return;
        }
        match self.write(SPEAKERS, &speakers.values().collect::<Vec<_>>()) {
            Ok(()) => {
                let _ = std::fs::remove_file(self.dir.join(SPEAKERS_BEFORE_1_3));
            }
            Err(e) => tracing::warn!("{SPEAKERS}: {e}"),
        }
    }

    /// Written next to the old file first: a crash halfway leaves the old one whole.
    fn write(&self, name: &str, value: &impl Serialize) -> Result<(), String> {
        let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
        let (file, draft) = (self.dir.join(name), self.dir.join(format!("{name}.new")));
        std::fs::write(&draft, text).and_then(|()| std::fs::rename(draft, file)).map_err(|e| e.to_string())
    }

    pub fn log(&self, kind: &'static str, who: &str, text: impl Into<String>) {
        let entry = Entry { at: now_ms(), kind, who: who.into(), text: text.into() };
        let line = format!("[{}] [{kind}] [{who}] {}\n", entry.at, entry.text);
        let mut log = lock(&self.log);
        let file = std::fs::File::options().append(true).create(true).open(self.dir.join("aura-voice.log"));
        if let Err(e) = file.and_then(|mut f| f.write_all(line.as_bytes())) {
            tracing::warn!("log: {e}");
        }
        log.push_back(entry);
        if log.len() > 120 {
            log.pop_front();
        }
    }

    pub fn recent_log(&self) -> Vec<Entry> {
        lock(&self.log).iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aura-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn speakers_saved_by_version_1_2_are_taken_over() {
        let dir = folder("old");
        let old = r#"[{"ble_mac":"43:00:00:00:00:19","classic_mac":"9C:00:00:00:05:01","classic_mac_crc":22512,"pid":8552,"mid":192,
            "name":"JBL Go 5","last_firmware":"26.11.10","last_feedback_tone":null,"last_adv_eq":null,
            "last_adv7_eq":{"active_category":193,"active_name":"VOCAL","custom_gains":[-3.0,0.0,0.0,3.0,2.0,3.0,-1.0]}},
            {"classic_mac_crc":null,"pid":0,"name":"junk"}]"#;
        std::fs::write(dir.join(SPEAKERS_BEFORE_1_3), old).unwrap();
        let store = Store::open(dir.clone());
        let list = store.speakers();
        assert_eq!(list.len(), 1);
        let go5 = &list[&22512];
        assert_eq!((go5.model, go5.name.as_str(), go5.eq.as_ref().unwrap().name.as_str()), (0x2168, "JBL Go 5", "VOCAL"));
        store.change_speakers(|l| l.get_mut(&22512).unwrap().hidden = true);
        assert!(!dir.join(SPEAKERS_BEFORE_1_3).exists());
        assert!(Store::open(dir.clone()).speakers()[&22512].hidden);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unchanged_list_is_not_written_and_missing_settings_get_defaults() {
        let dir = folder("same");
        std::fs::write(dir.join("settings.json"), r#"{"main_speaker":"JBL Go 4"}"#).unwrap();
        let store = Store::open(dir.clone());
        store.change_speakers(|_| {});
        assert!(!dir.join(SPEAKERS).exists());
        assert_eq!((store.settings().main_speaker.as_str(), store.settings().auto_auracast), ("JBL Go 4", true));
        store.change_scenes(|l| crate::scenes::put(l, Scene { name: "Film".into(), ..Default::default() })).unwrap();
        assert!(store.change_scenes(|l| { l.clear(); Err("no".into()) }).is_err());
        assert_eq!(Store::open(dir.clone()).scenes()[0].name, "Film");
        store.log("INFO", "TEST", "hello");
        assert!(std::fs::read_to_string(dir.join("aura-voice.log")).unwrap().ends_with("[INFO] [TEST] hello\n"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
