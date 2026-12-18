//! Commands the screens call.

use crate::prices::{ModelPrice, PriceTable};
use crate::providers::{planned, ProviderInfo, ScanProgress};
use crate::settings::{os_name, Settings, ADMIN_KEY, SYNC_ADDRESS};
use crate::state::{AppState, Job, LimitsStatus, ScanStatus, SourceStatus, SyncStatus};
use crate::store::{Machine, UsageRow};
use crate::{sync, tray};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
pub struct ProviderView {
    #[serde(flatten)]
    pub info: ProviderInfo,
    pub enabled: bool,
}

#[derive(Serialize)]
pub struct MachineView {
    pub id: String,
    pub name: String,
    pub os: String,
    pub last_seen: i64,
    pub is_self: bool,
}

#[derive(Serialize)]
pub struct Keys {
    pub admin_key_tail: Option<String>,
    pub sync_host: Option<String>,
}

#[derive(Serialize)]
pub struct Snapshot {
    pub version: String,
    pub os: String,
    pub settings: Settings,
    pub keys: Keys,
    pub providers: Vec<ProviderView>,
    pub planned: Vec<ProviderInfo>,
    pub sources: BTreeMap<String, SourceStatus>,
    pub scan: ScanStatus,
    pub sync: SyncStatus,
    pub limits: BTreeMap<String, LimitsStatus>,
    pub machines: Vec<MachineView>,
    pub prices: Vec<PriceTable>,
    /// Earliest hour with usage from any computer, unix seconds.
    pub earliest_hour: Option<i64>,
    /// Earliest hour read from this computer's logs.
    pub local_earliest_hour: Option<i64>,
    pub local_tokens: i64,
}

fn snapshot_of(app: &AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().unwrap().clone();
    let keys = {
        let s = state.secrets.lock().unwrap();
        Keys { admin_key_tail: s.tail(ADMIN_KEY), sync_host: s.get(SYNC_ADDRESS).map(sync::host_of) }
    };
    let (sources, scan, mut sync_status, limits) = {
        let st = state.status.lock().unwrap();
        (st.sources.clone(), st.scan.clone(), st.sync.clone(), st.limits.clone())
    };
    sync_status.configured = keys.sync_host.is_some();
    let (machines, earliest, local_earliest, local_tokens) = {
        let store = state.store.lock().unwrap();
        let mut ms: Vec<Machine> = store.machines().unwrap_or_default();
        if !ms.iter().any(|m| m.id == settings.machine_id) {
            ms.push(Machine { id: settings.machine_id.clone(), name: settings.machine_name.clone(), os: os_name().into(), last_seen: crate::store::now_ms() });
        }
        (
            ms,
            store.earliest_hour(None).ok().flatten(),
            store.earliest_hour(Some(&settings.machine_id)).ok().flatten(),
            store.total_tokens(&settings.machine_id).unwrap_or(0),
        )
    };
    let machines = machines
        .into_iter()
        .map(|m| {
            let is_self = m.id == settings.machine_id;
            let name = if is_self {
                settings.machine_name.clone()
            } else {
                settings.machine_names.get(&m.id).cloned().unwrap_or(m.name)
            };
            MachineView { id: m.id, name, os: m.os, last_seen: if is_self { crate::store::now_ms() } else { m.last_seen }, is_self }
        })
        .collect();
    let providers = state
        .providers
        .iter()
        .map(|p| {
            let info = p.info();
            let enabled = settings.provider_enabled(info.id);
            ProviderView { info, enabled }
        })
        .collect();
    Snapshot {
        version: app.package_info().version.to_string(),
        os: os_name().into(),
        keys,
        providers,
        planned: planned(),
        sources,
        scan,
        sync: sync_status,
        limits,
        machines,
        prices: state.price_tables(),
        earliest_hour: earliest,
        local_earliest_hour: local_earliest,
        local_tokens,
        settings,
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("state-changed", ());
}

#[tauri::command]
pub fn get_state(app: AppHandle) -> Snapshot {
    snapshot_of(&app)
}

/// Usage rows for every computer and provider between two hours (unix seconds).
#[tauri::command]
pub fn get_usage(state: State<AppState>, from_hour: i64, to_hour: i64) -> CmdResult<Vec<UsageRow>> {
    state.store.lock().unwrap().usage_between(from_hour, to_hour).map_err(|e| e.to_string())
}

/// Settings the screens may change. Anything left out stays as it is.
#[derive(Deserialize, Default)]
pub struct SettingsPatch {
    pub plan_name: Option<String>,
    pub plan_price_month: Option<f64>,
    pub week_start: Option<u8>,
    pub start_with_computer: Option<bool>,
    pub keep_running_when_closed: Option<bool>,
    pub tray_meter: Option<bool>,
    pub first_run_done: Option<bool>,
}

#[tauri::command]
pub fn update_settings(app: AppHandle, patch: SettingsPatch) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    {
        let mut s = state.settings.lock().unwrap();
        if let Some(v) = patch.plan_name {
            s.plan_name = v;
        }
        if let Some(v) = patch.plan_price_month {
            s.plan_price_month = v.max(0.0);
        }
        if let Some(v) = patch.week_start {
            s.week_start = if v == 0 { 0 } else { 1 };
        }
        if let Some(v) = patch.keep_running_when_closed {
            s.keep_running_when_closed = v;
        }
        if let Some(v) = patch.tray_meter {
            s.tray_meter = v;
        }
        if let Some(v) = patch.first_run_done {
            s.first_run_done = v;
        }
        if let Some(v) = patch.start_with_computer {
            s.start_with_computer = v;
        }
        s.save(&state.paths.settings).map_err(|e| e.to_string())?;
    }
    apply_autostart(&app);
    tray::refresh(&app);
    changed(&app);
    Ok(snapshot_of(&app))
}

/// Makes the computer's login items match the "Start with the computer" switch.
pub fn apply_autostart(app: &AppHandle) {
    let want = app.state::<AppState>().settings.lock().unwrap().start_with_computer;
    // Only installed copies register themselves; a development build, a build
    // still in the build folder, or a copy opened straight from the disk image
    // would register a path that disappears.
    if cfg!(debug_assertions) || std::env::current_exe().map(|p| is_temporary_copy(&p)).unwrap_or(true) {
        return;
    }
    let al = app.autolaunch();
    if want {
        // Written every start, so the login item follows the copy that is
        // running now (for example after moving the app into Applications).
        let _ = al.enable();
    } else if al.is_enabled().unwrap_or(false) {
        let _ = al.disable();
    }
}

/// A copy in a build folder (`target/release`) or on a mounted disk image.
fn is_temporary_copy(exe: &std::path::Path) -> bool {
    let parts: Vec<String> = exe.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let in_build_folder = parts.windows(2).any(|w| w[0] == "target" && (w[1] == "release" || w[1] == "debug"));
    let on_disk_image = cfg!(target_os = "macos") && exe.starts_with("/Volumes");
    in_build_folder || on_disk_image
}

#[cfg(test)]
mod autostart_tests {
    use super::is_temporary_copy;
    use std::path::Path;

    #[test]
    fn temporary_copies_do_not_start_with_the_computer() {
        assert!(is_temporary_copy(Path::new("/Users/me/build/src-tauri/target/release/bundle/macos/Token Tracker.app/Contents/MacOS/token-tracker")));
        assert!(is_temporary_copy(Path::new("/Users/me/build/src-tauri/target/debug/token-tracker")));
        assert!(!is_temporary_copy(Path::new("/Applications/Token Tracker.app/Contents/MacOS/token-tracker")));
        #[cfg(target_os = "macos")]
        assert!(is_temporary_copy(Path::new("/Volumes/Token Tracker/Token Tracker.app/Contents/MacOS/token-tracker")));
    }
}

#[tauri::command]
pub async fn save_admin_key(app: AppHandle, provider: String, key: String) -> CmdResult<Snapshot> {
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err("Paste the admin key first.".into());
    }
    let app2 = app.clone();
    let checked = tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let p = state.provider(&provider).ok_or("That provider isn't built yet.")?;
        let name = p.account_key_name().ok_or("That provider has no usage report.")?;
        p.check_account_key(&key).map_err(|e| e.message().to_string())?;
        state.secrets.lock().unwrap().set(name, Some(&key)).map_err(|e| e.to_string())?;
        Ok::<_, String>(())
    })
    .await
    .map_err(|e| e.to_string())?;
    checked?;
    let state = app.state::<AppState>();
    state.send(Job::ReadAccount);
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub fn remove_admin_key(app: AppHandle, provider: String) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    if let Some(name) = state.provider(&provider).and_then(|p| p.account_key_name()) {
        state.secrets.lock().unwrap().set(name, None).map_err(|e| e.to_string())?;
        state.set_source(&format!("{provider}:account"), |s| {
            s.state = "needs_key".into();
            s.message = None;
            s.error_kind = None;
        });
    }
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub async fn set_sync_address(app: AppHandle, address: String) -> CmdResult<Snapshot> {
    let addr = sync::normalize_address(&address).map_err(|e| e.to_string())?;
    let a2 = addr.clone();
    tauri::async_runtime::spawn_blocking(move || sync::ping(&a2))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    state.secrets.lock().unwrap().set(SYNC_ADDRESS, Some(&addr)).map_err(|e| e.to_string())?;
    state.status.lock().unwrap().sync.configured = true;
    state.send(Job::Sync);
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub fn remove_sync_address(app: AppHandle) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    state.secrets.lock().unwrap().set(SYNC_ADDRESS, None).map_err(|e| e.to_string())?;
    {
        let mut st = state.status.lock().unwrap();
        st.sync = SyncStatus::default();
    }
    changed(&app);
    Ok(snapshot_of(&app))
}

/// The whole sync address, so it can be copied to the other computer.
#[tauri::command]
pub fn get_sync_address(state: State<AppState>) -> Option<String> {
    state.secrets.lock().unwrap().get(SYNC_ADDRESS).map(String::from)
}

#[tauri::command]
pub fn run_job(state: State<AppState>, job: String) {
    let j = match job.as_str() {
        "logs" => Job::ReadLogs,
        "account" => Job::ReadAccount,
        "limits" => Job::ReadLimits,
        "sync" => Job::Sync,
        _ => Job::Everything,
    };
    state.send(j);
}

#[tauri::command]
pub fn save_prices(app: AppHandle, provider: String, models: Vec<ModelPrice>) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    {
        let mut saved = state.saved_prices.lock().unwrap();
        saved.tables.insert(provider, models);
        saved.save(&state.paths.prices).map_err(|e| e.to_string())?;
    }
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub fn reset_prices(app: AppHandle, provider: String) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    {
        let mut saved = state.saved_prices.lock().unwrap();
        saved.tables.remove(&provider);
        saved.save(&state.paths.prices).map_err(|e| e.to_string())?;
    }
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub fn rename_machine(app: AppHandle, id: String, name: String) -> CmdResult<Snapshot> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Give the computer a name.".into());
    }
    let state = app.state::<AppState>();
    {
        let mut s = state.settings.lock().unwrap();
        if id == s.machine_id {
            s.machine_name = name;
        } else {
            s.machine_names.insert(id, name);
        }
        s.save(&state.paths.settings).map_err(|e| e.to_string())?;
    }
    state.send(Job::Sync);
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub fn set_provider_enabled(app: AppHandle, id: String, enabled: bool) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    {
        let mut s = state.settings.lock().unwrap();
        s.providers_enabled.insert(id.clone(), enabled);
        s.save(&state.paths.settings).map_err(|e| e.to_string())?;
    }
    if !enabled {
        state.status.lock().unwrap().limits.remove(&id);
    }
    state.send(Job::Everything);
    tray::refresh(&app);
    changed(&app);
    Ok(snapshot_of(&app))
}

/// Writes every usage row to a CSV file, with local dates and cost at API prices.
#[tauri::command]
pub fn export_csv(app: AppHandle, path: String) -> CmdResult<usize> {
    let state = app.state::<AppState>();
    let rows = state.store.lock().unwrap().all_usage().map_err(|e| e.to_string())?;
    let tables = state.price_tables();
    let names: BTreeMap<String, String> = {
        let snap = snapshot_of(&app);
        snap.machines.into_iter().map(|m| (m.id, m.name)).collect()
    };
    let mut out = String::from("date,hour,computer,provider,tool,model,input,output,cache_write_5m,cache_write_1h,cache_read,total_tokens,cost_usd\n");
    for r in &rows {
        let local = chrono::DateTime::from_timestamp(r.hour, 0)
            .map(|d| d.with_timezone(&chrono::Local))
            .unwrap();
        let computer = if r.machine == "account" { "API (account)".to_string() } else { names.get(&r.machine).cloned().unwrap_or_else(|| r.machine.clone()) };
        let price = tables.iter().find(|t| t.provider == r.provider).and_then(|t| t.models.iter().find(|m| m.model == r.model));
        let cost = price.map(|p| format!("{:.4}", p.cost(r))).unwrap_or_default();
        let total = r.input + r.output + r.cache_write_5m + r.cache_write_1h + r.cache_read;
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            local.format("%Y-%m-%d"),
            local.format("%H:00"),
            csv_field(&computer),
            csv_field(&r.provider),
            csv_field(&r.source),
            csv_field(&r.model),
            r.input,
            r.output,
            r.cache_write_5m,
            r.cache_write_1h,
            r.cache_read,
            total,
            cost
        ));
    }
    std::fs::write(&path, out).map_err(|e| format!("Could not save the file: {e}"))?;
    Ok(rows.len())
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Removes this computer's copy of the data and starts reading again from scratch.
#[tauri::command]
pub fn clear_this_computer(app: AppHandle) -> CmdResult<Snapshot> {
    let state = app.state::<AppState>();
    state.store.lock().unwrap().clear_all().map_err(|e| e.to_string())?;
    {
        let mut st = state.status.lock().unwrap();
        st.scan = ScanStatus { running: false, first_done: false, progress: ScanProgress::default() };
        st.limits.clear();
    }
    {
        let mut s = state.settings.lock().unwrap();
        s.first_run_done = false;
        s.save(&state.paths.settings).map_err(|e| e.to_string())?;
    }
    state.send(Job::Everything);
    changed(&app);
    Ok(snapshot_of(&app))
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> CmdResult<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only web addresses can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}
