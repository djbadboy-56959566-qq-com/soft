use ledger_core::backup::{self, *};
use ledger_core::ledger::*;
use ledger_core::models::*;
use ledger_core::{calc, storage, sync, terminal, update, webdav};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use ledger_core::storage::Storage;
use tauri::Manager;
use ledger_core::timeutil::*;
use ledger_core::webdav::WebdavOpts;

/// All commands lock this mutex: reads/writes/sync are fully serialized
/// (legacy global write queue), so sync can never overwrite a fresh entry.
struct AppState {
    storage: Mutex<Storage>,
    app_data_dir: PathBuf,
    update_state: Mutex<UpdateState>,
    update_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    last_snapshot_check_ms: Mutex<i64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateState {
    progress: update::DownloadProgress,
    file_path: String,
    running: bool,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState {
            progress: update::DownloadProgress {
                phase: "idle".into(),
                source: String::new(),
                downloaded: 0,
                total: 0,
                percent: 0,
                message: String::new(),
            },
            file_path: String::new(),
            running: false,
        }
    }
}

/// 合并各服务器账号档案：已存的打底，提交的覆盖（第19条，切换不串不丢）。
fn merge_webdav_profiles(config: &mut LocalConfig, current: &LocalConfig) {
    let mut merged = current.webdav_profiles.clone();
    for (k, v) in std::mem::take(&mut config.webdav_profiles) { merged.insert(k, v); }
    config.webdav_profiles = merged;
    config.ensure_webdav_profiles();
}

fn opts_from(config: &LocalConfig) -> WebdavOpts {
    WebdavOpts {
        url: config.webdav_url.clone(),
        user: config.webdav_user.clone(),
        password: config.webdav_password.clone(),
        dir: config.dir(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    config: LocalConfig,
    settings: SharedSettings,
    recent_plates: Vec<String>,
    today: String,
    current_year: i64,
    current_month: u32,
    app_version: String,
    years: Vec<i64>,
    terminal_display: String,
    update_sources: Vec<String>,
}

fn terminal_display_of(config: &LocalConfig) -> String {
    let (model, ver) = match (&config.device_model, &config.android_version) {
        (Some(m), v) if !m.is_empty() => (m.clone(), v.clone().unwrap_or_default()),
        _ => terminal::device_info_from_build_prop(),
    };
    terminal::terminal_display(&model, &ver, config.terminal_id.as_deref())
}

#[tauri::command]
async fn get_bootstrap(state: tauri::State<'_, AppState>) -> Result<Bootstrap, String> {
    eprintln!("logistics-ledger: get_bootstrap start");
    let storage = state.storage.lock().unwrap();
    eprintln!("logistics-ledger: get_bootstrap locked, reading local data");
    let (y, m, d) = today_shanghai();
    let result = (|| {
        let config = storage.read_local_config()?;
        let mut years: Vec<i64> = storage
            .list_ledger_months()
            .into_iter()
            .map(|(yy, _)| yy)
            .collect();
        years.push(y);
        years.sort();
        years.dedup();
        Ok(Bootstrap {
            terminal_display: terminal_display_of(&config),
            update_sources: config
                .update_sources
                .clone()
                .unwrap_or_else(update::default_sources),
            config,
            settings: storage.read_shared_settings()?,
            recent_plates: storage.read_recent_plates(),
            today: format!("{y:04}-{m:02}-{d:02}"),
            current_year: y,
            current_month: m,
            app_version: update::CURRENT_VERSION.to_string(),
            years,
        })
    })();
    match &result {
        Ok(_) => eprintln!("logistics-ledger: get_bootstrap done"),
        Err(e) => eprintln!("logistics-ledger: get_bootstrap error: {e}"),
    }
    result
}

#[tauri::command]
async fn get_month_trips(
    state: tauri::State<'_, AppState>,
    year: i64,
    month: u32,
) -> Result<Vec<Trip>, String> {
    let storage = state.storage.lock().unwrap();
    Ok(normalize_ledger(storage.read_ledger(year, month)?).trips)
}

fn months_between(start: &str, end: &str) -> Vec<(i64, u32)> {
    let parse = |s: &str| -> Option<(i64, u32)> {
        Some((s.get(..4)?.parse().ok()?, s.get(5..7)?.parse().ok()?))
    };
    let (Some((mut y, mut m)), Some((ey, em))) = (parse(start), parse(end)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while (y, m) <= (ey, em) && out.len() < 240 {
        out.push((y, m));
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    out
}

#[tauri::command]
async fn get_range_trips(
    state: tauri::State<'_, AppState>,
    start: String,
    end: String,
) -> Result<Vec<Trip>, String> {
    let storage = state.storage.lock().unwrap();
    let mut trips = Vec::new();
    for (y, m) in months_between(&start, &end) {
        let ledger = normalize_ledger(storage.read_ledger(y, m)?);
        trips.extend(
            ledger
                .trips
                .into_iter()
                .filter(|t| t.date.as_str() >= start.as_str() && t.date.as_str() <= end.as_str()),
        );
    }
    Ok(trips)
}

#[tauri::command]
async fn get_trip(state: tauri::State<'_, AppState>, id: String) -> Result<Option<Trip>, String> {
    let storage = state.storage.lock().unwrap();
    for (y, m) in storage.list_ledger_months() {
        let ledger = normalize_ledger(storage.read_ledger(y, m)?);
        if let Some(trip) = ledger.trips.into_iter().find(|t| t.id == id && !t.deleted()) {
            return Ok(Some(trip));
        }
    }
    Ok(None)
}

#[tauri::command]
async fn summarize(state: tauri::State<'_, AppState>, trips: Vec<Trip>) -> Result<calc::Summary, String> {
    let storage = state.storage.lock().unwrap();
    let settings = storage.read_shared_settings()?;
    Ok(calc::summarize(&settings, &trips))
}

fn trip_year_month(trip: &Trip) -> Result<(i64, u32), String> {
    let y: i64 = trip
        .date
        .get(..4)
        .and_then(|s| s.parse().ok())
        .ok_or("日期格式建议为 YYYY-MM-DD")?;
    let m: u32 = trip
        .date
        .get(5..7)
        .and_then(|s| s.parse().ok())
        .ok_or("日期格式建议为 YYYY-MM-DD")?;
    if !(1..=12).contains(&m) || trip.date.len() != 10 {
        return Err("日期格式建议为 YYYY-MM-DD".to_string());
    }
    Ok((y, m))
}

fn after_save_side_effects(
    storage: &Storage,
    trip: &Trip,
) -> Result<(), String> {
    // Legacy: remember last entry + shared defaults + recent plate.
    let mut config = storage.read_local_config()?;
    config.last_entry_date = Some(trip.date.clone());
    config.last_entry_departure_station = Some(trip.departure_station.clone());
    config.last_entry_arrival_station = Some(trip.arrival_station.clone());
    storage.write_local_config(&config)?;

    let mut settings = storage.read_shared_settings()?;
    settings.default_departure_station = Some(trip.departure_station.clone());
    settings.default_arrival_station = Some(trip.arrival_station.clone());
    settings.default_vehicle = trip.vehicle.clone();
    settings.default_tonnage = trip.tonnage.clone();
    stamp_settings(&mut settings, &config.device_id);
    storage.write_shared_settings(&settings)?;

    let plate = trip.plate.trim().to_uppercase();
    if !plate.is_empty() {
        let mut plates: Vec<String> = storage
            .read_recent_plates()
            .into_iter()
            .filter(|p| p.to_uppercase() != plate)
            .collect();
        plates.insert(0, plate);
        plates.truncate(50);
        storage.write_recent_plates(&plates)?;
    }
    Ok(())
}

fn stamp_settings(settings: &mut SharedSettings, device_id: &str) {
    stamp_file_meta(
        &mut settings.created_at,
        &mut settings.updated_at,
        &mut settings.created_by_device_id,
        &mut settings.updated_by_device_id,
        device_id,
    );
}

fn stamp_ledger_meta(ledger: &mut MonthlyLedger, device_id: &str) {
    stamp_file_meta(
        &mut ledger.created_at,
        &mut ledger.updated_at,
        &mut ledger.created_by_device_id,
        &mut ledger.updated_by_device_id,
        device_id,
    );
}

/// Add (editing_id empty) or update a trip; cross-month edits leave a
/// tombstone in the source month. Returns the saved trip.
#[tauri::command]
async fn save_trip(
    state: tauri::State<'_, AppState>,
    mut trip: Trip,
    editing_id: String,
) -> Result<Trip, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    trip.plate = trip.plate.trim().to_uppercase();
    let (ty, tm) = trip_year_month(&trip)?;

    let saved = if editing_id.is_empty() {
        stamp_trip_new(&mut trip, &config.device_id);
        trip.is_deleted = Some(false);
        let mut ledger = normalize_ledger(storage.read_ledger(ty, tm)?);
        ledger.trips.push(trip.clone());
        stamp_ledger_meta(&mut ledger, &config.device_id);
        storage.write_ledger(&ledger)?;
        trip
    } else {
        // locate current month of the record
        let mut found: Option<(i64, u32, MonthlyLedger, Trip)> = None;
        for (y, m) in storage.list_ledger_months() {
            let ledger = normalize_ledger(storage.read_ledger(y, m)?);
            if let Some(existing) = ledger.trips.iter().find(|t| t.id == editing_id && !t.deleted()) {
                found = Some((y, m, ledger.clone(), existing.clone()));
                break;
            }
        }
        let (sy, sm, source, existing) =
            found.ok_or("未找到要编辑的记录，可能已被删除")?;
        trip.id = editing_id;
        trip.created_at = existing.created_at.clone();
        trip.created_by_device_id = existing.created_by_device_id.clone();
        if (sy, sm) == (ty, tm) {
            stamp_trip_update(&mut trip, &config.device_id);
            trip.is_deleted = Some(false);
            let mut ledger = source;
            for t in ledger.trips.iter_mut() {
                if t.id == trip.id {
                    *t = trip.clone();
                }
            }
            stamp_ledger_meta(&mut ledger, &config.device_id);
            storage.write_ledger(&ledger)?;
            trip
        } else {
            let target = normalize_ledger(storage.read_ledger(ty, tm)?);
            let (mut next_source, mut next_target) =
                move_trip(&source, &target, trip.clone(), &config.device_id)
                    .ok_or("未找到要编辑的记录，可能已被删除")?;
            let saved = next_target
                .trips
                .iter()
                .find(|t| t.id == trip.id)
                .cloned()
                .unwrap();
            stamp_ledger_meta(&mut next_target, &config.device_id);
            stamp_ledger_meta(&mut next_source, &config.device_id);
            // target first, then source tombstone
            storage.write_ledger(&next_target)?;
            storage.write_ledger(&next_source)?;
            saved
        }
    };

    after_save_side_effects(&storage, &saved)?;
    Ok(saved)
}

#[tauri::command]
async fn delete_trips(state: tauri::State<'_, AppState>, ids: Vec<String>) -> Result<usize, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    let now = now_shanghai_iso();
    let who = short_device_id(&config.device_id);
    let mut deleted = 0usize;
    for (y, m) in storage.list_ledger_months() {
        let mut ledger = normalize_ledger(storage.read_ledger(y, m)?);
        let mut changed = false;
        for t in ledger.trips.iter_mut() {
            if ids.contains(&t.id) && !t.deleted() {
                t.is_deleted = Some(true);
                t.updated_at = now.clone();
                t.updated_by_device_id = Some(who.clone());
                deleted += 1;
                changed = true;
            }
        }
        if changed {
            stamp_ledger_meta(&mut ledger, &config.device_id);
            storage.write_ledger(&ledger)?;
        }
    }
    if deleted == 0 {
        return Err("删除失败：未找到要删除的记录（可能已删除）".to_string());
    }
    Ok(deleted)
}

#[tauri::command]
async fn update_settings(
    state: tauri::State<'_, AppState>,
    mut settings: SharedSettings,
) -> Result<SharedSettings, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    settings = normalize_shared_settings(settings);
    stamp_settings(&mut settings, &config.device_id);
    storage.write_shared_settings(&settings)?;
    Ok(settings)
}

#[tauri::command]
async fn update_local_config(
    state: tauri::State<'_, AppState>,
    mut config: LocalConfig,
) -> Result<LocalConfig, String> {
    let storage = state.storage.lock().unwrap();
    let current = storage.read_local_config()?;
    config.device_id = current.device_id.clone();
    merge_webdav_profiles(&mut config, &current);
    stamp_file_meta(
        &mut config.created_at,
        &mut config.updated_at,
        &mut config.created_by_device_id,
        &mut config.updated_by_device_id,
        &current.device_id,
    );
    storage.write_local_config(&config)?;
    Ok(config)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SimpleResult {
    ok: bool,
    message: String,
}

#[tauri::command]
async fn test_webdav(config: LocalConfig) -> SimpleResult {
    let opts = opts_from(&config);
    match webdav::webdav_test(&opts).and_then(|_| webdav::webdav_mkdir(&opts)) {
        Ok(()) => SimpleResult {
            ok: true,
            message: "连接成功，同步目录已就绪。".to_string(),
        },
        Err(e) => SimpleResult { ok: false, message: e },
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveConfigResult {
    status: String, // need_confirm | ask_cloud | saved | error
    message: String,
    sync_message: Option<String>,
    cloud_settings: Option<RemoteSettingsInfo>,
}

/// Legacy save flow: validate -> account/url/dir change needs confirmation
/// -> verify new config BEFORE clearing local -> inspect remote -> sync.
#[tauri::command]
async fn save_webdav_config(
    state: tauri::State<'_, AppState>,
    mut config: LocalConfig,
    confirmed: bool,
) -> Result<SaveConfigResult, String> {
    let storage = state.storage.lock().unwrap();
    config.webdav_url = config.webdav_url.trim().to_string();
    config.webdav_user = config.webdav_user.trim().to_string();
    config.webdav_password = config.webdav_password.trim().to_string();
    let dir = config.dir();
    if dir.contains('/') {
        return Ok(SaveConfigResult {
            status: "error".into(),
            message: "WebDAV 目录仅支持单层目录名（不要包含 / ）".into(),
            sync_message: None,
            cloud_settings: None,
        });
    }
    config.webdav_dir = Some(dir);
    if config.webdav_url.is_empty() || config.webdav_user.is_empty() || config.webdav_password.is_empty() {
        return Ok(SaveConfigResult {
            status: "error".into(),
            message: "请先填写完整的 WebDAV 地址、用户名和密码".into(),
            sync_message: None,
            cloud_settings: None,
        });
    }

    let current = storage.read_local_config()?;
    merge_webdav_profiles(&mut config, &current);
    let changed = !current.webdav_user.is_empty()
        && (current.webdav_url != config.webdav_url
            || current.webdav_user != config.webdav_user
            || current.dir() != config.dir());
    if changed && !confirmed {
        return Ok(SaveConfigResult {
            status: "need_confirm".into(),
            message: "账号、地址或目录已变更。验证新配置成功后，本地原有数据将被清除并从新云端同步（旧云端数据不受影响）。是否确定更换？".into(),
            sync_message: None,
            cloud_settings: None,
        });
    }

    let opts = opts_from(&config);
    // Verify first; local data untouched on failure.
    let verify = webdav::webdav_test(&opts)
        .and_then(|_| webdav::webdav_mkdir(&opts))
        .and_then(|_| webdav::webdav_list(&opts));
    let remote_files = match verify {
        Ok(files) => files,
        Err(e) => {
            return Ok(SaveConfigResult {
                status: "error".into(),
                message: if changed {
                    format!("更换失败：{e}，本地数据未改动")
                } else {
                    e
                },
                sync_message: None,
                cloud_settings: None,
            })
        }
    };

    if changed {
        storage.reset_local_data()?;
    }
    config.device_id = current.device_id.clone();
    config.theme = current.theme.clone();
    config.has_seen_onboarding = current.has_seen_onboarding;
    config.theme_color = current.theme_color.clone();
    config.terminal_id = current.terminal_id.clone();
    config.device_model = current.device_model.clone();
    config.android_version = current.android_version.clone();
    config.update_sources = current.update_sources.clone();
    config.cloud_settings_prompted = current.cloud_settings_prompted;
    stamp_file_meta(
        &mut config.created_at,
        &mut config.updated_at,
        &mut config.created_by_device_id,
        &mut config.updated_by_device_id,
        &current.device_id,
    );
    storage.write_local_config(&config)?;

    // 新设备首连：云端已有设置且本地从未同步过 → 先弹窗问是否拉取，
    // 用户选择后再走 confirm_cloud_settings 完成同步。
    let local_settings = storage.read_shared_settings()?;
    let first_connect = local_settings.last_sync_time.trim().is_empty()
        && !current.cloud_settings_prompted.unwrap_or(false)
        && remote_files.iter().any(|f| f == "shared-settings.json");
    if first_connect {
        let info = fetch_remote_settings(&storage).ok().map(|s| RemoteSettingsInfo {
            station_name: s.station_name.clone(),
            stations: s.stations.len(),
            vehicles: s.vehicles.len(),
            tonnages: s.tonnages.len(),
            rate_years: s
                .fazhan_revenue_rate_by_year
                .as_ref()
                .map(|m| m.len())
                .unwrap_or(0),
        });
        return Ok(SaveConfigResult {
            status: "ask_cloud".into(),
            message: "检测到云端已有设置（站点/线路/比例），是否拉取到本机？".into(),
            sync_message: None,
            cloud_settings: info,
        });
    }

    let data_files = remote_files
        .iter()
        .filter(|f| f.as_str() == "shared-settings.json" || storage::parse_ledger_file_name(f).is_some())
        .count();
    let message = if data_files > 0 {
        format!("检测到云端已有 {data_files} 个数据文件，正在同步到本地")
    } else {
        "WebDAV 配置已保存，当前云端目录暂无账本数据".to_string()
    };

    let result = sync::sync_all(&storage, &opts, &config.device_id);
    let sync_message = if result.ok {
        format!(
            "同步完成：上传 {}，下载 {}，合并 {}",
            result.uploaded, result.downloaded, result.merged
        )
    } else {
        result.error.clone().unwrap_or_else(|| "同步失败".to_string())
    };
    let terminal_note = assign_terminal_cloud(&storage, &opts).unwrap_or_default();
    Ok(SaveConfigResult {
        status: "saved".into(),
        message: format!("{message}{terminal_note}"),
        sync_message: Some(sync_message),
        cloud_settings: None,
    })
}

/// 首连弹窗选择后完成同步：pull=true 拉取云端设置，false 本机设置覆盖云端。
#[tauri::command]
async fn confirm_cloud_settings(
    state: tauri::State<'_, AppState>,
    pull: bool,
) -> Result<SaveConfigResult, String> {
    let storage = state.storage.lock().unwrap();
    let mut config = storage.read_local_config()?;
    config.cloud_settings_prompted = Some(true);
    storage.write_local_config(&config)?;
    let opts = opts_from(&config);
    let result = sync::sync_all_ex(&storage, &opts, &config.device_id, !pull);
    let sync_message = if result.ok {
        format!(
            "同步完成：上传 {}，下载 {}，合并 {}",
            result.uploaded, result.downloaded, result.merged
        )
    } else {
        result.error.clone().unwrap_or_else(|| "同步失败".to_string())
    };
    let terminal_note = if result.ok {
        assign_terminal_cloud(&storage, &opts).unwrap_or_default()
    } else {
        String::new()
    };
    Ok(SaveConfigResult {
        status: if result.ok { "saved".into() } else { "error".into() },
        message: format!(
            "{}{terminal_note}",
            if pull { "已拉取云端设置" } else { "已保留本机设置" }
        ),
        sync_message: Some(sync_message),
        cloud_settings: None,
    })
}

/// 云端终端编号分配：读 terminals.json，认回/分配 dj56vNN 并回写。
/// 失败不阻断同步，返回提示文案（成功时含编号）。
fn assign_terminal_cloud(storage: &Storage, opts: &WebdavOpts) -> Option<String> {
    let mut config = storage.read_local_config().ok()?;
    let registry_json = webdav::webdav_download(opts, "terminals.json").unwrap_or_default();
    let registry = terminal::parse_registry(&registry_json);
    let (model, ver) = match (&config.device_model, &config.android_version) {
        (Some(m), v) if !m.is_empty() => (m.clone(), v.clone().unwrap_or_default()),
        _ => terminal::device_info_from_build_prop(),
    };
    let (next, id, is_new) = terminal::assign_terminal(
        registry,
        &config.device_id,
        &model,
        &ver,
        &now_shanghai_iso(),
    );
    let body = serde_json::to_string_pretty(&next).ok()?;
    webdav::webdav_upload(opts, "terminals.json", &body).ok()?;
    if config.terminal_id.as_deref() != Some(id.as_str()) {
        config.terminal_id = Some(id.clone());
        if config.device_model.is_none() && !model.is_empty() {
            config.device_model = Some(model);
        }
        if config.android_version.is_none() && !ver.is_empty() {
            config.android_version = Some(ver);
        }
        storage.write_local_config(&config).ok()?;
    }
    Some(if is_new {
        format!("；本机终端编号 {id}")
    } else {
        String::new()
    })
}

/// 同步前云端快照：手动同步必留一份；自动同步距上次快照超 24 小时才留，
/// 避免 5 分钟自动同步反复上传整包。保留最近 5 份，超了删最旧。
fn snapshot_before_sync(
    state: &AppState,
    storage: &Storage,
    opts: &WebdavOpts,
    manual: bool,
) {
    let now = now_ms();
    if !manual {
        let mut last = state.last_snapshot_check_ms.lock().unwrap();
        if now - *last < 60 * 60 * 1000 {
            return;
        }
        *last = now;
        let newest = webdav::list_backups(opts)
            .into_iter()
            .filter(|b| b.name.starts_with("56-"))
            .map(|b| b.time_ms)
            .max()
            .unwrap_or(0);
        if newest > 0 && now - newest < 24 * 60 * 60 * 1000 {
            return;
        }
    }
    let Ok(config) = storage.read_local_config() else { return };
    let Ok(settings) = storage.read_shared_settings() else { return };
    let Ok(ledgers) = collect_local_ledgers(storage) else { return };
    if ledgers.is_empty() {
        return;
    }
    let zip = build_backup_zip(&config, &settings, ledgers);
    if webdav::create_snapshot(opts, &zip).is_ok() {
        webdav::prune_snapshots(opts, 5);
    }
}

#[tauri::command]
async fn sync_now(
    state: tauri::State<'_, AppState>,
    manual: Option<bool>,
) -> Result<sync::SyncResult, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    if !config.configured() {
        return Ok(sync::SyncResult {
            ok: false,
            uploaded: 0,
            downloaded: 0,
            merged: 0,
            error: Some("请先在设置中填写 WebDAV 信息".to_string()),
        });
    }
    let opts = opts_from(&config);
    snapshot_before_sync(&state, &storage, &opts, manual.unwrap_or(false));
    let result = sync::sync_all(&storage, &opts, &config.device_id);
    if result.ok {
        let _ = assign_terminal_cloud(&storage, &opts);
    }
    Ok(result)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteSettingsInfo {
    station_name: String,
    stations: usize,
    vehicles: usize,
    tonnages: usize,
    rate_years: usize,
}

fn fetch_remote_settings(storage: &Storage) -> Result<SharedSettings, String> {
    let config = storage.read_local_config()?;
    if !config.configured() {
        return Err("请先完善 WebDAV 配置".to_string());
    }
    let content = webdav::webdav_download(&opts_from(&config), "shared-settings.json")
        .map_err(|e| format!("读取云端 shared-settings.json 失败：{e}"))?;
    serde_json::from_str(&content)
        .map_err(|_| "读取云端 shared-settings.json 失败：JSON 解析错误".to_string())
}

#[tauri::command]
async fn inspect_remote_settings(
    state: tauri::State<'_, AppState>,
) -> Result<RemoteSettingsInfo, String> {
    let storage = state.storage.lock().unwrap();
    let s = fetch_remote_settings(&storage)?;
    Ok(RemoteSettingsInfo {
        station_name: s.station_name.clone(),
        stations: s.stations.len(),
        vehicles: s.vehicles.len(),
        tonnages: s.tonnages.len(),
        rate_years: s
            .fazhan_revenue_rate_by_year
            .as_ref()
            .map(|m| m.len())
            .unwrap_or(0),
    })
}

#[tauri::command]
async fn pull_remote_settings(state: tauri::State<'_, AppState>) -> Result<SharedSettings, String> {
    let storage = state.storage.lock().unwrap();
    let remote = fetch_remote_settings(&storage)?;
    let base = serde_json::to_value(SharedSettings::default()).unwrap();
    let over = serde_json::to_value(&remote).unwrap();
    let merged: SharedSettings =
        serde_json::from_value(backup::merge_json(base, over)).unwrap_or(remote);
    let merged = normalize_shared_settings(merged);
    storage.write_shared_settings(&merged)?;
    Ok(merged)
}

#[tauri::command]
async fn list_backups(state: tauri::State<'_, AppState>) -> Result<Vec<webdav::BackupInfo>, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    if !config.configured() {
        return Err("请先配置 WebDAV 后再查看备份".to_string());
    }
    Ok(webdav::list_backups(&opts_from(&config)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupResult {
    message: String,
    ledgers: usize,
    trips: usize,
}

#[tauri::command]
async fn create_backup(state: tauri::State<'_, AppState>) -> Result<BackupResult, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    if !config.configured() {
        return Err("请先配置 WebDAV 后再创建备份".to_string());
    }
    let settings = storage.read_shared_settings()?;
    let ledgers = collect_local_ledgers(&storage)?;
    let trips: usize = ledgers
        .iter()
        .map(|l| l.trips.iter().filter(|t| !t.deleted()).count())
        .sum();
    let months = ledgers.len();
    let zip = build_backup_zip(&config, &settings, ledgers);
    let opts = opts_from(&config);
    let info = webdav::create_snapshot(&opts, &zip)
        .map_err(|e| format!("备份创建失败：{e}"))?;
    webdav::prune_snapshots(&opts, 5);
    Ok(BackupResult {
        message: format!("云端快照 {} 已创建（含 {months} 个月账本、{trips} 条分录，保留最近5份）", info.name),
        ledgers: months,
        trips,
    })
}

#[tauri::command]
async fn restore_backup(state: tauri::State<'_, AppState>, path: String) -> Result<BackupResult, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    if !config.configured() {
        return Err("请先配置 WebDAV 后再恢复备份".to_string());
    }
    // 恢复前先给当前数据留一份快照，恢复错了还能回来
    let opts = opts_from(&config);
    snapshot_before_sync(&state, &storage, &opts, true);
    let bytes = if path.starts_with('/') {
        webdav::webdav_download_bytes(&opts, &path)
    } else {
        webdav::restore_backup(&opts, &path).map(|s| s.into_bytes())
    }
    .map_err(|e| format!("备份恢复失败：{e}"))?;
    let (ledgers, trips) = apply_backup_bytes(&storage, &bytes, &config.device_id)
        .map_err(|e| format!("备份恢复失败：{e}"))?;
    Ok(BackupResult {
        message: format!("备份已恢复（含 {ledgers} 个月账本、{trips} 条分录）"),
        ledgers,
        trips,
    })
}

/// 导出目录候选：Download/dj56（文件管理可见）→ 应用外部目录 → 内部目录。
fn export_dirs(app_data_dir: &PathBuf) -> Vec<PathBuf> {
    vec![
        PathBuf::from("/storage/emulated/0/Download/dj56"),
        PathBuf::from(
            "/storage/emulated/0/Android/data/com.logistics.ledger.mobile/files/exports",
        ),
        app_data_dir.join("exports"),
    ]
}

fn write_export(app_data_dir: &PathBuf, file_name: &str, content: &[u8]) -> Result<String, String> {
    let safe: String = file_name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let name = if safe.is_empty() { "export.csv".to_string() } else { safe };
    let mut last_err = String::new();
    for dir in export_dirs(app_data_dir) {
        match std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(dir.join(&name), content))
        {
            Ok(()) => return Ok(dir.join(&name).to_string_lossy().to_string()),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!("导出失败：{last_err}"))
}

/// Write an export file (CSV/HTML); returns the actual path written.
#[tauri::command]
async fn export_file(
    state: tauri::State<'_, AppState>,
    file_name: String,
    content: String,
) -> Result<String, String> {
    let _guard = state.storage.lock().unwrap();
    write_export(&state.app_data_dir, &file_name, content.as_bytes())
}

#[tauri::command]
async fn delete_backup(state: tauri::State<'_, AppState>, path: String) -> Result<String, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    if !config.configured() {
        return Err("请先配置 WebDAV".to_string());
    }
    webdav::webdav_delete_path(&opts_from(&config), &path)?;
    Ok("快照已删除".to_string())
}

/// 导出备份到本地文件（56-时间.zip，含全部账本+设置，不含密码）。
#[tauri::command]
async fn export_backup_local(state: tauri::State<'_, AppState>) -> Result<BackupResult, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    let settings = storage.read_shared_settings()?;
    let ledgers = collect_local_ledgers(&storage)?;
    let trips: usize = ledgers
        .iter()
        .map(|l| l.trips.iter().filter(|t| !t.deleted()).count())
        .sum();
    let months = ledgers.len();
    let zip = build_backup_zip(&config, &settings, ledgers);
    let name = format_snapshot_name();
    let path = write_export(&state.app_data_dir, &name, &zip)?;
    Ok(BackupResult {
        message: format!("备份已导出：{path}（含 {months} 个月账本、{trips} 条分录）"),
        ledgers: months,
        trips,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportFileInfo {
    name: String,
    path: String,
    size: u64,
}

/// 列本地可导入的备份文件（导出目录 + Download 根目录的 56-*.zip）。
#[tauri::command]
async fn list_import_files(state: tauri::State<'_, AppState>) -> Result<Vec<ImportFileInfo>, String> {
    let _guard = state.storage.lock().unwrap();
    let mut dirs = export_dirs(&state.app_data_dir);
    dirs.push(PathBuf::from("/storage/emulated/0/Download"));
    let mut out = Vec::new();
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let lower = name.to_lowercase();
                if (lower.starts_with("56-") && lower.ends_with(".zip"))
                    || (lower.starts_with("backup-") && lower.ends_with(".json"))
                {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push(ImportFileInfo {
                        name,
                        path: entry.path().to_string_lossy().to_string(),
                        size,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out.dedup_by(|a, b| a.path == b.path);
    Ok(out)
}

/// 从本地备份文件导入恢复（zip 或旧 json）。
#[tauri::command]
async fn import_backup_file(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<BackupResult, String> {
    let storage = state.storage.lock().unwrap();
    let config = storage.read_local_config()?;
    let allowed = export_dirs(&state.app_data_dir)
        .iter()
        .any(|d| path.starts_with(&d.to_string_lossy().to_string()))
        || path.starts_with("/storage/emulated/0/Download/");
    if !allowed {
        return Err("只能导入导出目录或 Download 里的备份文件".to_string());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("读取备份文件失败：{e}"))?;
    let (ledgers, trips) = apply_backup_bytes(&storage, &bytes, &config.device_id)
        .map_err(|e| format!("导入恢复失败：{e}"))?;
    Ok(BackupResult {
        message: format!("已从本地备份恢复（含 {ledgers} 个月账本、{trips} 条分录）"),
        ledgers,
        trips,
    })
}

/// 前端原生桥上报机型/安卓版本，存入本机配置供终端显示与云端注册。
#[tauri::command]
async fn set_device_info(
    state: tauri::State<'_, AppState>,
    model: String,
    android_version: String,
) -> Result<String, String> {
    let storage = state.storage.lock().unwrap();
    let mut config = storage.read_local_config()?;
    if !model.trim().is_empty() {
        config.device_model = Some(model.trim().to_string());
    }
    if !android_version.trim().is_empty() {
        config.android_version = Some(android_version.trim().to_string());
    }
    storage.write_local_config(&config)?;
    Ok(terminal_display_of(&config))
}

#[tauri::command]
async fn check_update(
    state: tauri::State<'_, AppState>,
) -> Result<Option<update::UpdateInfo>, String> {
    let sources = {
        let storage = state.storage.lock().unwrap();
        storage
            .read_local_config()
            .ok()
            .and_then(|c| c.update_sources)
            .unwrap_or_else(update::default_sources)
    };
    update::check_update_with_sources(update::CURRENT_VERSION, &sources)
}

/// 开始加速下载更新包（后台线程多源竞速），前端轮询 update_status。
#[tauri::command]
async fn start_update_download(
    state: tauri::State<'_, AppState>,
    info: update::UpdateInfo,
) -> Result<String, String> {
    {
        let mut st = state.update_state.lock().unwrap();
        if st.running {
            return Ok("正在下载中".to_string());
        }
        st.running = true;
        st.file_path = String::new();
        st.progress = update::DownloadProgress {
            phase: "probing".into(),
            source: String::new(),
            downloaded: 0,
            total: info.size,
            percent: 0,
            message: "正在探测加速线路…".into(),
        };
    }
    state
        .update_cancel
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let sources = {
        let storage = state.storage.lock().unwrap();
        storage
            .read_local_config()
            .ok()
            .and_then(|c| c.update_sources)
            .unwrap_or_else(update::default_sources)
    };
    let dest = state
        .app_data_dir
        .join("updates")
        .join(&info.asset_name);
    let cancel = state.update_cancel.clone();
    // 状态共享：用全局静态承载进度，避免跨线程借用 AppState
    let shared = UPDATE_SHARED.clone();
    {
        let mut g = shared.lock().unwrap();
        *g = UpdateState {
            progress: state.update_state.lock().unwrap().progress.clone(),
            file_path: String::new(),
            running: true,
        };
    }
    std::thread::spawn(move || {
        let shared2 = shared.clone();
        let result = update::download_update(&info, &sources, &dest, &cancel, &|p| {
            if let Ok(mut g) = shared2.lock() {
                g.progress = p;
            }
        });
        let mut g = shared.lock().unwrap();
        g.running = false;
        match result {
            Ok(()) => {
                g.file_path = dest.to_string_lossy().to_string();
                g.progress.phase = "done".into();
                g.progress.percent = 100;
            }
            Err(e) => {
                g.progress.phase = "error".into();
                g.progress.message = e;
            }
        }
    });
    Ok("开始下载".to_string())
}

static UPDATE_SHARED: std::sync::LazyLock<std::sync::Arc<Mutex<UpdateState>>> =
    std::sync::LazyLock::new(|| std::sync::Arc::new(Mutex::new(UpdateState::default())));

#[tauri::command]
async fn update_status() -> Result<UpdateState, String> {
    Ok(UPDATE_SHARED.lock().unwrap().clone())
}

#[tauri::command]
async fn cancel_update(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state
        .update_cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Surface panics in logcat (stderr) instead of a silent abort, so a
    // launch crash is diagnosable from the user's emulator logs.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("logistics-ledger panic: {info}");
    }));
    tauri::Builder::default()
        .setup(|app| {
            // Never fail startup over the data dir: fall back to cache/temp.
            let app_data_dir = app
                .path()
                .app_data_dir()
                .or_else(|_| app.path().app_cache_dir())
                .unwrap_or_else(|_| std::env::temp_dir().join("logistics-ledger"));
            if let Err(e) = std::fs::create_dir_all(&app_data_dir) {
                eprintln!("logistics-ledger: create data dir failed: {e}");
            }
            eprintln!(
                "logistics-ledger: setup done, data dir {}",
                app_data_dir.display()
            );
            app.manage(AppState {
                storage: Mutex::new(Storage::new(app_data_dir.clone())),
                app_data_dir,
                update_state: Mutex::new(UpdateState::default()),
                update_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                last_snapshot_check_ms: Mutex::new(0),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            get_month_trips,
            get_range_trips,
            get_trip,
            summarize,
            save_trip,
            delete_trips,
            update_settings,
            update_local_config,
            test_webdav,
            save_webdav_config,
            sync_now,
            inspect_remote_settings,
            pull_remote_settings,
            list_backups,
            create_backup,
            restore_backup,
            delete_backup,
            export_file,
            export_backup_local,
            list_import_files,
            import_backup_file,
            confirm_cloud_settings,
            set_device_info,
            check_update,
            start_update_download,
            update_status,
            cancel_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
