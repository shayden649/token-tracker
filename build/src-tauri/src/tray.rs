//! The tray (Windows) / menu bar (macOS) icon: open the window, sync, quit.
//! With "Show limits in the tray icon" on, the icon carries a small meter of
//! the closest limit.

use crate::state::{AppState, Job};
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const TRAY_ID: &str = "main-tray";
const BASE_ICON: &[u8] = include_bytes!("../icons/32x32.png");

pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "Open Token Tracker").build(app)?;
    let sync = MenuItemBuilder::with_id("sync", "Sync now").build(app)?;
    let check = MenuItemBuilder::with_id("check", "Check limits now").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit Token Tracker").build(app)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = MenuBuilder::new(app).items(&[&open, &sync, &check, &sep, &quit]).build()?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(BASE_ICON)?)
        .tooltip("Token Tracker")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            "sync" => app.state::<AppState>().send(Job::Sync),
            "check" => app.state::<AppState>().send(Job::ReadLimits),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// The limit closest to running out: (name, percent left).
fn closest_limit(state: &AppState) -> Option<(String, f64)> {
    let st = state.status.lock().unwrap();
    st.limits
        .values()
        .flat_map(|l| l.readings.iter())
        .map(|r| (r.name.clone(), (100.0 - r.used_pct).clamp(0.0, 100.0)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
}

pub fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    let closest = closest_limit(&state);
    let tooltip = match &closest {
        Some((name, left)) => format!("Token Tracker\n{name}: {left:.0}% left"),
        None => "Token Tracker".to_string(),
    };
    let _ = tray.set_tooltip(Some(tooltip));
    let meter = state.settings.lock().unwrap().tray_meter;
    let icon = match (meter, closest) {
        (true, Some((_, left))) => meter_icon(left),
        _ => Image::from_bytes(BASE_ICON).ok(),
    };
    if let Some(icon) = icon {
        let _ = tray.set_icon(Some(icon));
    }
}

/// The app icon with a meter along the bottom: violet for what is left,
/// yellow when less than a quarter is left.
fn meter_icon(left_pct: f64) -> Option<Image<'static>> {
    let base = Image::from_bytes(BASE_ICON).ok()?;
    let (w, h) = (base.width() as usize, base.height() as usize);
    let mut rgba = base.rgba().to_vec();
    let bar_h = (h / 4).max(4);
    let y0 = h - bar_h;
    let filled = ((w as f64) * left_pct / 100.0).round() as usize;
    let fill = if left_pct < 25.0 { [0xF2, 0xB4, 0x00, 0xFF] } else { [0xB9, 0xA6, 0xEE, 0xFF] };
    let track = [0x46, 0x32, 0x7A, 0xFF];
    for y in y0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let c = if x < filled { fill } else { track };
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    Some(Image::new_owned(rgba, w as u32, h as u32))
}
