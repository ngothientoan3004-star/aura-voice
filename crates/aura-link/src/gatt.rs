//! The control connection to a speaker: one Bluetooth LE service with a pipe in each direction.

use crate::address::Address;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use windows::core::{Error as WinError, RuntimeType, GUID, HRESULT};
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristic, GattClientCharacteristicConfigurationDescriptorValue as Notify, GattCommunicationStatus as Status,
    GattDeviceService, GattSession, GattValueChangedEventArgs, GattWriteOption,
};
use windows::Devices::Bluetooth::{BluetoothAddressType, BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice};
use windows::Foundation::{AsyncStatus, EventRegistrationToken, IAsyncOperation, TypedEventHandler};
use windows::Storage::Streams::{DataReader, DataWriter, IBuffer};

/// "excelpoint.com" in ASCII; the last byte tells the service (0), replies (1) and commands (2) apart.
const fn pipe(n: u128) -> GUID {
    GUID::from_u128(0x65786365_6c70_6f69_6e74_2e636f6d0000 + n)
}

/// The object behind a call was closed (RO_E_CLOSED).
const CLOSED: HRESULT = HRESULT(0x8000_0013_u32 as i32);

#[derive(Debug, thiserror::Error)]
pub enum Fault {
    #[error("Bluetooth: {0}")]
    Windows(#[from] WinError),
    #[error("it does not answer over Bluetooth")]
    Unreachable,
    #[error("it does not offer its control service right now")]
    NoService,
    #[error("it took too long")]
    TooSlow,
    #[error("it refused {0}")]
    Refused(&'static str),
    #[error("it did not answer {0}")]
    Silent(&'static str),
    #[error("{0}")]
    Unsupported(String),
}

impl Fault {
    /// After these, the connection never works again.
    fn is_final(&self) -> bool {
        matches!(self, Fault::Unreachable) || matches!(self, Fault::Windows(e) if e.code() == CLOSED)
    }
}

/// Waits for Windows, but not forever: a speaker that goes quiet used to block the app for 48 seconds.
fn finish<T: RuntimeType>(work: IAsyncOperation<T>, seconds: u64) -> Result<T, Fault> {
    let end = Instant::now() + Duration::from_secs(seconds);
    while work.Status()? == AsyncStatus::Started {
        if Instant::now() > end {
            let _ = work.Cancel();
            return Err(Fault::TooSlow);
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(work.GetResults()?)
}

pub(crate) fn bytes_of(buffer: &IBuffer) -> windows::core::Result<Vec<u8>> {
    let mut bytes = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(buffer)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// The Windows objects of a connection. Dropping them lets go of the speaker, also halfway through opening.
struct Handles {
    device: BluetoothLEDevice,
    session: Option<GattSession>,
    service: Option<GattDeviceService>,
    replies: Option<(GattCharacteristic, EventRegistrationToken)>,
}

impl Drop for Handles {
    fn drop(&mut self) {
        if let Some((pipe, token)) = self.replies.take() {
            let _ = pipe.RemoveValueChanged(token);
            if let Ok(work) = pipe.WriteClientCharacteristicConfigurationDescriptorAsync(Notify::None) {
                let _ = finish(work, 1);
            }
        }
        if let Some(service) = &self.service {
            let _ = service.Close();
        }
        if let Some(session) = &self.session {
            let _ = session.SetMaintainConnection(false);
            let _ = session.Close();
        }
        let _ = self.device.Close();
    }
}

pub struct Link {
    handles: Handles,
    commands: GattCharacteristic,
    inbox: UnboundedReceiver<Vec<u8>>,
    /// Windows can keep reporting "connected" after it has closed the service underneath.
    broken: Arc<AtomicBool>,
}

// WinRT Bluetooth objects are agile: any thread may use them.
unsafe impl Send for Link {}
unsafe impl Sync for Link {}

impl Link {
    pub async fn open(address: Address, random: bool) -> Result<Self, Fault> {
        let started = Instant::now();
        let mut pause = Duration::from_millis(250);
        loop {
            let opened = tokio::task::spawn_blocking(move || Self::open_now(address, random)).await;
            match opened.map_err(|_| Fault::Unreachable)? {
                // Quick failures are radio hiccups; a slow one means that the speaker is not answering.
                Err(e) if started.elapsed() < Duration::from_secs(5) && pause < Duration::from_secs(1) => {
                    tracing::debug!("{address}: {e}, trying again");
                    tokio::time::sleep(pause).await;
                    pause *= 2;
                }
                done => return done,
            }
        }
    }

    fn open_now(address: Address, random: bool) -> Result<Self, Fault> {
        let kind = if random { BluetoothAddressType::Random } else { BluetoothAddressType::Public };
        let device = BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(address.0, kind)?;
        // Windows answers with "nothing" for a speaker it has not heard.
        let device = finish(device, 3).map_err(|_| Fault::Unreachable)?;
        let mut handles = Handles { device, session: None, service: None, replies: None };

        let session = handles.device.BluetoothDeviceId().and_then(|id| GattSession::FromDeviceIdAsync(&id));
        handles.session = session.ok().and_then(|work| finish(work, 2).ok());
        if let Some(session) = &handles.session {
            // Keeps an idle link up, so that a lost one really means that the speaker is gone.
            let _ = session.SetMaintainConnection(true);
        }

        let find = |cache, seconds| -> Result<GattDeviceService, Fault> {
            let found = finish(handles.device.GetGattServicesForUuidWithCacheModeAsync(pipe(0), cache)?, seconds)?;
            found.Services()?.GetAt(0).map_err(|_| Fault::NoService)
        };
        let service = find(BluetoothCacheMode::Uncached, 6).or_else(|_| find(BluetoothCacheMode::Cached, 2))?;
        handles.service = Some(service.clone());

        let characteristic = |n| -> Result<GattCharacteristic, Fault> {
            let work = service.GetCharacteristicsForUuidWithCacheModeAsync(pipe(n), BluetoothCacheMode::Uncached)?;
            finish(work, 4)?.Characteristics()?.GetAt(0).map_err(|_| Fault::NoService)
        };
        let (replies, commands) = (characteristic(1)?, characteristic(2)?);

        let (outbox, inbox) = unbounded_channel();
        let on_reply = TypedEventHandler::new(move |_, event: &Option<GattValueChangedEventArgs>| {
            if let Some(event) = event {
                let _ = outbox.send(bytes_of(&event.CharacteristicValue()?)?);
            }
            Ok(())
        });
        handles.replies = Some((replies.clone(), replies.ValueChanged(&on_reply)?));
        if finish(replies.WriteClientCharacteristicConfigurationDescriptorAsync(Notify::Notify)?, 4)? != Status::Success {
            return Err(Fault::Refused("the control connection"));
        }
        // Commands sent in the first moments after subscribing get lost on some speakers.
        std::thread::sleep(Duration::from_millis(120));
        Ok(Self { handles, commands, inbox, broken: Arc::default() })
    }

    pub fn is_up(&self) -> bool {
        !self.broken.load(Ordering::Relaxed)
            && self.handles.device.ConnectionStatus().is_ok_and(|s| s == BluetoothConnectionStatus::Connected)
    }

    /// The connection is gone for good.
    pub fn is_broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }

    /// Sends one packet and forgets every reply that came before it.
    pub async fn send(&mut self, packet: Vec<u8>) -> Result<(), Fault> {
        while self.inbox.try_recv().is_ok() {}
        let (pipe, broken) = (self.commands.clone(), self.broken.clone());
        let write = move |option| -> Result<(), Fault> {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&packet)?;
            let work = pipe.WriteValueWithResultAndOptionAsync(&writer.DetachBuffer()?, option)?;
            match finish(work, 3)?.Status()? {
                Status::Success => Ok(()),
                Status::Unreachable => Err(Fault::Unreachable),
                _ => Err(Fault::Refused("the command")),
            }
        };
        let sent = tokio::task::spawn_blocking(move || {
            // In this order: a write that waits for confirmation makes some speakers hang up.
            write(GattWriteOption::WriteWithoutResponse).or_else(|_| write(GattWriteOption::WriteWithResponse))
        });
        let sent = sent.await.unwrap_or(Err(Fault::Unreachable));
        if sent.as_ref().is_err_and(Fault::is_final) {
            broken.store(true, Ordering::Relaxed);
        }
        sent
    }

    /// The next notification, or None when none comes in time.
    pub async fn receive(&mut self, within: Duration) -> Option<Vec<u8>> {
        tokio::time::timeout(within, self.inbox.recv()).await.ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lost_connection_is_final() {
        assert!(Fault::Windows(WinError::from_hresult(CLOSED)).is_final());
        assert!(Fault::Unreachable.is_final());
        assert!(!Fault::TooSlow.is_final() && !Fault::Refused("x").is_final());
    }

    #[test]
    fn the_service_is_the_one_jbl_uses() {
        assert_eq!(pipe(2), GUID::from("65786365-6c70-6f69-6e74-2e636f6d0002"));
    }
}
