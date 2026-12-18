// Hide the console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod prices;
mod providers;
mod settings;
mod state;
mod store;
mod sync;
mod tray;
mod worker;

use prices::SavedPrices;
use settings::{Secrets, Settings, SYNC_ADDRESS};
use state::{AppState, Paths, Status};
use std::sync::Mutex;
use store::Store;
use tauri::{LogicalSize, Manager, RunEvent, Size, WindowEvent};

fn main() {
    let start_hidden = std::env::args().any(|a| a == "--minimized");

    let app = tauri::Builder::default()
        // Must come first: a second launch focuses the running app instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--minimized"])
                .app_name("Token Tracker")
                .build(),
        )
        .setup(move |app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let paths = Paths {
                db: dir.join("usage.db"),
                settings: dir.join("settings.json"),
                secrets: dir.join(".env"),
                prices: dir.join("prices.json"),
            };
            let settings = Settings::load(&paths.settings);
            let secrets = Secrets::load(&paths.secrets);
            let mut status = Status::default();
            status.sync.configured = secrets.get(SYNC_ADDRESS).is_some();
            let state = AppState {
                store: Mutex::new(Store::open(&paths.db)?),
                saved_prices: Mutex::new(SavedPrices::load(&paths.prices)),
                settings: Mutex::new(settings),
                secrets: Mutex::new(secrets),
                status: Mutex::new(status),
                providers: providers::registry(),
                jobs: Mutex::new(None),
                paths,
            };
            app.manage(state);

            tray::create(app.handle())?;
            commands::apply_autostart(app.handle());
            fit_window_to_screen(app.handle());
            if !start_hidden {
                tray::show_main_window(app.handle());
            }
            worker::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let keep = window.state::<AppState>().settings.lock().unwrap().keep_running_when_closed;
                if keep {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_usage,
            commands::update_settings,
            commands::save_admin_key,
            commands::remove_admin_key,
            commands::set_sync_address,
            commands::remove_sync_address,
            commands::get_sync_address,
            commands::run_job,
            commands::save_prices,
            commands::reset_prices,
            commands::rename_machine,
            commands::set_provider_enabled,
            commands::export_csv,
            commands::clear_this_computer,
            commands::open_url,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Token Tracker");

    app.run(|app, event| {
        // macOS: clicking the Dock icon brings the window back.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            tray::show_main_window(app);
        }
        // Keep running in the tray when the window is hidden, unless asked to quit.
        if let RunEvent::ExitRequested { api, code, .. } = &event {
            let keep = app.state::<AppState>().settings.lock().unwrap().keep_running_when_closed;
            if code.is_none() && keep {
                api.prevent_exit();
            }
        }
    });
}

/// The design is 1360 x 1020. On smaller screens (a MacBook, a laptop) the
/// window starts smaller and the screens adapt.
fn fit_window_to_screen(app: &tauri::AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let Ok(Some(monitor)) = w.current_monitor().or_else(|_| w.primary_monitor()) else { return };
    let scale = monitor.scale_factor();
    let size = monitor.size().to_logical::<f64>(scale);
    let width = 1360f64.min(size.width * 0.94);
    let height = 1020f64.min(size.height * 0.9);
    let _ = w.set_size(Size::Logical(LogicalSize::new(width, height)));
    let _ = w.center();
}
