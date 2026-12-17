use ledger_core::backup::{self, *};
use ledger_core::ledger::*;
use ledger_core::models::*;
use ledger_core::{calc, storage, sync, webdav};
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
}

#[tauri::command]
async fn get_bootstrap(state: tauri::State<'_, AppState>) -> Result<Bootstrap, String> {
    eprintln!("logistics-ledger: get_bootstrap start");
    let storage = state.storage.lock().unwrap();
    eprintln!("logistics-ledger: get_bootstrap locked, reading local data");
    let (y, m, d) = today_shanghai();
    let result = (|| {
        Ok(Bootstrap {
            config: storage.read_local_config()?,
            settings: storage.read_shared_settings()?,
            recent_plates: storage.read_recent_plates(),
            today: format!("{y:04}-{m:02}-{d:02}"),
            current_year: y,
            current_month: m,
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
    status: String, // need_confirm | saved | error
    message: String,
    sync_message: Option<String>,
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
        });
    }
    config.webdav_dir = Some(dir);
    if config.webdav_url.is_empty() || config.webdav_user.is_empty() || config.webdav_password.is_empty() {
        return Ok(SaveConfigResult {
            status: "error".into(),
            message: "请先填写完整的 WebDAV 地址、用户名和密码".into(),
            sync_message: None,
        });
    }

    let current = storage.read_local_config()?;
    let changed = !current.webdav_user.is_empty()
        && (current.webdav_url != config.webdav_url
            || current.webdav_user != config.webdav_user
            || current.dir() != config.dir());
    if changed && !confirmed {
        return Ok(SaveConfigResult {
            status: "need_confirm".into(),
            message: "账号、地址或目录已变更。验证新配置成功后，本地原有数据将被清除并从新云端同步（旧云端数据不受影响）。是否确定更换？".into(),
            sync_message: None,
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
            })
        }
    };

    if changed {
        storage.reset_local_data()?;
    }
    config.device_id = current.device_id.clone();
    config.theme = current.theme.clone();
    config.has_seen_onboarding = current.has_seen_onboarding;
    stamp_file_meta(
        &mut config.created_at,
        &mut config.updated_at,
        &mut config.created_by_device_id,
        &mut config.updated_by_device_id,
        &current.device_id,
    );
    storage.write_local_config(&config)?;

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
    Ok(SaveConfigResult {
        status: "saved".into(),
        message,
        sync_message: Some(sync_message),
    })
}

#[tauri::command]
async fn sync_now(state: tauri::State<'_, AppState>) -> Result<sync::SyncResult, String> {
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
    Ok(sync::sync_all(&storage, &opts_from(&config), &config.device_id))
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
    let data = build_backup_data(&config, &settings, ledgers);
    let content = serde_json::to_string_pretty(&data).unwrap();
    webdav::create_backup(&opts_from(&config), &content)
        .map_err(|e| format!("备份创建失败：{e}"))?;
    Ok(BackupResult {
        message: format!("备份已创建（含 {months} 个月账本、{trips} 条分录）"),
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
    let content = webdav::restore_backup(&opts_from(&config), &path)
        .map_err(|e| format!("备份恢复失败：{e}"))?;
    let (ledgers, trips) = apply_backup_data(&storage, &content, &config.device_id)
        .map_err(|e| format!("备份恢复失败：{e}"))?;
    Ok(BackupResult {
        message: format!("备份已恢复（含 {ledgers} 个月账本、{trips} 条分录）"),
        ledgers,
        trips,
    })
}

/// Write an export file (CSV/HTML) into app data exports dir; returns path.
#[tauri::command]
async fn export_file(
    state: tauri::State<'_, AppState>,
    file_name: String,
    content: String,
) -> Result<String, String> {
    let _guard = state.storage.lock().unwrap();
    let safe: String = file_name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let dir = state.app_data_dir.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建导出目录失败：{e}"))?;
    let path = dir.join(if safe.is_empty() { "export.csv".into() } else { safe });
    std::fs::write(&path, content).map_err(|e| format!("导出失败：{e}"))?;
    Ok(path.to_string_lossy().to_string())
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
            export_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
