//! WebDAV sync, ported from packages/core/src/usecases/sync.ts including
//! the 2026-12-16 P0 fixes: per-file result checks (failure never reported
//! as success, lastSyncTime untouched), first-sync cloud-wins, signature
//! includes route rates, month union, lastSyncTime does not bump updatedAt.

use crate::backup::stamp_file_meta;
use crate::ledger::{merge_ledger, merge_settings, normalize_ledger};
use crate::models::*;
use crate::storage::{parse_ledger_file_name, Storage};
use crate::timeutil::*;
use crate::webdav::{self, WebdavOpts};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub ok: bool,
    pub uploaded: usize,
    pub downloaded: usize,
    pub merged: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn stable_stringify(value: &Value) -> String {
    match value {
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(stable_stringify).collect::<Vec<_>>().join(",")
        ),
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            format!(
                "{{{}}}",
                keys.iter()
                    .map(|k| format!(
                        "{}:{}",
                        serde_json::to_string(k).unwrap(),
                        stable_stringify(&map[*k])
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

pub fn settings_signature(settings: &SharedSettings) -> String {
    let mut stations = settings.stations.clone();
    stations.sort_by(|a, b| a.id.cmp(&b.id));
    let mut vehicles = settings.vehicles.clone();
    vehicles.sort();
    let mut tonnages = settings.tonnages.clone();
    tonnages.sort();
    let value = serde_json::json!({
        "version": settings.version,
        "stationName": settings.station_name,
        "stations": stations,
        "vehicles": vehicles,
        "tonnages": tonnages,
        "defaultVehicle": settings.default_vehicle,
        "defaultTonnage": settings.default_tonnage,
        "defaultDepartureStation": settings.default_departure_station.clone().unwrap_or_default(),
        "defaultArrivalStation": settings.default_arrival_station.clone().unwrap_or_default(),
        "fazhanRevenueRateByYear": settings.fazhan_revenue_rate_by_year.clone().unwrap_or_default(),
        "fazhanRevenueRateByYearAndRoute": settings.fazhan_revenue_rate_by_year_and_route.clone().unwrap_or_default(),
        "fazhanRevenueRate": settings.fazhan_revenue_rate,
    });
    stable_stringify(&value)
}

fn ledger_signature(ledger: &MonthlyLedger) -> String {
    let mut trips: Vec<Value> = ledger
        .trips
        .iter()
        .map(|t| {
            let mut v = serde_json::to_value(t).unwrap_or(Value::Null);
            if let Value::Object(map) = &mut v {
                map.remove("status");
            }
            v
        })
        .collect();
    trips.sort_by(|a, b| {
        a.get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .cmp(b.get("id").and_then(|v| v.as_str()).unwrap_or(""))
    });
    stable_stringify(&serde_json::json!({
        "version": ledger.version,
        "year": ledger.year,
        "month": ledger.month,
        "trips": trips,
    }))
}

struct Counters {
    uploaded: usize,
    downloaded: usize,
    merged: usize,
}

pub fn sync_all(storage: &Storage, opts: &WebdavOpts, device_id: &str) -> SyncResult {
    let mut c = Counters { uploaded: 0, downloaded: 0, merged: 0 };
    match sync_inner(storage, opts, device_id, &mut c) {
        Ok(()) => SyncResult {
            ok: true,
            uploaded: c.uploaded,
            downloaded: c.downloaded,
            merged: c.merged,
            error: None,
        },
        Err(error) => SyncResult {
            ok: false,
            uploaded: c.uploaded,
            downloaded: c.downloaded,
            merged: c.merged,
            error: Some(error),
        },
    }
}

fn upload(opts: &WebdavOpts, c: &mut Counters, file: &str, content: &str) -> Result<(), String> {
    webdav::webdav_upload(opts, file, content)
        .map_err(|e| format!("上传 {file} 失败：{e}"))?;
    c.uploaded += 1;
    Ok(())
}

fn download(opts: &WebdavOpts, file: &str) -> Result<String, String> {
    let content = webdav::webdav_download(opts, file)
        .map_err(|e| format!("下载 {file} 失败：{e}"))?;
    if content.is_empty() {
        return Err(format!("下载 {file} 失败：文件内容为空"));
    }
    Ok(content)
}

fn stamp_settings(s: &mut SharedSettings, device_id: &str, now: &str) {
    stamp_file_meta(
        &mut s.created_at,
        &mut s.updated_at,
        &mut s.created_by_device_id,
        &mut s.updated_by_device_id,
        device_id,
    );
    s.updated_at = Some(now.to_string());
}

fn stamp_ledger(l: &mut MonthlyLedger, device_id: &str, now: &str) {
    stamp_file_meta(
        &mut l.created_at,
        &mut l.updated_at,
        &mut l.created_by_device_id,
        &mut l.updated_by_device_id,
        device_id,
    );
    l.updated_at = Some(now.to_string());
}

fn sync_inner(
    storage: &Storage,
    opts: &WebdavOpts,
    device_id: &str,
    c: &mut Counters,
) -> Result<(), String> {
    let now_iso = now_shanghai_iso();
    let remote_files = webdav::webdav_list(opts)
        .map_err(|e| if e.is_empty() { "获取云端文件列表失败".to_string() } else { e })?;
    let remote_set: BTreeSet<&str> = remote_files.iter().map(|s| s.as_str()).collect();

    // ---- shared settings ----
    let local_settings = storage.read_shared_settings()?;
    if remote_set.contains("shared-settings.json") {
        let content = download(opts, "shared-settings.json")?;
        let remote_settings: SharedSettings = serde_json::from_str(&content)
            .map_err(|_| "下载 shared-settings.json 失败：JSON 解析错误".to_string())?;
        let default_settings = SharedSettings::default();
        let local_sig = settings_signature(&local_settings);
        let remote_sig = settings_signature(&remote_settings);
        let is_first_sync = local_settings.last_sync_time.trim().is_empty();

        if is_first_sync {
            // Cloud wins; only a just-typed station name is kept.
            let local_name = local_settings.station_name.trim().to_string();
            let keep = !local_name.is_empty()
                && local_name != default_settings.station_name
                && local_name != remote_settings.station_name;
            if keep {
                let mut next = remote_settings.clone();
                next.station_name = local_name;
                stamp_settings(&mut next, device_id, &now_iso);
                storage.write_shared_settings(&next)?;
                upload(opts, c, "shared-settings.json", &serde_json::to_string(&next).unwrap())?;
            } else if remote_sig != local_sig {
                storage.write_shared_settings(&remote_settings)?;
                c.downloaded += 1;
            }
        } else {
            let merged = merge_settings(&local_settings, &remote_settings);
            let merged_sig = settings_signature(&merged);
            if merged_sig != local_sig && merged_sig == remote_sig {
                storage.write_shared_settings(&remote_settings)?;
                c.downloaded += 1;
            } else if merged_sig != remote_sig && merged_sig == local_sig {
                let mut to_upload = local_settings.clone();
                stamp_settings(&mut to_upload, device_id, &now_iso);
                upload(opts, c, "shared-settings.json", &serde_json::to_string(&to_upload).unwrap())?;
                storage.write_shared_settings(&to_upload)?;
            }
        }
    } else {
        let mut to_upload = local_settings.clone();
        stamp_settings(&mut to_upload, device_id, &now_iso);
        upload(opts, c, "shared-settings.json", &serde_json::to_string(&to_upload).unwrap())?;
        storage.write_shared_settings(&to_upload)?;
    }

    // ---- ledgers: union of remote files and local months ----
    let mut months: BTreeSet<(i64, u32)> = BTreeSet::new();
    for file in &remote_files {
        if let Some(ym) = parse_ledger_file_name(file) {
            months.insert(ym);
        }
    }
    for ym in storage.list_ledger_months() {
        months.insert(ym);
    }
    let (cy, cm, _) = today_shanghai();
    months.insert((cy, cm));

    for (year, month) in months {
        let file_name = MonthlyLedger::file_name(year, month);
        let local_ledger = normalize_ledger(storage.read_ledger(year, month)?);
        let has_local = !local_ledger.trips.is_empty();

        if remote_set.contains(file_name.as_str()) {
            let content = download(opts, &file_name)?;
            let parsed: Value = serde_json::from_str(&content)
                .map_err(|_| format!("下载 {file_name} 失败：JSON 解析错误"))?;
            if !parsed.get("trips").map(|t| t.is_array()).unwrap_or(false) {
                return Err(format!("下载 {file_name} 失败：trips 不是数组"));
            }
            let mut remote_ledger: MonthlyLedger = serde_json::from_value(parsed)
                .map_err(|e| format!("下载 {file_name} 失败：{e}"))?;
            remote_ledger.year = year;
            remote_ledger.month = month;
            let remote_ledger = normalize_ledger(remote_ledger);

            let merged_ledger = merge_ledger(&local_ledger, &remote_ledger);
            let local_sig = ledger_signature(&local_ledger);
            let remote_sig = ledger_signature(&remote_ledger);
            let merged_sig = ledger_signature(&merged_ledger);

            if merged_sig != local_sig && merged_sig == remote_sig {
                storage.write_ledger(&remote_ledger)?;
                c.downloaded += 1;
            } else if merged_sig != remote_sig && merged_sig == local_sig {
                let mut to_upload = local_ledger.clone();
                stamp_ledger(&mut to_upload, device_id, &now_iso);
                upload(opts, c, &file_name, &serde_json::to_string(&to_upload).unwrap())?;
            } else if merged_sig != local_sig && merged_sig != remote_sig {
                let mut merged_stamped = merged_ledger;
                stamp_ledger(&mut merged_stamped, device_id, &now_iso);
                storage.write_ledger(&merged_stamped)?;
                upload(opts, c, &file_name, &serde_json::to_string(&merged_stamped).unwrap())?;
                c.merged += 1;
            }
        } else if has_local {
            let mut to_upload = local_ledger.clone();
            stamp_ledger(&mut to_upload, device_id, &now_iso);
            upload(opts, c, &file_name, &serde_json::to_string(&to_upload).unwrap())?;
        }
    }

    // Record sync time WITHOUT touching updatedAt (LWW pollution guard).
    let mut updated = storage.read_shared_settings()?;
    updated.last_sync_time = now_iso;
    storage.write_shared_settings(&updated)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn signature_includes_route_rates() {
        let a = SharedSettings::default();
        let mut b = a.clone();
        let mut by_route = BTreeMap::new();
        by_route.insert("昆明→广东".to_string(), 0.9);
        let mut outer = BTreeMap::new();
        outer.insert("2026".to_string(), by_route);
        b.fazhan_revenue_rate_by_year_and_route = Some(outer);
        assert_ne!(settings_signature(&a), settings_signature(&b));
        // order-insensitive for vehicles
        let mut c = a.clone();
        c.vehicles.reverse();
        assert_eq!(settings_signature(&a), settings_signature(&c));
    }
}
