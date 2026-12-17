//! Backup payload, ported from packages/core/src/usecases/backup.ts:
//! all ledgers + shared settings, password NEVER included, restore
//! validates everything before writing and preserves device identity.

use crate::ledger::normalize_ledger;
use crate::models::*;
use crate::storage::Storage;
use crate::timeutil::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupData {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_config: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_settings: Option<SharedSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledgers: Option<Vec<MonthlyLedger>>,
}

/// Desktop-compatible name: backup-YYYY-MM-DD-HH-mm-ss.json (UTC).
pub fn format_backup_name() -> String {
    format!("backup-{}.json", format_utc_backup_stamp(now_ms()))
}

/// Parse both desktop and legacy mobile backup names to epoch ms.
pub fn parse_backup_time_ms(name: &str) -> i64 {
    let stamp = name
        .strip_prefix("backup-")
        .unwrap_or(name)
        .strip_suffix(".json")
        .unwrap_or(name);
    let parts: Vec<&str> = stamp.split('-').collect();
    // desktop: YYYY-MM-DD-HH-mm-ss
    if parts.len() == 6 && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit())) {
        let n: Vec<i64> = parts.iter().map(|p| p.parse().unwrap_or(0)).collect();
        return utc_ms(n[0], n[1] as u32, n[2] as u32, n[3], n[4], n[5], 0);
    }
    // legacy: YYYY-MM-DDTHH-mm-ss.sssZ
    if let Some((date, time)) = stamp.split_once('T') {
        let d: Vec<&str> = date.split('-').collect();
        let t: Vec<&str> = time.trim_end_matches('Z').split('-').collect();
        if d.len() == 3 && t.len() == 3 {
            let sec_parts: Vec<&str> = t[2].split('.').collect();
            let milli: i64 = sec_parts
                .get(1)
                .map(|f| {
                    let mut v: i64 = f.parse().unwrap_or(0);
                    for _ in f.len()..3 {
                        v *= 10;
                    }
                    v
                })
                .unwrap_or(0);
            return utc_ms(
                d[0].parse().unwrap_or(0),
                d[1].parse().unwrap_or(0),
                d[2].parse().unwrap_or(0),
                t[0].parse().unwrap_or(0),
                t[1].parse().unwrap_or(0),
                sec_parts[0].parse().unwrap_or(0),
                milli,
            );
        }
    }
    0
}

pub fn build_backup_data(
    local_config: &LocalConfig,
    shared_settings: &SharedSettings,
    ledgers: Vec<MonthlyLedger>,
) -> BackupData {
    let mut safe = serde_json::to_value(local_config).unwrap_or(Value::Null);
    if let Value::Object(map) = &mut safe {
        map.remove("webdavPassword");
    }
    BackupData {
        version: "2.0".to_string(),
        created_at: now_shanghai_iso(),
        local_config: Some(safe),
        shared_settings: Some(shared_settings.clone()),
        ledgers: Some(ledgers),
    }
}

pub fn collect_local_ledgers(storage: &Storage) -> Result<Vec<MonthlyLedger>, String> {
    let mut ledgers = Vec::new();
    for (year, month) in storage.list_ledger_months() {
        let ledger = normalize_ledger(storage.read_ledger(year, month)?);
        if !ledger.trips.is_empty() {
            ledgers.push(ledger);
        }
    }
    Ok(ledgers)
}

fn validate(data: &BackupData) -> Result<(), String> {
    if let Some(ledgers) = &data.ledgers {
        for ledger in ledgers {
            if !(1..=12).contains(&ledger.month) {
                return Err(format!(
                    "备份账本损坏：ledger-{}-{}",
                    ledger.year, ledger.month
                ));
            }
        }
    }
    let empty = data.shared_settings.is_none()
        && data.ledgers.as_ref().map(|l| l.is_empty()).unwrap_or(true)
        && data.local_config.is_none();
    if empty {
        return Err("备份为空，没有可恢复的数据".to_string());
    }
    Ok(())
}

/// Restore into storage; returns (ledger months, live trip count).
pub fn apply_backup_data(
    storage: &Storage,
    raw: &str,
    device_id: &str,
) -> Result<(usize, usize), String> {
    let data: BackupData =
        serde_json::from_str(raw).map_err(|_| "备份内容不是有效对象".to_string())?;
    validate(&data)?;
    let current = storage.read_local_config()?;
    let who = if device_id.is_empty() {
        current.device_id.clone()
    } else {
        device_id.to_string()
    };

    let ledgers: Vec<MonthlyLedger> = data
        .ledgers
        .unwrap_or_default()
        .into_iter()
        .map(normalize_ledger)
        .collect();
    let mut trip_count = 0;
    for ledger in &ledgers {
        let mut stamped = ledger.clone();
        stamp_file_meta(&mut stamped.created_at, &mut stamped.updated_at,
                        &mut stamped.created_by_device_id, &mut stamped.updated_by_device_id, &who);
        storage.write_ledger(&stamped)?;
        trip_count += ledger.trips.iter().filter(|t| !t.deleted()).count();
    }

    if let Some(settings) = data.shared_settings {
        // defaults underneath, backup values on top (legacy merge)
        let base = serde_json::to_value(SharedSettings::default()).unwrap();
        let over = serde_json::to_value(&settings).unwrap();
        let merged_value = merge_json(base, over);
        let mut merged: SharedSettings = serde_json::from_value(merged_value)
            .map_err(|e| format!("备份 sharedSettings 字段损坏：{e}"))?;
        merged = normalize_shared_settings(merged);
        stamp_file_meta(&mut merged.created_at, &mut merged.updated_at,
                        &mut merged.created_by_device_id, &mut merged.updated_by_device_id, &who);
        storage.write_shared_settings(&merged)?;
    }

    if let Some(config_value) = data.local_config {
        let base = serde_json::to_value(LocalConfig::default()).unwrap();
        let current_value = serde_json::to_value(&current).unwrap();
        let merged_value = merge_json(merge_json(base, current_value), config_value);
        let mut merged: LocalConfig = serde_json::from_value(merged_value)
            .map_err(|e| format!("备份 localConfig 字段损坏：{e}"))?;
        merged.device_id = current.device_id.clone();
        merged.webdav_password = current.webdav_password.clone();
        stamp_file_meta(&mut merged.created_at, &mut merged.updated_at,
                        &mut merged.created_by_device_id, &mut merged.updated_by_device_id, &who);
        storage.write_local_config(&merged)?;
    }

    Ok((ledgers.len(), trip_count))
}

pub fn stamp_file_meta(
    created_at: &mut Option<String>,
    updated_at: &mut Option<String>,
    created_by: &mut Option<String>,
    updated_by: &mut Option<String>,
    device_id: &str,
) {
    let now = now_shanghai_iso();
    let who = short_device_id(device_id);
    *created_at = Some(
        created_at
            .as_deref()
            .map(to_shanghai_iso)
            .unwrap_or_else(|| now.clone()),
    );
    if created_by.is_none() {
        *created_by = Some(who.clone());
    } else {
        *created_by = created_by.as_deref().map(short_device_id);
    }
    *updated_at = Some(now);
    *updated_by = Some(who);
}

pub fn merge_json(base: Value, over: Value) -> Value {
    match (base, over) {
        (Value::Object(mut b), Value::Object(o)) => {
            for (k, v) in o {
                b.insert(k, v);
            }
            Value::Object(b)
        }
        (_, over) => over,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_name_roundtrip_both_formats() {
        let name = format_backup_name();
        assert!(name.starts_with("backup-") && name.ends_with(".json"));
        assert!(parse_backup_time_ms(&name) > 0);
        let desktop = parse_backup_time_ms("backup-2026-12-16-04-00-00.json");
        let legacy = parse_backup_time_ms("backup-2026-12-16T04-00-00.000Z.json");
        assert_eq!(desktop, legacy);
        assert_eq!(parse_backup_time_ms("junk"), 0);
    }

    #[test]
    fn backup_strips_password() {
        let mut config = LocalConfig::default();
        config.webdav_password = "topsecret".into();
        let data = build_backup_data(&config, &SharedSettings::default(), vec![]);
        let json = serde_json::to_string(&data).unwrap();
        assert!(!json.contains("topsecret"));
        assert!(!json.contains("webdavPassword"));
    }
}
