//! Battery levels of the other Bluetooth devices connected to this PC, as Windows knows them.

use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW, CM_Locate_DevNodeW,
    CM_GETIDLIST_FILTER_PRESENT, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
};
use windows::Win32::Devices::Properties::{DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_FriendlyName, DEVPROPKEY, DEVPROPTYPE};

const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Headset {
    pub name: String,
    pub percent: u8,
}

/// Lists connected devices that report a battery, except those whose address is in `skip`.
pub fn list(skip: &[u64]) -> Vec<Headset> {
    let nodes: Vec<Node> = node_ids().into_iter().filter_map(|id| Node::open(&id)).collect();
    // One device has several nodes, and only its root knows whether it is connected.
    let roots: HashMap<u64, bool> =
        nodes.iter().filter(|n| n.is_root).filter_map(|n| Some((n.address, n.flag(&CONNECTED)?))).collect();
    let mut found = BTreeMap::new();
    for node in &nodes {
        let Some(percent) = node.byte(&BATTERY).filter(|p| *p <= 100) else { continue };
        // Windows keeps the last level of a device that has left.
        if !is_connected(node.flag(&CONNECTED), roots.get(&node.address).copied()) || skip.contains(&node.address) {
            continue;
        }
        let name = node.text(&DEVPKEY_Device_FriendlyName).or_else(|| node.text(&DEVPKEY_Device_DeviceDesc));
        if let Some(name) = name {
            found.entry(node.address).or_insert(Headset { name: plain_name(&name).to_string(), percent });
        }
    }
    found.into_values().collect()
}

fn is_connected(node: Option<bool>, root: Option<bool>) -> bool {
    node != Some(false) && root != Some(false) && (node, root) != (None, None)
}

/// Windows names the parts of a headset after their job.
fn plain_name(name: &str) -> &str {
    [" Hands-Free", " Avrcp Transport", " Stereo"].iter().filter_map(|job| name.find(job)).min().map_or(name, |at| &name[..at]).trim()
}

/// The Bluetooth address inside a node id such as `BTHENUM\DEV_20185B7BC9F9\...`.
fn address_in(id: &str) -> Option<u64> {
    let parts = id.rsplit(['\\', '&', '_']).filter(|p| p.len() == 12);
    parts.filter_map(|p| u64::from_str_radix(p, 16).ok()).find(|a| *a != 0)
}

fn node_ids() -> Vec<String> {
    unsafe {
        let mut len = 0;
        if CM_Get_Device_ID_List_SizeW(&mut len, PCWSTR::null(), CM_GETIDLIST_FILTER_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        let mut text = vec![0; len as usize];
        if CM_Get_Device_ID_ListW(PCWSTR::null(), &mut text, CM_GETIDLIST_FILTER_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        text.split(|c| *c == 0).map(String::from_utf16_lossy).filter(|id| id.starts_with("BTH")).collect()
    }
}

struct Node {
    handle: u32,
    address: u64,
    is_root: bool,
}

impl Node {
    fn open(id: &str) -> Option<Self> {
        let address = address_in(id)?;
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        let mut handle = 0;
        let found = unsafe { CM_Locate_DevNodeW(&mut handle, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
        (found == CR_SUCCESS).then(|| Self { handle, address, is_root: id.to_uppercase().contains("\\DEV_") })
    }

    fn property(&self, key: &DEVPROPKEY) -> Option<Vec<u8>> {
        let (mut kind, mut data, mut len) = (DEVPROPTYPE(0), [0u8; 512], 512);
        let got = unsafe { CM_Get_DevNode_PropertyW(self.handle, key, &mut kind, Some(data.as_mut_ptr()), &mut len, 0) };
        (got == CR_SUCCESS).then(|| data[..len as usize].to_vec())
    }

    fn byte(&self, key: &DEVPROPKEY) -> Option<u8> {
        self.property(key)?.first().copied()
    }

    fn flag(&self, key: &DEVPROPKEY) -> Option<bool> {
        self.byte(key).map(|b| b != 0)
    }

    fn text(&self, key: &DEVPROPKEY) -> Option<String> {
        let wide: Vec<u16> = self.property(key)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let text = String::from_utf16_lossy(wide.split(|c| *c == 0).next()?);
        (!text.trim().is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_addresses() {
        assert_eq!(plain_name("Buds Core Hands-Free AG Audio"), "Buds Core");
        assert_eq!(plain_name("MX Master"), "MX Master");
        assert_eq!(address_in(r"BTHENUM\DEV_20185B7BC9F9\7&1A2B&0&BLUETOOTHDEVICE_20185B7BC9F9"), Some(0x2018_5B7B_C9F9));
        assert_eq!(address_in(r"BTHENUM\{0000111E}\8&5&0&5C5E0A31E3DC_C00000000"), Some(0x5C5E_0A31_E3DC));
        assert_eq!(address_in(r"BTH\MS_BTHBRB\6&1"), None);
    }

    #[test]
    fn a_remembered_level_is_not_shown() {
        assert!(is_connected(Some(true), None) && is_connected(None, Some(true)));
        assert!(!is_connected(Some(false), Some(true)) && !is_connected(Some(true), Some(false)) && !is_connected(None, None));
    }
}
