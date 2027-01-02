//! Which speakers are around: the ones heard over Bluetooth LE and the ones paired with Windows.

use crate::address::Address;
use crate::advert::{self, Advert, Heard, Role};
use crate::gatt::bytes_of;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisement, BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementType as Kind,
    BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementWatcherStatus as Status, BluetoothLEScanningMode,
};
use windows::Devices::Bluetooth::{BluetoothAddressType, BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Foundation::TypedEventHandler;

/// Broadcasts repeat many times a second: ten quiet seconds mean that it has ended.
const BROADCAST_ENDED: Duration = Duration::from_secs(10);

/// The latest adverts of one speaker.
#[derive(Debug, Clone)]
pub struct Sighting {
    /// Its Bluetooth LE address of the moment.
    pub address: Address,
    pub random: bool,
    /// It accepts a control connection.
    pub reachable: bool,
    pub at: Instant,
    pub advert: Advert,
    pub broadcast_at: Option<Instant>,
}

impl Sighting {
    /// Role, Auracast on, and when that was heard. A Go 5 tells its role only by broadcasting.
    pub fn role(&self) -> Option<(Role, bool, Instant)> {
        match self.broadcast_at {
            Some(at) if self.on_air() => Some((Role::Sender, true, at)),
            _ => self.advert.role.map(|role| (role, self.advert.auracast_on, self.at)),
        }
    }

    /// Its broadcast is there, whatever its adverts say.
    pub fn on_air(&self) -> bool {
        self.broadcast_at.is_some_and(|at| at.elapsed() < BROADCAST_ENDED)
    }

    pub fn last_heard(&self) -> Instant {
        self.broadcast_at.map_or(self.at, |b| b.max(self.at))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paired {
    pub address: Address,
    pub name: String,
    pub connected: bool,
}

#[derive(Default)]
struct Picture {
    heard: HashMap<u16, Sighting>,
    /// Broadcasts whose sender has not been heard itself yet.
    broadcasts: HashMap<u16, Instant>,
    paired: HashMap<u16, Paired>,
}

impl Picture {
    fn broadcast(&mut self, tag: u16, now: Instant) {
        match self.heard.get_mut(&tag) {
            Some(sender) => sender.broadcast_at = Some(now),
            None => {
                self.broadcasts.insert(tag, now);
            }
        }
    }

    /// `partial` marks the second half of an advert, which never says that a speaker is reachable.
    fn speaker(&mut self, mut new: Sighting, partial: bool) {
        let tag = new.advert.tag;
        new.broadcast_at = self.broadcasts.remove(&tag);
        if let Some(old) = self.heard.get(&tag) {
            new.broadcast_at = new.broadcast_at.or(old.broadcast_at);
            new.reachable |= partial && old.reachable;
        }
        self.heard.insert(tag, new);
    }
}

pub struct Radar {
    picture: Arc<Mutex<Picture>>,
    ears: Arc<Ears>,
    stop: Arc<AtomicBool>,
}

struct Ears(BluetoothLEAdvertisementWatcher);

// The watcher is an agile WinRT object.
unsafe impl Send for Ears {}
unsafe impl Sync for Ears {}

impl Ears {
    fn open(&self) -> bool {
        self.0.Status().is_ok_and(|s| s == Status::Started)
    }

    /// Windows stops the watcher when Bluetooth is turned off, and does not start it again.
    fn keep_open(&self) {
        if self.0.Status().is_ok_and(|s| s != Status::Started && s != Status::Stopping) {
            let _ = self.0.Start();
        }
    }
}

fn lock(picture: &Mutex<Picture>) -> MutexGuard<'_, Picture> {
    picture.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Radar {
    pub fn start() -> Result<Self> {
        let picture = Arc::new(Mutex::new(Picture::default()));
        let watcher = BluetoothLEAdvertisementWatcher::new()?;
        watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
        let _ = watcher.SetAllowExtendedAdvertisements(true);
        let seen = picture.clone();
        watcher.Received(&TypedEventHandler::new(move |_, event: &Option<BluetoothLEAdvertisementReceivedEventArgs>| {
            event.as_ref().map_or(Ok(()), |event| hear(event, &seen))
        }))?;
        // Without Bluetooth this fails now and is tried again later.
        let ears = Arc::new(Ears(watcher));
        ears.keep_open();

        let stop = Arc::new(AtomicBool::new(false));
        let (paired, listening, ended) = (picture.clone(), ears.clone(), stop.clone());
        std::thread::spawn(move || follow_paired(&paired, &listening, &ended));
        Ok(Self { picture, ears, stop })
    }

    /// Bluetooth is there and turned on.
    pub fn listens(&self) -> bool {
        self.ears.open()
    }

    pub fn heard(&self) -> HashMap<u16, Sighting> {
        let mut picture = lock(&self.picture);
        picture.heard.retain(|_, s| s.last_heard().elapsed() < Duration::from_secs(180));
        picture.heard.clone()
    }

    pub fn paired(&self) -> HashMap<u16, Paired> {
        lock(&self.picture).paired.clone()
    }

    pub fn forget(&self, tag: u16) {
        lock(&self.picture).heard.remove(&tag);
    }
}

impl Drop for Radar {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.ears.0.Stop();
    }
}

fn hear(event: &BluetoothLEAdvertisementReceivedEventArgs, picture: &Mutex<Picture>) -> Result<()> {
    let Some(heard) = read_advert(&event.Advertisement()?)? else { return Ok(()) };
    let (address, now) = (Address(event.BluetoothAddress()?), Instant::now());
    let random = event.BluetoothAddressType()? != BluetoothAddressType::Public;
    let kind = event.AdvertisementType()?;
    match heard {
        Heard::Broadcast if random => {}
        Heard::Broadcast => lock(picture).broadcast(address.tag(), now),
        Heard::Speaker(advert) => {
            let reachable = matches!(kind, Kind::ConnectableUndirected | Kind::ConnectableDirected)
                || event.IsConnectable().unwrap_or(false);
            let sighting = Sighting { address, random, reachable, at: now, advert, broadcast_at: None };
            lock(picture).speaker(sighting, kind == Kind::ScanResponse);
        }
    }
    Ok(())
}

fn read_advert(advert: &BluetoothLEAdvertisement) -> Result<Option<Heard>> {
    for data in advert.GetManufacturerDataByCompanyId(advert::COMPANY)? {
        if let Some(heard) = advert::from_company_data(&bytes_of(&data.Data()?)?) {
            return Ok(Some(heard));
        }
    }
    // 0x16: service data, starting with the service's number.
    for section in advert.GetSectionsByType(0x16)? {
        let data = bytes_of(&section.Data()?)?;
        if let Some(advert) = data.strip_prefix(&advert::SERVICE).and_then(advert::from_service_data) {
            return Ok(Some(Heard::Speaker(advert)));
        }
    }
    Ok(None)
}

/// Listing paired devices is slow, asking a known one whether it is connected is not.
fn follow_paired(picture: &Mutex<Picture>, ears: &Ears, stop: &AtomicBool) {
    let mut devices = HashMap::new();
    for round in 0u32.. {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        ears.keep_open();
        if round % 8 == 0 {
            let _ = update_paired(&mut devices);
        }
        let now = devices.values().map(|(address, name, device): &Known| {
            let connected = device.ConnectionStatus().is_ok_and(|s| s == BluetoothConnectionStatus::Connected);
            (address.tag(), Paired { address: *address, name: name.clone(), connected })
        });
        let now = now.collect();
        lock(picture).paired = now;
        std::thread::sleep(Duration::from_millis(1500));
    }
}

type Known = (Address, String, BluetoothDevice);

/// Opening a device costs far more than listing it, so only new ones are opened.
fn update_paired(devices: &mut HashMap<String, Known>) -> Result<()> {
    let query = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    let mut now = HashMap::new();
    for info in DeviceInformation::FindAllAsyncAqsFilter(&query)?.get()? {
        // One broken device must not hide the others.
        if let Ok((id, known)) = open_paired(&info, devices) {
            now.insert(id, known);
        }
    }
    *devices = now;
    Ok(())
}

fn open_paired(info: &DeviceInformation, devices: &HashMap<String, Known>) -> Result<(String, Known)> {
    let id = info.Id()?;
    let key = id.to_string();
    // The name can have been changed in Windows.
    let name = info.Name()?.to_string();
    let (address, device) = match devices.get(&key) {
        Some((address, _, device)) => (*address, device.clone()),
        None => {
            let device = BluetoothDevice::FromIdAsync(&id)?.get()?;
            (Address(device.BluetoothAddress()?), device)
        }
    };
    Ok((key, (address, name, device)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAG: u16 = 0x57F0;

    fn go5(address: u64, reachable: bool) -> Sighting {
        let data = [0x68, 0x21, 0xC0, 0x97, 0x1C, 0xF0, 0x57, 0x64, 0x80, 0x90, 0xC0, 0x40, 0x00, 0x00];
        let advert = advert::from_service_data(&data).unwrap();
        Sighting { address: Address(address), random: true, reachable, at: Instant::now(), advert, broadcast_at: None }
    }

    #[test]
    fn a_broadcast_belongs_to_its_sender_whichever_is_heard_first() {
        for broadcast_first in [true, false] {
            let mut p = Picture::default();
            if broadcast_first {
                p.broadcast(TAG, Instant::now());
                assert!(p.heard.is_empty(), "a broadcast is not a speaker");
            }
            p.speaker(go5(1, true), false);
            if !broadcast_first {
                p.broadcast(TAG, Instant::now());
            }
            p.speaker(go5(1, true), false);
            assert_eq!(p.heard.len(), 1);
            assert_eq!(p.heard[&TAG].role().map(|(r, on, _)| (r, on)), Some((Role::Sender, true)));
        }
    }

    #[test]
    fn a_broadcast_that_stopped_says_nothing() {
        let mut p = Picture::default();
        p.speaker(go5(1, true), false);
        p.heard.get_mut(&TAG).unwrap().broadcast_at = Instant::now().checked_sub(Duration::from_secs(11));
        assert!(p.heard[&TAG].role().is_none());
    }

    #[test]
    fn a_new_address_is_the_same_speaker() {
        let mut p = Picture::default();
        p.speaker(go5(1, true), false);
        p.speaker(go5(2, true), false);
        assert_eq!((p.heard.len(), p.heard[&TAG].address), (1, Address(2)));
        p.speaker(go5(2, false), true);
        assert!(p.heard[&TAG].reachable, "a scan response does not make it unreachable");
        p.speaker(go5(2, false), false);
        assert!(!p.heard[&TAG].reachable);
    }
}
