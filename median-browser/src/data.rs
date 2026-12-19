//! Persistent data: one JSON file in %LOCALAPPDATA%\MedianBrowser
//! (private mode: temp folder). Passwords and the WebDAV password are
//! stored DPAPI-encrypted (base64) inside it, never in plain text.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub added: u64,
    /// Folder path like "书签栏/子夹" (empty = root). Kept on import/export.
    #[serde(default)]
    pub folder: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct HistoryItem {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub time: u64,
    /// Visit count for this URL (v1.2.0; old records default to 1).
    #[serde(default)]
    pub count: u32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Shortcut {
    pub name: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct UserScript {
    pub name: String,
    pub matches: Vec<String>,
    pub code: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub updated: u64,
    /// GM values: JSON object serialized as string.
    #[serde(default)]
    pub values: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Subscription {
    pub name: String,
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Rule text lives in <data dir>/subscriptions/<name>.txt,
    /// not in data.json (keeps per-navigation saves small).
    #[serde(skip)]
    pub rules_text: String,
    #[serde(default)]
    pub updated: u64,
    #[serde(default)]
    pub rule_count: usize,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct DownloadRec {
    pub id: u64,
    pub url: String,
    pub path: String,
    pub total: i64,
    pub received: i64,
    pub state: String, // 进行中/已暂停/已完成/已取消/已中断
    #[serde(default)]
    pub time: u64,
    /// Current speed bytes/sec while downloading (v1.2.0).
    #[serde(default)]
    pub speed: i64,
    /// True when handled by the multi-thread segment downloader.
    #[serde(default)]
    pub multithread: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub engine: String,
    pub adblock: bool,
    pub download_dir: String,
    pub homepage: String, // "home" or a URL
    pub restore_tabs: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// Sidebar width px, drag-adjustable (v1.2.0, default 170).
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: i32,
    /// Ask where to save on every download (v1.2.0).
    #[serde(default)]
    pub download_ask: bool,
    /// Multi-thread segment download acceleration (v1.2.0, default on).
    #[serde(default = "default_true")]
    pub download_multithread: bool,
    /// Memory: suspend inactive background tabs (default on).
    #[serde(default = "default_true")]
    pub suspend_enabled: bool,
    /// Idle minutes before a background tab is suspended (1/5/15/30).
    #[serde(default = "default_suspend_minutes")]
    pub suspend_minutes: u32,
    /// Memory: cap WebView2 renderer processes via browser arguments
    /// (default on; takes effect on next launch).
    #[serde(default = "default_true")]
    pub limit_renderer: bool,
    /// Theme color / primary color, "#rrggbb" (v1.1.0 换肤).
    #[serde(default = "default_theme_color")]
    pub theme_color: String,
    /// Webpage translation engine: "bing" (default, domestic-verified),
    /// "edge" (backup), "google" (proxy only).
    #[serde(default = "default_translate_engine")]
    pub translate_engine: String,
    /// Translation target language code, e.g. "zh-Hans".
    #[serde(default = "default_translate_target")]
    pub translate_target: String,
    /// Performance: warm up WebView2 environment right after the window
    /// shows (default on).
    #[serde(default = "default_true")]
    pub perf_preheat: bool,
    /// Performance: lazy-load images on web pages (default on).
    #[serde(default = "default_true")]
    pub perf_lazy_images: bool,
    /// Performance: clear WebView2 cache folders on exit, data kept
    /// (default on).
    #[serde(default = "default_true")]
    pub perf_clear_cache_on_exit: bool,
    /// Mouse gestures on web pages (v1.3.0, default on).
    #[serde(default = "default_true")]
    pub mouse_gestures: bool,
    /// Default-browser first-run prompt already shown (v1.3.0).
    #[serde(default)]
    pub default_prompt_shown: bool,
    /// User chose "never ask" for the default-browser prompt (v1.3.0).
    #[serde(default)]
    pub default_prompt_never: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            engine: "baidu".into(),
            adblock: true,
            download_dir: String::new(),
            homepage: "home".into(),
            restore_tabs: false,
            sidebar_collapsed: false,
            sidebar_width: default_sidebar_width(),
            download_ask: false,
            download_multithread: true,
            suspend_enabled: true,
            suspend_minutes: 5,
            limit_renderer: true,
            theme_color: default_theme_color(),
            translate_engine: default_translate_engine(),
            translate_target: default_translate_target(),
            perf_preheat: true,
            perf_lazy_images: true,
            perf_clear_cache_on_exit: true,
            mouse_gestures: true,
            default_prompt_shown: false,
            default_prompt_never: false,
        }
    }
}

fn default_sidebar_width() -> i32 {
    170
}

fn default_suspend_minutes() -> u32 {
    5
}

fn default_theme_color() -> String {
    "#2f7de1".into()
}

fn default_translate_engine() -> String {
    "bing".into()
}

fn default_translate_target() -> String {
    "zh-Hans".into()
}

/// OneTab: a group of tabs collected at one moment.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct OneTabItem {
    pub title: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct OneTabGroup {
    /// Unix seconds when the group was collected.
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub items: Vec<OneTabItem>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct WebDavCfg {
    pub server: String,
    pub dir: String,
    pub user: String,
    /// DPAPI-encrypted password, base64. Plain only if DPAPI unavailable
    /// (prefixed "plain:" so it is never mistaken for ciphertext).
    pub pass_enc: String,
    #[serde(default)]
    pub last_sync: u64,
    /// Auto sync on startup and after data changes (default on;
    /// only acts once server/account/password are filled in).
    #[serde(default = "default_true")]
    pub auto_sync: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Store {
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub history: Vec<HistoryItem>,
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
    #[serde(default)]
    pub scripts: Vec<UserScript>,
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    #[serde(default)]
    pub custom_rules: String,
    /// Hosts where adblock is disabled by the user.
    #[serde(default)]
    pub adblock_off_sites: Vec<String>,
    #[serde(default)]
    pub downloads: Vec<DownloadRec>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub webdav: WebDavCfg,
    /// Whole password vault JSON, DPAPI-encrypted base64.
    #[serde(default)]
    pub vault_enc: String,
    #[serde(default)]
    pub last_tabs: Vec<String>,
    #[serde(default)]
    pub next_download_id: u64,
    /// OneTab collected groups, oldest first.
    #[serde(default)]
    pub onetab: Vec<OneTabGroup>,
    /// Sites where the user chose "never save password" (v1.2.0).
    #[serde(default)]
    pub pw_never_sites: Vec<String>,
    /// User-defined bookmark group names (v1.2.0).
    #[serde(default)]
    pub bookmark_groups: Vec<String>,
    /// Undo snapshot for one-click bookmark grouping: (url, old folder).
    #[serde(default)]
    pub bookmark_group_undo: Vec<(String, String)>,
}

impl Default for Store {
    fn default() -> Self {
        Store {
            bookmarks: Vec::new(),
            history: Vec::new(),
            shortcuts: vec![
                Shortcut { name: "Google".into(), url: "https://www.google.com/".into() },
                Shortcut { name: "百度".into(), url: "https://www.baidu.com/".into() },
                Shortcut { name: "B站".into(), url: "https://www.bilibili.com/".into() },
                Shortcut { name: "知乎".into(), url: "https://www.zhihu.com/".into() },
                Shortcut { name: "微博".into(), url: "https://weibo.com/".into() },
                Shortcut { name: "淘宝".into(), url: "https://www.taobao.com/".into() },
                Shortcut { name: "京东".into(), url: "https://www.jd.com/".into() },
                Shortcut { name: "GitHub".into(), url: "https://github.com/".into() },
            ],
            scripts: Vec::new(),
            subscriptions: vec![Subscription {
                name: "EasyList China（可选订阅）".into(),
                url: "https://easylist-downloads.adblockplus.org/easylistchina.txt".into(),
                enabled: false,
                rules_text: String::new(),
                updated: 0,
                rule_count: 0,
            }],
            custom_rules: String::new(),
            adblock_off_sites: Vec::new(),
            downloads: Vec::new(),
            settings: Settings::default(),
            webdav: WebDavCfg {
                server: "https://dav.jianguoyun.com/dav".into(),
                dir: "MedianBrowser".into(),
                user: String::new(),
                pass_enc: String::new(),
                last_sync: 0,
                auto_sync: true,
            },
            vault_enc: String::new(),
            last_tabs: Vec::new(),
            next_download_id: 1,
            onetab: Vec::new(),
            pw_never_sites: Vec::new(),
            bookmark_groups: Vec::new(),
            bookmark_group_undo: Vec::new(),
        }
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// System data directory: %LOCALAPPDATA%\MedianBrowser. Nothing is
/// created beside the exe any more (user decision 2026-12-19).
pub fn system_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("MedianBrowser")
}

/// Legacy locations used before the move: MedianBrowser.data beside the
/// exe, or %LOCALAPPDATA%\MedianBrowser.data (old not-writable fallback).
fn legacy_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("MedianBrowser.data"));
        }
    }
    if let Ok(base) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(base).join("MedianBrowser.data"));
    }
    dirs
}

/// Migrate only when the system dir has no data yet and a legacy dir does.
pub fn should_migrate(system_has_data: bool, legacy_has_data: bool) -> bool {
    !system_has_data && legacy_has_data
}

/// Recursively copy src into dst, never overwriting existing files.
/// Returns (files copied, files failed).
pub fn copy_dir_missing(src: &std::path::Path, dst: &std::path::Path) -> (usize, usize) {
    let (mut copied, mut failed) = (0usize, 0usize);
    if std::fs::create_dir_all(dst).is_err() {
        return (0, 1);
    }
    let entries = match std::fs::read_dir(src) {
        Ok(e) => e,
        Err(_) => return (0, 1),
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        match entry.file_type() {
            Ok(t) if t.is_dir() => {
                let (c, f) = copy_dir_missing(&from, &to);
                copied += c;
                failed += f;
            }
            Ok(_) => {
                if to.exists() {
                    continue;
                }
                match std::fs::copy(&from, &to) {
                    Ok(_) => copied += 1,
                    Err(_) => failed += 1,
                }
            }
            Err(_) => failed += 1,
        }
    }
    (copied, failed)
}

/// Data directory plus an optional migration note for the log.
/// First run after the move: if a legacy MedianBrowser.data holds data
/// and the system dir does not, copy it over (legacy folder is kept,
/// the user deletes it manually; from then on only the system dir is used).
pub fn data_dir(private: bool) -> (PathBuf, Option<String>) {
    if private {
        // Unique per launch (pid + timestamp) so a crashed earlier
        // incognito profile is never reused; deleted on window close.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir()
            .join(format!("MedianBrowserPrivate-{}-{stamp}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        return (dir, None);
    }
    let dir = system_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let system_has_data = dir.join("data.json").exists();
    let mut note = None;
    for legacy in legacy_data_dirs() {
        if legacy == dir {
            continue;
        }
        let legacy_has_data = legacy.join("data.json").exists();
        if should_migrate(system_has_data, legacy_has_data) {
            let (copied, failed) = copy_dir_missing(&legacy, &dir);
            note = Some(format!(
                "data: migrated {copied} files ({failed} failed) from legacy {} to {}; legacy folder kept, delete it manually",
                legacy.display(),
                dir.display()
            ));
            break;
        }
    }
    (dir, note)
}

impl Store {
    pub fn load(dir: &PathBuf) -> Store {
        let path = dir.join("data.json");
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(store) = serde_json::from_str::<Store>(&text) {
                return store;
            }
            // Corrupt file: keep a copy, start fresh (never silently lose).
            let _ = std::fs::copy(&path, dir.join("data.json.bak"));
        }
        Store::default()
    }
    pub fn save(&self, dir: &PathBuf) {
        if let Ok(text) = serde_json::to_string(self) {
            let tmp = dir.join("data.json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join("data.json"));
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct VaultEntry {
    pub site: String,
    pub user: String,
    pub pass: String,
    #[serde(default)]
    pub note: String,
    /// Last fill/save time, for multi-account ordering (v1.2.0).
    #[serde(default)]
    pub last_used: u64,
}
