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
/// Timestamped history copies live here, one file per backup, so the
/// cloud-backup list can show, restore and delete single copies.
/// `sync.json` stays the newest pointer older versions read.
const HISTORY_DIR: &str = "flectar-mail-lite/history";
/// History copies kept per server; older ones are pruned on write.
const HISTORY_KEEP: usize = 5;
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
    ui.on_refresh_webdav_backups(refresh_backups);
    ui.on_restore_webdav_backup(|server_index, path| {
        restore_backup(server_index, path.to_string())
    });
    ui.on_delete_webdav_backup(|server_index, path| delete_backup(server_index, path.to_string()));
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

fn dav_path_url(server: &LiteWebdavServer, path: &str) -> String {
    let base = server.url.trim().trim_end_matches('/');
    format!("{base}/{path}")
}

/// This backup's history file name: timestamp first so a plain sort
/// is chronological, then version and a short device tag.
fn history_file(envelope: &lite_core::SyncEnvelope) -> String {
    let device: String = envelope
        .device_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect();
    format!(
        "{HISTORY_DIR}/backup-{}-{}-{}.json",
        envelope.updated_at_ms, envelope.version, device
    )
}

async fn dav_mkcol(client: &reqwest::Client, server: &LiteWebdavServer, path: &str) {
    let mkcol = reqwest::Method::from_bytes(b"MKCOL").expect("MKCOL is a method");
    // 201 created, 405/301 already there: both fine, the PUT decides.
    let _ = client
        .request(mkcol, dav_path_url(server, path))
        .header(reqwest::header::AUTHORIZATION, basic_auth(server))
        .send()
        .await;
}

async fn dav_put(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    path: &str,
    body: Vec<u8>,
) -> Result<(), String> {
    let response = client
        .put(dav_path_url(server, path))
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

/// Write the envelope to one server: `sync.json` (the newest pointer
/// every version reads) plus a timestamped history copy for the
/// cloud-backup list, then prune history beyond the newest few.
/// A history failure never fails the sync itself.
async fn dav_write(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    envelope: &lite_core::SyncEnvelope,
) -> Result<(), String> {
    dav_mkcol(client, server, "flectar-mail-lite").await;
    dav_mkcol(client, server, HISTORY_DIR).await;
    let body = serde_json::to_vec(envelope).map_err(|error| error.to_string())?;
    dav_put(client, server, SYNC_FILE, body.clone()).await?;
    if dav_put(client, server, &history_file(envelope), body)
        .await
        .is_ok()
    {
        prune_history(client, server).await;
    }
    Ok(())
}

/// Write only a history copy (the pre-restore safety backup), leaving
/// the newest pointer untouched until the restore itself lands.
async fn dav_write_history(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    envelope: &lite_core::SyncEnvelope,
) -> Result<(), String> {
    dav_mkcol(client, server, "flectar-mail-lite").await;
    dav_mkcol(client, server, HISTORY_DIR).await;
    let body = serde_json::to_vec(envelope).map_err(|error| error.to_string())?;
    dav_put(client, server, &history_file(envelope), body).await
}

/// One file in a PROPFIND listing.
struct DavEntry {
    /// Path relative to the server root, e.g. `flectar-mail-lite/history/backup-….json`.
    path: String,
    size: u64,
}

/// List a folder on one server (Depth: 1). `Ok(vec![])` when the
/// folder does not exist yet.
async fn dav_list(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    folder: &str,
) -> Result<Vec<DavEntry>, String> {
    let propfind = reqwest::Method::from_bytes(b"PROPFIND").expect("PROPFIND is a method");
    let response = client
        .request(propfind, dav_path_url(server, folder))
        .header(reqwest::header::AUTHORIZATION, basic_auth(server))
        .header("Depth", "1")
        .header(reqwest::header::CONTENT_TYPE, "application/xml")
        .body(
            "<?xml version=\"1.0\"?><propfind xmlns=\"DAV:\"><prop>\
             <getcontentlength/></prop></propfind>",
        )
        .send()
        .await
        .map_err(|error| format!("连接失败：{error}"))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    if !response.status().is_success() {
        return Err(format!("服务器返回 {}", response.status()));
    }
    let text = response
        .text()
        .await
        .map_err(|error| format!("读取失败：{error}"))?;
    Ok(parse_dav_listing(&text, folder))
}

/// Pull file entries out of a multistatus body without an XML parser:
/// each `<response>` block carries one `<href>` and optionally a
/// `<getcontentlength>`. Namespace prefixes vary by server, so match
/// on the local names. Only `.json` files under `folder` are kept.
fn parse_dav_listing(xml: &str, folder: &str) -> Vec<DavEntry> {
    fn tag_text<'a>(block: &'a str, local: &str) -> Option<&'a str> {
        let mut rest = block;
        loop {
            let open = rest.find('<')?;
            let after = &rest[open + 1..];
            let close = after.find('>')?;
            let name = after[..close].trim_end_matches('/').trim();
            let name = name.rsplit(':').next().unwrap_or(name);
            if name == local {
                let value = &after[close + 1..];
                let end = value.find('<')?;
                return Some(value[..end].trim());
            }
            rest = &after[close + 1..];
        }
    }
    let mut entries = Vec::new();
    // Split per response element, whatever its prefix.
    let mut rest = xml;
    while let Some(at) = rest.find("response>") {
        let block = &rest[..at];
        rest = &rest[at + "response>".len()..];
        let Some(href) = tag_text(block, "href") else {
            continue;
        };
        let href = href.trim_end_matches('/');
        let Some(name) = href.rsplit('/').next() else {
            continue;
        };
        if !name.ends_with(".json") || !href.contains(folder) {
            continue;
        }
        let size = tag_text(block, "getcontentlength")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        entries.push(DavEntry {
            path: format!("{folder}/{name}"),
            size,
        });
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries.dedup_by(|a, b| a.path == b.path);
    entries
}

/// Delete one file on one server. Already-gone counts as done.
async fn dav_delete(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    path: &str,
) -> Result<(), String> {
    let response = client
        .delete(dav_path_url(server, path))
        .header(reqwest::header::AUTHORIZATION, basic_auth(server))
        .send()
        .await
        .map_err(|error| format!("连接失败：{error}"))?;
    if response.status().is_success() || response.status() == reqwest::StatusCode::NOT_FOUND {
        Ok(())
    } else {
        Err(format!("服务器返回 {}", response.status()))
    }
}

/// Keep only the newest `HISTORY_KEEP` history copies on one server.
/// Best effort: a prune failure never fails a sync or a restore.
async fn prune_history(client: &reqwest::Client, server: &LiteWebdavServer) {
    let Ok(mut entries) = dav_list(client, server, HISTORY_DIR).await else {
        return;
    };
    if entries.len() <= HISTORY_KEEP {
        return;
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let excess = entries.len() - HISTORY_KEEP;
    for entry in entries.into_iter().take(excess) {
        let _ = dav_delete(client, server, &entry.path).await;
    }
}

/// Read one envelope file by path; `Ok(None)` when missing.
async fn dav_read_path(
    client: &reqwest::Client,
    server: &LiteWebdavServer,
    path: &str,
) -> Result<Option<lite_core::SyncEnvelope>, String> {
    let response = client
        .get(dav_path_url(server, path))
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
            let mut healed = lite_core::seal(
                &settled,
                &password,
                envelope.version,
                envelope.updated_at_ms,
                &lock().device_id.clone(),
            )?;
            stamp_meta(&mut healed, &settled);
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
            let mut envelope = lite_core::seal(
                &local_payload,
                &password,
                version,
                at,
                &lock().device_id.clone(),
            )?;
            stamp_meta(&mut envelope, &local_payload);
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

/// Human-readable label for this device in the cloud-backup list:
/// platform plus host name when the system offers one.
fn device_label() -> String {
    let platform = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "ios") {
        "iOS"
    } else {
        "Linux"
    };
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let host = host.trim();
    if host.is_empty() {
        platform.to_owned()
    } else {
        format!("{platform} · {host}")
    }
}

/// Stamp list metadata (device label + account count) onto a sealed
/// envelope. Plaintext by design, like the existing stamp fields.
fn stamp_meta(envelope: &mut lite_core::SyncEnvelope, payload: &[u8]) {
    envelope.device_name = device_label();
    envelope.account_count = serde_json::from_slice::<serde_json::Value>(payload)
        .ok()
        .and_then(|value| {
            value
                .get("accounts")
                .and_then(|accounts| accounts.as_array())
                .map(|accounts| accounts.len() as u32)
        })
        .unwrap_or(0);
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
// Cloud-backup list: per-server history copies the user can see,
// restore one of, or delete. The legacy single sync.json shows up as
// a backup too, so copies written before v0.1.3 stay reachable.
// ---------------------------------------------------------------------------

/// Display name for a server slot, matching the settings dropdown.
fn server_label(index: i32) -> &'static str {
    match index {
        1 => "InfiniCLOUD",
        2 => "自建",
        _ => "坚果云",
    }
}

fn server_by_index(settings: &Settings, index: i32) -> LiteWebdavServer {
    match index {
        1 => settings.lite.webdav_backup.clone(),
        2 => settings.lite.webdav_custom.clone(),
        _ => settings.lite.webdav_primary.clone(),
    }
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn set_backups_status(status: String, busy: bool) {
    with_ui(move |app| {
        let ui = app.global::<LiteUi>();
        ui.set_webdav_backups_status(status.into());
        ui.set_webdav_backups_busy(busy);
    });
}

/// One listed backup: which server, which file, its envelope stamp.
struct BackupRow {
    server_index: i32,
    path: String,
    envelope: lite_core::SyncEnvelope,
    size: u64,
}

/// Collect every configured server's backups, newest first per
/// server. History copies come from the history folder; the legacy
/// `sync.json` joins the list when no history copy carries its stamp.
async fn collect_backups(
    client: &reqwest::Client,
    settings: &Settings,
) -> (Vec<(i32, Vec<BackupRow>)>, Vec<String>) {
    let mut groups = Vec::new();
    let mut errors = Vec::new();
    for index in 0..3 {
        let server = server_by_index(settings, index);
        if !server.configured() {
            continue;
        }
        let mut rows: Vec<BackupRow> = Vec::new();
        match dav_list(client, &server, HISTORY_DIR).await {
            Ok(entries) => {
                for entry in entries {
                    if let Ok(Some(envelope)) = dav_read_path(client, &server, &entry.path).await {
                        rows.push(BackupRow {
                            server_index: index,
                            path: entry.path,
                            envelope,
                            size: entry.size,
                        });
                    }
                }
            }
            Err(error) => errors.push(format!("{}：{error}", server_label(index))),
        }
        if let Ok(Some(envelope)) = dav_read(client, &server).await {
            let known = rows.iter().any(|row| {
                row.envelope.updated_at_ms == envelope.updated_at_ms
                    && row.envelope.version == envelope.version
            });
            if !known {
                let size = serde_json::to_vec(&envelope).map_or(0, |body| body.len() as u64);
                rows.push(BackupRow {
                    server_index: index,
                    path: SYNC_FILE.to_owned(),
                    envelope,
                    size,
                });
            }
        }
        rows.sort_by(|a, b| b.envelope.stamp().cmp(&a.envelope.stamp()));
        groups.push((index, rows));
    }
    (groups, errors)
}

/// Push the collected groups into the LiteUi model: one heading row
/// per server (name + real directory), then its backups.
fn publish_backups(groups: Vec<(i32, Vec<BackupRow>)>) {
    let mut model: Vec<LiteBackupRow> = Vec::new();
    for (index, rows) in groups {
        model.push(LiteBackupRow {
            kind: "heading".into(),
            server_index: index,
            path: "".into(),
            title: format!(
                "{} · 目录 /{HISTORY_DIR}/（最新指针 /{SYNC_FILE}）",
                server_label(index)
            )
            .into(),
            detail: if rows.is_empty() {
                "还没有云备份，点「备份到 WebDAV」生成第一份。".into()
            } else {
                format!("共 {} 份，自动保留最近 {HISTORY_KEEP} 份。", rows.len()).into()
            },
            latest: false,
        });
        for (position, row) in rows.into_iter().enumerate() {
            let device = if row.envelope.device_name.trim().is_empty() {
                let short: String = row.envelope.device_id.chars().take(8).collect();
                format!("设备 {short}")
            } else {
                row.envelope.device_name.clone()
            };
            let accounts = if row.envelope.account_count > 0 {
                format!("{} 个账号", row.envelope.account_count)
            } else {
                "账号数未知（旧版备份）".to_owned()
            };
            model.push(LiteBackupRow {
                kind: "backup".into(),
                server_index: row.server_index,
                path: row.path.into(),
                title: format!(
                    "{}{}",
                    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(
                        row.envelope.updated_at_ms
                    )
                    .map(|at| at
                        .with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string())
                    .unwrap_or_default(),
                    if position == 0 { " · 最新" } else { "" }
                )
                .into(),
                detail: format!("{device} · {accounts} · {}", size_label(row.size)).into(),
                latest: position == 0,
            });
        }
    }
    with_ui(move |app| {
        app.global::<LiteUi>()
            .set_webdav_backups(ModelRc::new(VecModel::from(model)));
    });
}

fn refresh_backups() {
    let (core, runtime) = {
        let lite = lock();
        match (lite.core.clone(), lite.runtime.clone()) {
            (Some(core), Some(runtime)) => (core, runtime),
            _ => return,
        }
    };
    set_backups_status("正在读取云端备份…".into(), true);
    runtime.spawn(async move {
        let result = async {
            let settings = core
                .get_settings()
                .await
                .map_err(|error| error.to_string())?;
            if !settings.lite.webdav_configured() {
                return Err("还没配置 WebDAV：先填服务器账号和应用密码。".to_string());
            }
            let client = http_client()?;
            Ok(collect_backups(&client, &settings).await)
        }
        .await;
        match result {
            Ok((groups, errors)) => {
                publish_backups(groups);
                if errors.is_empty() {
                    set_backups_status(
                        "恢复前会自动备份当前设置，恢复错了能退回。删除只删云端那一份，不删本地账号。"
                            .into(),
                        false,
                    );
                } else {
                    set_backups_status(format!("部分读取失败：{}", errors.join("；")), false);
                }
            }
            Err(message) => set_backups_status(message, false),
        }
    });
}

/// Restore one chosen backup. Current settings are first saved as a
/// history copy on that server (the rollback), then the chosen copy
/// is applied and written back as the new newest everywhere, so the
/// next sync does not undo the restore.
fn restore_backup(server_index: i32, path: String) {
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
    set_backups_status("正在恢复…".into(), true);
    runtime.spawn(async move {
        let result = restore_backup_inner(&core, server_index, &path).await;
        lock().syncing = false;
        with_ui(|app| app.global::<LiteUi>().set_webdav_syncing(false));
        match result {
            Ok(message) => {
                set_webdav_status(
                    message.clone(),
                    format!("WebDAV 已同步 {}", time_label(now_ms())),
                    "ok",
                );
                set_backups_status(message, false);
            }
            Err(message) => set_backups_status(format!("恢复失败：{message}"), false),
        }
        refresh_backups();
    });
}

async fn restore_backup_inner(
    core: &Core,
    server_index: i32,
    path: &str,
) -> Result<String, String> {
    let settings = core
        .get_settings()
        .await
        .map_err(|error| error.to_string())?;
    let server = server_by_index(&settings, server_index);
    if !server.configured() {
        return Err(format!("{} 还没配置", server_label(server_index)));
    }
    let password = settings.lite.sync_password().ok_or("没有可用的同步密码")?;
    let client = http_client()?;
    let envelope = dav_read_path(&client, &server, path)
        .await?
        .ok_or("这份备份已经不在云端了，刷新列表再选")?;
    let payload = lite_core::open(&envelope, &password)?;

    // Rollback copy of the current settings, history-only.
    let current = build_payload(core).await?;
    let mut safety = lite_core::seal(
        &current,
        &password,
        envelope.version + 1,
        now_ms().max(envelope.updated_at_ms + 1),
        &lock().device_id.clone(),
    )?;
    stamp_meta(&mut safety, &current);
    dav_write_history(&client, &server, &safety)
        .await
        .map_err(|error| format!("恢复前备份当前设置失败，已取消恢复：{error}"))?;

    let notes = apply_payload(core, &payload).await?;
    let settled = build_payload(core).await?;
    let settled_hash = lite_core::payload_hash(&settled);
    let at = now_ms().max(safety.updated_at_ms + 1);
    let mut restored = lite_core::seal(
        &settled,
        &password,
        safety.version + 1,
        at,
        &lock().device_id.clone(),
    )?;
    stamp_meta(&mut restored, &settled);
    let servers: Vec<(String, LiteWebdavServer)> = settings
        .lite
        .webdav_servers()
        .into_iter()
        .map(|(name, server)| (name.to_owned(), server.clone()))
        .collect();
    let failures = write_all(&client, &servers, &restored).await;
    adopt(&restored, &settled_hash);
    let mut message = format!(
        "已恢复 {} {} 的备份，恢复前的设置已另存一份可退回",
        server_label(server_index),
        time_label(envelope.updated_at_ms)
    );
    if !notes.is_empty() {
        message.push_str(&format!("；{}", notes.join("；")));
    }
    if !failures.is_empty() {
        message.push_str(&format!("；写回失败 {}", failures.join("；")));
    }
    Ok(message)
}

/// Delete one cloud backup copy. Cloud only; local accounts and the
/// other servers' copies stay. The UI asks for confirmation first.
fn delete_backup(server_index: i32, path: String) {
    let (core, runtime) = {
        let lite = lock();
        match (lite.core.clone(), lite.runtime.clone()) {
            (Some(core), Some(runtime)) => (core, runtime),
            _ => return,
        }
    };
    set_backups_status("正在删除…".into(), true);
    runtime.spawn(async move {
        let result = async {
            let settings = core
                .get_settings()
                .await
                .map_err(|error| error.to_string())?;
            let server = server_by_index(&settings, server_index);
            if !server.configured() {
                return Err(format!("{} 还没配置", server_label(server_index)));
            }
            // Only our own backup files may be deleted from here.
            if path != SYNC_FILE && !path.starts_with(&format!("{HISTORY_DIR}/backup-")) {
                return Err("只能删除云端备份文件".to_string());
            }
            let client = http_client()?;
            dav_delete(&client, &server, &path).await
        }
        .await;
        match result {
            Ok(()) => set_backups_status(
                format!(
                    "已删除 {} 的这一份云备份，本地账号没动。",
                    server_label(server_index)
                ),
                false,
            ),
            Err(message) => set_backups_status(format!("删除失败：{message}"), false),
        }
        refresh_backups();
    });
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
