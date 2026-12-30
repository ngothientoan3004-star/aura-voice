//! Connect / disconnect a paired Bluetooth speaker's audio from Windows.
//!
//! This is what the "Connect" / "Disconnect" button in Windows Sound settings does: the Bluetooth
//! audio driver answers KSPROPERTY_ONESHOT_RECONNECT / _DISCONNECT (property set KSPROPSETID_BtAudio)
//! on the speaker's audio endpoint. A speaker that powered on without calling the PC back (for
//! example straight into an Auracast group) is reconnected this way.

use windows::core::GUID;

/// KSPROPSETID_BtAudio (bthhfpddi.h / ksmedia.h).
pub const KSPROPSETID_BT_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
pub const KSPROPERTY_ONESHOT_RECONNECT: u32 = 0;
pub const KSPROPERTY_ONESHOT_DISCONNECT: u32 = 1;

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

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        eRender, IConnector, IDeviceTopology, IMMDevice, IMMDeviceEnumerator, IPart,
        MMDeviceEnumerator, DEVICE_STATE, DEVICE_STATEMASK_ALL,
    };
    use windows::Win32::Media::KernelStreaming::{
        IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_TYPE_GET,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
    };

    fn friendly_name(device: &IMMDevice) -> Option<String> {
        unsafe {
            let store = device.OpenPropertyStore(STGM_READ).ok()?;
            let value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let name = value.to_string();
            (!name.is_empty()).then_some(name)
        }
    }

    fn send(device: &IMMDevice, property: u32) -> Result<(), String> {
        let step = |name: &str, e: windows::core::Error| format!("{name}: {e}");
        unsafe {
            let topology: IDeviceTopology =
                device.Activate(CLSCTX_ALL, None).map_err(|e| step("IMMDevice.Activate(IDeviceTopology)", e))?;
            let connector: IConnector = topology.GetConnector(0).map_err(|e| step("GetConnector(0)", e))?;
            let other: IConnector = connector.GetConnectedTo().map_err(|e| step("GetConnectedTo", e))?;
            let part: IPart = other.cast().map_err(|e| step("IConnector->IPart", e))?;
            // The KS control lives on the Bluetooth audio driver filter that the endpoint connects to.
            let filter_topology = part.GetTopologyObject().map_err(|e| step("IPart.GetTopologyObject", e))?;
            let filter_id = filter_topology.GetDeviceId().map_err(|e| step("GetDeviceId", e))?;
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| step("MMDeviceEnumerator", e))?;
            let filter = enumerator
                .GetDevice(windows::core::PCWSTR(filter_id.0))
                .map_err(|e| step("GetDevice(filter)", e))?;
            windows::Win32::System::Com::CoTaskMemFree(Some(filter_id.0 as *const _));
            let ks: IKsControl = filter.Activate(CLSCTX_ALL, None).map_err(|e| step("filter.Activate(IKsControl)", e))?;
            let prop = KSIDENTIFIER {
                Anonymous: KSIDENTIFIER_0 {
                    Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPSETID_BT_AUDIO, Id: property, Flags: KSPROPERTY_TYPE_GET },
                },
            };
            let mut returned = 0u32;
            ks.KsProperty(&prop, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut returned)
                .map_err(|e| step("IKsControl.KsProperty", e))
        }
    }

    /// Asks Windows to connect (true) or disconnect (false) the speaker's Bluetooth audio.
    /// Returns the Windows output name it acted on.
    pub fn set_audio_connected(speaker_name: &str, connect: bool) -> Result<String, String> {
        let property = if connect {
            KSPROPERTY_ONESHOT_RECONNECT
        } else {
            KSPROPERTY_ONESHOT_DISCONNECT
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
            // All states: a disconnected speaker's output is "unplugged", not active.
            let devices = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE(DEVICE_STATEMASK_ALL))
                .map_err(|e| e.to_string())?;
            let count = devices.GetCount().map_err(|e| e.to_string())?;
            let mut last_err = None;
            for i in 0..count {
                let Ok(device) = devices.Item(i) else { continue };
                let Some(name) = friendly_name(&device) else { continue };
                if !endpoint_matches(&name, speaker_name) {
                    continue;
                }
                match send(&device, property) {
                    Ok(()) => return Ok(name),
                    Err(e) => {
                        let msg = format!("{name} -> {e}");
                        tracing::debug!("bt audio: {msg}");
                        last_err = Some(last_err.map(|p: String| format!("{p}; {msg}")).unwrap_or(msg));
                    }
                }
            }
            Err(last_err.unwrap_or_else(|| {
                format!("No Windows sound output found for {speaker_name}. Pair it in Windows Bluetooth settings first.")
            }))
        }
    }
}

#[cfg(windows)]
pub use imp::set_audio_connected;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bt_audio_property_set_is_the_windows_one() {
        assert_eq!(
            format!("{:?}", KSPROPSETID_BT_AUDIO).to_uppercase(),
            "7FA06C40-B8F6-4C7E-8556-E8C33A12E54D"
        );
        assert_eq!((KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_ONESHOT_DISCONNECT), (0, 1));
    }

    #[test]
    fn matches_only_that_speakers_output() {
        assert!(endpoint_matches("Speakers (JBL Go 4)", "JBL Go 4"));
        assert!(!endpoint_matches("Speakers (JBL Go 5)", "JBL Go 4"));
        assert!(!endpoint_matches("Speakers (JBL Go 4 Duo)", "JBL Go 4"));
    }
}
