//! The window, the tray icon and the battery alert.

use crate::hub::Hub;
use crate::store::Store;
use crate::{commands, system, watch};
use aura_link::models;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

const WINDOW: &str = "main";
const ALERT: &str = "toast";
const TRAY: &str = "aura-voice-tray";

/// The app was sent to the tray, so having no window is not a reason to end.
static IN_TRAY: AtomicBool = AtomicBool::new(false);

pub fn run() {
    let has = |arg: &str| std::env::args().any(|a| a == arg);
    let (quit, minimized) = (has("--quit"), has("--minimized"));

    let app = tauri::Builder::default()
        // A second start opens the window of the first one, or ends it with --quit (the installer does).
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--quit") { app.exit(0) } else { open_window(app) }
        }))
        .setup(move |app| {
            if quit {
                std::process::exit(0);
            }
            let folder = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("Aura Voice");
            let hub = Arc::new(Hub::start(Store::open(folder))?);
            hub.store.log("INFO", "APP", format!("Aura Voice {} started", env!("CARGO_PKG_VERSION")));
            app.manage(hub.clone());
            add_tray(app.handle(), &hub.store.settings().language)?;
            watch::start(app.handle(), &hub);
            IN_TRAY.store(minimized, SeqCst);
            if !minimized {
                open_window(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::open_speaker,
            commands::release_speaker,
            commands::hide_speaker,
            commands::show_hidden,
            commands::link,
            commands::unlink,
            commands::set_mode,
            commands::scenes,
            commands::save_scene,
            commands::delete_scene,
            commands::play_scene,
            commands::locate,
            commands::set_preset,
            commands::set_bands,
            commands::set_tone,
            commands::rename,
            commands::get_volume,
            commands::set_volume,
            commands::set_mute,
            commands::watch_sound,
            commands::connect_audio,
            commands::media_key,
            commands::version,
            commands::settings,
            commands::change_settings,
            commands::test_alert,
            commands::close_alert,
            commands::to_tray,
        ])
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        // Without this the app would vanish without a word: it has no console.
        Err(e) => return system::show_error(&format!("Aura Voice cannot start.\n\n{e}")),
    };

    app.run(|app, event| match event {
        RunEvent::ExitRequested { code: None, api, .. } => {
            if IN_TRAY.load(SeqCst) || hub(app).store.settings().minimize_to_tray {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => hub(app).close_all(),
        _ => {}
    });
}

fn hub(app: &AppHandle) -> Arc<Hub> {
    app.state::<Arc<Hub>>().inner().clone()
}

/// Windows are created off the event loop: creating one from a tray or command callback can block it.
fn aside(app: &AppHandle, work: impl FnOnce(&AppHandle) -> tauri::Result<()> + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = work(&app) {
            hub(&app).store.log("ERR", "APP", format!("Window: {e}"));
        }
    });
}

pub fn window_is_open(app: &AppHandle) -> bool {
    app.get_webview_window(WINDOW).is_some()
}

pub fn open_window(app: &AppHandle) {
    IN_TRAY.store(false, SeqCst);
    aside(app, |app| {
        let window = match app.get_webview_window(WINDOW) {
            Some(window) => window,
            None => WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
                .title("Aura Voice")
                .inner_size(1160.0, 760.0)
                .min_inner_size(940.0, 640.0)
                .center()
                .background_color(Color(0xF7, 0xCF, 0xD3, 0xFF))
                .initialization_script(language_script(app))
                .build()?,
        };
        window.unminimize()?;
        window.show()?;
        window.set_focus()
    });
}

/// Closes the window for good, which frees its memory. The app goes on in the tray.
pub fn to_tray(app: &AppHandle) {
    IN_TRAY.store(true, SeqCst);
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.destroy();
    }
}

fn language_script(app: &AppHandle) -> String {
    format!("window.__LANG = {};", serde_json::json!(hub(app).store.settings().language))
}

fn tray_menu(app: &AppHandle, vietnamese: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let [open, test, quit] = if vietnamese {
        ["Mở Aura Voice", "Thử cảnh báo pin", "Thoát Aura Voice"]
    } else {
        ["Open Aura Voice", "Test battery alert", "Quit Aura Voice"]
    };
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(app, &[&item("open", open)?, &item("test", test)?, &item("quit", quit)?])
}

fn add_tray(app: &AppHandle, language: &str) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY)
        .icon(Image::from_bytes(include_bytes!("../icons/icon.png"))?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => open_window(app),
            "test" => show_test_alert(app),
            _ => app.exit(0),
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                open_window(tray.app_handle());
            }
        })
        .build(app)?;
    label_tray(app, language)
}

pub fn label_tray(app: &AppHandle, language: &str) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY) else { return Ok(()) };
    let vietnamese = language == "vi";
    tray.set_menu(Some(tray_menu(app, vietnamese)?))?;
    tray.set_tooltip(Some(if vietnamese {
        "Aura Voice — đang theo dõi Bluetooth"
    } else {
        "Aura Voice — Bluetooth monitor in background"
    }))
}

pub fn show_test_alert(app: &AppHandle) {
    let cards = hub(app).cards();
    let name = cards.iter().find(|c| c.online).or(cards.first()).map_or(models::MODELS[0].name, |c| c.name.as_str());
    show_alert(app, name, hub(app).store.settings().battery_alert_threshold, true);
}

/// A small window in the corner that leaves by itself.
pub fn show_alert(app: &AppHandle, name: &str, percent: u8, test: bool) {
    let what = serde_json::json!({ "name": name, "percent": percent, "test": test });
    aside(app, move |app| {
        close_alert(app);
        const SIZE: (f64, f64) = (396.0, 132.0);
        let window = WebviewWindowBuilder::new(app, ALERT, WebviewUrl::App("toast.html".into()))
            .initialization_script(format!("{} window.__ALERT = {what};", language_script(app)))
            .title("Aura Voice")
            .inner_size(SIZE.0, SIZE.1)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .build()?;
        if let Some(monitor) = app.primary_monitor()? {
            let (area, scale) = (monitor.work_area(), monitor.scale_factor());
            let x = area.position.x + area.size.width as i32 - ((SIZE.0 + 16.0) * scale) as i32;
            let y = area.position.y + area.size.height as i32 - ((SIZE.1 + 16.0) * scale) as i32;
            window.set_position(tauri::PhysicalPosition::new(x, y))?;
        }
        window.show()?;
        system::chime();
        // In case the page itself does not close it.
        std::thread::sleep(Duration::from_secs(20));
        let _ = window.destroy();
        Ok(())
    });
}

pub fn close_alert(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(ALERT) {
        let _ = window.destroy();
        // The label is free again only after the event loop has seen this.
        for _ in 0..20 {
            if app.get_webview_window(ALERT).is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}
