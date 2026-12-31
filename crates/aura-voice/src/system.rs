//! Small things asked of Windows: starting with it, the alert sound and the media keys.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONASTERISK, MB_ICONERROR};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Aura Voice");

pub fn show_error(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Aura Voice"), MB_ICONERROR) };
}

pub fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

pub fn start_with_windows(on: bool) -> Result<(), String> {
    let done = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let line = HSTRING::from(format!("\"{}\" --minimized", exe.display()));
        let size = (line.len() as u32 + 1) * 2;
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(line.as_ptr().cast()), size) }
    } else if starts_with_windows() {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    } else {
        return Ok(());
    };
    done.ok().map_err(|e| e.to_string())
}

pub fn chime() {
    let _ = unsafe { MessageBeep(MB_ICONASTERISK) };
}

pub fn press_media_key(action: &str) -> Result<(), String> {
    let key = match action {
        "previous" => VK_MEDIA_PREV_TRACK,
        "next" => VK_MEDIA_NEXT_TRACK,
        _ => VK_MEDIA_PLAY_PAUSE,
    };
    let event = |key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } },
    };
    let press = [event(key, KEYBD_EVENT_FLAGS(0)), event(key, KEYEVENTF_KEYUP)];
    match unsafe { SendInput(&press, size_of::<INPUT>() as i32) } {
        2 => Ok(()),
        _ => Err("Windows did not accept the media key".into()),
    }
}
