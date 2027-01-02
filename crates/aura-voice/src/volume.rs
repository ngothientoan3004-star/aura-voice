//! Speaker volume and mute through the speaker's Windows audio output.
//!
//! JBL's control protocol has no volume command, so, like JBLControl (MIT,
//! github.com/ffrafat/JBLControl, `SpeakerVolume.cs`), this drives the Bluetooth audio endpoint
//! Windows made for the speaker ("Speakers (JBL Go 5)"). With Bluetooth absolute volume the speaker
//! follows it. Only available while the speaker is connected to this PC as an audio output.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SpeakerVolumeDto {
    /// Windows name of the audio output that was matched.
    pub endpoint_name: String,
    /// 0.0 ..= 1.0
    pub level: f32,
    pub muted: bool,
}

/// Whether a Windows audio output belongs to the speaker with this Bluetooth name.
/// Windows names Bluetooth outputs "Speakers (<device name>)" or "Headphones (<device name>)".
pub fn endpoint_matches(endpoint_name: &str, speaker_name: &str) -> bool {
    let e = endpoint_name.trim().to_lowercase();
    let s = speaker_name.trim().to_lowercase();
    if s.is_empty() {
        return false;
    }
    e == s || e.ends_with(&format!("({s})"))
}

/// The sound for finding a speaker: three rising pairs of notes, with silence before them because a
/// Bluetooth speaker swallows the first moment after a pause. None: it is over.
fn beep_at(t: f32) -> Option<f32> {
    const LEAD: f32 = 0.5;
    const NOTE: f32 = 0.16;
    const PAIR: f32 = 0.6;
    let since = t - LEAD;
    if since < 0.0 {
        return Some(0.0);
    }
    if since >= 3.0 * PAIR {
        return None;
    }
    let (note, at) = ((since % PAIR / NOTE) as u32, since % PAIR % NOTE);
    let pitch = match note {
        0 => 880.0,
        1 => 1318.5,
        _ => return Some(0.0),
    };
    // Soft edges: a hard start or end clicks.
    let edge = (at.min(NOTE - at) / 0.012).min(1.0);
    Some(0.5 * edge * (std::f32::consts::TAU * pitch * at).sin())
}

#[cfg(windows)]
mod imp {
    use super::{beep_at, endpoint_matches, SpeakerVolumeDto};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use windows::core::{IUnknown, Interface, GUID, PCWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioClient, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
    };

    fn friendly_name(device: &IMMDevice) -> Option<String> {
        unsafe {
            let store = device.OpenPropertyStore(STGM_READ).ok()?;
            let value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let name = value.to_string();
            if name.is_empty() {
                None
            } else {
                Some(name)
            }
        }
    }

    /// The active output for this speaker, with its Windows name.
    fn find(speaker_name: &str) -> Result<(IAudioEndpointVolume, String), String> {
        let (device, name) = find_device(speaker_name)?;
        let volume = unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(|e| e.to_string())?;
        Ok((volume, name))
    }

    /// Plays silence on the speaker's output until `stop`, so its audio link is streaming.
    fn play_silence(speaker_name: &str, stop: &AtomicBool) -> Result<(), String> {
        let (device, _) = find_device(speaker_name)?;
        let run = || -> windows::core::Result<()> {
            unsafe {
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
                let format = client.GetMixFormat()?;
                let ready = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 5_000_000, 0, format, None);
                CoTaskMemFree(Some(format as *const _));
                ready?;
                let size = client.GetBufferSize()?;
                let render: IAudioRenderClient = client.GetService()?;
                let silent = AUDCLNT_BUFFERFLAGS_SILENT.0 as u32;
                render.GetBuffer(size)?;
                render.ReleaseBuffer(size, silent)?;
                client.Start()?;
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(80));
                    let free = size - client.GetCurrentPadding()?;
                    if free > 0 {
                        render.GetBuffer(free)?;
                        render.ReleaseBuffer(free, silent)?;
                    }
                }
                client.Stop()
            }
        };
        run().map_err(|e| e.to_string())
    }

    /// Plays the locating sound on one speaker's own output and waits for its end.
    pub fn beep(speaker_name: &str) -> Result<(), String> {
        let state = get(speaker_name)?;
        if state.muted || state.level < 0.01 {
            return Err(format!("{speaker_name} is muted. Turn its volume up first."));
        }
        let (device, _) = find_device(speaker_name)?;
        let run = || -> windows::core::Result<bool> {
            unsafe {
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
                let format = client.GetMixFormat()?;
                let (channels, rate, bits) = ((*format).nChannels as usize, (*format).nSamplesPerSec as f32, (*format).wBitsPerSample);
                let ready = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 5_000_000, 0, format, None);
                CoTaskMemFree(Some(format as *const _));
                ready?;
                // Windows mixes in 32-bit floats; anything else would come out as noise.
                if bits != 32 {
                    return Ok(false);
                }
                let size = client.GetBufferSize()?;
                let render: IAudioRenderClient = client.GetService()?;
                let (mut frame, mut playing) = (0u32, true);
                let mut started = false;
                while playing {
                    let free = size - client.GetCurrentPadding()?;
                    if free > 0 {
                        let samples = std::slice::from_raw_parts_mut(render.GetBuffer(free)? as *mut f32, free as usize * channels);
                        for out in samples.chunks_exact_mut(channels) {
                            let value = beep_at(frame as f32 / rate);
                            playing = value.is_some();
                            out.fill(value.unwrap_or(0.0));
                            frame += 1;
                        }
                        render.ReleaseBuffer(free, 0)?;
                    }
                    if !std::mem::replace(&mut started, true) {
                        client.Start()?;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(80));
                }
                // What is left in the buffer still has to be heard.
                std::thread::sleep(std::time::Duration::from_millis(500));
                client.Stop()?;
                Ok(true)
            }
        };
        match run() {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("Windows uses an unusual sound format for {speaker_name}")),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Keeps the speaker's audio link streaming (with silence) while it exists. A JBL speaker that is
    /// receiving audio when Auracast is turned on becomes the transmitter; an idle one looks for one.
    pub struct KeepAudioRunning(Arc<AtomicBool>);

    impl KeepAudioRunning {
        pub fn start(speaker_name: &str) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let (flag, name) = (stop.clone(), speaker_name.to_string());
            std::thread::spawn(move || {
                // A speaker that has just connected has no output yet, and a lost one comes back.
                while !flag.load(Ordering::Relaxed) {
                    if play_silence(&name, &flag).is_err() {
                        std::thread::sleep(std::time::Duration::from_millis(700));
                    }
                }
            });
            Self(stop)
        }
    }

    impl Drop for KeepAudioRunning {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }

    /// Makes the speaker Windows' default sound output, as picking it in the volume flyout does.
    /// Windows has no public call for this; IPolicyConfig is what sound switcher tools use.
    pub fn set_default_output(speaker_name: &str) -> Result<String, String> {
        const CLSID: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
        const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
        type SetDefaultEndpoint =
            unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> windows::core::HRESULT;
        let (device, name) = find_device(speaker_name)?;
        let run = || -> windows::core::Result<()> {
            unsafe {
                let id = device.GetId()?;
                let unknown: IUnknown = CoCreateInstance(&CLSID, None, CLSCTX_ALL)?;
                let mut raw = std::ptr::null_mut();
                unknown.query(&IID, &mut raw).ok()?;
                let _release = IUnknown::from_raw(raw);
                // IUnknown (3 entries) + 10 methods come before SetDefaultEndpoint.
                let vtable = *(raw as *const *const usize);
                let set: SetDefaultEndpoint = std::mem::transmute(*vtable.add(13));
                let res = [0, 1].iter().try_for_each(|role| set(raw, PCWSTR(id.0), *role).ok());
                CoTaskMemFree(Some(id.0 as *const _));
                res
            }
        };
        run().map(|_| name).map_err(|e| e.to_string())
    }

    /// True while this PC is sending audible sound to the speaker.
    pub fn is_audible(speaker_name: &str) -> bool {
        let Ok((device, _)) = find_device(speaker_name) else {
            return false;
        };
        unsafe {
            device
                .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                .and_then(|m| m.GetPeakValue())
                .is_ok_and(|peak| peak > 0.0005)
        }
    }

    /// Reports the loudness of the PC's sound on a speaker 16 times a second for ten seconds, or until
    /// `report` returns false. The speaker is looked up once, so listening costs next to nothing.
    pub fn watch(speaker_name: &str, report: impl Fn(f32) -> bool) -> Result<(), String> {
        let (device, _) = find_device(speaker_name)?;
        unsafe {
            let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
            for _ in 0..160 {
                if !report(meter.GetPeakValue().map_err(|e| e.to_string())?) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(62));
            }
        }
        Ok(())
    }

    fn find_device(speaker_name: &str) -> Result<(IMMDevice, String), String> {
        unsafe {
            // Each Tauri command runs on a worker thread; joining the MTA there is cheap and idempotent.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let devices = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .map_err(|e| e.to_string())?;
            let count = devices.GetCount().map_err(|e| e.to_string())?;
            for i in 0..count {
                let Ok(device) = devices.Item(i) else {
                    continue;
                };
                let Some(name) = friendly_name(&device) else {
                    continue;
                };
                if endpoint_matches(&name, speaker_name) {
                    return Ok((device, name));
                }
            }
            Err(format!(
                "{speaker_name} is not a sound output of this PC right now (connect it in Windows Bluetooth settings)."
            ))
        }
    }

    fn read(volume: &IAudioEndpointVolume, name: String) -> Result<SpeakerVolumeDto, String> {
        unsafe {
            let level = volume
                .GetMasterVolumeLevelScalar()
                .map_err(|e| e.to_string())?;
            let muted = volume.GetMute().map_err(|e| e.to_string())?.as_bool();
            Ok(SpeakerVolumeDto {
                endpoint_name: name,
                level,
                muted,
            })
        }
    }

    /// Windows name of the default sound output ("Speakers (JBL Go 4)").
    pub fn default_output_name() -> Option<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            friendly_name(&device)
        }
    }

    pub fn get(speaker_name: &str) -> Result<SpeakerVolumeDto, String> {
        let (volume, name) = find(speaker_name)?;
        read(&volume, name)
    }

    pub fn set_level(speaker_name: &str, level: f32) -> Result<SpeakerVolumeDto, String> {
        let (volume, name) = find(speaker_name)?;
        unsafe {
            volume
                .SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
                .map_err(|e| e.to_string())?;
            // Raising the volume of a muted speaker unmutes it, as the volume keys do.
            if level > 0.0 && volume.GetMute().map(|m| m.as_bool()).unwrap_or(false) {
                let _ = volume.SetMute(false, std::ptr::null());
            }
        }
        read(&volume, name)
    }

    pub fn set_muted(speaker_name: &str, muted: bool) -> Result<SpeakerVolumeDto, String> {
        let (volume, name) = find(speaker_name)?;
        unsafe {
            volume
                .SetMute(muted, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        read(&volume, name)
    }
}

#[cfg(windows)]
pub use imp::{beep, default_output_name, is_audible, get, set_default_output, set_level, set_muted, watch, KeepAudioRunning};

#[cfg(test)]
mod tests {
    use super::{beep_at, endpoint_matches};

    #[test]
    fn the_locating_sound_starts_silent_never_clips_and_ends() {
        let sound: Vec<f32> = (0..).map_while(|i| beep_at(i as f32 / 48000.0)).collect();
        assert!((2.2..2.4).contains(&(sound.len() as f32 / 48000.0)));
        assert!(sound[..23_000].iter().all(|v| *v == 0.0));
        let peak = sound.iter().fold(0.0f32, |p, v| p.max(v.abs()));
        assert!((0.45..=0.5).contains(&peak));
        // No jumps between samples: those are clicks.
        assert!(sound.windows(2).all(|w| (w[0] - w[1]).abs() < 0.1));
    }

    #[test]
    fn matches_windows_bluetooth_output_names() {
        assert!(endpoint_matches("Speakers (JBL Go 5)", "JBL Go 5"));
        assert!(endpoint_matches("Headphones (JBL Go 4)", "jbl go 4"));
        assert!(endpoint_matches("JBL Go 5", "JBL Go 5"));
    }

    #[test]
    fn does_not_mix_up_similar_names() {
        assert!(!endpoint_matches("Speakers (JBL Go 5)", "JBL Go 4"));
        assert!(!endpoint_matches("Speakers (JBL Go 4 Duo)", "JBL Go 4"));
        assert!(!endpoint_matches(
            "Digital Output (Realtek USB2.0 Audio)",
            "JBL Go 5"
        ));
        assert!(!endpoint_matches("Speakers (JBL Go 5)", ""));
    }
}
