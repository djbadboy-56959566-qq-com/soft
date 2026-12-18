//! Local storage, same file layout as the legacy mobile app:
//! `<data>/ledger-data/{local-config,shared-settings,recent-plates}.json`
//! and `ledger-YYYY-MM.json` per month. Writes are atomic (tmp + .bak
//! rotation + rename); corrupt JSON is quarantined, never silently wiped.
//! The WebDAV password and deviceId live in a separate credentials file
//! (legacy used SecureStore) and never inside local-config.json.

use crate::models::*;
use crate::timeutil::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Credentials {
    #[serde(default)]
    webdav_password: String,
    #[serde(default)]
    device_id: String,
}

pub struct Storage {
    dir: PathBuf,
}

impl Storage {
    pub fn new(app_data_dir: PathBuf) -> Self {
        Storage {
            dir: app_data_dir.join("ledger-data"),
        }
    }

    fn ensure_dir(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("创建数据目录失败：{e}"))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Atomic write: tmp file, rotate current to .bak, rename into place.
    fn write_raw(&self, name: &str, content: &str) -> Result<(), String> {
        self.ensure_dir()?;
        let path = self.path(name);
        let tmp = self.path(&format!("{name}.tmp-{}", new_id()));
        let bak = self.path(&format!("{name}.bak"));
        fs::write(&tmp, content).map_err(|e| format!("写入 {name} 失败：{e}"))?;
        let mut rotated = false;
        if path.exists() {
            let _ = fs::remove_file(&bak);
            if fs::rename(&path, &bak).is_ok() {
                rotated = true;
            }
        }
        match fs::rename(&tmp, &path) {
            Ok(()) => Ok(()),
            Err(e) => {
                if rotated && !path.exists() {
                    let _ = fs::rename(&bak, &path);
                }
                let _ = fs::remove_file(&tmp);
                Err(format!("写入 {name} 失败：{e}"))
            }
        }
    }

    fn read_raw(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.path(name)).ok()
    }

    fn quarantine(&self, name: &str) {
        let stamp = now_ms();
        let _ = fs::rename(
            self.path(name),
            self.path(&format!("{name}.corrupt-{stamp}")),
        );
    }

    /// Read JSON; missing -> write fallback (created=true);
    /// corrupt -> quarantine + fallback (created=true), never panic.
    fn read_json<T>(&self, name: &str, fallback: T) -> Result<(T, bool), String>
    where
        T: Serialize + for<'de> Deserialize<'de> + Clone,
    {
        self.ensure_dir()?;
        match self.read_raw(name) {
            None => {
                self.write_json(name, &fallback)?;
                Ok((fallback, true))
            }
            Some(content) => match serde_json::from_str::<T>(&content) {
                Ok(v) => Ok((v, false)),
                Err(_) => {
                    self.quarantine(name);
                    self.write_json(name, &fallback)?;
                    Ok((fallback, true))
                }
            },
        }
    }

    fn write_json<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let content =
            serde_json::to_string_pretty(value).map_err(|e| format!("序列化 {name} 失败：{e}"))?;
        self.write_raw(name, &content)
    }

    fn read_credentials(&self) -> Credentials {
        self.read_json("credentials.json", Credentials::default())
            .map(|(v, _)| v)
            .unwrap_or_default()
    }

    fn write_credentials(&self, creds: &Credentials) -> Result<(), String> {
        self.write_json("credentials.json", creds)
    }

    pub fn read_local_config(&self) -> Result<LocalConfig, String> {
        let (mut data, _) = self.read_json("local-config.json", LocalConfig::default())?;
        let mut creds = self.read_credentials();
        if data.webdav_password.is_empty() {
            data.webdav_password = creds.webdav_password.clone();
        }
        if data.device_id.is_empty() {
            data.device_id = creds.device_id.clone();
        }
        if data.device_id.is_empty() {
            data.device_id = generate_device_id();
        }
        if creds.device_id != data.device_id || creds.webdav_password != data.webdav_password {
            creds.device_id = data.device_id.clone();
            creds.webdav_password = data.webdav_password.clone();
            self.write_credentials(&creds)?;
        }
        let created = data
            .created_at
            .as_deref()
            .map(to_shanghai_iso)
            .unwrap_or_else(now_shanghai_iso);
        let updated = data
            .updated_at
            .as_deref()
            .map(to_shanghai_iso)
            .unwrap_or_else(|| created.clone());
        let who = short_device_id(&data.device_id);
        data.created_at = Some(created);
        data.updated_at = Some(updated);
        if data.created_by_device_id.is_none() {
            data.created_by_device_id = Some(who.clone());
        }
        if data.updated_by_device_id.is_none() {
            data.updated_by_device_id = Some(who);
        }
        Ok(data)
    }

    pub fn write_local_config(&self, data: &LocalConfig) -> Result<(), String> {
        let creds = Credentials {
            webdav_password: data.webdav_password.clone(),
            device_id: data.device_id.clone(),
        };
        self.write_credentials(&creds)?;
        let mut sanitized = data.clone();
        sanitized.webdav_password = String::new();
        self.write_json("local-config.json", &sanitized)
    }

    pub fn read_shared_settings(&self) -> Result<SharedSettings, String> {
        let (value, created) =
            self.read_json("shared-settings.json", SharedSettings::default())?;
        let normalized = normalize_shared_settings(value);
        if !created {
            return Ok(normalized);
        }
        let config = self.read_local_config()?;
        let now = now_shanghai_iso();
        let who = short_device_id(&config.device_id);
        let mut next = normalized;
        next.created_at = Some(now.clone());
        next.updated_at = Some(now);
        next.created_by_device_id = Some(who.clone());
        next.updated_by_device_id = Some(who);
        self.write_json("shared-settings.json", &next)?;
        Ok(next)
    }

    pub fn write_shared_settings(&self, data: &SharedSettings) -> Result<(), String> {
        self.write_json("shared-settings.json", data)
    }

    pub fn read_ledger(&self, year: i64, month: u32) -> Result<MonthlyLedger, String> {
        let name = MonthlyLedger::file_name(year, month);
        let (value, created) = self.read_json(&name, MonthlyLedger::empty(year, month))?;
        if !created {
            let mut v = value;
            v.year = year;
            v.month = month;
            return Ok(v);
        }
        let config = self.read_local_config()?;
        let now = now_shanghai_iso();
        let who = short_device_id(&config.device_id);
        let mut next = value;
        next.created_at = Some(now.clone());
        next.updated_at = Some(now);
        next.created_by_device_id = Some(who.clone());
        next.updated_by_device_id = Some(who);
        self.write_json(&name, &next)?;
        Ok(next)
    }

    pub fn write_ledger(&self, ledger: &MonthlyLedger) -> Result<(), String> {
        self.write_json(
            &MonthlyLedger::file_name(ledger.year, ledger.month),
            ledger,
        )
    }

    pub fn list_ledger_months(&self) -> Vec<(i64, u32)> {
        let mut months = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if let Some((y, m)) = parse_ledger_file_name(&name) {
                    months.push((y, m));
                }
            }
        }
        months.sort();
        months.dedup();
        months
    }

    pub fn read_recent_plates(&self) -> Vec<String> {
        self.read_json::<Vec<String>>("recent-plates.json", Vec::new())
            .map(|(v, _)| v)
            .unwrap_or_default()
    }

    pub fn write_recent_plates(&self, plates: &[String]) -> Result<(), String> {
        self.write_json("recent-plates.json", &plates)
    }

    /// Clear all local data but keep deviceId (legacy reset behaviour).
    pub fn reset_local_data(&self) -> Result<(), String> {
        let creds = self.read_credentials();
        if self.dir.exists() {
            fs::remove_dir_all(&self.dir).map_err(|e| format!("清空本地数据失败：{e}"))?;
        }
        self.ensure_dir()?;
        self.write_credentials(&Credentials {
            webdav_password: String::new(),
            device_id: creds.device_id,
        })
    }
}

pub fn parse_ledger_file_name(name: &str) -> Option<(i64, u32)> {
    // ledger-YYYY-MM.json
    let inner = name.strip_prefix("ledger-")?.strip_suffix(".json")?;
    let (y, m) = inner.split_once('-')?;
    if y.len() != 4 || m.len() != 2 {
        return None;
    }
    let year: i64 = y.parse().ok()?;
    let month: u32 = m.parse().ok()?;
    if (1..=12).contains(&month) {
        Some((year, month))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_storage(tag: &str) -> Storage {
        let dir = std::env::temp_dir().join(format!("ledger-test-{tag}-{}", new_id()));
        Storage::new(dir)
    }

    #[test]
    fn atomic_write_and_corrupt_quarantine() {
        let st = temp_storage("atomic");
        let mut settings = SharedSettings::default();
        settings.station_name = "昆明站".into();
        st.write_shared_settings(&settings).unwrap();
        assert_eq!(st.read_shared_settings().unwrap().station_name, "昆明站");
        // corrupt the file: read must quarantine and fall back, not panic
        fs::write(st.path("shared-settings.json"), "{broken").unwrap();
        let recovered = st.read_shared_settings().unwrap();
        assert_eq!(recovered.station_name, ""); // 默认空，不写死站点名
        let names: Vec<String> = fs::read_dir(&st.dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(names.iter().any(|n| n.contains(".corrupt-")), "{names:?}");
    }

    #[test]
    fn password_not_in_local_config_file() {
        let st = temp_storage("creds");
        let mut config = st.read_local_config().unwrap();
        config.webdav_user = "a@b.com".into();
        config.webdav_password = "secret-pw".into();
        st.write_local_config(&config).unwrap();
        let raw = fs::read_to_string(st.path("local-config.json")).unwrap();
        assert!(!raw.contains("secret-pw"));
        assert_eq!(st.read_local_config().unwrap().webdav_password, "secret-pw");
    }

    #[test]
    fn ledger_month_listing() {
        let st = temp_storage("months");
        st.write_ledger(&MonthlyLedger::empty(2024, 3)).unwrap();
        st.write_ledger(&MonthlyLedger::empty(2026, 12)).unwrap();
        assert_eq!(st.list_ledger_months(), vec![(2024, 3), (2026, 12)]);
    }
}
