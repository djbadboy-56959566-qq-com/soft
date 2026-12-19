//! Data models byte-compatible with the legacy app
//! (packages/core/src/types.ts + defaults.ts). Unknown fields are preserved
//! via `extra` flatten maps so old/new data round-trips losslessly.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub type Extra = Map<String, Value>;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub departure_station: String,
    #[serde(default)]
    pub arrival_station: String,
    #[serde(default)]
    pub vehicle: String,
    #[serde(default)]
    pub plate: String,
    #[serde(default)]
    pub arrival_income: f64,
    #[serde(default)]
    pub departure_cash: f64,
    #[serde(default)]
    pub freight: f64,
    /// 临时加价（超重/临时加运费），旧数据无此字段默认 0。
    #[serde(default)]
    pub temp_surcharge: f64,
    #[serde(default)]
    pub in_kind_compensation: f64,
    #[serde(default)]
    pub compensation: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_compensation: Option<String>,
    #[serde(default)]
    pub initial_calc: f64,
    #[serde(default)]
    pub tonnage: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_deleted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Trip {
    pub fn deleted(&self) -> bool {
        self.is_deleted.unwrap_or(false)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Station {
    pub id: String,
    pub name: String,
    #[serde(default = "default_station_status")]
    pub status: String,
    #[serde(flatten)]
    pub extra: Extra,
}

fn default_station_status() -> String {
    "运行中".to_string()
}

/// 固定线路（设置-线路维护，录入默认与仪表盘筛选共用）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FixedRoute {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub departure_station: String,
    #[serde(default)]
    pub arrival_station: String,
    #[serde(flatten)]
    pub extra: Extra,
}

/// 每个 WebDAV 服务器独立保存的账号（2026-12-18 用户定第19条）：
/// 切换服务器显示各自账号密码，没填过为空，不串。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebdavProfile {
    #[serde(default)]
    pub webdav_url: String,
    #[serde(default)]
    pub webdav_user: String,
    #[serde(default)]
    pub webdav_password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webdav_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalConfig {
    #[serde(default = "default_webdav_url")]
    pub webdav_url: String,
    #[serde(default)]
    pub webdav_user: String,
    #[serde(default)]
    pub webdav_password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webdav_dir: Option<String>,
    /// 各服务器独立账号：jianguoyun / infinicloud / custom。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub webdav_profiles: BTreeMap<String, WebdavProfile>,
    #[serde(default = "default_true")]
    pub auto_sync: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_entry_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_entry_departure_station: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_entry_arrival_station: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_seen_onboarding: Option<bool>,
    /// 主题色 Theme Color（#rrggbb），None 用默认蓝。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_color: Option<String>,
    /// 终端编号 dj56v01/v02…，连云端后按接入顺序分配。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android_version: Option<String>,
    /// 在线更新加速源（前缀模板列表），None 用内置多源。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_sources: Option<Vec<String>>,
    /// 新设备首连云端设置弹窗是否已问过。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_settings_prompted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by_device_id: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

fn default_true() -> bool {
    true
}
fn default_theme() -> String {
    "light".to_string()
}
pub fn default_webdav_url() -> String {
    "https://dav.jianguoyun.com/dav/".to_string()
}
pub const DEFAULT_WEBDAV_DIR: &str = "56";
/// 旧版默认目录；新目录为空时自动从旧目录迁移数据，避免旧云端数据看不见。
pub const LEGACY_WEBDAV_DIR: &str = "logistics_station_ledger";

impl Default for LocalConfig {
    fn default() -> Self {
        LocalConfig {
            webdav_url: default_webdav_url(),
            webdav_user: String::new(),
            webdav_password: String::new(),
            webdav_dir: Some(DEFAULT_WEBDAV_DIR.to_string()),
            webdav_profiles: BTreeMap::new(),
            auto_sync: true,
            theme: default_theme(),
            device_id: String::new(),
            last_entry_date: None,
            last_entry_departure_station: None,
            last_entry_arrival_station: None,
            has_seen_onboarding: None,
            theme_color: None,
            terminal_id: None,
            device_model: None,
            android_version: None,
            update_sources: None,
            cloud_settings_prompted: None,
            created_at: None,
            updated_at: None,
            created_by_device_id: None,
            updated_by_device_id: None,
            extra: Extra::new(),
        }
    }
}

pub const WEBDAV_JIANGUOYUN_URL: &str = "https://dav.jianguoyun.com/dav/";
pub const WEBDAV_INFINICLOUD_URL: &str = "https://dav.infini-cloud.net/dav/";
pub fn webdav_server_key(url: &str) -> &'static str {
    match url.trim() {
        WEBDAV_JIANGUOYUN_URL => "jianguoyun",
        WEBDAV_INFINICLOUD_URL => "infinicloud",
        _ => "custom",
    }
}

impl LocalConfig {
    /// 把当前顶层 WebDAV 字段存进对应服务器档案，并保证档案存在（旧数据迁移）。
    pub fn ensure_webdav_profiles(&mut self) {
        let key = webdav_server_key(&self.webdav_url).to_string();
        let cur = WebdavProfile {
            webdav_url: self.webdav_url.clone(),
            webdav_user: self.webdav_user.clone(),
            webdav_password: self.webdav_password.clone(),
            webdav_dir: self.webdav_dir.clone(),
        };
        // 顶层字段是当前生效服务器的配置，始终同步进它的档案（旧数据迁移）。
        self.webdav_profiles.insert(key, cur);
    }
    pub fn configured(&self) -> bool {
        !self.webdav_user.trim().is_empty() && !self.webdav_password.is_empty()
    }
    pub fn dir(&self) -> String {
        let d = self
            .webdav_dir
            .clone()
            .unwrap_or_else(|| DEFAULT_WEBDAV_DIR.to_string());
        let d = d.trim().trim_matches('/').to_string();
        if d.is_empty() {
            DEFAULT_WEBDAV_DIR.to_string()
        } else {
            d
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedSettings {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_station_name")]
    pub station_name: String,
    #[serde(default)]
    pub stations: Vec<Station>,
    #[serde(default)]
    pub vehicles: Vec<String>,
    #[serde(default)]
    pub tonnages: Vec<String>,
    #[serde(default)]
    pub default_vehicle: String,
    #[serde(default)]
    pub default_tonnage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_departure_station: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_arrival_station: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fazhan_revenue_rate_by_year: Option<BTreeMap<String, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fazhan_revenue_rate_by_year_and_route:
        Option<BTreeMap<String, BTreeMap<String, f64>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fazhan_revenue_rate: Option<f64>,
    /// 全局发站占比（0-1），到站自动补满；年度+线路配置优先于它。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fazhan_rate: Option<f64>,
    #[serde(default)]
    pub fixed_routes: Vec<FixedRoute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_route_id: Option<String>,
    #[serde(default)]
    pub last_sync_time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by_device_id: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

fn default_version() -> String {
    "1.0".to_string()
}
fn default_station_name() -> String {
    // 站点名称不写死（2026-12-18 用户定）：默认空，首次打开引导用户填自己的；
    // 已有数据（如昆明）保留不清空。
    String::new()
}

impl Default for SharedSettings {
    fn default() -> Self {
        SharedSettings {
            version: default_version(),
            station_name: default_station_name(),
            // 站点默认空、用户自建（不写死昆明）；已有站点数据保留。
            stations: Vec::new(),
            vehicles: [
                "9.6栏", "9.6柜", "9.6三桥", "12柜", "13.7柜", "13.7宽", "13.7侧",
                "13.7宽.侧", "14宽.侧", "15柜", "15宽.侧", "13.7板", "16板", "17.5板",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            tonnages: ["17T", "27T", "32T", "34T"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            // 默认值空（2026-12-18 用户定）：录入不预填车型/吨位，用户选过后才记默认。
            default_vehicle: String::new(),
            default_tonnage: String::new(),
            default_departure_station: Some(String::new()),
            default_arrival_station: Some(String::new()),
            fazhan_revenue_rate_by_year: Some(BTreeMap::new()),
            fazhan_revenue_rate_by_year_and_route: Some(BTreeMap::new()),
            fazhan_revenue_rate: None,
            fazhan_rate: None,
            fixed_routes: Vec::new(),
            default_route_id: None,
            last_sync_time: String::new(),
            created_at: None,
            updated_at: None,
            created_by_device_id: None,
            updated_by_device_id: None,
            extra: Extra::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyLedger {
    #[serde(default = "default_version")]
    pub version: String,
    pub year: i64,
    pub month: u32,
    #[serde(default)]
    pub trips: Vec<Trip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by_device_id: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl MonthlyLedger {
    pub fn empty(year: i64, month: u32) -> Self {
        MonthlyLedger {
            version: default_version(),
            year,
            month,
            trips: Vec::new(),
            created_at: None,
            updated_at: None,
            created_by_device_id: None,
            updated_by_device_id: None,
            extra: Extra::new(),
        }
    }
    pub fn file_name(year: i64, month: u32) -> String {
        format!("ledger-{year}-{month:02}.json")
    }
}

/// Legacy normalizeSharedSettings: ensure rate maps exist; fold the old
/// scalar fazhanRevenueRate into the current year and drop it.
pub fn normalize_shared_settings(mut s: SharedSettings) -> SharedSettings {
    if s.fazhan_revenue_rate_by_year.is_none() {
        s.fazhan_revenue_rate_by_year = Some(BTreeMap::new());
    }
    if let Some(rate) = s.fazhan_revenue_rate.take() {
        if rate.is_finite() {
            let (y, _, _) = crate::timeutil::today_shanghai();
            s.fazhan_revenue_rate_by_year
                .get_or_insert_with(BTreeMap::new)
                .entry(y.to_string())
                .or_insert(rate);
        }
    }
    s
}

/// nanoid-compatible id (21 chars, URL-safe alphabet), seeded from time,
/// pid and a counter through xorshift — uniqueness, not secrecy.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    const ALPHABET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
    let mut state = (crate::timeutil::now_ms() as u64)
        ^ ((std::process::id() as u64) << 32)
        ^ COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    if state == 0 {
        state = 0x2545_F491_4F6C_DD1D;
    }
    let mut out = String::with_capacity(21);
    for _ in 0..21 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.push(ALPHABET[(state % 64) as usize] as char);
    }
    out
}

pub fn generate_device_id() -> String {
    let a = new_id();
    let b = new_id();
    format!(
        "dev_{}_{}{}",
        radix36(crate::timeutil::now_ms() as u64),
        &a[..8],
        &b[..8]
    )
}

fn radix36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize] as char);
        n /= 36;
    }
    out.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_legacy() {
        let s = SharedSettings::default();
        assert_eq!(s.station_name, "");
        assert_eq!(s.stations.len(), 0);
        assert_eq!(s.default_vehicle, "");
        assert_eq!(s.default_tonnage, "");
        assert_eq!(s.vehicles.len(), 14);
        assert_eq!(s.tonnages.len(), 4);
        let c = LocalConfig::default();
        assert_eq!(c.webdav_url, "https://dav.jianguoyun.com/dav/");
        assert_eq!(c.dir(), "56");
    }

    #[test]
    fn trip_roundtrip_preserves_unknown_fields() {
        let raw = r#"{"id":"a1","date":"2026-12-01","departureStation":"昆明","arrivalStation":"广东","vehicle":"9.6柜","plate":"云A12345","arrivalIncome":100,"departureCash":20,"freight":50,"inKindCompensation":0,"compensation":0,"initialCalc":70,"tonnage":"17T","createdAt":"2026-12-01T10:00:00.000+08:00","updatedAt":"2026-12-01T10:00:00.000+08:00","futureField":{"x":1}}"#;
        let trip: Trip = serde_json::from_str(raw).unwrap();
        let out = serde_json::to_string(&trip).unwrap();
        assert!(out.contains("futureField"));
        assert!(out.contains("\"arrivalIncome\":100.0") || out.contains("\"arrivalIncome\":100"));
    }
}
