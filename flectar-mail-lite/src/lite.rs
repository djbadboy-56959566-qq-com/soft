//! Lite's backend: WebDAV sync, Telegram/WeChat push, attachment
//! auto-download and online update, wired to the LiteUi global
//! (ui/lite.slint). Pure decisions live in `flectar_mail_core::lite`;
//! this module owns the network, the files and the UI state.
//!
//! Credentials typed in Settings live in `Settings::lite` on this
//! device. They are stripped from the WebDAV payload, never logged,
//! and only sent to the server they belong to. Account passwords do
//! travel inside the encrypted payload — that is what lets a second
//! device sign in — under the sync password's AES-256-GCM key.

use super::*;
use flectar_mail_core::Core;
use flectar_mail_core::events::CoreEvent;
use flectar_mail_core::lite as lite_core;
use flectar_mail_core::models::{
    AccountConfig, LiteSettings, LiteWebdavServer, MailRule, PortableAccountConfig, Settings,
    Snippet,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// The sync file's name under each DAV root.
const SYNC_FILE: &str = "flectar-mail-lite/sync.json";
/// How often local changes are noticed and pushed (the debounce), and
/// the newest remote copy is checked for.
const SYNC_POLL: Duration = Duration::from_secs(60);
/// Every Lite network request gives up after this; a failure never
/// blocks mail sync, which runs on its own tasks.
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Default)]
struct LiteState {
    core: Option<Arc<Core>>,
    runtime: Option<tokio::runtime::Handle>,
    app: Option<slint::Weak<AppWindow>>,
    data_dir: PathBuf,
    /// This device's name in sync envelopes, made once and kept.
    device_id: String,
    /// Stamp of the last state agreed with the servers.
    base: Option<(i64, u64)>,
    /// Hash of the payload at `base`.
    base_hash: String,
    /// When the local payload first differed from `base`.
    local_changed_at: Option<i64>,
    syncing: bool,
    /// Attachment id -> where auto-download put it, for the reader note.
    downloaded: BTreeMap<String, String>,
    /// Messages already pushed/downloaded this run.
    seen_messages: HashSet<i64>,
    /// The update found, if any.
    update: Option<ReleaseInfo>,
    update_busy: bool,
    /// Asset time of the update already installed, so it is not
    /// offered again.
    installed_asset_ms: i64,
}

#[derive(Clone, Debug)]
struct ReleaseInfo {
    version: String,
    page: String,
    asset_name: String,
    asset_url: String,
    asset_updated_ms: i64,
}

/// What survives restarts beside the database: sync agreement,
/// downloaded attachments, installed update. No credentials here.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LiteFileState {
    device_id: String,
    base_at_ms: i64,
    base_version: u64,
    base_hash: String,
    downloaded: BTreeMap<String, String>,
    installed_asset_ms: i64,
}

fn state() -> &'static Mutex<LiteState> {
    static STATE: OnceLock<Mutex<LiteState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(LiteState::default()))
}

fn lock() -> std::sync::MutexGuard<'static, LiteState> {
    state().lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

fn state_file(data_dir: &Path) -> PathBuf {
    data_dir.join("lite-state.json")
}

fn save_file_state() {
    let (path, file) = {
        let state = lock();
        if state.data_dir.as_os_str().is_empty() {
            return;
        }
        (
            state_file(&state.data_dir),
            LiteFileState {
                device_id: state.device_id.clone(),
                base_at_ms: state.base.map_or(0, |(at, _)| at),
                base_version: state.base.map_or(0, |(_, version)| version),
                base_hash: state.base_hash.clone(),
                downloaded: state.downloaded.clone(),
                installed_asset_ms: state.installed_asset_ms,
            },
        )
    };
    if let Ok(json) = serde_json::to_vec(&file) {
        let _ = std::fs::write(path, json);
    }
}

/// Keywords + per-account pin switches the mail list reads while
/// projecting rows (src/mail_view_model.rs). Refreshed whenever Lite
/// settings or accounts load.
static KEYWORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PIN_ACCOUNTS: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

pub(crate) fn refresh_keywords(settings: &Settings, configs: &[AccountConfig]) {
    *KEYWORDS.lock().unwrap_or_else(PoisonError::into_inner) = settings.lite.keywords.clone();
    *PIN_ACCOUNTS.lock().unwrap_or_else(PoisonError::into_inner) = configs
        .iter()
        .filter(|config| config.settings.lite.keyword_pin)
        .map(|config| config.id)
        .collect();
}

/// The pinned keyword a row carries, or empty: the account must have
/// keyword pinning on and the subject or preview must carry a word.
pub(crate) fn keyword_tag(account_id: i64, subject: &str, preview: &str) -> String {
    if !PIN_ACCOUNTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&account_id)
    {
        return String::new();
    }
    let keywords = KEYWORDS.lock().unwrap_or_else(PoisonError::into_inner);
    lite_core::matched_keyword(&keywords, subject, preview)
        .unwrap_or_default()
        .to_owned()
}

/// The reader's attachment note for one message, or empty when its
/// files were not auto-downloaded.
pub(crate) fn attachment_note(attachment_ids: &[i64]) -> String {
    if attachment_ids.is_empty() {
        return String::new();
    }
    let state = lock();
    let found: Vec<&String> = attachment_ids
        .iter()
        .filter_map(|id| state.downloaded.get(&id.to_string()))
        .collect();
    if found.is_empty() {
        return String::new();
    }
    let folder = Path::new(found[0])
        .parent()
        .map(|parent| parent.display().to_string())
        .unwrap_or_default();
    if found.len() == attachment_ids.len() {
        format!("附件已自动下载到 {folder}")
    } else {
        format!("部分附件已自动下载到 {folder}")
    }
}

fn with_ui(work: impl FnOnce(&AppWindow) + Send + 'static) {
    let app = lock().app.clone();
    if let Some(app) = app {
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = app.upgrade() {
                work(&app);
            }
        });
    }
}

fn set_webdav_status(status: String, sidebar: String, kind: &str) {
    let kind = kind.to_owned();
    with_ui(move |app| {
        let ui = app.global::<LiteUi>();
        ui.set_webdav_status(status.into());
        ui.set_webdav_sidebar_status(sidebar.into());
        ui.set_webdav_sidebar_kind(kind.into());
    });
}

fn time_label(at_ms: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(at_ms)
        .map(|at| {
            at.with_timezone(&chrono::Local)
                .format("%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Fill the LiteUi fields from saved settings. Passwords go back into
/// their fields (masked) so saving never blanks them by accident.
fn fill_ui(settings: &Settings) {
    let lite = settings.lite.clone();
    let auto = settings.check_for_updates;
    with_ui(move |app| {
        let ui = app.global::<LiteUi>();
        ui.set_webdav_primary_url(lite.webdav_primary.url.clone().into());
        ui.set_webdav_primary_user(lite.webdav_primary.username.clone().into());
        ui.set_webdav_primary_password(lite.webdav_primary.password.clone().into());
        ui.set_webdav_backup_url(lite.webdav_backup.url.clone().into());
        ui.set_webdav_backup_user(lite.webdav_backup.username.clone().into());
        ui.set_webdav_backup_password(lite.webdav_backup.password.clone().into());
        ui.set_webdav_custom_url(lite.webdav_custom.url.clone().into());
        ui.set_webdav_custom_user(lite.webdav_custom.username.clone().into());
        ui.set_webdav_custom_password(lite.webdav_custom.password.clone().into());
        ui.set_webdav_sync_password(lite.webdav_sync_password.clone().into());
        ui.set_webdav_configured(lite.webdav_configured());
        ui.set_telegram_token(lite.telegram_bot_token.clone().into());
        ui.set_telegram_chat_id(lite.telegram_chat_id.clone().into());
        ui.set_wechat_url(lite.wechat_push_url.clone().into());
        ui.set_wechat_token(lite.wechat_push_token.clone().into());
        ui.set_push_only_code_or_keyword(lite.push_only_code_or_keyword);
        ui.set_attachment_directory(lite.attachment_directory.clone().into());
        ui.set_attachment_per_account_folder(lite.attachment_per_account_folder);
        ui.set_keywords(lite.keywords.join(", ").into());
        ui.set_update_auto(auto);
        if !lite.webdav_configured() {
            ui.set_webdav_status("未配置 WebDAV：填主服务器账号和应用密码后自动同步。".into());
            ui.set_webdav_sidebar_status("WebDAV 未配置".into());
            ui.set_webdav_sidebar_kind("off".into());
        }
    });
}

fn read_ui(app: &AppWindow) -> (LiteSettings, bool) {
    let ui = app.global::<LiteUi>();
    let server = |url: slint::SharedString,
                  user: slint::SharedString,
                  password: slint::SharedString| LiteWebdavServer {
        url: url.trim().to_owned(),
        username: user.trim().to_owned(),
        password: password.to_string(),
    };
    let lite = LiteSettings {
        webdav_primary: server(
            ui.get_webdav_primary_url(),
            ui.get_webdav_primary_user(),
            ui.get_webdav_primary_password(),
        ),
        webdav_backup: server(
            ui.get_webdav_backup_url(),
            ui.get_webdav_backup_user(),
            ui.get_webdav_backup_password(),
        ),
        webdav_custom: server(
            ui.get_webdav_custom_url(),
            ui.get_webdav_custom_user(),
            ui.get_webdav_custom_password(),
        ),
        webdav_sync_password: ui.get_webdav_sync_password().to_string(),
        telegram_bot_token: ui.get_telegram_token().trim().to_owned(),
        telegram_chat_id: ui.get_telegram_chat_id().trim().to_owned(),
        wechat_push_url: ui.get_wechat_url().trim().to_owned(),
        wechat_push_token: ui.get_wechat_token().trim().to_owned(),
        push_only_code_or_keyword: false,
        attachment_directory: ui.get_attachment_directory().trim().to_owned(),
        attachment_per_account_folder: ui.get_attachment_per_account_folder(),
        keywords: ui
            .get_keywords()
            .split([',', '，', '、'])
            .map(|word| word.trim().to_owned())
            .filter(|word| !word.is_empty())
            .collect(),
    };
    (lite, ui.get_update_auto())
}

/// Wire the LiteUi callbacks and the account-card switch. Called once
/// with the other settings registrations; the engine starts in
/// [`core_ready`].
pub(crate) fn register(
    app: &AppWindow,
    state: &Rc<RefCell<InboxState>>,
    runtime: &tokio::runtime::Handle,
    data_dir: &Path,
) {
    {
        let mut lite = lock();
        lite.app = Some(app.as_weak());
        lite.runtime = Some(runtime.clone());
        lite.data_dir = data_dir.to_path_buf();
    }
    let ui = app.global::<LiteUi>();

    let state_for_save = Rc::clone(state);
    let runtime_for_save = runtime.clone();
    let app_weak = app.as_weak();
    ui.on_save(move || {
        let Some(app) = app_weak.upgrade() else {
            return;
        };
        let (lite, update_auto) = read_ui(&app);
        app.global::<LiteUi>()
            .set_webdav_configured(lite.webdav_configured());
        let Some(core) = state_for_save
            .borrow()
            .core
            .as_ref()
            .map(|core| core.file_core())
        else {
            return;
        };
        runtime_for_save.spawn(async move {
            let saved = core
                .update_settings(move |settings| {
                    settings.lite = lite;
                    settings.check_for_updates = update_auto;
                })
                .await;
            if let Err(error) = saved {
                tracing::warn!(%error, "lite: could not save settings");
                return;
            }
            refresh_from_core(&core).await;
            // A first WebDAV setup syncs at once instead of waiting
            // for the poll.
            sync_now();
        });
    });

    ui.on_sync_now(sync_now);
    ui.on_test_webdav(test_webdav);
    ui.on_restore_webdav(sync_now);
    ui.on_test_push(test_push);
    ui.on_check_update(|| check_update(true));
    ui.on_download_update(download_update);

    let state_for_switch = Rc::clone(state);
    let runtime_for_switch = runtime.clone();
    app.on_save_account_lite_switch(move |account_id, kind, enabled| {
        let Some(core) = state_for_switch
            .borrow()
            .core
            .as_ref()
            .map(|core| core.file_core())
        else {
            return;
        };
        let kind = kind.to_string();
        runtime_for_switch.spawn(async move {
            if let Err(error) = core
                .set_account_lite_switch(i64::from(account_id), &kind, enabled)
                .await
            {
                tracing::warn!(%error, "lite: could not save account switch");
                return;
            }
            refresh_from_core(&core).await;
        });
    });
}

/// The core is up: load state, fill the UI, start the new-mail
/// watcher, the sync poll (with a startup pull) and the daily update
/// check.
pub(crate) fn core_ready(runtime: &tokio::runtime::Handle, core: Arc<Core>, data_dir: &Path) {
    {
        let mut lite = lock();
        lite.core = Some(Arc::clone(&core));
        lite.runtime = Some(runtime.clone());
        if lite.data_dir.as_os_str().is_empty() {
            lite.data_dir = data_dir.to_path_buf();
        }
        let saved: LiteFileState = std::fs::read(state_file(&lite.data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        lite.device_id = if saved.device_id.is_empty() {
            format!("device-{}", now_ms())
        } else {
            saved.device_id
        };
        lite.base = (saved.base_at_ms > 0).then_some((saved.base_at_ms, saved.base_version));
        lite.base_hash = saved.base_hash;
        lite.downloaded = saved.downloaded;
        lite.installed_asset_ms = saved.installed_asset_ms;
    }
    save_file_state();

    let runtime = runtime.clone();
    let watcher_core = Arc::clone(&core);
    runtime.spawn(async move {
        refresh_from_core(&core).await;
        if let Ok(settings) = core.get_settings().await {
            fill_ui(&settings);
            if settings.check_for_updates && crate::branding::update::ENABLED {
                check_update(false);
            }
        }
        // Startup pull, then the debounced poll.
        sync_now();
        let mut ticker = tokio::time::interval(SYNC_POLL);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            sync_now();
        }
    });

    spawn_mail_watcher(&runtime, watcher_core);
}

async fn refresh_from_core(core: &Core) {
    if let (Ok(settings), Ok(configs)) =
        (core.get_settings().await, core.list_account_configs().await)
    {
        refresh_keywords(&settings, &configs);
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    flectar_mail_core::net::proxy::http_builder(flectar_mail_core::net::proxy::Owner::App)
        .user_agent("Flectar Mail Lite")
        .connect_timeout(Duration::from_secs(10))
        .timeout(HTTP_TIMEOUT)
        .build()
        .map_err(|error| format!("无法创建网络连接：{error}"))
}

// ---------------------------------------------------------------------------
// WebDAV sync
// ---------------------------------------------------------------------------

/// One account in the synced payload. The password rides inside the
/// encrypted envelope; OAuth accounts carry none and sign in again on
/// the new device.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncedAccount {
    config: PortableAccountConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smtp_password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proxy_password: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncedRule {
    account_email: Option<String>,
    rule: MailRule,
}

/// The whole synced document. Account ids differ per device, so
/// everything keyed by id at home (colors, signature owners and
/// defaults, rule owners, order) is keyed by address here.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncPayload {
    accounts: Vec<SyncedAccount>,
    order: Vec<String>,
    colors: BTreeMap<String, String>,
    settings: Settings,
    /// Signature id -> owning account address.
    signature_accounts: BTreeMap<String, String>,
    /// Signature defaults keyed by account address.
    signature_defaults: BTreeMap<String, flectar_mail_core::models::SignatureDefaults>,
    templates: Vec<Snippet>,
    rules: Vec<SyncedRule>,
}

async fn build_payload(core: &Core) -> Result<Vec<u8>, String> {
    let configs = core
        .list_account_configs()
        .await
        .map_err(|error| error.to_string())?;
    let mut settings = core
        .get_settings()
        .await
        .map_err(|error| error.to_string())?;
    let by_id: BTreeMap<i64, &AccountConfig> =
        configs.iter().map(|config| (config.id, config)).collect();

    let mut accounts = Vec::new();
    for config in &configs {
        if config.mail_protocol == flectar_mail_core::models::MailProtocol::Local {
            continue;
        }
        let (password, smtp_password, proxy_password) = core.lite_account_secrets(config.id).await;
        let mut portable = PortableAccountConfig::from(config);
        // Portable configs drop the proxy as device-local; Lite syncs
        // the account's own choice (its password rides encrypted too).
        portable.settings.connection.proxy = config.settings.connection.proxy.clone();
        accounts.push(SyncedAccount {
            config: portable,
            password,
            smtp_password,
            proxy_password,
        });
    }
    let order = configs
        .iter()
        .filter(|config| config.mail_protocol != flectar_mail_core::models::MailProtocol::Local)
        .map(|config| config.email.clone())
        .collect();
    let colors = settings
        .account_colors
        .iter()
        .filter_map(|(id, color)| {
            id.parse::<i64>()
                .ok()
                .and_then(|id| by_id.get(&id))
                .map(|config| (config.email.clone(), color.clone()))
        })
        .collect();
    let signature_accounts = settings
        .signature_list
        .iter()
        .filter_map(|signature| {
            by_id
                .get(&signature.account_id)
                .map(|config| (signature.id.clone(), config.email.clone()))
        })
        .collect();
    let signature_defaults = settings
        .signature_defaults
        .iter()
        .filter_map(|(id, defaults)| {
            id.parse::<i64>()
                .ok()
                .and_then(|id| by_id.get(&id))
                .map(|config| (config.email.clone(), defaults.clone()))
        })
        .collect();
    // Secrets and device-local paths never enter the payload.
    settings.lite = settings.lite.without_secrets();
    settings.account_colors.clear();
    settings.signature_defaults.clear();
    settings.download_directory.clear();
    settings.new_mail_account = None;

    let templates = core
        .list_snippets()
        .await
        .map_err(|error| error.to_string())?;
    let rules = core
        .mail_rules()
        .await
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|rule| SyncedRule {
            account_email: rule
                .account_id
                .and_then(|id| by_id.get(&id))
                .map(|config| config.email.clone()),
            rule,
        })
        .collect();

    let payload = SyncPayload {
        accounts,
        order,
        colors,
        settings,
        signature_accounts,
        signature_defaults,
        templates,
        rules,
    };
    serde_json::to_vec(&payload).map_err(|error| error.to_string())
}

/// Apply a payload from another device. Returns notes for the status
/// line (accounts that still need a sign-in, and the like).
async fn apply_payload(core: &Core, bytes: &[u8]) -> Result<Vec<String>, String> {
    let payload: SyncPayload =
        serde_json::from_slice(bytes).map_err(|error| format!("同步数据读不懂：{error}"))?;
    let mut notes = Vec::new();

    // Accounts first: colors, signatures and rules key off their ids.
    for synced in &payload.accounts {
        let existing = core
            .list_account_configs()
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|config| config.email.eq_ignore_ascii_case(&synced.config.email));
        match existing {
            Some(config) => {
                core.lite_replace_account_settings(config.id, synced.config.settings.clone())
                    .await
                    .map_err(|error| error.to_string())?;
                core.lite_store_account_secrets(
                    config.id,
                    synced.password.clone(),
                    synced.smtp_password.clone(),
                    synced.proxy_password.clone(),
                )
                .await
                .map_err(|error| error.to_string())?;
            }
            None => {
                let config = &synced.config;
                let can_add = synced.password.is_some()
                    && config.auth_kind == flectar_mail_core::models::AuthKind::Password;
                if can_add {
                    let args = flectar_mail_core::models::AddPasswordAccountArgs {
                        email: config.email.clone(),
                        display_name: config.display_name.clone(),
                        username: config.username.clone(),
                        password: synced.password.clone().unwrap_or_default(),
                        mail_protocol: config.mail_protocol,
                        jmap_url: config.jmap_url.clone(),
                        incoming_host: config.incoming_host.clone(),
                        incoming_port: config.incoming_port,
                        smtp_host: config.smtp_host.clone(),
                        smtp_port: config.smtp_port,
                        smtp_password: synced.smtp_password.clone(),
                        connection: config.settings.connection.clone(),
                    };
                    match core.add_account_password(args).await {
                        Ok(account) => {
                            let _ = core
                                .lite_replace_account_settings(account.id, config.settings.clone())
                                .await;
                            let _ = core
                                .lite_store_account_secrets(
                                    account.id,
                                    None,
                                    None,
                                    synced.proxy_password.clone(),
                                )
                                .await;
                        }
                        Err(error) => {
                            notes.push(format!("{} 添加失败：{error}", config.email));
                        }
                    }
                } else {
                    // OAuth or no password synced: import the shape,
                    // the user signs in on this device.
                    let _ = core.import_account_configs(vec![config.clone()]).await;
                    notes.push(format!("{} 需要在本机重新登录", config.email));
                }
            }
        }
    }

    let configs = core
        .list_account_configs()
        .await
        .map_err(|error| error.to_string())?;
    let id_of = |email: &str| {
        configs
            .iter()
            .find(|config| config.email.eq_ignore_ascii_case(email))
            .map(|config| config.id)
    };

    let ordered: Vec<i64> = payload
        .order
        .iter()
        .filter_map(|email| id_of(email))
        .collect();
    if !ordered.is_empty() {
        let _ = core.lite_set_account_order(ordered).await;
    }

    // Templates and rules replace the local sets whole (newest wins).
    if let Ok(existing) = core.list_snippets().await {
        for snippet in existing {
            let _ = core.delete_snippet(snippet.id).await;
        }
    }
    for template in &payload.templates {
        let _ = core
            .save_snippet(
                None,
                template.name.clone(),
                template.shortcut.clone(),
                template.subject.clone(),
                template.body_text.clone(),
            )
            .await;
    }
    if let Ok(existing) = core.mail_rules().await {
        for rule in existing {
            let _ = core.delete_mail_rule(rule.id).await;
        }
    }
    for synced in &payload.rules {
        let mut rule = synced.rule.clone();
        rule.id = 0;
        rule.account_id = synced
            .account_email
            .as_deref()
            .and_then(|email| id_of(email));
        if let Err(error) = core.save_mail_rule(rule).await {
            notes.push(format!("规则「{}」未同步：{error}", synced.rule.name));
        }
    }

    // Settings: the synced copy, with this device's credentials,
    // attachment folder, download folder and proxy kept.
    let local = core
        .get_settings()
        .await
        .map_err(|error| error.to_string())?;
    let mut settings = payload.settings;
    let synced_lite = settings.lite.clone();
    settings.lite = local.lite.clone();
    settings.lite.keywords = synced_lite.keywords;
    settings.lite.push_only_code_or_keyword = synced_lite.push_only_code_or_keyword;
    settings.lite.attachment_per_account_folder = synced_lite.attachment_per_account_folder;
    settings.lite.telegram_chat_id = synced_lite.telegram_chat_id;
    if settings.lite.wechat_push_url.is_empty() {
        settings.lite.wechat_push_url = synced_lite.wechat_push_url;
    }
    settings.download_directory = local.download_directory;
    settings.proxy = local.proxy;
    settings.new_mail_account = local.new_mail_account;
    settings.account_colors = payload
        .colors
        .iter()
        .filter_map(|(email, color)| id_of(email).map(|id| (id.to_string(), color.clone())))
        .collect();
    for signature in &mut settings.signature_list {
        if let Some(email) = payload.signature_accounts.get(&signature.id)
            && let Some(id) = id_of(email)
        {
            signature.account_id = id;
        }
    }
    settings.signature_defaults = payload
        .signature_defaults
        .iter()
        .filter_map(|(email, defaults)| id_of(email).map(|id| (id.to_string(), defaults.clone())))
        .collect();
    core.set_settings(settings)
        .await
        .map_err(|error| error.to_string())?;
    refresh_from_core(core).await;
    if let Ok(settings) = core.get_settings().await {
        fill_ui(&settings);
    }
    Ok(notes)
}

fn dav_url(server: &LiteWebdavServer) -> String {
    let base = server.url.trim().trim_end_matches('/');
    format!("{base}/{SYNC_FILE}")
}

fn basic_auth(server: &LiteWebdavServer) -> String {
    use base64::Engine;
    let raw = format!("{}:{}", server.username.trim(), server.password);
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(raw)
    )
}

/// Read one server's envelope: `Ok(None)` when it has no file yet.
async fn dav_read(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
) -> Result<Option<lite_core::SyncEnvelope>, String> {
    let response = client
        .get(dav_url(server))
        .header(reqwest::header::AUTHORIZATION, basic_auth(server))
        .send()
        .await
        .map_err(|error| format!("连接失败：{error}"))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!("服务器返回 {}", response.status()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("读取失败：{error}"))?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("同步文件过大".into());
    }
    let envelope: lite_core::SyncEnvelope =
        serde_json::from_slice(&bytes).map_err(|_| "同步文件读不懂".to_string())?;
    Ok(Some(envelope))
}

/// Write the envelope to one server, making the folder first.
async fn dav_write(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    envelope: &lite_core::SyncEnvelope,
) -> Result<(), String> {
    let base = server.url.trim().trim_end_matches('/');
    let folder = format!("{base}/flectar-mail-lite");
    let mkcol = reqwest::Method::from_bytes(b"MKCOL").expect("MKCOL is a method");
    // 201 created, 405/301 already there: both fine, the PUT decides.
    let _ = client
        .request(mkcol, &folder)
        .header(reqwest::header::AUTHORIZATION, basic_auth(server))
        .send()
        .await;
    let body = serde_json::to_vec(envelope).map_err(|error| error.to_string())?;
    let response = client
        .put(dav_url(server))
        .header(reqwest::header::AUTHORIZATION, basic_auth(server))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| format!("连接失败：{error}"))?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("服务器返回 {}", response.status()))
    }
}

/// Test one WebDAV server from the dropdown: a PROPFIND on its base
/// address, so wrong account/password (401) and wrong address (404)
/// read differently. The result lands in the card's status line.
fn test_webdav(index: i32) {
    let (core, runtime) = {
        let lite = lock();
        match (lite.core.clone(), lite.runtime.clone()) {
            (Some(core), Some(runtime)) => (core, runtime),
            _ => return,
        }
    };
    set_webdav_status("正在测试连接…".into(), "WebDAV 测试中…".into(), "syncing");
    runtime.spawn(async move {
        let result = async {
            let settings = core
                .get_settings()
                .await
                .map_err(|error| error.to_string())?;
            let server = match index {
                1 => &settings.lite.webdav_backup,
                2 => &settings.lite.webdav_custom,
                _ => &settings.lite.webdav_primary,
            };
            if server.url.trim().is_empty() {
                return Err("先填服务器地址".to_string());
            }
            let client = http_client()?;
            let propfind = reqwest::Method::from_bytes(b"PROPFIND").expect("PROPFIND is a method");
            let response = client
                .request(propfind, server.url.trim())
                .header(reqwest::header::AUTHORIZATION, basic_auth(server))
                .header("Depth", "0")
                .send()
                .await
                .map_err(|error| format!("连接失败：{error}"))?;
            match response.status().as_u16() {
                200 | 207 => Ok("连接成功，服务器通，账号密码正确".to_string()),
                401 | 403 => Err("账号或应用密码不对".to_string()),
                404 => Err("地址不对，服务器上没有这个路径".to_string()),
                code => Err(format!("服务器返回 {code}")),
            }
        }
        .await;
        match result {
            Ok(message) => set_webdav_status(message, "WebDAV 连接正常".into(), "ok"),
            Err(message) => {
                set_webdav_status(message.clone(), format!("WebDAV {message}"), "error")
            }
        }
    });
}

/// One sync round, as the poll, the startup pull, a settings save and
/// the Sync now button all ask for. Concurrent asks collapse.
fn sync_now() {
    let (core, runtime) = {
        let mut lite = lock();
        if lite.syncing {
            return;
        }
        let (Some(core), Some(runtime)) = (lite.core.clone(), lite.runtime.clone()) else {
            return;
        };
        lite.syncing = true;
        (core, runtime)
    };
    runtime.spawn(async move {
        let result = sync_round(&core).await;
        lock().syncing = false;
        with_ui(|app| app.global::<LiteUi>().set_webdav_syncing(false));
        match result {
            Ok(Some(message)) => {
                let at = time_label(now_ms());
                set_webdav_status(message, format!("WebDAV 已同步 {at}"), "ok");
            }
            Ok(None) => {}
            Err(message) => {
                set_webdav_status(
                    message.clone(),
                    format!("WebDAV 同步失败：{message}"),
                    "error",
                );
            }
        }
    });
}

/// The round itself. `Ok(Some)` carries a status worth showing;
/// `Ok(None)` means nothing was configured or nothing changed.
async fn sync_round(core: &Core) -> Result<Option<String>, String> {
    let settings = core
        .get_settings()
        .await
        .map_err(|error| error.to_string())?;
    let servers: Vec<(String, LiteWebdavServer)> = settings
        .lite
        .webdav_servers()
        .into_iter()
        .map(|(name, server)| (name.to_owned(), server.clone()))
        .collect();
    if servers.is_empty() {
        return Ok(None);
    }
    let password = settings.lite.sync_password().ok_or("没有可用的同步密码")?;
    with_ui(|app| app.global::<LiteUi>().set_webdav_syncing(true));
    set_webdav_status("正在同步…".into(), "WebDAV 同步中…".into(), "syncing");

    let client = http_client()?;
    let mut newest: Option<lite_core::SyncEnvelope> = None;
    let mut read_errors = Vec::new();
    for (name, server) in &servers {
        match dav_read(&client, server).await {
            Ok(Some(envelope)) => {
                if newest
                    .as_ref()
                    .is_none_or(|current| envelope.stamp() > current.stamp())
                {
                    newest = Some(envelope);
                }
            }
            Ok(None) => {}
            Err(error) => read_errors.push(format!("{name}：{error}")),
        }
    }
    if newest.is_none() && read_errors.len() == servers.len() {
        return Err(read_errors.join("；"));
    }

    let local_payload = build_payload(core).await?;
    let local_hash = lite_core::payload_hash(&local_payload);
    let (base, base_hash, mut local_changed_at) = {
        let lite = lock();
        (lite.base, lite.base_hash.clone(), lite.local_changed_at)
    };
    if local_hash != base_hash && local_changed_at.is_none() {
        local_changed_at = Some(now_ms());
        lock().local_changed_at = local_changed_at;
    }
    if local_hash == base_hash {
        local_changed_at = None;
        lock().local_changed_at = None;
    }

    // Does the local payload already equal the remote one?
    let remote_payload = match &newest {
        Some(envelope) => Some(lite_core::open(envelope, &password)?),
        None => None,
    };
    let local_matches_remote = remote_payload
        .as_ref()
        .is_some_and(|payload| lite_core::payload_hash(payload) == local_hash);

    let decision = lite_core::decide_sync(
        base,
        newest.as_ref(),
        local_changed_at,
        local_matches_remote,
    );
    match decision {
        lite_core::SyncDecision::UpToDate => {
            if let Some(envelope) = &newest {
                adopt(envelope, &local_hash);
            }
            Ok(Some(format!("已是最新（{}）", time_label(now_ms()))))
        }
        lite_core::SyncDecision::ApplyRemote => {
            let envelope = newest.expect("apply needs a remote");
            let payload = remote_payload.expect("apply needs a payload");
            let notes = apply_payload(core, &payload).await?;
            // Rebuild after applying: ids and local fields settle, and
            // the healed copy written back matches this device.
            let settled = build_payload(core).await?;
            let settled_hash = lite_core::payload_hash(&settled);
            adopt(&envelope, &settled_hash);
            let healed = lite_core::seal(
                &settled,
                &password,
                envelope.version,
                envelope.updated_at_ms,
                &lock().device_id.clone(),
            )?;
            let failures = write_all(&client, &servers, &healed).await;
            let mut message = format!("已拉取 {} 的同步数据", time_label(envelope.updated_at_ms));
            if !notes.is_empty() {
                message.push_str(&format!("；{}", notes.join("；")));
            }
            if !failures.is_empty() {
                message.push_str(&format!("；写回失败 {}", failures.join("；")));
            }
            Ok(Some(message))
        }
        lite_core::SyncDecision::PushLocal => {
            let version = base
                .map_or(1, |(_, version)| version + 1)
                .max(newest.as_ref().map_or(0, |envelope| envelope.version + 1));
            let at = now_ms().max(newest.as_ref().map_or(0, |e| e.updated_at_ms + 1));
            let envelope = lite_core::seal(
                &local_payload,
                &password,
                version,
                at,
                &lock().device_id.clone(),
            )?;
            let failures = write_all(&client, &servers, &envelope).await;
            if failures.len() == servers.len() {
                return Err(failures.join("；"));
            }
            adopt(&envelope, &local_hash);
            if failures.is_empty() {
                Ok(Some(format!(
                    "已同步到 {} 处（{}）",
                    servers.len(),
                    time_label(at)
                )))
            } else {
                Ok(Some(format!("已同步，部分失败：{}", failures.join("；"))))
            }
        }
    }
}

fn adopt(envelope: &lite_core::SyncEnvelope, hash: &str) {
    {
        let mut lite = lock();
        lite.base = Some((envelope.updated_at_ms, envelope.version));
        lite.base_hash = hash.to_owned();
        lite.local_changed_at = None;
    }
    save_file_state();
}

async fn write_all(
    client: &reqwest::Client,
    servers: &[(String, LiteWebdavServer)],
    envelope: &lite_core::SyncEnvelope,
) -> Vec<String> {
    let mut failures = Vec::new();
    for (name, server) in servers {
        if let Err(error) = dav_write(client, server, envelope).await {
            failures.push(format!("{name}：{error}"));
        }
    }
    failures
}

// ---------------------------------------------------------------------------
// New-mail push and attachment auto-download
// ---------------------------------------------------------------------------

/// Watch `MailNew` — raised only for mail that just arrived, never
/// for the backlog a first sync pulls — and push/download from it.
/// Each message is handled once per run.
fn spawn_mail_watcher(runtime: &tokio::runtime::Handle, core: Arc<Core>) {
    let mut events = core.bus.subscribe();
    runtime.spawn(async move {
        loop {
            match events.recv().await {
                Ok(CoreEvent::MailNew {
                    account_id,
                    thread_ids,
                }) => {
                    for thread_id in thread_ids {
                        handle_new_thread(&core, account_id, thread_id).await;
                    }
                }
                Ok(_) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}

async fn handle_new_thread(core: &Core, account_id: i64, thread_id: i64) {
    let Ok(detail) = core.get_thread(thread_id).await else {
        return;
    };
    let Some(message) = detail
        .messages
        .iter()
        .filter(|message| !message.is_outgoing)
        .max_by_key(|message| message.date)
    else {
        return;
    };
    {
        let mut lite = lock();
        if !lite.seen_messages.insert(message.id) {
            return;
        }
        if lite.seen_messages.len() > 4096 {
            lite.seen_messages.clear();
            lite.seen_messages.insert(message.id);
        }
    }
    let Ok(settings) = core.get_settings().await else {
        return;
    };
    let Ok(configs) = core.list_account_configs().await else {
        return;
    };
    let Some(config) = configs.iter().find(|config| config.id == account_id) else {
        return;
    };
    let account_switches = config.settings.lite.clone();

    // Push.
    let body_text = message.text_body.clone().unwrap_or_default();
    let code = flectar_mail_core::verification_code::find(&message.subject, &body_text);
    let keyword =
        lite_core::matched_keyword(&settings.lite.keywords, &message.subject, &message.snippet)
            .map(str::to_owned);
    let sender = match &message.from.name {
        Some(name) if !name.trim().is_empty() => {
            format!("{name} <{}>", message.from.email)
        }
        _ => message.from.email.clone(),
    };
    let mail = lite_core::PushMail {
        account: config.email.clone(),
        sender,
        subject: message.subject.clone(),
        verification_code: code,
        keyword,
    };
    // Lite: every new message is pushed; the old only-code-or-
    // keyword filter and its switch are gone.
    let only = false;
    if lite_core::should_push(account_switches.push_telegram, only, &mail)
        && settings.lite.telegram_configured()
    {
        if let Err(error) = send_telegram(&settings.lite, &mail).await {
            tracing::warn!("lite: telegram push failed: {error}");
            set_push_status(format!("Telegram 推送失败：{error}"));
        }
    }
    if lite_core::should_push(account_switches.push_wechat, only, &mail)
        && settings.lite.wechat_configured()
    {
        if let Err(error) = send_wechat(&settings.lite, &mail).await {
            tracing::warn!("lite: wechat push failed: {error}");
            set_push_status(format!("微信推送失败：{error}"));
        }
    }

    // Attachment auto-download (real files, not body images).
    if account_switches.auto_download_attachments {
        let files: Vec<_> = message
            .attachments
            .iter()
            .filter(|attachment| !attachment.in_body)
            .collect();
        if !files.is_empty() {
            let folder = attachment_folder(&settings.lite, &config.email);
            for attachment in files {
                let name = attachment
                    .filename
                    .clone()
                    .unwrap_or_else(|| "attachment".into());
                match download_attachment(core, attachment.id, &folder, &name).await {
                    Ok(path) => {
                        lock()
                            .downloaded
                            .insert(attachment.id.to_string(), path.display().to_string());
                        save_file_state();
                    }
                    Err(error) => {
                        tracing::warn!("lite: attachment download failed: {error}");
                    }
                }
            }
        }
    }
}

fn set_push_status(status: String) {
    with_ui(move |app| app.global::<LiteUi>().set_push_status(status.into()));
}

async fn send_telegram(lite: &LiteSettings, mail: &lite_core::PushMail) -> Result<(), String> {
    let client = http_client()?;
    // The token lives in the URL path only; errors below never echo it.
    let url = format!(
        "https://api.telegram.org/bot{}/sendMessage",
        lite.telegram_bot_token.trim()
    );
    let response = client
        .post(url)
        .json(&lite_core::telegram_body(&lite.telegram_chat_id, mail))
        .send()
        .await
        .map_err(|error| error.without_url().to_string())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("Telegram 返回 {}", response.status()))
    }
}

async fn send_wechat(lite: &LiteSettings, mail: &lite_core::PushMail) -> Result<(), String> {
    let (url, body) =
        lite_core::wechat_request(&lite.wechat_push_url, &lite.wechat_push_token, mail);
    let client = http_client()?;
    let response = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|error| error.without_url().to_string())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("微信推送返回 {}", response.status()))
    }
}

fn test_push() {
    let (core, runtime) = {
        let lite = lock();
        let (Some(core), Some(runtime)) = (lite.core.clone(), lite.runtime.clone()) else {
            set_push_status("应用还没就绪，稍后再试。".into());
            return;
        };
        (core, runtime)
    };
    runtime.spawn(async move {
        let Ok(settings) = core.get_settings().await else {
            return;
        };
        let mail = lite_core::PushMail {
            account: "测试".into(),
            sender: "Flectar Mail Lite".into(),
            subject: "推送测试".into(),
            verification_code: None,
            keyword: None,
        };
        let mut results = Vec::new();
        if settings.lite.telegram_configured() {
            results.push(match send_telegram(&settings.lite, &mail).await {
                Ok(()) => "Telegram 成功".to_string(),
                Err(error) => format!("Telegram 失败：{error}"),
            });
        }
        if settings.lite.wechat_configured() {
            results.push(match send_wechat(&settings.lite, &mail).await {
                Ok(()) => "微信成功".to_string(),
                Err(error) => format!("微信失败：{error}"),
            });
        }
        if results.is_empty() {
            results.push("还没有配置推送：先填 Telegram 或微信。".into());
        }
        set_push_status(results.join("；"));
    });
}

/// Where auto-downloaded files land: the configured folder, or
/// `D:\Mail附件\` on Windows (the home folder's `Mail附件` elsewhere),
/// with a per-account subfolder when that switch is on.
fn attachment_folder(lite: &LiteSettings, account_email: &str) -> PathBuf {
    let base = if lite.attachment_directory.trim().is_empty() {
        #[cfg(windows)]
        {
            PathBuf::from(r"D:\Mail附件")
        }
        #[cfg(not(windows))]
        {
            dirs_home().join("Mail附件")
        }
    } else {
        PathBuf::from(lite.attachment_directory.trim())
    };
    if lite.attachment_per_account_folder {
        base.join(lite_core::safe_file_name(account_email))
    } else {
        base
    }
}

#[cfg(not(windows))]
fn dirs_home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

async fn download_attachment(
    core: &Core,
    attachment_id: i64,
    folder: &Path,
    filename: &str,
) -> Result<PathBuf, String> {
    let cached = core
        .get_attachment(attachment_id)
        .await
        .map_err(|error| error.to_string())?;
    std::fs::create_dir_all(folder).map_err(|error| format!("建目录失败：{error}"))?;
    let safe = lite_core::safe_file_name(filename);
    let name = lite_core::unused_file_name(&safe, |candidate| folder.join(candidate).exists());
    let target = folder.join(name);
    std::fs::copy(&cached, &target).map_err(|error| format!("保存附件失败：{error}"))?;
    Ok(target)
}

// ---------------------------------------------------------------------------
// Online update
// ---------------------------------------------------------------------------

fn set_update_status(status: String, available: bool, busy: bool) {
    with_ui(move |app| {
        let ui = app.global::<LiteUi>();
        ui.set_update_status(status.into());
        ui.set_update_available(available);
        ui.set_update_busy(busy);
    });
}

/// Check the soft repo's Releases for a newer Lite build. Rebuilds may
/// keep the same version, so same-version rebuilds are told apart
/// by the Windows ZIP's upload time against this build's stamp
/// (`branding::update::BUILD_STAMP_MS`, injected by the release
/// workflow) — see `lite_core::update_available`.
fn check_update(manual: bool) {
    let runtime = {
        let lite = lock();
        match lite.runtime.clone() {
            Some(runtime) => runtime,
            None => return,
        }
    };
    if manual {
        set_update_status("正在检查更新…".into(), false, true);
    }
    runtime.spawn(async move {
        match fetch_latest_release().await {
            Ok(Some(release)) => {
                let installed = lock().installed_asset_ms;
                let available = lite_core::update_available(
                    env!("CARGO_PKG_VERSION"),
                    &release.version,
                    release.asset_updated_ms,
                    crate::branding::update::BUILD_STAMP_MS,
                    installed,
                );
                if available {
                    let status = format!(
                        "发现新版 {}（{}），点「下载并更新」一键替换，数据保留。",
                        release.version,
                        time_label(release.asset_updated_ms)
                    );
                    lock().update = Some(release);
                    set_update_status(status, true, false);
                } else if manual {
                    set_update_status(
                        format!("已是最新（{}）。", env!("CARGO_PKG_VERSION")),
                        false,
                        false,
                    );
                }
            }
            Ok(None) => {
                if manual {
                    set_update_status("还没有找到 Lite 的发布包。".into(), false, false);
                }
            }
            Err(error) => {
                if manual {
                    set_update_status(format!("检查更新失败：{error}"), false, false);
                } else {
                    tracing::warn!("lite: update check failed: {error}");
                }
            }
        }
    });
}

async fn fetch_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let client = http_client()?;
    let response = client
        .get(crate::branding::update::RELEASES_API_URL)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| error.without_url().to_string())?;
    if !response.status().is_success() {
        return Err(format!("GitHub 返回 {}", response.status()));
    }
    let releases: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("读不懂发布列表：{error}"))?;
    let Some(releases) = releases.as_array() else {
        return Ok(None);
    };
    for release in releases {
        if release["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(tag) = release["tag_name"].as_str() else {
            continue;
        };
        let Some(version) = tag.strip_prefix(crate::branding::update::TAG_PREFIX) else {
            continue;
        };
        let assets = release["assets"].as_array().cloned().unwrap_or_default();
        // Both Windows architectures ship in one release, arm64 first:
        // pick this machine's ZIP, not the first "windows" one.
        let asset = assets.iter().find(|asset| {
            asset["name"].as_str().is_some_and(|name| {
                lite_core::is_windows_asset_for_arch(name, std::env::consts::ARCH)
            })
        });
        let Some(asset) = asset else { continue };
        let updated = asset["updated_at"]
            .as_str()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .map_or(0, |at| at.timestamp_millis());
        return Ok(Some(ReleaseInfo {
            version: version.to_owned(),
            page: release["html_url"].as_str().unwrap_or_default().to_owned(),
            asset_name: asset["name"].as_str().unwrap_or_default().to_owned(),
            asset_url: asset["browser_download_url"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            asset_updated_ms: updated,
        }));
    }
    Ok(None)
}

/// Download the ZIP and swap the portable folder. On Windows a small
/// script waits for this process to exit, backs the old exe up as
/// `.bak`, copies the new files over (data lives elsewhere and is
/// untouched) and relaunches. Any failure before that point leaves
/// the running copy alone and points at the manual download.
fn download_update() {
    let (runtime, release) = {
        let mut lite = lock();
        if lite.update_busy {
            return;
        }
        let (Some(runtime), Some(release)) = (lite.runtime.clone(), lite.update.clone()) else {
            return;
        };
        lite.update_busy = true;
        (runtime, release)
    };
    set_update_status(format!("正在下载 {}…", release.asset_name), true, true);
    runtime.spawn(async move {
        let result = download_and_stage(&release).await;
        lock().update_busy = false;
        match result {
            Ok(staged) => {
                {
                    let mut lite = lock();
                    lite.installed_asset_ms = release.asset_updated_ms;
                }
                save_file_state();
                match launch_swap(&staged) {
                    Ok(()) => {
                        set_update_status(
                            "下载完成，正在替换并重启…".into(),
                            false,
                            true,
                        );
                        // Give the status a beat to paint, then exit so
                        // the swap script can replace the exe.
                        tokio::time::sleep(Duration::from_millis(600)).await;
                        std::process::exit(0);
                    }
                    Err(error) => {
                        set_update_status(
                            format!(
                                "已下载到 {}，自动替换失败：{error}。请手动解压覆盖，或打开 {} 下载。",
                                staged.display(),
                                release.page
                            ),
                            true,
                            false,
                        );
                    }
                }
            }
            Err(error) => {
                set_update_status(
                    format!("下载失败：{error}。可手动下载：{}", release.page),
                    true,
                    false,
                );
            }
        }
    });
}

/// Download beside the exe and unpack to a staging folder, checking
/// the ZIP really holds an exe before anything is replaced.
async fn download_and_stage(release: &ReleaseInfo) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let folder = exe.parent().ok_or("找不到程序所在目录")?.to_path_buf();
    // The update ZIP is tens of MB: the shared 30 s total timeout cut
    // it off mid-body ("error decoding response body") on every
    // mirror. Use a dedicated client with no total timeout (a read
    // timeout still catches a stalled connection), ask for identity
    // encoding so no gzip/brotli decoding can fail, stream to disk,
    // and fall through gh-proxy -> ghfast -> direct on any failure.
    let client =
        flectar_mail_core::net::proxy::http_builder(flectar_mail_core::net::proxy::Owner::App)
            .user_agent("Flectar Mail Lite")
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .build()
            .map_err(|error| format!("无法创建网络连接：{error}"))?;
    let zip_path = folder.join("flectar-mail-lite-update.zip");
    let mut last_error = String::new();
    let mut downloaded = false;
    for (index, url) in [
        format!("https://gh-proxy.com/{}", release.asset_url),
        format!("https://ghfast.top/{}", release.asset_url),
        release.asset_url.clone(),
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            set_update_status(
                format!("换一条线路继续下载 {}…", release.asset_name),
                true,
                true,
            );
        }
        match download_to_file(&client, &url, &zip_path).await {
            Ok(()) => {
                downloaded = true;
                break;
            }
            Err(error) => last_error = error,
        }
    }
    if !downloaded {
        return Err(last_error);
    }

    let staged = folder.join("flectar-mail-lite-update");
    let _ = std::fs::remove_dir_all(&staged);
    std::fs::create_dir_all(&staged).map_err(|error| error.to_string())?;
    let file = std::fs::File::open(&zip_path).map_err(|error| error.to_string())?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| format!("更新包读不懂：{error}"))?;
    let mut has_exe = false;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("更新包读不懂：{error}"))?;
        let Some(name) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            continue;
        };
        if name
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
        {
            has_exe = true;
        }
        let target = staged.join(&name);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            let mut out = std::fs::File::create(&target).map_err(|error| error.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|error| error.to_string())?;
        }
    }
    if !has_exe {
        return Err("更新包里没有程序文件".into());
    }
    Ok(staged)
}

/// Stream one update download to `path`, checking it really is a ZIP
/// of plausible size before the caller unpacks it.
async fn download_to_file(client: &reqwest::Client, url: &str, path: &Path) -> Result<(), String> {
    use std::io::Write;
    let mut response = client
        .get(url)
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()
        .await
        .map_err(|error| error.without_url().to_string())?;
    if !response.status().is_success() {
        return Err(format!("下载服务器返回 {}", response.status()));
    }
    let mut file =
        std::fs::File::create(path).map_err(|error| format!("写下载文件失败：{error}"))?;
    let mut total: u64 = 0;
    let mut magic = [0u8; 2];
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| error.without_url().to_string())?
    {
        if total == 0 && chunk.len() >= 2 {
            magic = [chunk[0], chunk[1]];
        }
        total += chunk.len() as u64;
        file.write_all(&chunk)
            .map_err(|error| format!("写下载文件失败：{error}"))?;
    }
    file.flush()
        .map_err(|error| format!("写下载文件失败：{error}"))?;
    if total <= 1024 * 1024 {
        return Err("下载到的文件太小".into());
    }
    if magic != *b"PK" {
        return Err("下载到的不是更新包".into());
    }
    Ok(())
}

/// Start the swap. Windows replaces in place via a batch script;
/// elsewhere the staged folder is left for a manual swap.
fn launch_swap(staged: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let folder = exe.parent().ok_or("找不到程序所在目录")?;
        let script = folder.join("flectar-mail-lite-update.bat");
        // Wait for this process to go, keep the old exe as .bak for
        // rollback, copy the staged files over, relaunch, clean up.
        let body = format!(
            "@echo off\r\n\
             :wait\r\n\
             tasklist /FI \"PID eq {pid}\" 2>nul | find \"{pid}\" >nul && (timeout /t 1 /nobreak >nul & goto wait)\r\n\
             copy /y \"{exe}\" \"{exe}.bak\" >nul\r\n\
             xcopy /e /y /q \"{staged}\\*\" \"{folder}\\\" >nul\r\n\
             start \"\" \"{exe}\"\r\n\
             rmdir /s /q \"{staged}\"\r\n\
             del /q \"{folder}\\flectar-mail-lite-update.zip\"\r\n\
             del \"%~f0\"\r\n",
            pid = std::process::id(),
            exe = exe.display(),
            staged = staged.display(),
            folder = folder.display(),
        );
        std::fs::write(&script, body).map_err(|error| error.to_string())?;
        std::process::Command::new("cmd")
            .args(["/C", "start", "/min", "", &script.display().to_string()])
            .spawn()
            .map_err(|error| error.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = staged;
        Err("这个系统请手动替换".into())
    }
}
