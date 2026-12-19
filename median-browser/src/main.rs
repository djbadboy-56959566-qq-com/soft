//! Median Browser for Windows (unofficial local build): native Win32
//! tabs/toolbar + system WebView2 rendering, Android Median feature set
//! re-implemented for desktop. Name follows the official Median Browser
//! (bi-box/Median, GPL-3.0); not an official build, not published.
//! Startup must never fail silently: window first, step log to
//! %TEMP%\MedianBrowser.log, Chinese dialog on every failure.
//! All dialogs are the self-drawn centered rounded theme window
//! (v13::show_prompt / show_message_dialog, item 10 baseline);
//! the system MessageBox remains only as creation-failure fallback;
//! panic/crash messages use the same rounded dialog in a clean
//! child process (--median-crash-dialog).
//! STATE is only ever accessed with try_borrow/try_borrow_mut and never
//! held across Win32/WebView2 calls (they reenter wnd_proc/callbacks).
#![windows_subsystem = "windows"]

mod data;
mod logic;
mod net;
mod pages;
mod v13;

use data::{now_secs, Store, VaultEntry};
use logic::AdRules;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    BytesReceivedChangedEventHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DocumentTitleChangedEventHandler,
    ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler,
    DownloadStartingEventHandler, FocusChangedEventHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler,
    NewWindowRequestedEventHandler,
    SourceChangedEventHandler, StateChangedEventHandler, TrySuspendCompletedHandler,
    WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler,
};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

const TOOLBAR_H: i32 = 42;
/// Bookmark bar row under the toolbar (v1.3.0).
const BOOKMARK_BAR_H: i32 = 30;
/// Toolbar + bookmark bar: content starts below this.
const CHROME_H: i32 = TOOLBAR_H + BOOKMARK_BAR_H;
const PANE_HEAD_H: i32 = 32;
const ID_BACK: usize = 101;
const ID_FORWARD: usize = 102;
const ID_RELOAD: usize = 103;
const ID_HOME: usize = 104;
const ID_EDIT: usize = 105;
const ID_STAR: usize = 106;
const ID_DL: usize = 107;
const ID_MENU: usize = 108;
const ID_PLUS: usize = 109;
const ID_SPLIT: usize = 110;
const ID_COLLAPSE: usize = 111;
const ID_PANE_L: usize = 112;
const ID_PANE_R: usize = 113;
const ID_PANE_CLOSE_L: usize = 114;
const ID_PANE_CLOSE_R: usize = 115;
const ID_ONETAB: usize = 116;
const ID_INCOGNITO: usize = 117;
const ID_SITEINFO: usize = 118;
const TIMER_SUSPEND: usize = 1;
const TIMER_TOOLTIP: usize = 2;
const ID_TAB_BASE: usize = 1000;
const ID_CLOSE_BASE: usize = 2000;
const ID_MENU_BASE: usize = 400;
const WM_APP_ACTION: u32 = WM_USER + 1;
const WM_APP_NEW_TAB: u32 = WM_USER + 2;
const WM_APP_NET: u32 = WM_USER + 3;
const WM_APP_CMD: u32 = WM_USER + 4;
const WM_APP_SPLIT_OPEN: u32 = WM_USER + 5;
const BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
const ASYNC_TIMEOUT: Duration = Duration::from_secs(30);
const EM_SETSEL: u32 = 0x00B1;
const VERSION: &str = "1.3.1";

#[derive(Clone, PartialEq)]
enum TabKind {
    Web,
    Home,
    Panel(String),
    Reading,
}

struct Tab {
    id: u64,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    title: String,
    url: String,
    kind: TabKind,
    zoom: f64,
    split_pane: bool,
    last_active: Instant,
    suspended: bool,
}

struct NetDone {
    kind: String,
    ok: bool,
    msg: String,
    body: String,
    extra: String,
    tab_id: u64,
}

struct State {
    hwnd: HWND,
    back: HWND,
    forward: HWND,
    reload: HWND,
    home_btn: HWND,
    edit: HWND,
    star: HWND,
    dl_btn: HWND,
    incognito_btn: HWND,
    site_btn: HWND,
    bm_bar: HWND,
    menu_btn: HWND,
    plus_btn: HWND,
    split_btn: HWND,
    onetab_btn: HWND,
    collapse_btn: HWND,
    pane_l: HWND,
    pane_r: HWND,
    pane_close_l: HWND,
    pane_close_r: HWND,
    split_id: Option<u64>,
    split_ratio: f64,
    focus_right: bool,
    drag_divider: bool,
    pending_same_tab: Option<(u64, Instant)>,
    tab_btns: Vec<(usize, HWND, HWND)>,
    env: Option<ICoreWebView2Environment>,
    tabs: Vec<Tab>,
    active: usize,
    next_tab_id: u64,
    store: Store,
    data_dir: PathBuf,
    private: bool,
    rules: AdRules,
    builtin_count: usize,
    download_ops: HashMap<u64, ICoreWebView2DownloadOperation>,
    vault: Vec<VaultEntry>,
    vault_locked: bool,
    last_msg: String,
    last_msg_err: bool,
    pending_pw_save: bool,
    pending_reading: bool,
    pending_offline: bool,
    pending_find: bool,
    pending_translate: Option<u64>,
    last_dl_refresh: Instant,
    /// download id -> tab id that started it (suspend protection)
    download_tab: HashMap<u64, u64>,
    update_info: Option<logic::UpdateInfo>,
    update_busy: String, // "" / "checking" / "downloading"
    update_progress_pct: u32,
    update_progress_line: String,
    /// WebDAV auto-sync: when data last changed / a sync is running /
    /// when the last auto attempt started (debounce + min interval).
    sync_dirty_since: Option<Instant>,
    sync_busy: bool,
    sync_last_attempt: Option<Instant>,
    /// Cloud backup versions (WebDAV): expand/collapse, loaded list
    /// (name, size) newest first, and a busy guard for cloud ops.
    cloud_expanded: bool,
    cloud_loaded: bool,
    cloud_busy: bool,
    cloud_backups: Vec<(String, u64)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// Set while applying a sync result so its save does not re-dirty.
    static SUPPRESS_SYNC_DIRTY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn with_state<R>(f: impl FnOnce(&State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(f)))
}
fn with_state_mut<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

fn log(step: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("MedianBrowser.log"))
    {
        let _ = writeln!(f, "{step}");
        let _ = f.flush();
    }
}

/// System MessageBox, ONLY as fallback when the rounded dialog
/// window cannot be created (or the crash-dialog child cannot
/// start). Everywhere else use msg_box / crash_dialog.
fn msg_box_system(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let t = wide(text);
    let c = wide("Median Browser");
    unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), style) }
}

/// Unified dialog (item 10): every 提示/确认/错误 popup goes through
/// the self-drawn centered rounded theme window, preserving the
/// MB_* button semantics and ID* return values of the old calls.
fn msg_box(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    match v13::show_message_dialog(text, style.0) {
        Some(result) => MESSAGEBOX_RESULT(result),
        None => {
            log("dialog: rounded window unavailable, system MessageBox fallback");
            msg_box_system(text, style)
        }
    }
}

fn fail(step: &str, code: i32) {
    log(&format!("FAIL step={step} code=0x{:08X}", code as u32));
    msg_box(
        &format!(
            "启动失败，卡在「{step}」这一步。\n错误代码：0x{:08X}\n\n详细记录在临时文件夹的 MedianBrowser.log 里，\n把这个文件或本弹窗截图发给开发者即可定位。",
            code as u32
        ),
        MB_OK | MB_ICONERROR,
    );
}

/// Show a crash/panic message in the unified rounded dialog by
/// re-launching this exe as a clean child process
/// (--median-crash-dialog <text>): creating windows in the crashed
/// process is unsafe, a fresh process is not. Falls back to the
/// system MessageBox only if the child cannot start.
fn crash_dialog(text: &str) {
    let spawned = std::env::current_exe().ok().and_then(|exe| {
        std::process::Command::new(exe)
            .arg("--median-crash-dialog")
            .arg(text)
            .spawn()
            .ok()
    });
    if spawned.is_none() {
        msg_box_system(text, MB_OK | MB_ICONERROR);
    }
}

unsafe extern "system" fn unhandled_filter(info: *const EXCEPTION_POINTERS) -> i32 {
    let (code, addr) = if info.is_null() || (*info).ExceptionRecord.is_null() {
        (0u32, 0usize)
    } else {
        let rec = &*(*info).ExceptionRecord;
        (rec.ExceptionCode.0 as u32, rec.ExceptionAddress as usize)
    };
    log(&format!("CRASH unhandled exception code=0x{code:08X} addr=0x{addr:X}"));
    crash_dialog(
        &format!("程序崩溃了。\n异常代码：0x{code:08X}\n地址：0x{addr:X}\n\n记录已写入临时文件夹的 MedianBrowser.log。"),
    );
    1
}

fn install_diagnostics() {
    log("start: main entered");
    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIC {info}"));
        crash_dialog(
            &format!("程序内部出错（panic）。\n{info}\n\n记录已写入临时文件夹的 MedianBrowser.log。"),
        );
    }));
    unsafe { SetUnhandledExceptionFilter(Some(unhandled_filter)) };
    log("start: diagnostics installed");
}

// ---------- WebView2 runtime presence / bootstrapper (from skeleton) ----------
fn runtime_present() -> (bool, i32, String) {
    unsafe {
        let mut version = PWSTR::null();
        let hr = GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version);
        let hr_code = match &hr { Ok(()) => 0, Err(e) => e.code().0 };
        let text = pwstr_to_string(version);
        (hr.is_ok() && !text.is_empty(), hr_code, text)
    }
}

fn download_bootstrapper(dest: &std::path::Path) -> std::result::Result<(), i32> {
    type UrlDownloadToFileW = unsafe extern "system" fn(
        *mut core::ffi::c_void, PCWSTR, PCWSTR, u32, *mut core::ffi::c_void,
    ) -> HRESULT;
    let dll = wide("urlmon.dll");
    let module = unsafe { LoadLibraryW(PCWSTR(dll.as_ptr())) }.map_err(|e| e.code().0)?;
    let name = b"URLDownloadToFileW\0";
    let proc = unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) }.ok_or(0x8007007Fu32 as i32)?;
    let func: UrlDownloadToFileW = unsafe { std::mem::transmute(proc) };
    let url_w = wide(BOOTSTRAPPER_URL);
    let path_w = wide(&dest.to_string_lossy());
    let hr = unsafe { func(std::ptr::null_mut(), PCWSTR(url_w.as_ptr()), PCWSTR(path_w.as_ptr()), 0, std::ptr::null_mut()) };
    if hr.is_ok() && dest.exists() { Ok(()) } else { Err(hr.0) }
}

fn ensure_runtime() -> bool {
    let (present, hr, version) = runtime_present();
    log(&format!("runtime check: present={present} hr=0x{:08X} version={version}", hr as u32));
    if present {
        return true;
    }
    let answer = msg_box(
        "这台电脑没有安装 WebView2 运行时，浏览器内核缺失，无法打开网页。\n\n是否现在从微软官网下载官方引导程序（约 2MB）并安装？\n引导程序会再从微软服务器下载完整运行时，需要联网，安装可能需要几分钟。\n\n点“是”开始下载安装，点“否”退出。",
        MB_YESNO | MB_ICONQUESTION,
    );
    if answer != IDYES {
        log("runtime: user declined bootstrapper");
        msg_box("已取消。没有 WebView2 运行时本程序无法运行。\n以后想装时，重新打开本程序即可，或到微软官网搜索 WebView2 Runtime 下载。", MB_OK | MB_ICONINFORMATION);
        return false;
    }
    let setup = std::env::temp_dir().join("MicrosoftEdgeWebview2Setup.exe");
    log("runtime: downloading bootstrapper");
    if let Err(code) = download_bootstrapper(&setup) {
        fail("下载 WebView2 引导程序", code);
        return false;
    }
    log("runtime: running bootstrapper");
    match std::process::Command::new(&setup).status() {
        Ok(s) if s.success() => {}
        Ok(s) => { fail("安装 WebView2 运行时", s.code().unwrap_or(-1)); return false; }
        Err(e) => { fail("启动 WebView2 安装程序", e.raw_os_error().unwrap_or(-1)); return false; }
    }
    let (present, hr, version) = runtime_present();
    log(&format!("runtime recheck: present={present} hr=0x{:08X} version={version}", hr as u32));
    if present { true } else { fail("安装后检测 WebView2 运行时", hr); false }
}

// ---------- store helpers ----------
fn save_store() {
    // Incognito (v1.3.0): never write data.json at all; the temp
    // profile is deleted on close and nothing persists.
    if with_state(|s| s.private).unwrap_or(false) {
        v13::refresh_bookmark_bar();
        return;
    }
    let snapshot = with_state(|s| (s.store.clone(), s.data_dir.clone()));
    if let Some((store, dir)) = snapshot {
        store.save(&dir);
    }
    v13::refresh_bookmark_bar();
    // Data changed: schedule a debounced WebDAV auto-sync when enabled
    // and the account is filled in. Unconfigured = silently do nothing.
    if !SUPPRESS_SYNC_DIRTY.with(|c| c.get()) {
        with_state_mut(|s| {
            if !s.private
                && s.store.webdav.auto_sync
                && !s.store.webdav.server.trim().is_empty()
                && !s.store.webdav.user.trim().is_empty()
                && !s.store.webdav.pass_enc.is_empty()
            {
                s.sync_dirty_since = Some(Instant::now());
            }
        });
    }
}

fn save_store_quiet() {
    SUPPRESS_SYNC_DIRTY.with(|c| c.set(true));
    save_store();
    SUPPRESS_SYNC_DIRTY.with(|c| c.set(false));
}

fn rebuild_rules() {
    with_state_mut(|s| {
        let mut rules = logic::parse_rules(logic::BUILTIN_RULES);
        s.builtin_count = rules.count();
        for sub in &s.store.subscriptions {
            if sub.enabled && !sub.rules_text.is_empty() {
                rules.merge(logic::parse_rules(&sub.rules_text));
            }
        }
        if !s.store.custom_rules.is_empty() {
            rules.merge(logic::parse_rules(&s.store.custom_rules));
        }
        s.rules = rules;
    });
}

fn sub_rules_path(data_dir: &PathBuf, name: &str) -> PathBuf {
    let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    data_dir.join("subscriptions").join(format!("{safe}.txt"))
}

fn load_subscription_rules() {
    let (dir, names) = with_state(|s| {
        (s.data_dir.clone(), s.store.subscriptions.iter().map(|x| x.name.clone()).collect::<Vec<_>>())
    }).unwrap_or((PathBuf::new(), Vec::new()));
    let texts: Vec<String> = names.iter()
        .map(|n| std::fs::read_to_string(sub_rules_path(&dir, n)).unwrap_or_default())
        .collect();
    with_state_mut(|s| {
        for (sub, text) in s.store.subscriptions.iter_mut().zip(texts) {
            if !text.is_empty() {
                sub.rule_count = logic::parse_rules(&text).count();
                sub.rules_text = text;
            }
        }
    });
}

fn vault_load() {
    let enc = with_state(|s| s.store.vault_enc.clone()).unwrap_or_default();
    if enc.is_empty() {
        return;
    }
    let decoded = logic::b64_decode(&enc).and_then(|b| net::dpapi_unprotect(&b));
    match decoded.and_then(|b| serde_json::from_slice::<Vec<VaultEntry>>(&b).ok()) {
        Some(entries) => with_state_mut(|s| s.vault = entries),
        None => with_state_mut(|s| s.vault_locked = true),
    };
}

fn vault_save() {
    let json = with_state(|s| serde_json::to_vec(&s.vault).unwrap_or_default()).unwrap_or_default();
    if let Some(enc) = net::dpapi_protect(&json) {
        with_state_mut(|s| {
            s.store.vault_enc = logic::b64_encode(&enc);
            s.vault_locked = false;
        });
        save_store();
    } else {
        msg_box("DPAPI 加密失败（crypt32 不可用），密码未保存。", MB_OK | MB_ICONERROR);
    }
}

fn webdav_password() -> String {
    let enc = with_state(|s| s.store.webdav.pass_enc.clone()).unwrap_or_default();
    if let Some(plain) = enc.strip_prefix("plain:") {
        return plain.to_string();
    }
    logic::b64_decode(&enc)
        .and_then(|b| net::dpapi_unprotect(&b))
        .map(|b| String::from_utf8_lossy(&b).to_string())
        .unwrap_or_default()
}

fn set_webdav_password(pass: &str) {
    let stored = match net::dpapi_protect(pass.as_bytes()) {
        Some(enc) => logic::b64_encode(&enc),
        None => format!("plain:{pass}"),
    };
    with_state_mut(|s| s.store.webdav.pass_enc = stored);
}

fn random_bytes(n: usize) -> Vec<u8> {
    let seed = format!(
        "{}-{}-{:?}",
        std::process::id(),
        now_secs(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    );
    let h = logic::sha256(seed.as_bytes());
    h[..n.min(32)].to_vec()
}

fn set_msg(msg: &str, err: bool) {
    with_state_mut(|s| {
        s.last_msg = msg.to_string();
        s.last_msg_err = err;
    });
}


// ---------- flat owner-drawn chrome (toolbar / tabs / address capsule) ----------
// Vector icons drawn with GDI lines: no reliance on symbol fonts (the
// stripped Windows showed tiny/missing glyphs) or the theme service.
fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | (g << 8) | (b << 16))
}

/// Draw the official Median icon from exe resources (id 1, app.rc)
/// at native resolution. Used in the caption overlay and bookmark
/// bar so both show the real official icon, never a drawn triangle
/// or emoji-font glyph (v1.3.1 bug 1). Icons must not be changed
/// casually: this is the official asset, unchanged.
fn draw_official_icon(hdc: Gdi::HDC, x: i32, y: i32, size: i32) {
    unsafe {
        let hinstance = GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).unwrap_or_default();
        if let Ok(icon) = LoadImageW(
            Some(hinstance),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            size,
            size,
            LR_SHARED,
        ) {
            let _ = DrawIconEx(
                hdc, x, y, HICON(icon.0), size, size, 0, None, DI_NORMAL,
            );
        }
    }
}
const COL_STRIP: (u32, u32, u32) = (0xE8, 0xEC, 0xF3);
const COL_TAB_OFF: (u32, u32, u32) = (0xDB, 0xE1, 0xEC);
const COL_TAB_HOVER: (u32, u32, u32) = (0xE4, 0xEA, 0xF4);
const COL_ICON: (u32, u32, u32) = (0x33, 0x40, 0x5A);
const COL_ICON_OFF: (u32, u32, u32) = (0xB7, 0xC0, 0xD0);
const COL_HOVER: (u32, u32, u32) = (0xEE, 0xF2, 0xF9);
const COL_PRESS: (u32, u32, u32) = (0xDB, 0xE7, 0xF7);
const COL_CAPSULE: (u32, u32, u32) = (0xF0, 0xF3, 0xF8);
const COL_ACCENT: (u32, u32, u32) = (0x2F, 0x7D, 0xE1);
const COL_STAR: (u32, u32, u32) = (0xF0, 0xA0, 0x20);
const COL_TEXT: (u32, u32, u32) = (0x1C, 0x23, 0x30);
const COL_TAB_TEXT: (u32, u32, u32) = (0x4A, 0x54, 0x68);

// Theme color (v1.1.0): primary color drives owner-drawn chrome;
// internal pages get the same palette as CSS variables via pages::set_theme.
thread_local! {
    static THEME_PRIMARY: Cell<(u32, u32, u32)> = const { Cell::new(COL_ACCENT) };
}
fn theme_primary() -> (u32, u32, u32) { THEME_PRIMARY.with(|c| c.get()) }
fn theme_hover() -> (u32, u32, u32) { logic::theme_palette(theme_primary()).2 }
fn theme_press() -> (u32, u32, u32) { logic::theme_palette(theme_primary()).3 }
fn theme_strip() -> (u32, u32, u32) { logic::theme_palette(theme_primary()).4 }
thread_local! {
    /// Incognito window (v1.3.0): dark chrome following theme color.
    static PRIVATE_MODE: Cell<bool> = const { Cell::new(false) };
    /// Current page is https (site-info lock icon).
    static SECURE_SITE: Cell<bool> = const { Cell::new(false) };
}
fn chrome_bg() -> (u32, u32, u32) {
    if PRIVATE_MODE.with(|c| c.get()) {
        logic::incognito_palette(theme_primary()).0
    } else {
        (0xFF, 0xFF, 0xFF)
    }
}
fn chrome_text() -> (u32, u32, u32) {
    if PRIVATE_MODE.with(|c| c.get()) { (0xED, 0xF1, 0xF7) } else { COL_TEXT }
}
fn chrome_icon() -> (u32, u32, u32) {
    if PRIVATE_MODE.with(|c| c.get()) { (0xC7, 0xD2, 0xE2) } else { COL_ICON }
}
fn strip_bg() -> (u32, u32, u32) {
    if PRIVATE_MODE.with(|c| c.get()) {
        logic::incognito_palette(theme_primary()).1
    } else {
        theme_strip()
    }
}

fn apply_theme(color: &str) {
    if let Some(c) = logic::parse_hex_color(color) {
        THEME_PRIMARY.with(|t| t.set(c));
    }
    pages::set_theme(color);
    // repaint chrome (toolbar/sidebar/capsule) with the new palette
    if let Some(hwnd) = with_state(|s| s.hwnd) {
        unsafe { let _ = Gdi::InvalidateRect(Some(hwnd), None, true); }
    }
    v13::refresh_bookmark_bar();
    // caption version pill follows the theme color (item 12)
    v13::refresh_caption_overlay();
}

thread_local! {
    static HOVER_BTN: Cell<isize> = const { Cell::new(0) };
    static PRESS_BTN: Cell<isize> = const { Cell::new(0) };
    static BOOKMARKED: Cell<bool> = const { Cell::new(false) };
    static CAN_BACK: Cell<bool> = const { Cell::new(false) };
    static CAN_FWD: Cell<bool> = const { Cell::new(false) };
    static ACTIVE_TAB: Cell<usize> = const { Cell::new(0) };
    static EDIT_FOCUS: Cell<bool> = const { Cell::new(false) };
    static EDIT_RECT: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    static SIDEBAR_COLLAPSED: Cell<bool> = const { Cell::new(false) };
    /// Drag-adjustable sidebar width (v1.2.0); persisted in settings.
    static SIDEBAR_WIDTH: Cell<i32> = const { Cell::new(170) };
    static SIDEBAR_DRAG: Cell<bool> = const { Cell::new(false) };
    /// True while restoring the saved session: suppress session saves
    /// so a crash mid-restore cannot overwrite the full saved list.
    static SESSION_RESTORING: Cell<bool> = const { Cell::new(false) };
    static SPLIT_ON: Cell<bool> = const { Cell::new(false) };
    // indices (into tabs vec) currently suspended, for sidebar fading
    static SUSPENDED_TABS: RefCell<std::collections::HashSet<usize>> =
        RefCell::new(std::collections::HashSet::new());
    static ORIG_PROCS: RefCell<HashMap<isize, isize>> = RefCell::new(HashMap::new());
    // 4x supersampling transform for owner-drawn chrome: drawing helpers
    // map logical coords through (v - origin) * scale into an offscreen
    // bitmap, which is then HALFTONE-downscaled -> antialiased edges
    // with plain GDI (no gdiplus dependency on stripped Windows).
    static SS_SCALE: Cell<i32> = const { Cell::new(1) };
    static SS_OX: Cell<i32> = const { Cell::new(0) };
    static SS_OY: Cell<i32> = const { Cell::new(0) };
}

fn ss() -> i32 { SS_SCALE.with(|c| c.get()) }
fn tx(x: i32) -> i32 { (x - SS_OX.with(|c| c.get())) * ss() }
fn ty(y: i32) -> i32 { (y - SS_OY.with(|c| c.get())) * ss() }
fn trect(rc: &RECT) -> RECT {
    RECT { left: tx(rc.left), top: ty(rc.top), right: tx(rc.right), bottom: ty(rc.bottom) }
}
fn tpen(w: i32) -> i32 { (w * ss()).max(1) }

/// Render `draw` into a 4x offscreen bitmap covering `rc`, then
/// HALFTONE-shrink it onto `hdc`. Falls back to direct drawing.
fn with_supersample(hdc: Gdi::HDC, rc: &RECT, draw: impl FnOnce(Gdi::HDC)) {
    const S: i32 = 4;
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 0 || h <= 0 || w > 8192 || h > 1024 {
        draw(hdc);
        return;
    }
    unsafe {
        let mem = Gdi::CreateCompatibleDC(Some(hdc));
        if mem.0.is_null() {
            draw(hdc);
            return;
        }
        let bmp = Gdi::CreateCompatibleBitmap(hdc, w * S, h * S);
        if bmp.0.is_null() {
            let _ = Gdi::DeleteDC(mem);
            draw(hdc);
            return;
        }
        let old = Gdi::SelectObject(mem, Gdi::HGDIOBJ(bmp.0));
        SS_SCALE.with(|c| c.set(S));
        SS_OX.with(|c| c.set(rc.left));
        SS_OY.with(|c| c.set(rc.top));
        draw(mem);
        SS_SCALE.with(|c| c.set(1));
        SS_OX.with(|c| c.set(0));
        SS_OY.with(|c| c.set(0));
        let _ = Gdi::SetStretchBltMode(hdc, Gdi::HALFTONE);
        let _ = Gdi::SetBrushOrgEx(hdc, 0, 0, None);
        let _ = Gdi::StretchBlt(
            hdc, rc.left, rc.top, w, h, Some(mem), 0, 0, w * S, h * S, Gdi::SRCCOPY,
        );
        let _ = Gdi::SelectObject(mem, old);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(bmp.0));
        let _ = Gdi::DeleteDC(mem);
    }
}

fn orig_proc(hwnd: HWND) -> Option<WNDPROC> {
    ORIG_PROCS.with(|m| {
        m.try_borrow().ok().and_then(|m| m.get(&(hwnd.0 as isize)).copied())
    }).map(|p| unsafe { std::mem::transmute::<isize, WNDPROC>(p) })
}

fn subclass(hwnd: HWND, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) {
    let orig = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as isize) };
    if orig != 0 {
        ORIG_PROCS.with(|m| {
            if let Ok(mut m) = m.try_borrow_mut() {
                m.insert(hwnd.0 as isize, orig);
            }
        });
    }
}

unsafe extern "system" fn flat_btn_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let me = hwnd.0 as isize;
    match msg {
        WM_MOUSEMOVE => {
            if HOVER_BTN.with(|c| c.get()) != me {
                HOVER_BTN.with(|c| c.set(me));
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
            }
        }
        0x02A3 => { // WM_MOUSELEAVE
            if HOVER_BTN.with(|c| c.get()) == me {
                HOVER_BTN.with(|c| c.set(0));
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_LBUTTONDOWN => {
            PRESS_BTN.with(|c| c.set(me));
            let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        WM_LBUTTONUP => {
            PRESS_BTN.with(|c| c.set(0));
            let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        WM_DESTROY => {
            if HOVER_BTN.with(|c| c.get()) == me {
                HOVER_BTN.with(|c| c.set(0));
            }
            if PRESS_BTN.with(|c| c.get()) == me {
                PRESS_BTN.with(|c| c.set(0));
            }
            ORIG_PROCS.with(|m| {
                if let Ok(mut m) = m.try_borrow_mut() {
                    m.remove(&me);
                }
            });
        }
        _ => {}
    }
    match orig_proc(hwnd) {
        Some(p) => CallWindowProcW(p, hwnd, msg, wparam, lparam),
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // v1.3.0: custom context menu with 粘贴并转到/粘贴并搜索 on top,
    // standard edit items below (undo/cut/copy/paste/delete/select all)
    if msg == WM_CONTEXTMENU {
        let mut pt = POINT {
            x: (lparam.0 & 0xffff) as i16 as i32,
            y: ((lparam.0 >> 16) & 0xffff) as i16 as i32,
        };
        if pt.x == -1 && pt.y == -1 {
            // keyboard invocation: anchor under the edit
            let mut rc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rc);
            pt = POINT { x: rc.left, y: rc.bottom };
        }
        let _ = SetFocus(Some(hwnd));
        v13::edit_context_menu(hwnd, pt);
        return LRESULT(0);
    }
    match msg {
        WM_SETFOCUS | WM_KILLFOCUS => {
            EDIT_FOCUS.with(|c| c.set(msg == WM_SETFOCUS));
            if let Ok(parent) = GetParent(hwnd) {
                let strip = RECT { left: 0, top: 0, right: 100000, bottom: TOOLBAR_H };
                let _ = Gdi::InvalidateRect(Some(parent), Some(&strip), true);
                let _ = Gdi::InvalidateRect(Some(hwnd), None, true);
            }
        }
        WM_DESTROY => {
            ORIG_PROCS.with(|m| {
                if let Ok(mut m) = m.try_borrow_mut() {
                    m.remove(&(hwnd.0 as isize));
                }
            });
        }
        _ => {}
    }
    match orig_proc(hwnd) {
        Some(p) => CallWindowProcW(p, hwnd, msg, wparam, lparam),
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Site-info button (v1.3.0): click = site info panel, press-drag to
/// the bookmark bar = bookmark there. Drag suppresses the click.
unsafe extern "system" fn site_btn_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let me = hwnd.0 as isize;
    match msg {
        WM_MOUSEMOVE => {
            if HOVER_BTN.with(|c| c.get()) != me {
                HOVER_BTN.with(|c| c.set(me));
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
            }
            v13::drag_move();
            return LRESULT(0);
        }
        0x02A3 => { // WM_MOUSELEAVE
            if HOVER_BTN.with(|c| c.get()) == me {
                HOVER_BTN.with(|c| c.set(0));
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            PRESS_BTN.with(|c| c.set(me));
            let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
            if let Some((_, _, _, url, kind)) = active_webview() {
                if kind == TabKind::Web && url.starts_with("http") {
                    let title = with_state(|s| {
                        s.tabs.iter().find(|t| t.url == url)
                            .map(|t| if t.title.is_empty() { url.clone() } else { t.title.clone() })
                            .unwrap_or_default()
                    }).unwrap_or_default();
                    v13::drag_begin(url, title);
                }
            }
            let _ = SetCapture(hwnd);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            PRESS_BTN.with(|c| c.set(0));
            let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
            let _ = ReleaseCapture();
            if !v13::drag_end() {
                v13::site_info_clicked();
            }
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            v13::drag_cancel();
            return LRESULT(0);
        }
        WM_DESTROY => {
            ORIG_PROCS.with(|m| {
                if let Ok(mut m) = m.try_borrow_mut() {
                    m.remove(&me);
                }
            });
        }
        _ => {}
    }
    match orig_proc(hwnd) {
        Some(p) => CallWindowProcW(p, hwnd, msg, wparam, lparam),
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Sidebar tab button (v1.3.0): normal click activates; press-drag
/// onto a bookmark-bar folder chip bookmarks the tab into that group
/// (empty bar area = single bookmark). Drag suppresses activation.
unsafe extern "system" fn tab_btn_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let id = GetDlgCtrlID(hwnd) as usize;
            if (ID_TAB_BASE..ID_TAB_BASE + 200).contains(&id) {
                let idx = id - ID_TAB_BASE;
                let page = with_state(|s| {
                    s.tabs.get(idx).and_then(|t| {
                        if t.kind == TabKind::Web && t.url.starts_with("http") {
                            Some((t.url.clone(),
                                  if t.title.is_empty() { t.url.clone() } else { t.title.clone() }))
                        } else {
                            None
                        }
                    })
                }).flatten();
                if let Some((url, title)) = page {
                    v13::drag_begin(url, title);
                }
            }
        }
        WM_MOUSEMOVE => {
            if v13::drag_move() {
                return LRESULT(0);
            }
        }
        WM_LBUTTONUP => {
            if v13::drag_end() {
                PRESS_BTN.with(|c| c.set(0));
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                let _ = ReleaseCapture();
                return LRESULT(0);
            }
        }
        WM_CAPTURECHANGED => {
            v13::drag_cancel();
        }
        _ => {}
    }
    flat_btn_proc(hwnd, msg, wparam, lparam)
}

fn fill(hdc: Gdi::HDC, rc: &RECT, c: (u32, u32, u32)) {
    unsafe {
        let brush = Gdi::CreateSolidBrush(rgb(c.0, c.1, c.2));
        let _ = Gdi::FillRect(hdc, &trect(rc), brush);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
    }
}

fn circle_fill(hdc: Gdi::HDC, rc: &RECT, c: (u32, u32, u32)) {
    unsafe {
        let brush = Gdi::CreateSolidBrush(rgb(c.0, c.1, c.2));
        let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
        let null_pen = Gdi::GetStockObject(Gdi::NULL_PEN);
        let old_p = Gdi::SelectObject(hdc, null_pen);
        let r = trect(rc);
        let _ = Gdi::Ellipse(hdc, r.left, r.top, r.right, r.bottom);
        let _ = Gdi::SelectObject(hdc, old_b);
        let _ = Gdi::SelectObject(hdc, old_p);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
    }
}

fn polyline(hdc: Gdi::HDC, pts: &[(i32, i32)], c: (u32, u32, u32), width: i32) {
    if pts.len() < 2 {
        return;
    }
    unsafe {
        let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(width), rgb(c.0, c.1, c.2));
        let old = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
        let _ = Gdi::MoveToEx(hdc, tx(pts[0].0), ty(pts[0].1), None);
        for p in &pts[1..] {
            let _ = Gdi::LineTo(hdc, tx(p.0), ty(p.1));
        }
        let _ = Gdi::SelectObject(hdc, old);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
    }
}

fn draw_icon(hdc: Gdi::HDC, id: usize, cx: i32, cy: i32, c: (u32, u32, u32)) {
    match id {
        ID_BACK => polyline(hdc, &[(cx + 7, cy), (cx - 6, cy)], c, 2),
        ID_FORWARD => polyline(hdc, &[(cx - 7, cy), (cx + 6, cy)], c, 2),
        _ => {}
    }
    match id {
        ID_BACK => polyline(hdc, &[(cx - 1, cy - 6), (cx - 7, cy), (cx - 1, cy + 6)], c, 2),
        ID_FORWARD => polyline(hdc, &[(cx + 1, cy - 6), (cx + 7, cy), (cx + 1, cy + 6)], c, 2),
        ID_RELOAD => {
            unsafe {
                let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(2), rgb(c.0, c.1, c.2));
                let old = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                let null_brush = Gdi::GetStockObject(Gdi::NULL_BRUSH);
                let old_b = Gdi::SelectObject(hdc, null_brush);
                // arc from upper-right around through left/bottom to right
                let _ = Gdi::Arc(hdc, tx(cx - 7), ty(cy - 7), tx(cx + 8), ty(cy + 8), tx(cx + 6), ty(cy - 5), tx(cx + 8), ty(cy + 1));
                let _ = Gdi::SelectObject(hdc, old);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
            }
            polyline(hdc, &[(cx + 1, cy - 9), (cx + 7, cy - 6), (cx + 3, cy - 1)], c, 2);
        }
        ID_HOME => {
            polyline(hdc, &[(cx - 8, cy - 1), (cx, cy - 8), (cx + 8, cy - 1)], c, 2);
            polyline(hdc, &[(cx - 5, cy - 4), (cx - 5, cy + 7), (cx + 5, cy + 7), (cx + 5, cy - 4)], c, 2);
            polyline(hdc, &[(cx - 2, cy + 7), (cx - 2, cy + 2), (cx + 2, cy + 2), (cx + 2, cy + 7)], c, 2);
        }
        ID_STAR => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let r = if i % 2 == 0 { 8.5 } else { 3.6 };
                let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0;
                pts.push(POINT {
                    x: ((cx as f64 + r * a.cos() - SS_OX.with(|c| c.get()) as f64) * ss() as f64).round() as i32,
                    y: ((cy as f64 + r * a.sin() - SS_OY.with(|c| c.get()) as f64) * ss() as f64).round() as i32,
                });
            }
            unsafe {
                let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(2), rgb(c.0, c.1, c.2));
                let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                let brush = if BOOKMARKED.with(|b| b.get()) {
                    Gdi::CreateSolidBrush(rgb(COL_STAR.0, COL_STAR.1, COL_STAR.2))
                } else {
                    Gdi::HBRUSH(Gdi::GetStockObject(Gdi::NULL_BRUSH).0)
                };
                let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
                let _ = Gdi::Polygon(hdc, &pts);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
                if BOOKMARKED.with(|b| b.get()) {
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
                }
            }
        }
        ID_DL => {
            polyline(hdc, &[(cx, cy - 8), (cx, cy + 3)], c, 2);
            polyline(hdc, &[(cx - 5, cy - 2), (cx, cy + 4), (cx + 5, cy - 2)], c, 2);
            polyline(hdc, &[(cx - 7, cy + 7), (cx + 7, cy + 7)], c, 2);
        }
        ID_MENU => {
            for dy in [-5, 0, 5] {
                polyline(hdc, &[(cx - 7, cy + dy), (cx + 7, cy + dy)], c, 2);
            }
        }
        ID_PLUS => {
            polyline(hdc, &[(cx - 6, cy), (cx + 6, cy)], c, 2);
            polyline(hdc, &[(cx, cy - 6), (cx, cy + 6)], c, 2);
        }
        ID_SPLIT => {
            polyline(hdc, &[(cx - 8, cy - 7), (cx + 8, cy - 7), (cx + 8, cy + 7), (cx - 8, cy + 7), (cx - 8, cy - 7)], c, 2);
            polyline(hdc, &[(cx, cy - 7), (cx, cy + 7)], c, 2);
        }
        ID_ONETAB => {
            // OneTab blue funnel, filled polygon (supersampled = AA edges)
            let blue = (0x1E, 0x88, 0xE5);
            let raw = [
                (cx - 8, cy - 7), (cx + 8, cy - 7), (cx + 3, cy),
                (cx + 3, cy + 7), (cx - 3, cy + 7), (cx - 3, cy),
            ];
            let pts: Vec<POINT> = raw.iter().map(|(x, y)| POINT { x: tx(*x), y: ty(*y) }).collect();
            unsafe {
                let brush = Gdi::CreateSolidBrush(rgb(blue.0, blue.1, blue.2));
                let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
                let old_p = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_PEN));
                let _ = Gdi::Polygon(hdc, &pts);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
            }
            let _ = c;
        }
        ID_INCOGNITO => {
            v13::draw_sunglasses(hdc, cx, cy, c);
        }
        ID_SITEINFO => {
            // Chrome-style tune sliders (v1.3.1 bug 4), self-drawn:
            // two horizontal tracks with round knobs, same in
            // normal and incognito, no lock/info glyph swap.
            polyline(hdc, &[(cx - 8, cy - 4), (cx + 8, cy - 4)], c, 2);
            polyline(hdc, &[(cx - 8, cy + 4), (cx + 8, cy + 4)], c, 2);
            for (kx, ky) in [(cx + 3, cy - 4), (cx - 3, cy + 4)] {
                circle_fill(hdc, &RECT { left: kx - 4, top: ky - 4, right: kx + 4, bottom: ky + 4 },
                            if PRIVATE_MODE.with(|b| b.get()) {
                                logic::incognito_palette(theme_primary()).2
                            } else if EDIT_FOCUS.with(|b| b.get()) {
                                (0xFF, 0xFF, 0xFF)
                            } else {
                                COL_CAPSULE
                            });
                unsafe {
                    let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(2), rgb(c.0, c.1, c.2));
                    let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                    let old_b = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_BRUSH));
                    let r = trect(&RECT { left: kx - 4, top: ky - 4, right: kx + 4, bottom: ky + 4 });
                    let _ = Gdi::Ellipse(hdc, r.left, r.top, r.right, r.bottom);
                    let _ = Gdi::SelectObject(hdc, old_p);
                    let _ = Gdi::SelectObject(hdc, old_b);
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
                }
            }
        }
        ID_COLLAPSE => {
            let collapsed = sidebar_icon_mode();
            let d = if collapsed { 1 } else { -1 };
            polyline(hdc, &[(cx - 2 * d, cy - 6), (cx + 4 * d, cy), (cx - 2 * d, cy + 6)], c, 2);
            polyline(hdc, &[(cx - 7 * d, cy - 6), (cx - 1 * d, cy), (cx - 7 * d, cy + 6)], c, 2);
        }
        ID_PANE_CLOSE_L | ID_PANE_CLOSE_R => {
            polyline(hdc, &[(cx - 4, cy - 4), (cx + 4, cy + 4)], c, 2);
            polyline(hdc, &[(cx + 4, cy - 4), (cx - 4, cy + 4)], c, 2);
        }
        _ if (ID_CLOSE_BASE..ID_CLOSE_BASE + 200).contains(&id) => {
            polyline(hdc, &[(cx - 4, cy - 4), (cx + 4, cy + 4)], c, 2);
            polyline(hdc, &[(cx + 4, cy - 4), (cx - 4, cy + 4)], c, 2);
        }
        _ => {}
    }
}

fn ui_font(px: i32, bold: bool) -> Gdi::HFONT {
    let name = wide("Microsoft YaHei UI");
    unsafe {
        Gdi::CreateFontW(
            -px, 0, 0, 0, if bold { 600 } else { 400 }, 0, 0, 0,
            Gdi::DEFAULT_CHARSET, Gdi::OUT_DEFAULT_PRECIS, Gdi::CLIP_DEFAULT_PRECIS,
            Gdi::CLEARTYPE_QUALITY, 0, PCWSTR(name.as_ptr()),
        )
    }
}

fn draw_btn_text(dis: &DRAWITEMSTRUCT, text: &str, x: i32, col: (u32, u32, u32), bold: bool) {
    let rc = dis.rcItem;
    let mut buf: Vec<u16> = text.encode_utf16().collect();
    let font = ui_font(13, bold);
    unsafe {
        let old_f = Gdi::SelectObject(dis.hDC, Gdi::HGDIOBJ(font.0));
        let _ = Gdi::SetBkMode(dis.hDC, Gdi::TRANSPARENT);
        let _ = Gdi::SetTextColor(dis.hDC, rgb(col.0, col.1, col.2));
        let mut trc = RECT { left: x, top: rc.top, right: rc.right - 2, bottom: rc.bottom };
        let _ = Gdi::DrawTextW(dis.hDC, &mut buf, &mut trc,
            Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
        let _ = Gdi::SelectObject(dis.hDC, old_f);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
    }
}

fn draw_item(dis: &DRAWITEMSTRUCT) {
    let rc = dis.rcItem;
    with_supersample(dis.hDC, &rc, |mem| draw_item_shapes(dis, mem));
    // tab title at native resolution (supersampling would soften text)
    let id = dis.CtlID as usize;
    if id == ID_COLLAPSE && !sidebar_icon_mode() {
        draw_btn_text(dis, "收起侧栏", rc.left + 34, chrome_text(), false);
    }
    if id == ID_PANE_L || id == ID_PANE_R {
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(dis.hwndItem, &mut buf) };
        if n > 0 {
            let font = ui_font(12, false);
            unsafe {
                let old_f = Gdi::SelectObject(dis.hDC, Gdi::HGDIOBJ(font.0));
                let _ = Gdi::SetBkMode(dis.hDC, Gdi::TRANSPARENT);
                let _ = Gdi::SetTextColor(dis.hDC, rgb(COL_TAB_TEXT.0, COL_TAB_TEXT.1, COL_TAB_TEXT.2));
                let mut trc = RECT { left: rc.left + 14, top: rc.top, right: rc.right - 6, bottom: rc.bottom };
                let _ = Gdi::DrawTextW(dis.hDC, &mut buf[..n as usize], &mut trc,
                    Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                let _ = Gdi::SelectObject(dis.hDC, old_f);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
            }
        }
    }
    if (ID_TAB_BASE..ID_TAB_BASE + 200).contains(&id) && !sidebar_icon_mode() {
        let idx = id - ID_TAB_BASE;
        let active = idx == ACTIVE_TAB.with(|c| c.get());
        let mut buf = [0u16; 128];
        let n = unsafe { GetWindowTextW(dis.hwndItem, &mut buf) };
        if n > 0 {
            let font = ui_font(13, active);
            unsafe {
                let old_f = Gdi::SelectObject(dis.hDC, Gdi::HGDIOBJ(font.0));
                let _ = Gdi::SetBkMode(dis.hDC, Gdi::TRANSPARENT);
                let suspended = SUSPENDED_TABS.with(|set| {
                    set.try_borrow().map(|set| set.contains(&idx)).unwrap_or(false)
                });
                let col = if active {
                    chrome_text()
                } else if suspended {
                    (0x9A, 0xA6, 0xB8)
                } else {
                    COL_TAB_TEXT
                };
                let _ = Gdi::SetTextColor(dis.hDC, rgb(col.0, col.1, col.2));
                let mut trc = RECT { left: rc.left + 21, top: rc.top, right: rc.right - 2, bottom: rc.bottom };
                let _ = Gdi::DrawTextW(
                    dis.hDC, &mut buf[..n as usize], &mut trc,
                    Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS,
                );
                let _ = Gdi::SelectObject(dis.hDC, old_f);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
            }
        }
    }
    if id == ID_PLUS && !sidebar_icon_mode() {
        draw_btn_text(dis, "新标签页", rc.left + 34,
                      if PRIVATE_MODE.with(|c| c.get()) {
                          logic::incognito_palette(theme_primary()).4
                      } else {
                          theme_primary()
                      }, false);
    }
    if dis.itemState.0 & ODS_FOCUS.0 != 0 {
        let frc = RECT { left: rc.left + 2, top: rc.top + 2, right: rc.right - 2, bottom: rc.bottom - 2 };
        unsafe { let _ = Gdi::DrawFocusRect(dis.hDC, &frc); }
    }
}

fn draw_item_shapes(dis: &DRAWITEMSTRUCT, hdc: Gdi::HDC) {
    let id = dis.CtlID as usize;
    let rc = dis.rcItem;
    let hwnd = dis.hwndItem;
    let hover = HOVER_BTN.with(|c| c.get()) == hwnd.0 as isize;
    let pressed = PRESS_BTN.with(|c| c.get()) == hwnd.0 as isize
        || dis.itemState.0 & ODS_SELECTED.0 != 0;
    let disabled = dis.itemState.0 & ODS_DISABLED.0 != 0
        || (id == ID_BACK && !CAN_BACK.with(|c| c.get()))
        || (id == ID_FORWARD && !CAN_FWD.with(|c| c.get()));
    let cx = (rc.left + rc.right) / 2;
    let cy = (rc.top + rc.bottom) / 2;

    if (ID_TAB_BASE..ID_TAB_BASE + 200).contains(&id)
        || (ID_CLOSE_BASE..ID_CLOSE_BASE + 200).contains(&id)
    {
        let idx = if id >= ID_CLOSE_BASE { id - ID_CLOSE_BASE } else { id - ID_TAB_BASE };
        let active = idx == ACTIVE_TAB.with(|c| c.get());
        fill(hdc, &rc, strip_bg());
        let suspended = !active && SUSPENDED_TABS.with(|set| {
            set.try_borrow().map(|set| set.contains(&idx)).unwrap_or(false)
        });
        let dark = PRIVATE_MODE.with(|c| c.get());
        let bg = if active {
            chrome_bg()
        } else if hover {
            if dark { logic::incognito_palette(theme_primary()).2 } else { COL_TAB_HOVER }
        } else if suspended {
            if dark { logic::darken(theme_primary(), 0.72) } else { (0xE2, 0xE7, 0xF0) }
        } else if dark {
            logic::incognito_palette(theme_primary()).1
        } else {
            COL_TAB_OFF
        };
        // vertical sidebar tab: fully rounded pill
        unsafe {
            let brush = Gdi::CreateSolidBrush(rgb(bg.0, bg.1, bg.2));
            let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
            let null_pen = Gdi::GetStockObject(Gdi::NULL_PEN);
            let old_p = Gdi::SelectObject(hdc, null_pen);
            let r = trect(&rc);
            let _ = Gdi::RoundRect(hdc, r.left, r.top, r.right, r.bottom, 16 * ss(), 16 * ss());
            let _ = Gdi::SelectObject(hdc, old_b);
            let _ = Gdi::SelectObject(hdc, old_p);
            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
        }
        if id >= ID_CLOSE_BASE {
            if hover {
                let d = 18;
                circle_fill(hdc, &RECT { left: cx - d / 2, top: cy - d / 2, right: cx + d / 2, bottom: cy + d / 2 }, (0xF0, 0xC8, 0xC8));
            }
            draw_icon(hdc, id, cx, cy, if hover { (0xB0, 0x30, 0x30) } else { COL_TAB_TEXT });
        } else if suspended {
            // crescent moon: blue-grey disc with bg-colored disc cut out
            let dx = if sidebar_icon_mode() { cx } else { rc.left + 12 };
            circle_fill(hdc, &RECT { left: dx - 5, top: cy - 5, right: dx + 5, bottom: cy + 5 }, (0x7D, 0x8C, 0xA8));
            circle_fill(hdc, &RECT { left: dx - 1, top: cy - 6, right: dx + 7, bottom: cy + 2 }, bg);
        } else {
            let dot = if active { theme_primary() } else { COL_ICON_OFF };
            let dx = if sidebar_icon_mode() { cx } else { rc.left + 12 };
            circle_fill(hdc, &RECT { left: dx - 3, top: cy - 3, right: dx + 3, bottom: cy + 3 }, dot);
        }
    } else if id == ID_PLUS || id == ID_COLLAPSE {
        fill(hdc, &rc, strip_bg());
        if hover || pressed {
            unsafe {
                let brush = Gdi::CreateSolidBrush(rgb(COL_TAB_HOVER.0, COL_TAB_HOVER.1, COL_TAB_HOVER.2));
                let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
                let old_p = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_PEN));
                let r = trect(&rc);
                let _ = Gdi::RoundRect(hdc, r.left, r.top, r.right, r.bottom, 16 * ss(), 16 * ss());
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
            }
        }
        let ix = if sidebar_icon_mode() { cx } else { rc.left + 17 };
        draw_icon(hdc, id, ix, cy, if id == ID_PLUS { theme_primary() } else { COL_TAB_TEXT });
    } else if id == ID_PANE_L || id == ID_PANE_R {
        fill(hdc, &rc, chrome_bg());
        unsafe {
            let cap_c = if PRIVATE_MODE.with(|c| c.get()) {
                logic::incognito_palette(theme_primary()).2
            } else {
                COL_CAPSULE
            };
            let brush = Gdi::CreateSolidBrush(rgb(cap_c.0, cap_c.1, cap_c.2));
            let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
            let old_p = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_PEN));
            let r = trect(&rc);
            let _ = Gdi::RoundRect(hdc, r.left, r.top, r.right, r.bottom, 24 * ss(), 24 * ss());
            let _ = Gdi::SelectObject(hdc, old_b);
            let _ = Gdi::SelectObject(hdc, old_p);
            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
        }
    } else if id == ID_PANE_CLOSE_L || id == ID_PANE_CLOSE_R {
        fill(hdc, &rc, chrome_bg());
        if hover {
            circle_fill(hdc, &rc, (0xF0, 0xC8, 0xC8));
        }
        draw_icon(hdc, id, cx, cy, if hover { (0xB0, 0x30, 0x30) } else { COL_TAB_TEXT });
    } else {
        // site-info icon sits inside the address capsule: match its bg
        let btn_bg = if id == ID_SITEINFO {
            if PRIVATE_MODE.with(|c| c.get()) {
                logic::incognito_palette(theme_primary()).2
            } else if EDIT_FOCUS.with(|c| c.get()) {
                (0xFF, 0xFF, 0xFF)
            } else {
                COL_CAPSULE
            }
        } else {
            chrome_bg()
        };
        fill(hdc, &rc, btn_bg);
        let split_active = id == ID_SPLIT && SPLIT_ON.with(|b| b.get());
        if split_active {
            circle_fill(hdc, &rc, theme_press());
        } else if (hover || pressed) && !disabled {
            circle_fill(hdc, &rc, if pressed { theme_press() } else { theme_hover() });
        }
        let col = if split_active {
            theme_primary()
        } else if disabled {
            COL_ICON_OFF
        } else if id == ID_STAR && BOOKMARKED.with(|b| b.get()) {
            COL_STAR
        } else if id == ID_INCOGNITO {
            // sunglasses in theme color (light variant on dark chrome)
            if PRIVATE_MODE.with(|c| c.get()) {
                logic::incognito_palette(theme_primary()).4
            } else {
                theme_primary()
            }
        } else {
            chrome_icon()
        };
        draw_icon(hdc, id, cx, cy, col);
    }
}

/// Icon-only sidebar: explicitly collapsed, or dragged narrow (<=64px).
/// Reuses the collapsed drawing/layout logic for both.
fn sidebar_icon_mode() -> bool {
    SIDEBAR_COLLAPSED.with(|b| b.get())
        || logic::sidebar_is_icon(SIDEBAR_WIDTH.with(|c| c.get()))
}

fn sidebar_w() -> i32 {
    if SIDEBAR_COLLAPSED.with(|b| b.get()) {
        52
    } else {
        logic::sidebar_width_clamp(SIDEBAR_WIDTH.with(|c| c.get()))
    }
}

/// (sidebar_w, content_left, divider_x or -1, left_pane_w, right_pane_x, right_pane_w)
fn split_geometry(w: i32) -> (i32, i32, i32, i32, i32, i32) {
    let sw = sidebar_w();
    let content_w = (w - sw).max(0);
    let (on, ratio) = with_state(|s| (s.split_id.is_some(), s.split_ratio)).unwrap_or((false, 0.5));
    if !on || content_w < 200 {
        return (sw, sw, -1, content_w, w, 0);
    }
    let left_w = ((content_w as f64) * logic::split_ratio_clamp(ratio)) as i32;
    let divider_x = sw + left_w;
    (sw, sw, divider_x, left_w, divider_x + 7, (content_w - left_w - 7).max(0))
}

fn paint_chrome(hwnd: HWND, hdc: Gdi::HDC) {
    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(hwnd, &mut rc); }
    let sw = sidebar_w();
    let dark = PRIVATE_MODE.with(|c| c.get());
    // left sidebar strip (full height), toolbar + content
    // (dark theme-tinted chrome in incognito windows, v1.3.0)
    fill(hdc, &RECT { left: 0, top: 0, right: sw, bottom: rc.bottom }, strip_bg());
    fill(hdc, &RECT { left: sw, top: 0, right: rc.right, bottom: rc.bottom }, chrome_bg());
    fill(hdc, &RECT { left: sw - 1, top: 0, right: sw, bottom: rc.bottom },
         if dark { logic::darken(theme_primary(), 0.55) } else { (0xD5, 0xDC, 0xE8) });
    fill(hdc, &RECT { left: sw, top: TOOLBAR_H - 1, right: rc.right, bottom: TOOLBAR_H },
         if dark { logic::darken(theme_primary(), 0.62) } else { (0xE2, 0xE7, 0xF0) });
    // split divider
    let (_, _, divider_x, _, _, _) = split_geometry(rc.right);
    if divider_x >= 0 {
        fill(hdc, &RECT { left: divider_x, top: CHROME_H, right: divider_x + 7, bottom: rc.bottom },
             if dark { strip_bg() } else { COL_STRIP });
        fill(hdc, &RECT { left: divider_x + 3, top: TOOLBAR_H, right: divider_x + 4, bottom: rc.bottom }, (0xC4, 0xCE, 0xDE));
    }
    // address capsule behind the borderless edit; EDIT_RECT is the
    // capsule rect itself (v1.3.1 bug 10: complete capsule, never
    // clipped by the sidebar or toolbar buttons)
    let (ex, ey, ew, eh) = EDIT_RECT.with(|c| c.get());
    if ew > 0 {
        let focused = EDIT_FOCUS.with(|c| c.get());
        let cap = RECT { left: ex, top: ey, right: ex + ew, bottom: ey + eh };
        with_supersample(hdc, &cap, |mem| unsafe {
            fill(mem, &cap, chrome_bg());
            let bg = if PRIVATE_MODE.with(|c| c.get()) {
                logic::incognito_palette(theme_primary()).2
            } else if focused { (0xFF, 0xFF, 0xFF) } else { COL_CAPSULE };
            let brush = Gdi::CreateSolidBrush(rgb(bg.0, bg.1, bg.2));
            let old_b = Gdi::SelectObject(mem, Gdi::HGDIOBJ(brush.0));
            // thin 1px border: light grey normally, muted theme
            // color while focused (never bright/glaring green)
            let pen_c = if PRIVATE_MODE.with(|c| c.get()) {
                logic::darken(theme_primary(), 0.35)
            } else if focused {
                logic::darken(theme_primary(), 0.18)
            } else {
                (0xDB, 0xE1, 0xEC)
            };
            let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(1), rgb(pen_c.0, pen_c.1, pen_c.2));
            let old_p = Gdi::SelectObject(mem, Gdi::HGDIOBJ(pen.0));
            let r = trect(&cap);
            let _ = Gdi::RoundRect(mem, r.left, r.top, r.right, r.bottom, eh * ss(), eh * ss());
            let _ = Gdi::SelectObject(mem, old_b);
            let _ = Gdi::SelectObject(mem, old_p);
            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
        });
    }
}

// ---------- UI layout ----------
fn create_child(parent: HWND, class: &str, text: &str, style: WINDOW_STYLE, id: usize) -> HWND {
    let class_w = wide(class);
    let text_w = wide(text);
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_w.as_ptr()),
            PCWSTR(text_w.as_ptr()),
            style | WS_CHILD | WS_VISIBLE,
            0, 0, 10, 10,
            Some(parent),
            Some(HMENU(id as *mut _)),
            None, None,
        )
    }
    .unwrap_or_default();
    unsafe {
        let font = Gdi::GetStockObject(Gdi::DEFAULT_GUI_FONT);
        let _ = SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    }
    if class == "BUTTON" && id == ID_SITEINFO {
        subclass(hwnd, site_btn_proc);
    } else if class == "BUTTON" && (ID_TAB_BASE..ID_TAB_BASE + 200).contains(&id) {
        subclass(hwnd, tab_btn_proc);
    } else if class == "BUTTON" {
        subclass(hwnd, flat_btn_proc);
    } else if class == "EDIT" {
        subclass(hwnd, edit_proc);
        let font = ui_font(14, false); // leaked: process-lifetime
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            let cue = wide("搜索或输入网址");
            let _ = SendMessageW(hwnd, 0x1501, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));
            // EM_SETMARGINS: left+right margin 2px (capsule padding is outside)
            let _ = SendMessageW(hwnd, 0x00D3, Some(WPARAM(3)), Some(LPARAM(2 | (2 << 16))));
        }
    }
    hwnd
}

fn layout() {
    let Some(st) = with_state(|s| (
        s.hwnd, s.back, s.forward, s.reload, s.home_btn, s.edit, s.star, s.dl_btn,
        s.incognito_btn, s.site_btn, s.bm_bar,
        s.menu_btn, s.plus_btn, s.split_btn, s.onetab_btn, s.collapse_btn,
        s.pane_l, s.pane_r, s.pane_close_l, s.pane_close_r,
        s.tab_btns.clone(), s.active, s.split_id,
        s.tabs.iter().map(|t| (t.id, t.controller.clone())).collect::<Vec<_>>(),
    )) else { return };
    let (hwnd, back, forward, reload, home_btn, edit, star, dl_btn, incognito_btn,
         site_btn, bm_bar, menu_btn, plus_btn,
         split_btn, onetab_btn, collapse_btn, pane_l, pane_r, pane_close_l, pane_close_r,
         tab_btns, active, split_id, controllers) = st;
    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(hwnd, &mut rc); }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let collapsed = sidebar_icon_mode();
    let (sw, _, divider_x, left_w, right_x, right_w) = split_geometry(w);
    let split_on = divider_x >= 0 && split_id.is_some();
    SPLIT_ON.with(|b| b.set(split_id.is_some()));
    unsafe {
        // vertical sidebar tabs (button id encodes tab index; split pane excluded)
        for (row, (idx, btn, close)) in tab_btns.iter().enumerate() {
            let y = 8 + row as i32 * 38;
            if collapsed {
                let _ = MoveWindow(*btn, (sw - 36) / 2, y, 36, 34, true);
                let _ = ShowWindow(*close, SW_HIDE);
            } else {
                let _ = MoveWindow(*btn, 7, y, sw - 14 - 26, 34, true);
                let _ = ShowWindow(*close, SW_SHOW);
                let _ = MoveWindow(*close, sw - 33, y, 24, 34, true);
            }
            let _ = idx;
        }
        let plus_y = 8 + tab_btns.len() as i32 * 38;
        if collapsed {
            let _ = MoveWindow(plus_btn, (sw - 36) / 2, plus_y, 36, 34, true);
            let _ = MoveWindow(collapse_btn, (sw - 36) / 2, h - 42, 36, 34, true);
        } else {
            let _ = MoveWindow(plus_btn, 7, plus_y, sw - 14, 34, true);
            let _ = MoveWindow(collapse_btn, 7, h - 42, sw - 14, 34, true);
        }
        // toolbar: back/forward/reload/home/[site-info+address]/
        // split/onetab/star/download/incognito/menu (v1.3.0)
        let y = 4;
        let _ = MoveWindow(back, sw + 8, y, 34, 34, true);
        let _ = MoveWindow(forward, sw + 46, y, 34, 34, true);
        let _ = MoveWindow(reload, sw + 84, y, 34, 34, true);
        let _ = MoveWindow(home_btn, sw + 122, y, 34, 34, true);
        let _ = MoveWindow(split_btn, w - 232, y, 34, 34, true);
        let _ = MoveWindow(onetab_btn, w - 194, y, 34, 34, true);
        let _ = MoveWindow(star, w - 156, y, 34, 34, true);
        let _ = MoveWindow(dl_btn, w - 118, y, 34, 34, true);
        let _ = MoveWindow(incognito_btn, w - 80, y, 34, 34, true);
        let _ = MoveWindow(menu_btn, w - 42, y, 34, 34, true);
        // address capsule with the site-info icon inside its left end
        let cap_left = sw + 164;
        let cap_right = (w - 240).max(cap_left + 120);
        let _ = MoveWindow(site_btn, cap_left + 3, y + 4, 28, 28, true);
        let edit_x = cap_left + 34;
        let edit_w = (cap_right - 10 - edit_x).max(40);
        let _ = MoveWindow(edit, edit_x, y + 6, edit_w, 24, true);
        // EDIT_RECT is the capsule rect painted in paint_chrome
        EDIT_RECT.with(|c| c.set((cap_left, y + 3, cap_right - cap_left, 30)));
        // bookmark bar row under the toolbar
        let _ = MoveWindow(bm_bar, sw, TOOLBAR_H, (w - sw).max(0), BOOKMARK_BAR_H, true);
        let _ = Gdi::InvalidateRect(Some(hwnd), None, true);
        // pane headers + webview bounds / visibility
        let active_id = controllers.get(active).map(|c| c.0);
        for (id, controller) in &controllers {
            let is_left = Some(*id) == active_id;
            let is_right = split_on && Some(*id) == split_id;
            if is_left && split_on {
                let _ = controller.SetBounds(RECT { left: sw + 6, top: CHROME_H + PANE_HEAD_H, right: sw + left_w - 4, bottom: h - 4 });
                let _ = controller.SetIsVisible(true);
            } else if is_right {
                let _ = controller.SetBounds(RECT { left: right_x + 4, top: CHROME_H + PANE_HEAD_H, right: right_x + right_w - 6, bottom: h - 4 });
                let _ = controller.SetIsVisible(true);
            } else if is_left {
                let _ = controller.SetBounds(RECT { left: sw, top: CHROME_H, right: w, bottom: h });
                let _ = controller.SetIsVisible(true);
            } else {
                let _ = controller.SetIsVisible(false);
            }
        }
        if split_on {
            let _ = ShowWindow(pane_l, SW_SHOW);
            let _ = ShowWindow(pane_r, SW_SHOW);
            let _ = ShowWindow(pane_close_l, SW_SHOW);
            let _ = ShowWindow(pane_close_r, SW_SHOW);
            let hy = CHROME_H + 4;
            let _ = MoveWindow(pane_l, sw + 8, hy, (left_w - 52).max(40), 24, true);
            let _ = MoveWindow(pane_close_l, sw + left_w - 36, hy, 26, 24, true);
            let _ = MoveWindow(pane_r, right_x + 8, hy, (right_w - 52).max(40), 24, true);
            let _ = MoveWindow(pane_close_r, right_x + right_w - 36, hy, 26, 24, true);
        } else {
            let _ = ShowWindow(pane_l, SW_HIDE);
            let _ = ShowWindow(pane_r, SW_HIDE);
            let _ = ShowWindow(pane_close_l, SW_HIDE);
            let _ = ShowWindow(pane_close_r, SW_HIDE);
        }
    }
    refresh_pane_headers();
}

fn refresh_pane_headers() {
    let Some((pane_l, pane_r, left_text, right_text)) = with_state(|s| {
        let fmt = |t: Option<&Tab>| match t {
            Some(t) if t.kind == TabKind::Web && !t.url.is_empty() => t.url.clone(),
            Some(t) => t.title.clone(),
            None => String::new(),
        };
        let left = s.tabs.get(s.active);
        let right = s.split_id.and_then(|id| s.tabs.iter().find(|t| t.id == id));
        (s.pane_l, s.pane_r, fmt(left), fmt(right))
    }) else { return };
    unsafe {
        let l = wide(&left_text);
        let r = wide(&right_text);
        let _ = SetWindowTextW(pane_l, PCWSTR(l.as_ptr()));
        let _ = SetWindowTextW(pane_r, PCWSTR(r.as_ptr()));
        let _ = Gdi::InvalidateRect(Some(pane_l), None, false);
        let _ = Gdi::InvalidateRect(Some(pane_r), None, false);
    }
}

thread_local! {
    static LAST_WINDOW_TITLE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Window title (item 12): the window text stays the full
/// "网页标题 - Median Browser v1.3.0（无痕）" so the taskbar keeps
/// the app name + version, while the visual caption is self-drawn
/// by v13's overlay (official icon + page title / incognito
/// 标题", right "Median Browser-v1.3.0" pill by the buttons).
/// Called on tab switch (activate -> refresh_tab_buttons /
/// sync_address_bar) and on DocumentTitleChanged
/// (refresh_tab_buttons), so it always follows the visible page.
fn update_window_title() {
    let fid = focused_tab_id();
    let Some((hwnd, page, title)) = with_state(|s| {
        let page = fid.and_then(|id| s.tabs.iter().find(|t| t.id == id))
            .map(|t| t.title.clone()).unwrap_or_default();
        let title = logic::window_title(&page, VERSION, s.private);
        (s.hwnd, page, title)
    }) else { return };
    v13::set_caption_page_title(&page);
    let changed = LAST_WINDOW_TITLE.with(|c| {
        let mut last = c.borrow_mut();
        if *last == title { false } else { *last = title.clone(); true }
    });
    if changed && !hwnd.0.is_null() {
        let w = wide(&title);
        unsafe { let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr())); }
    }
}

fn refresh_tab_buttons() {
    let Some((hwnd, entries, active, old_btns, suspended)) = with_state(|s| {
        (
            s.hwnd,
            s.tabs.iter().enumerate().filter(|(_, t)| !t.split_pane).map(|(i, t)| {
                let mut title = if t.title.is_empty() { "新标签".to_string() } else { t.title.clone() };
                if title.chars().count() > 18 {
                    title = title.chars().take(17).collect::<String>() + "…";
                }
                (i, title)
            }).collect::<Vec<_>>(),
            s.active,
            s.tab_btns.clone(),
            s.tabs.iter().enumerate().filter(|(_, t)| t.suspended).map(|(i, _)| i)
                .collect::<std::collections::HashSet<_>>(),
        )
    }) else { return };
    SUSPENDED_TABS.with(|set| {
        if let Ok(mut set) = set.try_borrow_mut() {
            *set = suspended;
        }
    });
    // Destroy/create outside any STATE borrow: these dispatch messages.
    unsafe {
        for (_, b, c) in &old_btns {
            let _ = DestroyWindow(*b);
            let _ = DestroyWindow(*c);
        }
    }
    ACTIVE_TAB.with(|c| c.set(active));
    let mut btns = Vec::new();
    for (i, title) in entries.iter() {
        let btn = create_child(hwnd, "BUTTON", title, WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_TAB_BASE + i);
        let close = create_child(hwnd, "BUTTON", "×", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_CLOSE_BASE + i);
        btns.push((*i, btn, close));
    }
    with_state_mut(|s| s.tab_btns = btns);
    layout();
    update_window_title();
}

fn focused_tab_id() -> Option<u64> {
    with_state(|s| {
        if s.focus_right {
            if let Some(id) = s.split_id { return Some(id); }
        }
        s.tabs.get(s.active).map(|t| t.id)
    }).flatten()
}

fn sync_address_bar() {
    let fid = focused_tab_id();
    let Some((edit, star, url, kind)) = with_state(|s| {
        let t = fid.and_then(|id| s.tabs.iter().find(|t| t.id == id));
        (
            s.edit, s.star,
            t.map(|t| t.url.clone()).unwrap_or_default(),
            t.map(|t| t.kind.clone()).unwrap_or(TabKind::Web),
        )
    }) else { return };
    let text = match kind {
        TabKind::Web => url.clone(),
        _ => String::new(),
    };
    let bookmarked = with_state(|s| s.store.bookmarks.iter().any(|b| b.url == url)).unwrap_or(false);
    BOOKMARKED.with(|c| c.set(bookmarked));
    SECURE_SITE.with(|c| c.set(url.to_ascii_lowercase().starts_with("https://")));
    let (can_back, can_fwd) = match active_webview() {
        Some((_, wv, _, _, _)) => unsafe {
            let mut b = BOOL(0);
            let mut f = BOOL(0);
            let _ = wv.CanGoBack(&mut b);
            let _ = wv.CanGoForward(&mut f);
            (b.as_bool(), f.as_bool())
        },
        None => (false, false),
    };
    CAN_BACK.with(|c| c.set(can_back));
    CAN_FWD.with(|c| c.set(can_fwd));
    let (back, forward, split_btn, site_btn) =
        with_state(|s| (s.back, s.forward, s.split_btn, s.site_btn)).unwrap_or_default();
    unsafe {
        let w = wide(&text);
        let _ = SetWindowTextW(edit, PCWSTR(w.as_ptr()));
        let _ = Gdi::InvalidateRect(Some(star), None, false);
        let _ = Gdi::InvalidateRect(Some(back), None, false);
        let _ = Gdi::InvalidateRect(Some(forward), None, false);
        let _ = Gdi::InvalidateRect(Some(split_btn), None, false);
        let _ = Gdi::InvalidateRect(Some(site_btn), None, false);
    }
    refresh_pane_headers();
    update_window_title();
}

fn active_webview() -> Option<(u64, ICoreWebView2, ICoreWebView2Controller, String, TabKind)> {
    let fid = focused_tab_id()?;
    with_state(|s| {
        s.tabs.iter().find(|t| t.id == fid)
            .map(|t| (t.id, t.webview.clone(), t.controller.clone(), t.url.clone(), t.kind.clone()))
    }).flatten()
}

fn tab_webview(id: u64) -> Option<ICoreWebView2> {
    with_state(|s| s.tabs.iter().find(|t| t.id == id).map(|t| t.webview.clone())).flatten()
}

// ---------- WebView2 environment / tabs ----------
fn wait_callback<T>(step: &str, rx: mpsc::Receiver<std::result::Result<T, i32>>) -> std::result::Result<T, i32> {
    let deadline = Instant::now() + ASYNC_TIMEOUT;
    let mut msg = MSG::default();
    loop {
        match rx.try_recv() {
            Ok(result) => {
                log(&format!("{step}: callback received"));
                return result;
            }
            Err(mpsc::TryRecvError::Disconnected) => return Err(E_FAIL.0),
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if Instant::now() >= deadline {
            log(&format!("{step}: TIMEOUT"));
            return Err(0x800705B4u32 as i32);
        }
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Err(0x80004004u32 as i32);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn create_environment() -> std::result::Result<ICoreWebView2Environment, (String, i32)> {
    let (data_dir, limit_renderer) = with_state(|s| {
        (s.data_dir.clone(), s.store.settings.limit_renderer)
    }).unwrap_or_else(|| (std::env::temp_dir(), true));
    let profile = data_dir.join("profile");
    let _ = std::fs::create_dir_all(&profile);
    let profile_w = wide(&profile.to_string_lossy());
    log(&format!("webview: profile {}", profile.display()));
    let (tx, rx) = mpsc::channel();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error_code, environment| {
        let result = match (error_code, environment) {
            (Ok(()), Some(env)) => Ok(env),
            (Ok(()), None) => Err(E_POINTER.0),
            (Err(e), _) => Err(e.code().0),
        };
        let _ = tx.send(result);
        Ok(())
    }));
    // Memory optimization: cap renderer processes (setting, restart to
    // change). Only safe, well-known Chromium switches.
    let options: Option<ICoreWebView2EnvironmentOptions> = if limit_renderer {
        let opts: ICoreWebView2EnvironmentOptions =
            webview2_com::CoreWebView2EnvironmentOptions::default().into();
        let args = wide("--renderer-process-limit=4");
        unsafe { let _ = opts.SetAdditionalBrowserArguments(PCWSTR(args.as_ptr())); }
        log("webview: additional browser arguments --renderer-process-limit=4");
        Some(opts)
    } else {
        log("webview: renderer process limit off");
        None
    };
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            PCWSTR(profile_w.as_ptr()),
            options.as_ref(),
            &handler,
        )
    }
    .map_err(|e| ("创建 WebView2 环境（调用）".to_string(), e.code().0))?;
    wait_callback("webview environment", rx).map_err(|c| ("创建 WebView2 环境（回调）".to_string(), c))
}

/// GM bridge + enabled userscripts, injected at document creation.
/// Scripts added/edited later apply to newly created tabs.
fn gm_wrapper_script() -> String {
    let scripts_json = with_state(|s| {
        let arr: Vec<serde_json::Value> = s.store.scripts.iter().filter(|x| x.enabled).map(|x| {
            serde_json::json!({
                "name": x.name, "matches": x.matches, "code": x.code,
                "values": serde_json::from_str::<serde_json::Value>(&x.values).unwrap_or(serde_json::json!({})),
            })
        }).collect();
        serde_json::to_string(&arr).unwrap_or_else(|_| "[]".into())
    }).unwrap_or_else(|| "[]".into());
    let theme_color = logic::hex_color(theme_primary());
    let gestures_on = with_state(|s| s.store.settings.mouse_gestures).unwrap_or(true);
    let gesture_js = v13::gesture_script(gestures_on, &theme_color);
    // image lazy-loading (performance card, new tabs): native loading=lazy
    let lazy_js = if with_state(|s| s.store.settings.perf_lazy_images).unwrap_or(true) {
        "function __mbLazy(){document.querySelectorAll('img:not([loading])').forEach(function(i){i.loading='lazy';i.decoding='async';});}         if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',__mbLazy);else __mbLazy();         try{new MutationObserver(__mbLazy).observe(document.documentElement,{childList:true,subtree:true});}catch(e){}"
    } else { "" };
    format!(
        r#"(function(){{
if(window.__mbInjected)return;window.__mbInjected=true;
{lazy_js}
{gesture_js}
window.__mbXhr={{}};var __mbSeq=1;
window.__mbXhrDone=function(id,status,text){{var cb=window.__mbXhr[id];delete window.__mbXhr[id];
if(cb)cb({{status:status,responseText:text,response:text,readyState:4,finalUrl:''}});}};
function post(o){{try{{window.chrome.webview.postMessage(JSON.stringify(o));}}catch(e){{}}}}
function glob(p,t){{var parts=p.split('*');var pos=0;
for(var i=0;i<parts.length;i++){{var part=parts[i];if(part==='')continue;
var idx=t.indexOf(part,pos);if(idx<0)return false;
if(i===0&&idx!==0)return false;pos=idx+part.length;}}
return p.endsWith('*')||pos===t.length;}}
function matchPat(p,u){{if(p==='<all_urls>'||p==='*://*/*')return /^https?:/.test(u);
var m=p.match(/^(\*|https?):\/\/([^\/]+)(\/.*)?$/);if(!m)return false;
var um=u.match(/^(https?):\/\/([^\/:]+)(?::\d+)?(\/.*)?$/);if(!um)return false;
if(m[1]!=='*'&&m[1]!==um[1])return false;
var ph=m[2].toLowerCase(),uh=um[2].toLowerCase();
var ok=ph==='*'?true:(ph.indexOf('*.')===0?(uh===ph.slice(2)||uh.endsWith(ph.slice(1))):uh===ph);
return ok&&glob(m[3]||'/*',um[3]||'/');}}
var scripts={scripts_json};
scripts.forEach(function(sc){{
if(!sc.matches.some(function(p){{return matchPat(p,location.href);}}))return;
var values=sc.values||{{}};
function GM_getValue(k,d){{return k in values?values[k]:d;}}
function GM_setValue(k,v){{values[k]=v;post({{action:'gm_set',script:sc.name,key:k,value:v}});}}
function GM_deleteValue(k){{delete values[k];post({{action:'gm_del',script:sc.name,key:k}});}}
function GM_listValues(){{return Object.keys(values);}}
function GM_log(){{try{{console.log.apply(console,arguments);}}catch(e){{}}}}
function __mbReady(fn){{if(document.body)fn();else document.addEventListener('DOMContentLoaded',fn);}}
function GM_addStyle(css){{var st=document.createElement('style');st.textContent=css;
__mbReady(function(){{(document.head||document.documentElement).appendChild(st);}});return st;}}
function GM_xmlhttpRequest(d){{var id=__mbSeq++;window.__mbXhr[id]=function(r){{if(d.onload)d.onload(r);}};
post({{action:'gm_xhr',id:id,method:d.method||'GET',url:d.url,headers:d.headers||{{}},data:d.data||''}});return id;}}
function GM_registerMenuCommand(name,fn){{__mbReady(function(){{
var list=window.__mbMenuListEl;
if(!list){{var box=document.createElement('div');
box.style.cssText='position:fixed;right:10px;bottom:10px;z-index:2147483647;background:{theme_color};color:#fff;border-radius:12px;padding:6px 10px;font-size:12px;cursor:pointer';
box.textContent='脚本菜单';
list=document.createElement('div');
list.style.cssText='display:none;position:fixed;right:10px;bottom:44px;z-index:2147483647;background:#fff;color:#222;border:1px solid #ccc;border-radius:8px;padding:6px;font-size:13px';
box.onclick=function(){{list.style.display=list.style.display==='none'?'block':'none';}};
document.body.appendChild(box);document.body.appendChild(list);
window.__mbMenuListEl=list;}}
var item=document.createElement('div');item.textContent=name;item.style.cssText='padding:5px 8px;cursor:pointer';
item.onclick=function(){{try{{fn();}}catch(e){{}}}};
list.appendChild(item);}});}}
var GM={{getValue:function(k,d){{return Promise.resolve(GM_getValue(k,d));}},
setValue:function(k,v){{GM_setValue(k,v);return Promise.resolve();}},
deleteValue:function(k){{GM_deleteValue(k);return Promise.resolve();}},
xmlHttpRequest:GM_xmlhttpRequest,registerMenuCommand:GM_registerMenuCommand,
addStyle:GM_addStyle,log:GM_log,info:{{script:{{name:sc.name}}}}}};
try{{new Function('GM_getValue','GM_setValue','GM_deleteValue','GM_listValues','GM_xmlhttpRequest',
'GM_registerMenuCommand','GM_addStyle','GM_log','GM','unsafeWindow',sc.code)
(GM_getValue,GM_setValue,GM_deleteValue,GM_listValues,GM_xmlhttpRequest,
GM_registerMenuCommand,GM_addStyle,GM_log,GM,window);}}catch(e){{console.error('[Median script]',sc.name,e);}}
}});
}})();"#
    )
}

fn register_tab_events(tab_id: u64, webview: &ICoreWebView2, controller: &ICoreWebView2Controller) {
    unsafe {
        let mut token = 0i64;
        // title
        let h = DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(wv) = sender {
                let mut title = PWSTR::null();
                if wv.DocumentTitle(&mut title).is_ok() {
                    let title = pwstr_to_string(title);
                    let changed = with_state_mut(|s| {
                        if let Some(t) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
                            if t.title != title { t.title = title; return true; }
                        }
                        false
                    }).unwrap_or(false);
                    if changed { refresh_tab_buttons(); }
                }
            }
            Ok(())
        }));
        let _ = webview.add_DocumentTitleChanged(&h, &mut token);
        // source
        let h = SourceChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(wv) = sender {
                let mut uri = PWSTR::null();
                if wv.Source(&mut uri).is_ok() {
                    let url = pwstr_to_string(uri);
                    if url.starts_with("http") {
                        let is_active = with_state_mut(|s| {
                            let fid = if s.focus_right { s.split_id } else { s.tabs.get(s.active).map(|x| x.id) };
                            let mut act = false;
                            for t in s.tabs.iter_mut() {
                                if t.id == tab_id { t.url = url.clone(); act = Some(t.id) == fid; }
                            }
                            act
                        }).unwrap_or(false);
                        if is_active { sync_address_bar(); }
                        save_last_tabs();
                    }
                }
            }
            Ok(())
        }));
        let _ = webview.add_SourceChanged(&h, &mut token);
        // navigation completed: history, hiding, address
        let h = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
            let success = args.map(|a| {
                let mut ok = BOOL(0);
                let _ = a.IsSuccess(&mut ok);
                ok.as_bool()
            }).unwrap_or(false);
            if let Some(wv) = sender {
                let mut uri = PWSTR::null();
                let url = if wv.Source(&mut uri).is_ok() { pwstr_to_string(uri) } else { String::new() };
                let mut title_p = PWSTR::null();
                let title = if wv.DocumentTitle(&mut title_p).is_ok() { pwstr_to_string(title_p) } else { String::new() };
                if url.starts_with("http") {
                    let (is_active, selectors) = with_state_mut(|s| {
                        let fid = if s.focus_right { s.split_id } else { s.tabs.get(s.active).map(|x| x.id) };
                        let mut act = false;
                        for t in s.tabs.iter_mut() {
                            if t.id == tab_id {
                                t.url = url.clone();
                                if !title.is_empty() { t.title = title.clone(); }
                                act = Some(t.id) == fid;
                            }
                        }
                        if success && !s.private {
                            // v1.2.0: same URL merges into one record —
                            // count+1, time/title refreshed, moved to top
                            // (end of vec = most recent).
                            if let Some(pos) = s.store.history.iter().position(|h| h.url == url) {
                                let mut item = s.store.history.remove(pos);
                                item.count = if item.count == 0 { 2 } else { item.count + 1 };
                                item.time = now_secs();
                                if !title.is_empty() { item.title = title.clone(); }
                                s.store.history.push(item);
                            } else {
                                s.store.history.push(data::HistoryItem {
                                    title: title.clone(), url: url.clone(),
                                    time: now_secs(), count: 1,
                                });
                            }
                            if s.store.history.len() > 800 {
                                let excess = s.store.history.len() - 800;
                                s.store.history.drain(..excess);
                            }
                        }
                        let host = logic::host_of(&url);
                        let selectors = if s.store.settings.adblock && !s.store.adblock_off_sites.contains(&host) {
                            s.rules.hide_selectors_for(&url)
                        } else { Vec::new() };
                        (act, selectors)
                    }).unwrap_or((false, Vec::new()));
                    save_last_tabs();
                    if !selectors.is_empty() {
                        let css = selectors.join(",") + "{display:none!important}";
                        let js = format!(
                            "(function(){{var st=document.createElement('style');st.textContent={};(document.head||document.documentElement).appendChild(st);}})();",
                            serde_json::to_string(&css).unwrap_or_default()
                        );
                        let js_w = wide(&js);
                        let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
                    }
                    refresh_tab_buttons();
                    if is_active { sync_address_bar(); }
                }
            }
            Ok(())
        }));
        let _ = webview.add_NavigationCompleted(&h, &mut token);
        // New window: genuine user target=_blank clicks open a new tab.
        // Redirects, non-user-initiated popups, and the immediate follow-up
        // of a host-initiated navigation (home search / shortcut / address
        // bar — e.g. Baidu bouncing the search through window.open) stay
        // in the same tab. This was the "主页搜索弹出新标签" bug.
        let h = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut uri = PWSTR::null();
                if args.Uri(&mut uri).is_ok() {
                    let url = pwstr_to_string(uri);
                    let mut user = BOOL(0);
                    let _ = args.IsUserInitiated(&mut user);
                    let pending = with_state(|s| {
                        s.pending_same_tab
                            .map(|(id, until)| id == tab_id && Instant::now() < until)
                            .unwrap_or(false)
                    }).unwrap_or(false);
                    let same = logic::new_window_same_tab(user.as_bool(), false, pending);
                    log(&format!("new-window: user={} pending={pending} same_tab={same} url={url}",
                        user.as_bool()));
                    let _ = args.SetHandled(true);
                    if same {
                        with_state_mut(|s| s.pending_same_tab = None);
                        navigate_tab(tab_id, &url);
                    } else {
                        post_boxed(WM_APP_NEW_TAB, Box::new(url));
                    }
                }
            }
            Ok(())
        }));
        let _ = webview.add_NewWindowRequested(&h, &mut token);
        // v1.3.0: .user.js link click -> one-click script install
        // (fetch + validate first; plain .js is never intercepted)
        let h = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut uri = PWSTR::null();
                if args.Uri(&mut uri).is_ok() {
                    let url = pwstr_to_string(uri);
                    if v13::userscript_should_intercept(&url) {
                        let _ = args.SetCancel(true);
                        v13::intercept_userscript(tab_id, &url);
                    }
                }
            }
            Ok(())
        }));
        let _ = webview.add_NavigationStarting(&h, &mut token);
        // context menu: Edge-style "在另一侧打开" for links, plus
        // 翻译此页 / 翻译选中文字 (v1.1.0)
        if let Ok(wv11) = webview.cast::<ICoreWebView2_11>() {
            let h = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let target = args.ContextMenuTarget().ok();
                    let link = target.as_ref().and_then(|t| {
                        let mut uri = PWSTR::null();
                        if t.LinkUri(&mut uri).is_ok() {
                            let u = pwstr_to_string(uri);
                            if u.starts_with("http") { Some(u) } else { None }
                        } else { None }
                    });
                    let selection = target.as_ref().and_then(|t| {
                        let mut has = BOOL(0);
                        let _ = t.HasSelection(&mut has);
                        if !has.as_bool() { return None; }
                        let mut text = PWSTR::null();
                        if t.SelectionText(&mut text).is_ok() {
                            let v = pwstr_to_string(text);
                            if v.trim().is_empty() { None } else { Some(v) }
                        } else { None }
                    });
                    let env = with_state(|s| s.env.clone()).flatten();
                    if let Some(env) = env {
                        if let Ok(env11) = env.cast::<ICoreWebView2Environment9>() {
                            let mut insert_at = 0u32;
                            let mut add_item = |label: &str, action: Box<dyn Fn() + Send>| {
                                let label_w = wide(label);
                                if let Ok(item) = env11.CreateContextMenuItem(
                                    PCWSTR(label_w.as_ptr()),
                                    None::<&windows::Win32::System::Com::IStream>,
                                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
                                ) {
                                    let sel = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                                        action();
                                        Ok(())
                                    }));
                                    let mut t2 = 0i64;
                                    let _ = item.add_CustomItemSelected(&sel, &mut t2);
                                    if let Ok(items) = args.MenuItems() {
                                        let mut count = 0u32;
                                        let _ = items.Count(&mut count);
                                        let _ = items.InsertValueAtIndex(insert_at.min(count), &item);
                                        insert_at += 1;
                                    }
                                }
                            };
                            if let Some(url) = link {
                                add_item("在另一侧打开", Box::new(move || {
                                    post_boxed(WM_APP_SPLIT_OPEN, Box::new((tab_id, url.clone())));
                                }));
                            }
                            add_item("翻译此页", Box::new(move || {
                                post_boxed(WM_APP_CMD, Box::new("translate_page".to_string()));
                            }));
                            if let Some(text) = selection {
                                add_item("翻译选中文字", Box::new(move || {
                                    let text = text.clone();
                                    // run on UI thread via command queue
                                    post_boxed(WM_APP_CMD, Box::new(format!("translate_selection:{text}")));
                                }));
                            }
                        }
                    }
                }
                Ok(())
            }));
            let _ = wv11.add_ContextMenuRequested(&h, &mut token);
        }
        // pane focus follows clicks inside a webview
        let h = FocusChangedEventHandler::create(Box::new(move |_, _| {
            let changed = with_state_mut(|s| {
                let is_right = Some(tab_id) == s.split_id;
                let is_left = s.tabs.get(s.active).map(|t| t.id) == Some(tab_id);
                if is_right && !s.focus_right {
                    s.focus_right = true;
                    true
                } else if is_left && s.focus_right {
                    s.focus_right = false;
                    true
                } else {
                    false
                }
            }).unwrap_or(false);
            if changed {
                sync_address_bar();
            }
            Ok(())
        }));
        let _ = controller.add_GotFocus(&h, &mut token);
        // web messages -> queue to UI thread handler
        let h = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut src = PWSTR::null();
                let source = if args.Source(&mut src).is_ok() { pwstr_to_string(src) } else { String::new() };
                let mut msg = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut msg).is_ok() {
                    let text = pwstr_to_string(msg);
                    post_boxed(WM_APP_ACTION, Box::new((tab_id, source, text)));
                }
            }
            Ok(())
        }));
        let _ = webview.add_WebMessageReceived(&h, &mut token);
        // adblock interception
        let filter = wide("*");
        let _ = webview.AddWebResourceRequestedFilter(PCWSTR(filter.as_ptr()), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        let h = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                let _ = args.ResourceContext(&mut ctx);
                if ctx.0 != 1 {
                    // not a document navigation
                    if let Ok(req) = args.Request() {
                        let mut uri = PWSTR::null();
                        if req.Uri(&mut uri).is_ok() {
                            let url = pwstr_to_string(uri);
                            let decision = with_state(|s| {
                                if !s.store.settings.adblock { return None; }
                                // site toggle applies to the page host; approximate
                                // with the resource host's registrable parent check
                                // via the active tab url.
                                let page_host = s.tabs.iter().find(|t| t.id == tab_id)
                                    .map(|t| logic::host_of(&t.url)).unwrap_or_default();
                                if s.store.adblock_off_sites.contains(&page_host) { return None; }
                                if s.rules.blocks(&url) { s.env.clone() } else { None }
                            }).flatten();
                            if let Some(env) = decision {
                                let reason = wide("Blocked by Median ad filter");
                                let headers = wide("");
                                if let Ok(resp) = env.CreateWebResourceResponse(
                                    None::<&windows::Win32::System::Com::IStream>,
                                    403,
                                    PCWSTR(reason.as_ptr()),
                                    PCWSTR(headers.as_ptr()),
                                ) {
                                    let _ = args.SetResponse(&resp);
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        }));
        let _ = webview.add_WebResourceRequested(&h, &mut token);
        // downloads
        if let Ok(wv4) = webview.cast::<ICoreWebView2_4>() {
            let h = DownloadStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    on_download_starting(tab_id, &args);
                }
                Ok(())
            }));
            let _ = wv4.add_DownloadStarting(&h, &mut token);
        }
        // accelerator keys
        let h = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                let _ = args.KeyEventKind(&mut kind);
                let mut vk = 0u32;
                let _ = args.VirtualKey(&mut vk);
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                let alt = GetKeyState(0x12) < 0; // VK_MENU
                let shift = GetKeyState(0x10) < 0; // VK_SHIFT
                if kind.0 == 0 && alt && !ctrl && vk == 0x54 {
                    let _ = args.SetHandled(true);
                    post_boxed(WM_APP_CMD, Box::new("translate_page".to_string()));
                } else if kind.0 == 0 && ctrl {
                    let cmd = match vk {
                        0x54 => Some("new_tab"),       // T
                        0x57 => Some("close_tab"),     // W
                        0x4E if shift => Some("incognito"), // Shift+N
                        0x4E => Some("new_window"),    // N
                        0x09 if shift => Some("prev_tab"), // Shift+Tab
                        0x09 => Some("next_tab"),      // Tab
                        0x4C => Some("focus_addr"),    // L
                        0x46 => Some("find"),          // F
                        0x52 => Some("reload"),        // R
                        0x44 => Some("bookmark"),      // D
                        0xBB | 0x6B => Some("zoom_in"),
                        0xBD | 0x6D => Some("zoom_out"),
                        0x30 => Some("zoom_reset"),
                        _ => None,
                    };
                    if let Some(cmd) = cmd {
                        let _ = args.SetHandled(true);
                        post_boxed(WM_APP_CMD, Box::new(cmd.to_string()));
                    }
                }
            }
            Ok(())
        }));
        let _ = controller.add_AcceleratorKeyPressed(&h, &mut token);
    }
}

fn post_boxed<T>(msg: u32, boxed: Box<T>) {
    let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
    if hwnd.0.is_null() {
        return;
    }
    let ptr = Box::into_raw(boxed) as isize;
    unsafe {
        let _ = PostMessageW(Some(hwnd), msg, WPARAM(ptr as usize), LPARAM(0));
    }
}

enum TabTarget {
    Url(String),
    Home,
    Panel(String),
    Html(String, String), // title, html
}

fn create_tab(target: TabTarget, activate: bool) -> std::result::Result<u64, String> {
    create_tab_ex(target, activate, false)
}

fn create_tab_ex(target: TabTarget, activate: bool, split_pane: bool) -> std::result::Result<u64, String> {
    let (hwnd, env) = with_state(|s| (s.hwnd, s.env.clone()))
        .ok_or("状态未初始化")?;
    let env = env.ok_or("WebView2 环境未创建")?;
    let (tx, rx) = mpsc::channel();
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |error_code, controller| {
        let result = match (error_code, controller) {
            (Ok(()), Some(ctrl)) => Ok(ctrl),
            (Ok(()), None) => Err(E_POINTER.0),
            (Err(e), _) => Err(e.code().0),
        };
        let _ = tx.send(result);
        Ok(())
    }));
    unsafe { env.CreateCoreWebView2Controller(hwnd, &handler) }
        .map_err(|e| format!("创建标签控制器失败 0x{:08X}", e.code().0))?;
    let controller = wait_callback("tab controller", rx)
        .map_err(|c| format!("创建标签控制器失败 0x{:08X}", c as u32))?;
    let webview = unsafe { controller.CoreWebView2() }
        .map_err(|e| format!("取得 WebView2 对象失败 0x{:08X}", e.code().0))?;
    let tab_id = with_state_mut(|s| {
        let id = s.next_tab_id;
        s.next_tab_id += 1;
        id
    }).unwrap_or(0);
    register_tab_events(tab_id, &webview, &controller);
    // userscript/GM injection for this tab
    let wrapper = gm_wrapper_script();
    let wrapper_w = wide(&wrapper);
    let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(())));
    let pw_script_w = wide(pw_capture_script());
    unsafe {
        let _ = webview.AddScriptToExecuteOnDocumentCreated(PCWSTR(wrapper_w.as_ptr()), &handler);
        let _ = webview.AddScriptToExecuteOnDocumentCreated(PCWSTR(pw_script_w.as_ptr()), &handler);
        let _ = controller.SetIsVisible(activate);
    }
    let (title, url, kind) = match &target {
        TabTarget::Url(u) => ("加载中…".to_string(), u.clone(), TabKind::Web),
        TabTarget::Home => ("主页".to_string(), String::new(), TabKind::Home),
        TabTarget::Panel(k) => (panel_title(k).to_string(), String::new(), TabKind::Panel(k.clone())),
        TabTarget::Html(t, _) => (t.clone(), String::new(), TabKind::Reading),
    };
    let idx = with_state_mut(|s| {
        s.tabs.push(Tab { id: tab_id, controller: controller.clone(), webview: webview.clone(), title, url, kind, zoom: 1.0, split_pane, last_active: Instant::now(), suspended: false });
        let idx = s.tabs.len() - 1;
        if activate && !split_pane {
            s.active = idx;
            s.focus_right = false;
        }
        idx
    }).unwrap_or(0);
    let _ = idx;
    // navigate (outside borrow)
    match &target {
        TabTarget::Url(u) => {
            let u_w = wide(u);
            unsafe { let _ = webview.Navigate(PCWSTR(u_w.as_ptr())); }
        }
        TabTarget::Home => navigate_internal(tab_id, &home_html()),
        TabTarget::Panel(k) => navigate_internal(tab_id, &panel_html(k)),
        TabTarget::Html(_, html) => navigate_internal(tab_id, html),
    }
    if activate && !split_pane {
        activate_tab_by_id(tab_id);
    }
    refresh_tab_buttons();
    save_last_tabs();
    Ok(tab_id)
}

fn navigate_internal(tab_id: u64, html: &str) {
    if let Some(wv) = tab_webview(tab_id) {
        let w = wide(html);
        unsafe { let _ = wv.NavigateToString(PCWSTR(w.as_ptr())); }
    }
}

fn panel_title(kind: &str) -> &'static str {
    match kind {
        "bookmarks" => "书签",
        "history" => "历史",
        "downloads" => "下载中心",
        "adblock" => "广告过滤",
        "scripts" => "用户脚本",
        "passwords" => "密码库",
        "settings" => "设置同步",
        "onetab" => "OneTab",
        "about" => "关于",
        "shortcuts" => "快捷键与手势",
        _ => "主页",
    }
}

fn home_html() -> String {
    if let Some(c) = with_state(|s| s.store.settings.theme_color.clone()) {
        pages::set_theme(&c);
    }
    pages::set_private(PRIVATE_MODE.with(|c| c.get()));
    with_state(|s| pages::home(&s.store, s.private, &s.last_msg)).unwrap_or_default()
}

fn panel_html(kind: &str) -> String {
    let mem_text = if kind == "settings" {
        match net::process_tree_memory_bytes() {
            Some(bytes) => format!(
                "约 {:.0} MB（本进程 + WebView2 子进程）",
                bytes as f64 / 1048576.0
            ),
            None => "无法读取，请打开任务管理器查看 MedianBrowser 与 msedgewebview2 进程".to_string(),
        }
    } else {
        String::new()
    };
    let tz_offset = net::local_tz_offset_minutes();
    if let Some(c) = with_state(|s| s.store.settings.theme_color.clone()) {
        pages::set_theme(&c);
    }
    pages::set_private(PRIVATE_MODE.with(|c| c.get()));
    with_state(|s| match kind {
        "bookmarks" => pages::bookmarks(&s.store, &s.last_msg),
        "history" => pages::history(&s.store, &s.last_msg),
        "downloads" => {
            let (offline, dir) = offline_files(&s.data_dir);
            pages::downloads(&s.store, &offline, &dir.to_string_lossy(),
                             tz_offset, &s.last_msg)
        }
        "adblock" => {
            let host = s.tabs.iter().rev().find(|t| t.kind == TabKind::Web)
                .map(|t| logic::host_of(&t.url)).unwrap_or_default();
            pages::adblock(&s.store, &host, s.builtin_count, s.rules.count(), &s.last_msg, s.last_msg_err)
        }
        "scripts" => pages::scripts(&s.store, &s.last_msg, s.last_msg_err),
        "passwords" => pages::passwords(&s.vault, s.vault_locked, &s.last_msg, s.last_msg_err),
        "settings" => pages::settings(&s.store, &s.data_dir.to_string_lossy(), &mem_text,
            &pages::CloudBackups {
                expanded: s.cloud_expanded,
                loaded: s.cloud_loaded,
                busy: s.cloud_busy,
                items: &s.cloud_backups,
            },
            &s.last_msg, s.last_msg_err),
        "onetab" => pages::onetab(&s.store, tz_offset, &s.last_msg, s.last_msg_err),
        "shortcuts" => pages::shortcuts(&s.store, &s.last_msg, s.last_msg_err),
        "about" => pages::about(
            &s.store,
            v13::is_default_browser(),
            VERSION,
            s.update_info.as_ref().map(|u| u.version.as_str()).unwrap_or(""),
            &s.update_busy,
            s.update_progress_pct,
            &s.update_progress_line,
            &s.last_msg,
            s.last_msg_err,
        ),
        _ => pages::home(&s.store, s.private, &s.last_msg),
    }).unwrap_or_default()
}

fn refresh_active_panel() {
    let target = with_state(|s| {
        s.tabs.get(s.active).map(|t| (t.id, t.kind.clone()))
    }).flatten();
    if let Some((id, kind)) = target {
        match kind {
            TabKind::Home => navigate_internal(id, &home_html()),
            TabKind::Panel(k) => navigate_internal(id, &panel_html(&k)),
            _ => {}
        }
    }
}

fn open_panel(kind: &str) {
    // Reuse an existing panel/home tab if present.
    let existing = with_state(|s| {
        s.tabs.iter().find(|t| {
            (kind == "home" && t.kind == TabKind::Home)
                || t.kind == TabKind::Panel(kind.to_string())
        }).map(|t| t.id)
    }).flatten();
    if let Some(id) = existing {
        activate_tab_by_id(id);
        refresh_active_panel();
        return;
    }
    let target = if kind == "home" { TabTarget::Home } else { TabTarget::Panel(kind.to_string()) };
    if let Err(e) = create_tab(target, true) {
        msg_box(&e, MB_OK | MB_ICONERROR);
    }
}

fn activate_tab(idx: usize) {
    let resume_id = with_state_mut(|s| {
        if idx >= s.tabs.len() {
            return None;
        }
        let now = Instant::now();
        // previous active tab was in use until now: idle clock starts here
        if s.active < s.tabs.len() && s.active != idx {
            s.tabs[s.active].last_active = now;
        }
        s.tabs[idx].last_active = now;
        let id = s.tabs[idx].id;
        if s.tabs[idx].split_pane {
            s.focus_right = true;
        } else {
            s.active = idx;
            s.focus_right = false;
        }
        Some(id)
    }).flatten();
    if let Some(id) = resume_id {
        resume_tab(id);
    }
    layout();
    sync_address_bar();
    refresh_tab_buttons();
    save_last_tabs();
}

fn activate_tab_by_id(id: u64) {
    let idx = with_state(|s| s.tabs.iter().position(|t| t.id == id)).flatten();
    if let Some(idx) = idx {
        activate_tab(idx);
    }
}

fn close_tab(idx: usize) {
    let (removed, remaining) = with_state_mut(|s| {
        if idx >= s.tabs.len() {
            return (None, s.tabs.iter().filter(|t| !t.split_pane).count());
        }
        let t = s.tabs.remove(idx);
        if Some(t.id) == s.split_id {
            s.split_id = None;
            s.focus_right = false;
        }
        if s.active >= s.tabs.len() && !s.tabs.is_empty() {
            s.active = s.tabs.len() - 1;
        } else if idx < s.active {
            s.active -= 1;
        }
        // active must never point at the split pane
        if s.tabs.get(s.active).map(|t| t.split_pane).unwrap_or(false) {
            if let Some(pos) = s.tabs.iter().position(|t| !t.split_pane) {
                s.active = pos;
            }
        }
        (Some(t), s.tabs.iter().filter(|t| !t.split_pane).count())
    }).unwrap_or((None, 0));
    if let Some(t) = removed {
        unsafe { let _ = t.controller.Close(); }
    }
    if remaining == 0 {
        with_state_mut(|s| { s.split_id = None; s.focus_right = false; });
        let _ = create_tab(TabTarget::Home, true);
    } else {
        let active = with_state(|s| s.active).unwrap_or(0);
        activate_tab(active);
    }
    refresh_tab_buttons();
    save_last_tabs();
}

/// Toggle Edge-style split screen: right pane is a dedicated tab hidden
/// from the sidebar; toggling off closes it and restores single pane.
fn toggle_split() {
    let on = with_state(|s| s.split_id).flatten();
    if let Some(id) = on {
        let idx = with_state(|s| s.tabs.iter().position(|t| t.id == id)).flatten();
        with_state_mut(|s| { s.split_id = None; s.focus_right = false; });
        if let Some(idx) = idx {
            close_tab(idx);
        }
        layout();
        sync_address_bar();
        log("split: off");
        return;
    }
    match create_tab_ex(TabTarget::Home, false, true) {
        Ok(id) => {
            with_state_mut(|s| {
                s.split_id = Some(id);
                s.split_ratio = 0.5;
                s.focus_right = true;
            });
            layout();
            sync_address_bar();
            refresh_tab_buttons();
            save_last_tabs();
            log("split: on");
        }
        Err(e) => { msg_box(&e, MB_OK | MB_ICONERROR); }
    }
}

/// Open a link in the other split pane (enabling split if needed).
fn open_in_other_side(url: &str, from_tab_id: u64) {
    let (split_id, active_id) = with_state(|s| {
        (s.split_id, s.tabs.get(s.active).map(|t| t.id))
    }).unwrap_or((None, None));
    match split_id {
        Some(sid) => {
            let target_id = if from_tab_id == sid { active_id } else { Some(sid) };
            if let Some(tid) = target_id {
                navigate_tab(tid, url);
                with_state_mut(|s| s.focus_right = tid == sid);
                layout();
                sync_address_bar();
            }
        }
        None => match create_tab_ex(TabTarget::Url(url.to_string()), false, true) {
            Ok(id) => {
                with_state_mut(|s| {
                    s.split_id = Some(id);
                    s.split_ratio = 0.5;
                    s.focus_right = true;
                });
                layout();
                sync_address_bar();
                refresh_tab_buttons();
                save_last_tabs();
            }
            Err(e) => { msg_box(&e, MB_OK | MB_ICONERROR); }
        },
    }
}

fn navigate_tab(tab_id: u64, url: &str) {
    resume_tab(tab_id);
    with_state_mut(|s| {
        if let Some(t) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
            t.kind = TabKind::Web;
            t.url = url.to_string();
            t.title = "加载中…".to_string();
        }
        s.pending_same_tab = Some((tab_id, Instant::now() + Duration::from_secs(4)));
    });
    if let Some(wv) = tab_webview(tab_id) {
        let u = wide(url);
        unsafe { let _ = wv.Navigate(PCWSTR(u.as_ptr())); }
    }
    refresh_tab_buttons();
    refresh_pane_headers();
    save_last_tabs();
}

/// Close one split side; the other side takes the full width.
fn close_pane(right: bool) {
    let (split_id, active_idx) = with_state(|s| (s.split_id, s.active)).unwrap_or((None, 0));
    let Some(sid) = split_id else { return };
    if right {
        let idx = with_state(|s| s.tabs.iter().position(|t| t.id == sid)).flatten();
        with_state_mut(|s| { s.split_id = None; s.focus_right = false; });
        if let Some(idx) = idx { close_tab(idx); }
    } else {
        // right pane becomes the main tab, left tab closes
        with_state_mut(|s| {
            s.split_id = None;
            s.focus_right = false;
            if let Some(t) = s.tabs.iter_mut().find(|t| t.id == sid) {
                t.split_pane = false;
            }
        });
        close_tab(active_idx);
        activate_tab_by_id(sid);
    }
    layout();
    sync_address_bar();
    refresh_tab_buttons();
}

/// Encode one tab for the saved session: web URL, "home", or
/// "panel:<kind>". Reading tabs have no restorable URL -> home.
fn session_encode(kind: &TabKind, url: &str) -> String {
    match kind {
        TabKind::Web if url.starts_with("http") => url.to_string(),
        TabKind::Panel(k) => format!("panel:{k}"),
        _ => "home".to_string(),
    }
}

fn session_target(entry: &str) -> TabTarget {
    if entry == "home" || entry.is_empty() {
        TabTarget::Home
    } else if let Some(kind) = entry.strip_prefix("panel:") {
        TabTarget::Panel(kind.to_string())
    } else {
        TabTarget::Url(entry.to_string())
    }
}

/// Save the full session (v1.2.0): every sidebar tab (web/home/panel),
/// the active index, and the split pane, into store.last_tabs. Format:
/// tab entries in order, then one "meta:active=N;split=<entry>;
/// ratio=R;focus=0|1" entry. Sidebar width/collapsed live in settings.
/// Called on every tab/navigation change so even a crash restores the
/// last state. Private windows never save; restore suppresses saves.
fn save_last_tabs() {
    if SESSION_RESTORING.with(|c| c.get()) {
        return;
    }
    let changed = with_state_mut(|s| {
        if s.private {
            return false;
        }
        let mut entries: Vec<String> = Vec::new();
        let mut active_entry = 0usize;
        for (i, t) in s.tabs.iter().enumerate() {
            if t.split_pane {
                continue;
            }
            if i == s.active {
                active_entry = entries.len();
            }
            entries.push(session_encode(&t.kind, &t.url));
        }
        let split_entry = s.split_id
            .and_then(|id| s.tabs.iter().find(|t| t.id == id))
            .map(|t| session_encode(&t.kind, &t.url))
            .unwrap_or_default();
        entries.push(format!(
            "meta:active={};ratio={:.3};focus={};split={}",
            active_entry,
            s.split_ratio,
            if s.focus_right { 1 } else { 0 },
            split_entry
        ));
        if s.store.last_tabs == entries {
            false
        } else {
            s.store.last_tabs = entries;
            true
        }
    }).unwrap_or(false);
    if changed {
        save_store();
    }
}

fn navigate_active(input: &str) {
    let engine = with_state(|s| s.store.settings.engine.clone()).unwrap_or_else(|| "baidu".into());
    let Some(url) = logic::normalize_input(input, &engine) else { return };
    if let Some((id, _, _, _, _)) = active_webview() {
        navigate_tab(id, &url);
    }
}

// ---------- memory: suspend / resume background tabs ----------
fn resume_tab(tab_id: u64) {
    let target = with_state_mut(|s| {
        let t = s.tabs.iter_mut().find(|t| t.id == tab_id)?;
        t.last_active = Instant::now();
        if t.suspended {
            t.suspended = false;
            Some((t.webview.clone(), t.title.clone()))
        } else {
            None
        }
    }).flatten();
    if let Some((wv, title)) = target {
        unsafe {
            if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
                match wv3.Resume() {
                    Ok(()) => log(&format!("suspend: resumed tab {tab_id} ({title})")),
                    Err(e) => log(&format!("suspend: resume tab {tab_id} failed 0x{:08X}", e.code().0 as u32)),
                }
            }
        }
        refresh_tab_buttons();
    }
}

/// Timer tick (every 30s): suspend idle background web tabs.
fn check_suspend() {
    let snapshot = with_state(|s| {
        let active_id = s.tabs.get(s.active).map(|t| t.id);
        let downloading_tabs: std::collections::HashSet<u64> = s
            .store
            .downloads
            .iter()
            .filter(|d| d.state == "进行中")
            .filter_map(|d| s.download_tab.get(&d.id).copied())
            .collect();
        (
            s.store.settings.suspend_enabled,
            logic::suspend_minutes_clamp(s.store.settings.suspend_minutes),
            s.tabs
                .iter()
                .map(|t| {
                    (
                        t.id,
                        t.webview.clone(),
                        t.title.clone(),
                        t.kind == TabKind::Web,
                        Some(t.id) == active_id || Some(t.id) == s.split_id,
                        downloading_tabs.contains(&t.id),
                        t.suspended,
                        t.last_active.elapsed().as_secs(),
                    )
                })
                .collect::<Vec<_>>(),
        )
    });
    let Some((enabled, minutes, tabs)) = snapshot else { return };
    if !enabled {
        return;
    }
    for (id, wv, title, is_web, visible, downloading, suspended, idle) in tabs {
        // cheap checks first via pure logic (audio unknown yet = false)
        if !logic::should_suspend(enabled, is_web, visible, false, downloading, suspended, idle, minutes) {
            continue;
        }
        // playing audio? (ICoreWebView2_8)
        let playing = unsafe {
            match wv.cast::<ICoreWebView2_8>() {
                Ok(wv8) => {
                    let mut b = BOOL(0);
                    wv8.IsDocumentPlayingAudio(&mut b).is_ok() && b.as_bool()
                }
                Err(_) => false,
            }
        };
        if !logic::should_suspend(enabled, is_web, visible, playing, downloading, suspended, idle, minutes) {
            continue;
        }
        let Ok(wv3) = wv.cast::<ICoreWebView2_3>() else { continue };
        let handler = TrySuspendCompletedHandler::create(Box::new(move |error_code, is_successful| {
            let ok = error_code.is_ok() && is_successful;
            log(&format!(
                "suspend: tab {id} ({title}) idle={idle}s try-suspend {}",
                if ok { "ok" } else { "declined/failed" }
            ));
            if ok {
                with_state_mut(|s| {
                    if let Some(t) = s.tabs.iter_mut().find(|t| t.id == id) {
                        t.suspended = true;
                    }
                });
                refresh_tab_buttons();
            }
            Ok(())
        }));
        unsafe {
            if let Err(e) = wv3.TrySuspend(&handler) {
                log(&format!("suspend: TrySuspend tab {id} call failed 0x{:08X}", e.code().0 as u32));
            }
        }
    }
}

// ---------- OneTab ----------
/// Collect every ordinary web tab (incl. split right pane) into OneTab,
/// close them to free memory, then show the OneTab page.
fn collect_onetab() {
    let rows = with_state(|s| {
        s.tabs
            .iter()
            .map(|t| (t.id, t.title.clone(), t.url.clone(), t.kind == TabKind::Web))
            .collect::<Vec<_>>()
    }).unwrap_or_default();
    let collectable: Vec<(String, String, bool)> =
        rows.iter().map(|(_, title, url, is_web)| (title.clone(), url.clone(), *is_web)).collect();
    let items = logic::onetab_collect(&collectable);
    if items.is_empty() {
        set_msg("没有可收起的普通网页标签（主页和内部页不收）。", false);
        open_panel("onetab");
        return;
    }
    let urls: std::collections::HashSet<String> = items.iter().map(|(_, u)| u.clone()).collect();
    let close_ids: Vec<u64> = rows
        .iter()
        .filter(|(_, _, url, is_web)| *is_web && urls.contains(url))
        .map(|(id, _, _, _)| *id)
        .collect();
    let count = items.len();
    with_state_mut(|s| {
        s.store.onetab.push(data::OneTabGroup {
            time: now_secs(),
            items: items
                .into_iter()
                .map(|(title, url)| data::OneTabItem { title, url })
                .collect(),
        });
    });
    save_store();
    close_tabs_batch(&close_ids);
    set_msg(&format!("已收起 {count} 个标签到 OneTab，内存已释放。"), false);
    open_panel("onetab");
    log(&format!("onetab: collected {count} tabs"));
}

/// Close several tabs at once (OneTab collect). Keeps a home tab when
/// nothing but internal pages / nothing remains.
fn close_tabs_batch(ids: &[u64]) {
    let (controllers, remaining) = with_state_mut(|s| {
        let mut controllers = Vec::new();
        s.tabs.retain(|t| {
            if ids.contains(&t.id) {
                controllers.push(t.controller.clone());
                false
            } else {
                true
            }
        });
        if s.split_id.map(|id| ids.contains(&id)).unwrap_or(false) {
            s.split_id = None;
            s.focus_right = false;
        }
        // active must point at a non-split tab
        if s.active >= s.tabs.len()
            || s.tabs.get(s.active).map(|t| t.split_pane).unwrap_or(true)
        {
            s.active = s.tabs.iter().position(|t| !t.split_pane).unwrap_or(0);
        }
        let remaining = s.tabs.iter().filter(|t| !t.split_pane).count();
        (controllers, remaining)
    }).unwrap_or((Vec::new(), 0));
    for c in controllers {
        unsafe { let _ = c.Close(); }
    }
    if remaining == 0 {
        with_state_mut(|s| {
            s.split_id = None;
            s.focus_right = false;
        });
        let _ = create_tab(TabTarget::Home, true);
    } else {
        let active = with_state(|s| s.active).unwrap_or(0);
        activate_tab(active);
    }
    refresh_tab_buttons();
    save_last_tabs();
}

fn onetab_restore_group(gidx: usize) {
    let group = with_state_mut(|s| {
        if gidx < s.store.onetab.len() {
            Some(s.store.onetab.remove(gidx))
        } else {
            None
        }
    }).flatten();
    let Some(group) = group else {
        set_msg("这一组已经不在列表里了。", true);
        refresh_active_panel();
        return;
    };
    save_store();
    let mut failed: Vec<data::OneTabItem> = Vec::new();
    let mut opened = 0usize;
    for item in &group.items {
        match create_tab(TabTarget::Url(item.url.clone()), true) {
            Ok(_) => opened += 1,
            Err(_) => failed.push(item.clone()),
        }
    }
    if !failed.is_empty() {
        let n = failed.len();
        with_state_mut(|s| {
            s.store.onetab.push(data::OneTabGroup { time: group.time, items: failed });
        });
        save_store();
        msg_box(
            &format!("还原了 {opened} 个标签，{n} 个打开失败，已放回 OneTab 列表。"),
            MB_OK | MB_ICONERROR,
        );
    }
    log(&format!("onetab: restored group ({opened} tabs)"));
}

fn onetab_restore_one(gidx: usize, iidx: usize) {
    // work on (time, items) tuples via the pure helper, then write back
    let item = with_state_mut(|s| {
        let mut groups: Vec<(u64, Vec<data::OneTabItem>)> = s
            .store
            .onetab
            .drain(..)
            .map(|g| (g.time, g.items))
            .collect();
        let item = logic::onetab_remove_one(&mut groups, gidx, iidx);
        s.store.onetab = groups
            .into_iter()
            .map(|(time, items)| data::OneTabGroup { time, items })
            .collect();
        item
    }).flatten();
    match item {
        Some(item) => {
            save_store();
            if let Err(e) = create_tab(TabTarget::Url(item.url.clone()), true) {
                with_state_mut(|s| {
                    s.store.onetab.push(data::OneTabGroup {
                        time: now_secs(),
                        items: vec![item],
                    });
                });
                save_store();
                msg_box(&format!("打开标签失败，已放回 OneTab：{e}"), MB_OK | MB_ICONERROR);
            }
        }
        None => {
            set_msg("这一条已经不在列表里了。", true);
            refresh_active_panel();
        }
    }
}

// ---------- online update ----------
fn start_update_check(tab_id: u64) {
    let busy = with_state(|s| !s.update_busy.is_empty()).unwrap_or(false);
    if busy {
        return;
    }
    with_state_mut(|s| {
        s.update_busy = "checking".into();
        s.update_progress_pct = 0;
        s.update_progress_line = String::new();
    });
    set_msg("正在检查更新…", false);
    refresh_active_panel();
    spawn_net("update_check", tab_id, String::new(), move || {
        let mut errors: Vec<String> = Vec::new();
        for (name, url) in logic::update_lines(logic::UPDATE_VERSION_URL) {
            match net::http_request("GET", &url, &[], &[]) {
                Ok(r) if r.status == 200 => {
                    let text = String::from_utf8_lossy(&r.body).to_string();
                    if logic::parse_update_file(&text).is_some() {
                        return Ok(format!("{name}\n{text}"));
                    }
                    errors.push(format!("{name}：返回内容不是有效的更新文件"));
                }
                Ok(r) => errors.push(format!("{name}：服务器返回 {}", r.status)),
                Err(e) => errors.push(format!("{name}：{e}")),
            }
        }
        Err(errors.join("；"))
    });
}

fn start_update_install() {
    let info = with_state(|s| {
        if s.update_busy.is_empty() {
            s.update_info.clone()
        } else {
            None
        }
    }).flatten();
    let Some(info) = info else {
        set_msg("先点「检查更新」，有新版本时再一键更新安装。", true);
        refresh_active_panel();
        return;
    };
    let hwnd_isize = with_state(|s| s.hwnd.0 as isize).unwrap_or(0);
    with_state_mut(|s| {
        s.update_busy = "downloading".into();
        s.update_progress_pct = 0;
        s.update_progress_line = String::new();
    });
    set_msg(&format!("正在下载新版本 v{}…", info.version), false);
    refresh_active_panel();
    log(&format!("update: downloading v{} from {}", info.version, info.url));
    std::thread::spawn(move || {
        let post = |kind: &str, ok: bool, msg: String, body: String, extra: String| {
            if hwnd_isize != 0 {
                let boxed = Box::new(NetDone {
                    kind: kind.to_string(),
                    ok,
                    msg,
                    body,
                    extra,
                    tab_id: 0,
                });
                let ptr = Box::into_raw(boxed) as usize;
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_isize as *mut _)),
                        WM_APP_NET,
                        WPARAM(ptr),
                        LPARAM(0),
                    );
                }
            }
        };
        let mut errors: Vec<String> = Vec::new();
        for (name, url) in logic::update_lines(&info.url) {
            let name_cb = name.clone();
            let last_pct = std::cell::Cell::new(u32::MAX);
            let result = net::http_download(&url, &|received, total| {
                let pct = match total {
                    Some(t) if t > 0 => ((received * 100) / t).min(100) as u32,
                    _ => 0,
                };
                if pct != last_pct.get() {
                    last_pct.set(pct);
                    post("update_progress", true, String::new(), pct.to_string(), name_cb.clone());
                }
            });
            match result {
                Ok(bytes) => match logic::check_update_payload(&bytes, &info) {
                    Ok(()) => {
                        // write temp file beside the exe
                        let exe = match std::env::current_exe() {
                            Ok(e) => e,
                            Err(e) => {
                                post("update_failed", false, format!("找不到当前程序路径：{e}"), String::new(), String::new());
                                return;
                            }
                        };
                        let tmp = exe.with_extension("update.tmp");
                        match std::fs::write(&tmp, &bytes) {
                            Ok(()) => {
                                post(
                                    "update_downloaded",
                                    true,
                                    name.clone(),
                                    tmp.to_string_lossy().to_string(),
                                    info.version.clone(),
                                );
                                return;
                            }
                            Err(e) => {
                                post(
                                    "update_failed",
                                    false,
                                    format!("写入临时文件失败（{}）：{e}。请确认程序所在文件夹可写。", tmp.display()),
                                    String::new(),
                                    String::new(),
                                );
                                return;
                            }
                        }
                    }
                    Err(e) => errors.push(format!("{name}：{e}")),
                },
                Err(e) => errors.push(format!("{name}：{e}")),
            }
        }
        post(
            "update_failed",
            false,
            format!("所有线路都下载失败。{}", errors.join("；")),
            String::new(),
            String::new(),
        );
    });
}

/// Swap the downloaded temp exe in place of the running one, relaunch,
/// and exit. Data folder (%LOCALAPPDATA%\MedianBrowser) is untouched.
fn apply_update(tmp_path: &str, version: &str) {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            msg_box(&format!("更新失败：找不到当前程序路径（{e}）。"), MB_OK | MB_ICONERROR);
            return;
        }
    };
    let old = exe.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(&exe, &old) {
        msg_box(
            &format!("更新失败：无法把当前程序改名为 .old（{e}）。\n下载好的新版在：{tmp_path}\n可以关掉浏览器后手动改名替换。"),
            MB_OK | MB_ICONERROR,
        );
        return;
    }
    if let Err(e) = std::fs::rename(tmp_path, &exe) {
        // roll back
        let _ = std::fs::rename(&old, &exe);
        msg_box(
            &format!("更新失败：新版程序就位失败（{e}），已恢复旧版。\n下载好的新版在：{tmp_path}"),
            MB_OK | MB_ICONERROR,
        );
        return;
    }
    log(&format!("update: swapped to v{version}, relaunching {}", exe.display()));
    save_last_tabs();
    save_store();
    match std::process::Command::new(&exe).spawn() {
        Ok(_) => {
            let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
            unsafe { let _ = DestroyWindow(hwnd); }
        }
        Err(e) => {
            msg_box(
                &format!("新版 v{version} 已就位，但自动重启失败（{e}）。请关掉本窗口后重新双击打开程序。"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

/// Remove leftovers from a previous update (.old / .update.tmp).
fn cleanup_update_leftovers() {
    if let Ok(exe) = std::env::current_exe() {
        for ext in ["exe.old", "update.tmp"] {
            let p = exe.with_extension(ext);
            if p.exists() {
                match std::fs::remove_file(&p) {
                    Ok(()) => log(&format!("update: cleaned leftover {}", p.display())),
                    Err(e) => log(&format!("update: leftover {} not removed yet ({e})", p.display())),
                }
            }
        }
    }
}

// ---------- downloads ----------
// Default folder (v1.2.0): D:\Downloads when a D: drive exists,
// otherwise the system Downloads folder; a configured folder wins.
// download_ask prompts a save dialog every time. Multi-thread mode
// probes Range support first (short timeout, synchronous in the
// download-starting event): supported -> our segment downloader
// (.part + .part.meta, pause/cancel/resume, speed); unsupported /
// login-walled / probe failure -> the native WebView2 path below,
// so a download is never taken over unless it can actually run.
fn download_dir() -> PathBuf {
    let configured = with_state(|s| s.store.settings.download_dir.clone()).unwrap_or_default();
    if !configured.trim().is_empty() {
        let p = PathBuf::from(configured.trim());
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    if PathBuf::from("D:\\").exists() {
        let dir = PathBuf::from("D:\\Downloads");
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    let base = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("Downloads");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Offline pages for the download-center list (item 11): .html/.htm
/// in the download folder (where 离线保存 now writes, following the
/// download-folder setting) plus the legacy AppData `offline`
/// folder, which is listed for compatibility and never deleted.
/// Newest first, de-duplicated, capped at 100.
fn offline_files(data_dir: &std::path::Path) -> (Vec<pages::OfflineFile>, PathBuf) {
    let dir = download_dir();
    let legacy_dir = data_dir.join("offline");
    let mut out: Vec<pages::OfflineFile> = Vec::new();
    for (scan_dir, legacy) in [(&dir, false), (&legacy_dir, true)] {
        let Ok(entries) = std::fs::read_dir(scan_dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_html = path.extension()
                .map(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
                .unwrap_or(false);
            if !is_html || !path.is_file() {
                continue;
            }
            let path_str = path.to_string_lossy().to_string();
            if out.iter().any(|f: &pages::OfflineFile| {
                f.path.eq_ignore_ascii_case(&path_str)
            }) {
                continue;
            }
            let meta = entry.metadata().ok();
            let modified = meta.as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()).unwrap_or(0);
            out.push(pages::OfflineFile {
                name: path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path_str.clone()),
                path: path_str,
                size: meta.map(|m| m.len() as i64).unwrap_or(0),
                modified,
                legacy,
            });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.truncate(100);
    (out, dir)
}

fn open_in_explorer_select(path: &str) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(format!("/select,{path}"))
        .spawn();
}

fn unique_path(dir: &PathBuf, name: &str) -> PathBuf {
    let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let safe = if safe.trim().is_empty() { "download.bin".to_string() } else { safe };
    let mut candidate = dir.join(&safe);
    if !candidate.exists() && !dir.join(format!("{safe}.part")).exists() {
        return candidate;
    }
    let (stem, ext) = match safe.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (safe.clone(), String::new()),
    };
    for i in 1..1000 {
        candidate = dir.join(format!("{stem} ({i}){ext}"));
        if !candidate.exists() && !dir.join(format!("{stem} ({i}){ext}.part")).exists() {
            return candidate;
        }
    }
    candidate
}

struct DlControl {
    paused: AtomicBool,
    cancelled: AtomicBool,
}
thread_local! {
    /// Live multi-thread downloads by record id (UI thread side).
    static DL_CONTROLS: RefCell<HashMap<u64, Arc<DlControl>>> =
        RefCell::new(HashMap::new());
    /// (URI, chosen dest, when) whose next native download must not be
    /// probed/asked again (multi-thread failed, fell back to native).
    static DL_FORCE_NATIVE: RefCell<Vec<(String, String, Instant)>> =
        RefCell::new(Vec::new());
}

/// Post a NetDone to the main window from any thread.
fn post_net_done(hwnd_isize: isize, kind: &str, ok: bool, msg: String, body: String, extra: String, tab_id: u64) {
    if hwnd_isize == 0 {
        return;
    }
    let boxed = Box::new(NetDone { kind: kind.to_string(), ok, msg, body, extra, tab_id });
    let ptr = Box::into_raw(boxed) as usize;
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd_isize as *mut _)), WM_APP_NET, WPARAM(ptr), LPARAM(0));
    }
}

fn dl_part_path(dest: &std::path::Path) -> PathBuf {
    let mut s = dest.as_os_str().to_os_string();
    s.push(".part");
    PathBuf::from(s)
}
fn dl_meta_path(dest: &std::path::Path) -> PathBuf {
    let mut s = dest.as_os_str().to_os_string();
    s.push(".part.meta");
    PathBuf::from(s)
}

/// Resume state: (total, per-segment done bytes) from .part.meta,
/// only when the .part file still has the expected length.
fn dl_read_meta(dest: &std::path::Path, total: i64, segments: &[(i64, i64)]) -> Option<Vec<i64>> {
    let part = dl_part_path(dest);
    if std::fs::metadata(&part).map(|m| m.len() as i64).unwrap_or(-1) != total {
        return None;
    }
    let text = std::fs::read_to_string(dl_meta_path(dest)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    if v.get("total").and_then(|x| x.as_i64()) != Some(total) {
        return None;
    }
    let arr = v.get("segments").and_then(|x| x.as_array())?;
    if arr.len() != segments.len() {
        return None;
    }
    let mut done = Vec::new();
    for (item, (start, end)) in arr.iter().zip(segments) {
        let seg = item.as_array()?;
        if seg.len() != 3
            || seg[0].as_i64() != Some(*start)
            || seg[1].as_i64() != Some(*end)
        {
            return None;
        }
        done.push(seg[2].as_i64()?.clamp(0, end - start + 1));
    }
    Some(done)
}

fn dl_write_meta(dest: &std::path::Path, total: i64, segments: &[(i64, i64)], done: &[Arc<AtomicI64>]) {
    let arr: Vec<serde_json::Value> = segments.iter().zip(done).map(|((s, e), d)| {
        serde_json::json!([s, e, d.load(Ordering::Relaxed)])
    }).collect();
    let text = serde_json::json!({ "total": total, "segments": arr }).to_string();
    let _ = std::fs::write(dl_meta_path(dest), text);
}

/// Start (or resume) a multi-thread segment download on worker
/// threads. total=None (resume) probes again inside the worker.
/// Progress/completion arrive as NetDone kinds dl_progress/dl_done/
/// dl_fallback; the UI thread owns the DownloadRec.
fn start_multithread_download(id: u64, tab_id: u64, uri: String, dest: PathBuf, total: Option<i64>, referer: String) {
    let control = Arc::new(DlControl {
        paused: AtomicBool::new(false),
        cancelled: AtomicBool::new(false),
    });
    DL_CONTROLS.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            c.insert(id, control.clone());
        }
    });
    let hwnd_isize = with_state(|s| s.hwnd.0 as isize).unwrap_or(0);
    std::thread::spawn(move || {
        let headers: Vec<(String, String)> = {
            let mut h = vec![("Accept".to_string(), "*/*".to_string())];
            if referer.starts_with("http") {
                h.push(("Referer".to_string(), referer.clone()));
            }
            h
        };
        let post = |kind: &str, ok: bool, msg: String, body: String| {
            post_net_done(hwnd_isize, kind, ok, msg, body, id.to_string(), tab_id);
        };
        // resolve total (resume path probes again)
        let total = match total {
            Some(t) if t > 0 => t,
            _ => match net::http_probe_range(&uri, &headers) {
                Ok(p) if p.accept_ranges && p.total.unwrap_or(0) > 0 => p.total.unwrap(),
                Ok(p) => {
                    post("dl_done", false,
                        format!("服务器不支持分段续传（返回 {}），.part 已保留，可删除后重新下载", p.status),
                        serde_json::json!({"state":"已中断","speed":0}).to_string());
                    return;
                }
                Err(e) => {
                    post("dl_done", false, format!("续传探测失败：{e}，.part 已保留"),
                        serde_json::json!({"state":"已中断","speed":0}).to_string());
                    return;
                }
            },
        };
        let segments = logic::download_segments(total, 8);
        if segments.is_empty() {
            post("dl_done", false, "文件大小为 0，无法分段下载".into(),
                serde_json::json!({"state":"已中断","speed":0}).to_string());
            return;
        }
        let part = dl_part_path(&dest);
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // resume offsets from .part.meta; otherwise fresh preallocated .part
        let resume_done = dl_read_meta(&dest, total, &segments);
        let done: Vec<Arc<AtomicI64>> = match &resume_done {
            Some(d) => d.iter().map(|v| Arc::new(AtomicI64::new(*v))).collect(),
            None => {
                match std::fs::File::create(&part).and_then(|f| f.set_len(total as u64)) {
                    Ok(()) => {}
                    Err(e) => {
                        post("dl_done", false, format!("创建临时文件失败：{e}"),
                            serde_json::json!({"state":"已中断","speed":0}).to_string());
                        return;
                    }
                }
                segments.iter().map(|_| Arc::new(AtomicI64::new(0))).collect()
            }
        };
        let received0: i64 = done.iter().map(|d| d.load(Ordering::Relaxed)).sum();
        dl_write_meta(&dest, total, &segments, &done);
        post("dl_progress", true, String::new(),
            serde_json::json!({"received":received0,"total":total,"speed":0,"state":"进行中"}).to_string());

        // one thread per segment, writing its own offset in the .part
        let mut handles = Vec::new();
        for (i, (start, end)) in segments.iter().enumerate() {
            let (start, end) = (*start, *end);
            let seg_done = done[i].clone();
            let control = control.clone();
            let uri = uri.clone();
            let headers = headers.clone();
            let part = part.clone();
            handles.push(std::thread::spawn(move || -> std::result::Result<(), String> {
                use std::io::{Seek, SeekFrom, Write};
                let mut attempt = 0;
                loop {
                    if control.paused.load(Ordering::Relaxed)
                        || control.cancelled.load(Ordering::Relaxed)
                    {
                        return Ok(());
                    }
                    let offset = start + seg_done.load(Ordering::Relaxed);
                    if offset > end {
                        return Ok(());
                    }
                    let mut file = std::fs::OpenOptions::new().write(true).open(&part)
                        .map_err(|e| format!("打开临时文件失败：{e}"))?;
                    file.seek(SeekFrom::Start(offset as u64))
                        .map_err(|e| format!("定位临时文件失败：{e}"))?;
                    let ctrl = control.clone();
                    let sd = seg_done.clone();
                    let mut sink = |chunk: &[u8]| -> std::result::Result<bool, String> {
                        if ctrl.paused.load(Ordering::Relaxed)
                            || ctrl.cancelled.load(Ordering::Relaxed)
                        {
                            return Ok(false);
                        }
                        file.write_all(chunk).map_err(|e| format!("写入文件失败：{e}"))?;
                        sd.fetch_add(chunk.len() as i64, Ordering::Relaxed);
                        Ok(true)
                    };
                    match net::http_range_download(&uri, &headers, offset, end, &mut sink) {
                        Ok(_) => {
                            let _ = file.flush();
                            if start + seg_done.load(Ordering::Relaxed) > end
                                || control.paused.load(Ordering::Relaxed)
                                || control.cancelled.load(Ordering::Relaxed)
                            {
                                return Ok(());
                            }
                            // short read without error: treat as retryable
                            attempt += 1;
                            if attempt >= 3 {
                                return Err("分段下载不完整".into());
                            }
                        }
                        Err(e) => {
                            attempt += 1;
                            if attempt >= 3
                                || control.paused.load(Ordering::Relaxed)
                                || control.cancelled.load(Ordering::Relaxed)
                            {
                                return Err(e);
                            }
                            std::thread::sleep(Duration::from_millis(600));
                        }
                    }
                }
            }));
        }
        // manager: progress + speed every 500ms, meta every ~2s so a
        // crash/pause can resume from .part
        let started = Instant::now();
        let mut last_received = received0;
        let mut last_at = Instant::now();
        let mut tick = 0u32;
        while handles.iter().any(|h| !h.is_finished()) {
            std::thread::sleep(Duration::from_millis(350));
            tick += 1;
            let received: i64 = done.iter().map(|d| d.load(Ordering::Relaxed)).sum();
            let dt = last_at.elapsed().as_secs_f64();
            let speed = if dt > 0.1 {
                ((received - last_received).max(0) as f64 / dt) as i64
            } else { 0 };
            last_received = received;
            last_at = Instant::now();
            if tick % 4 == 0 {
                dl_write_meta(&dest, total, &segments, &done);
            }
            let state = if control.cancelled.load(Ordering::Relaxed) {
                "已取消"
            } else if control.paused.load(Ordering::Relaxed) {
                "已暂停"
            } else {
                "进行中"
            };
            post("dl_progress", true, String::new(),
                serde_json::json!({"received":received,"total":total,"speed":speed,"state":state}).to_string());
            let _ = started;
        }
        let mut first_err: Option<String> = None;
        for h in handles {
            match h.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
                Err(_) => {
                    if first_err.is_none() {
                        first_err = Some("下载线程异常退出".into());
                    }
                }
            }
        }
        let received: i64 = done.iter().map(|d| d.load(Ordering::Relaxed)).sum();
        dl_write_meta(&dest, total, &segments, &done);
        if control.cancelled.load(Ordering::Relaxed) {
            post("dl_done", true, String::new(),
                serde_json::json!({"state":"已取消","received":received,"total":total,"speed":0}).to_string());
            return;
        }
        if control.paused.load(Ordering::Relaxed) {
            post("dl_done", true, String::new(),
                serde_json::json!({"state":"已暂停","received":received,"total":total,"speed":0}).to_string());
            return;
        }
        if let Some(e) = first_err {
            // real failure: UI falls back to a native WebView2 download
            post("dl_fallback", false, e,
                serde_json::json!({"uri":uri,"received":received,"total":total}).to_string());
            return;
        }
        // verify size, then rename .part -> dest
        let part_len = std::fs::metadata(&part).map(|m| m.len() as i64).unwrap_or(-1);
        if received < total || part_len != total {
            post("dl_fallback", false,
                format!("下载大小校验失败（{received}/{total}）"),
                serde_json::json!({"uri":uri,"received":received,"total":total}).to_string());
            return;
        }
        let final_dest = if dest.exists() {
            match dest.parent() {
                Some(dir) => unique_path(&dir.to_path_buf(),
                    dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default().as_str()),
                None => dest.clone(),
            }
        } else {
            dest.clone()
        };
        match std::fs::rename(&part, &final_dest) {
            Ok(()) => {
                let _ = std::fs::remove_file(dl_meta_path(&dest));
                post("dl_done", true, String::new(),
                    serde_json::json!({"state":"已完成","received":total,"total":total,"speed":0,
                        "path":final_dest.to_string_lossy()}).to_string());
            }
            Err(e) => {
                post("dl_done", false, format!("下载完成但改名失败：{e}（.part 已保留）"),
                    serde_json::json!({"state":"已中断","received":received,"total":total,"speed":0}).to_string());
            }
        }
    });
}

fn on_download_starting(tab_id: u64, args: &ICoreWebView2DownloadStartingEventArgs) {
    unsafe {
        let Ok(op) = args.DownloadOperation() else { return };
        let mut uri_p = PWSTR::null();
        let uri = if op.Uri(&mut uri_p).is_ok() { pwstr_to_string(uri_p) } else { String::new() };
        let mut path_p = PWSTR::null();
        let suggested = if args.ResultFilePath(&mut path_p).is_ok() { pwstr_to_string(path_p) } else { String::new() };
        let name = suggested.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        let name = if name.is_empty() {
            uri.rsplit('/').next().unwrap_or("download.bin").split('?').next().unwrap_or("download.bin").to_string()
        } else { name };
        let name = if name.is_empty() { "download.bin".to_string() } else { name };
        // v1.3.0: .user.js download -> validate + install prompt
        // instead of saving the file (plain .js untouched)
        if v13::userscript_should_intercept(&uri)
            || (name.to_lowercase().ends_with(".user.js") && uri.starts_with("http"))
        {
            let _ = args.SetHandled(true);
            let _ = op.Cancel();
            v13::intercept_userscript(tab_id, &uri);
            return;
        }
        let (ask, multithread, hwnd, referer) = with_state(|s| {
            (
                s.store.settings.download_ask,
                s.store.settings.download_multithread,
                s.hwnd,
                s.tabs.iter().find(|t| t.id == tab_id).map(|t| t.url.clone()).unwrap_or_default(),
            )
        }).unwrap_or((false, true, HWND::default(), String::new()));
        // a URI we already fell back for goes straight to native,
        // without probing (or asking) again
        let force_dest = DL_FORCE_NATIVE.with(|c| {
            c.try_borrow_mut().ok().and_then(|mut c| {
                c.retain(|(_, _, at)| at.elapsed() < Duration::from_secs(120));
                c.iter().position(|(u, _, _)| *u == uri)
                    .map(|pos| c.remove(pos).1)
            })
        });
        let force_native = force_dest.is_some();
        // destination: ask every time, or default folder + unique name
        let dest = if let Some(d) = force_dest.filter(|d| !d.is_empty()) {
            PathBuf::from(d)
        } else if ask && !force_native {
            let ext = name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default();
            match net::save_file_dialog_named(hwnd, "保存下载文件", "所有文件|*.*", &ext, &name) {
                Some(path) => PathBuf::from(path),
                None => {
                    // user cancelled the save dialog: cancel the download
                    let _ = args.SetHandled(true);
                    let _ = op.Cancel();
                    log(&format!("download cancelled at save dialog uri={uri}"));
                    return;
                }
            }
        } else {
            unique_path(&download_dir(), &name)
        };
        // multi-thread decision: probe first, only take over on success
        if multithread && !force_native && uri.starts_with("http") {
            let mut headers = vec![("Accept".to_string(), "*/*".to_string())];
            if referer.starts_with("http") {
                headers.push(("Referer".to_string(), referer.clone()));
            }
            match net::http_probe_range(&uri, &headers) {
                Ok(probe) if probe.accept_ranges && probe.total.unwrap_or(0) > 0
                    && !(probe.content_type.to_lowercase().starts_with("text/html")
                        && !name.to_lowercase().ends_with(".html")
                        && !name.to_lowercase().ends_with(".htm")) =>
                {
                    let total = probe.total.unwrap();
                    let _ = args.SetHandled(true);
                    let _ = op.Cancel(); // stop the native download; ours runs instead
                    let id = with_state_mut(|s| {
                        let id = s.store.next_download_id;
                        s.store.next_download_id += 1;
                        s.store.downloads.push(data::DownloadRec {
                            id,
                            url: uri.clone(),
                            path: dest.to_string_lossy().to_string(),
                            total,
                            received: 0,
                            state: "进行中".into(),
                            time: now_secs(),
                            speed: 0,
                            multithread: true,
                        });
                        if s.store.downloads.len() > 200 {
                            let excess = s.store.downloads.len() - 200;
                            s.store.downloads.drain(..excess);
                        }
                        s.download_tab.insert(id, tab_id);
                        id
                    }).unwrap_or(0);
                    save_store();
                    log(&format!("download multithread id={id} total={total} uri={uri} dest={}", dest.display()));
                    start_multithread_download(id, tab_id, uri.clone(), dest, Some(total), referer);
                    return;
                }
                Ok(probe) => {
                    log(&format!(
                        "download probe: status={} accept_ranges={} total={:?}, native fallback uri={uri}",
                        probe.status, probe.accept_ranges, probe.total
                    ));
                }
                Err(e) => {
                    log(&format!("download probe failed ({e}), native fallback uri={uri}"));
                }
            }
        }
        // native WebView2 download path (fallback / multithread off)
        let dest_w = wide(&dest.to_string_lossy());
        let _ = args.SetResultFilePath(PCWSTR(dest_w.as_ptr()));
        let _ = args.SetHandled(true);
        let mut total: i64 = 0;
        let _ = op.TotalBytesToReceive(&mut total);
        let id = with_state_mut(|s| {
            let id = s.store.next_download_id;
            s.store.next_download_id += 1;
            s.store.downloads.push(data::DownloadRec {
                id,
                url: uri.clone(),
                path: dest.to_string_lossy().to_string(),
                total,
                received: 0,
                state: "进行中".into(),
                time: now_secs(),
                speed: 0,
                multithread: false,
            });
            if s.store.downloads.len() > 200 {
                let excess = s.store.downloads.len() - 200;
                s.store.downloads.drain(..excess);
            }
            s.download_ops.insert(id, op.clone());
            s.download_tab.insert(id, tab_id);
            id
        }).unwrap_or(0);
        save_store();
        log(&format!("download started id={id} uri={uri} dest={}", dest.display()));
        let speed_track = Arc::new(std::sync::Mutex::new((0i64, Instant::now())));
        let mut token = 0i64;
        let h = BytesReceivedChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(op) = sender {
                let mut received: i64 = 0;
                let mut total: i64 = 0;
                let _ = op.BytesReceived(&mut received);
                let _ = op.TotalBytesToReceive(&mut total);
                let speed = {
                    let mut track = speed_track.lock().unwrap();
                    let dt = track.1.elapsed().as_secs_f64();
                    if dt >= 0.5 {
                        let sp = ((received - track.0).max(0) as f64 / dt) as i64;
                        *track = (received, Instant::now());
                        Some(sp)
                    } else {
                        None
                    }
                };
                let refresh = with_state_mut(|s| {
                    if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                        d.received = received;
                        if total > 0 { d.total = total; }
                        if let Some(sp) = speed { d.speed = sp; }
                    }
                    let due = s.last_dl_refresh.elapsed() > Duration::from_millis(1200);
                    if due { s.last_dl_refresh = Instant::now(); }
                    due
                }).unwrap_or(false);
                if refresh {
                    let is_dl_panel = with_state(|s| {
                        s.tabs.get(s.active).map(|t| t.kind == TabKind::Panel("downloads".into())).unwrap_or(false)
                    }).unwrap_or(false);
                    if is_dl_panel { refresh_active_panel(); }
                }
            }
            Ok(())
        }));
        let _ = op.add_BytesReceivedChanged(&h, &mut token);
        let h = StateChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(op) = sender {
                let mut st = COREWEBVIEW2_DOWNLOAD_STATE::default();
                let _ = op.State(&mut st);
                let mut received: i64 = 0;
                let _ = op.BytesReceived(&mut received);
                let mut can_resume = BOOL(0);
                let _ = op.CanResume(&mut can_resume);
                with_state_mut(|s| {
                    if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                        d.received = received;
                        d.state = match st.0 {
                            2 => "已完成".into(),
                            1 => if can_resume.as_bool() { "已暂停".into() } else { "已中断".into() },
                            _ => "进行中".into(),
                        };
                        if st.0 != 0 { d.speed = 0; }
                    }
                    if st.0 == 2 {
                        s.download_ops.remove(&id);
                    }
                });
                save_store();
                let is_dl_panel = with_state(|s| {
                    s.tabs.get(s.active).map(|t| t.kind == TabKind::Panel("downloads".into())).unwrap_or(false)
                }).unwrap_or(false);
                if is_dl_panel { refresh_active_panel(); }
            }
            Ok(())
        }));
        let _ = op.add_StateChanged(&h, &mut token);
    }
}

// ---------- network workers ----------
fn spawn_net<F>(kind: &str, tab_id: u64, extra: String, work: F)
where
    F: FnOnce() -> std::result::Result<String, String> + Send + 'static,
{
    let kind = kind.to_string();
    let hwnd_isize = with_state(|s| s.hwnd.0 as isize).unwrap_or(0);
    std::thread::spawn(move || {
        let (ok, msg, body) = match work() {
            Ok(body) => (true, String::new(), body),
            Err(e) => (false, e, String::new()),
        };
        // PostMessage from worker thread to main window.
        if hwnd_isize != 0 {
            let boxed = Box::new(NetDone { kind, ok, msg, body, extra, tab_id });
            let ptr = Box::into_raw(boxed) as usize;
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd_isize as *mut _)), WM_APP_NET, WPARAM(ptr), LPARAM(0));
            }
        }
    });
}

fn webdav_cfg() -> (String, String, String, String) {
    let (server, dir, user) = with_state(|s| {
        (s.store.webdav.server.clone(), s.store.webdav.dir.clone(), s.store.webdav.user.clone())
    }).unwrap_or_default();
    (server, dir, user, webdav_password())
}

/// Upload-merge sync worker shared by manual upload and auto-sync.
/// kind is "wd_upload" (manual, user-visible messages) or "wd_auto"
/// (quiet: status/log only, never popups or message spam).
fn start_wd_upload(kind: &str, tab_id: u64) {
    let (server, dir, user, pass) = webdav_cfg();
    if server.trim().is_empty() || user.trim().is_empty() || pass.is_empty() {
        if kind == "wd_upload" {
            set_msg("服务器、账号、应用密码都要填（密码填过一次后可留空）。", true);
            refresh_active_panel();
        }
        return;
    }
    let auth = logic::basic_auth_header(&user, &pass);
    let dir_url = logic::webdav_url(&server, &dir, "");
    let file_url = logic::webdav_url(&server, &dir, "median-sync.json");
    let local_payload = sync_payload();
    with_state_mut(|s| {
        s.sync_busy = true;
        s.sync_last_attempt = Some(Instant::now());
        s.sync_dirty_since = None;
    });
    spawn_net(kind, tab_id, String::new(), move || {
        let _ = net::http_request("MKCOL", &dir_url, &[("Authorization".into(), auth.clone())], &[]);
        let merged = match net::http_request("GET", &file_url, &[("Authorization".into(), auth.clone())], &[]) {
            Ok(r) if r.status == 200 => {
                merge_payload_texts(&local_payload, &String::from_utf8_lossy(&r.body))
            }
            Ok(r) if r.status == 404 => local_payload.clone(),
            Ok(r) if r.status == 401 || r.status == 403 => {
                return Err("账号或应用密码不对".into());
            }
            Ok(r) => return Err(format!("读取云端失败，服务器返回 {}", r.status)),
            Err(e) => return Err(e),
        };
        let headers = vec![
            ("Authorization".to_string(), auth),
            ("Content-Type".to_string(), "application/json".to_string()),
        ];
        let r = net::http_request("PUT", &file_url, &headers, merged.as_bytes())?;
        match r.status {
            200 | 201 | 204 => Ok(merged),
            401 | 403 => Err("账号或应用密码不对".into()),
            s => Err(format!("上传失败，服务器返回 {s}")),
        }
    });
}

fn auto_sync_ready() -> bool {
    with_state(|s| {
        !s.private
            && s.store.webdav.auto_sync
            && !s.store.webdav.server.trim().is_empty()
            && !s.store.webdav.user.trim().is_empty()
            && !s.store.webdav.pass_enc.is_empty()
    })
    .unwrap_or(false)
}

/// Called on the 30s timer: sync when data changed >=30s ago
/// (debounce), at most once a minute, never overlapping.
fn check_auto_sync() {
    let due = with_state(|s| {
        !s.sync_busy
            && s.sync_dirty_since.map(|d| d.elapsed() >= Duration::from_secs(30)).unwrap_or(false)
            && s.sync_last_attempt.map(|d| d.elapsed() >= Duration::from_secs(60)).unwrap_or(true)
    })
    .unwrap_or(false);
    if due && auto_sync_ready() {
        log("webdav: auto-sync after data change");
        start_wd_upload("wd_auto", 0);
    }
}

/// Startup auto-sync: once after launch when configured (quiet).
fn startup_auto_sync() {
    if auto_sync_ready() {
        log("webdav: auto-sync on startup");
        start_wd_upload("wd_auto", 0);
    }
}

// ---------- cloud backup versions (WebDAV) ----------

/// Save WebDAV fields typed on the settings page (password only when
/// typed). Shared by sync test/upload/download and cloud backups.
fn save_wd_fields(v: &serde_json::Value) {
    let pass_typed = js_str(v, "wd_pass");
    let wd_auto = js_str(v, "wd_auto");
    with_state_mut(|s| {
        s.store.webdav.server = js_str(v, "wd_server").trim().to_string();
        s.store.webdav.dir = js_str(v, "wd_dir").trim().to_string();
        s.store.webdav.user = js_str(v, "wd_user").trim().to_string();
        if !wd_auto.is_empty() {
            s.store.webdav.auto_sync = wd_auto == "yes";
        }
    });
    if !pass_typed.is_empty() {
        set_webdav_password(&pass_typed);
    }
    save_store();
}

fn wd_configured() -> bool {
    let (server, _dir, user, pass) = webdav_cfg();
    !server.trim().is_empty() && !user.trim().is_empty() && !pass.is_empty()
}

/// Refresh the cloud backup list (PROPFIND Depth: 1 on the sync dir).
fn start_cloud_list(tab_id: u64) {
    let (server, dir, user, pass) = webdav_cfg();
    if server.trim().is_empty() || user.trim().is_empty() || pass.is_empty() {
        return;
    }
    let auth = logic::basic_auth_header(&user, &pass);
    let dir_url = logic::webdav_url(&server, &dir, "");
    with_state_mut(|s| s.cloud_busy = true);
    spawn_net("wd_backup_list", tab_id, String::new(), move || {
        let headers = vec![
            ("Authorization".to_string(), auth),
            ("Depth".to_string(), "1".to_string()),
        ];
        let r = net::http_request("PROPFIND", &dir_url, &headers, &[])?;
        match r.status {
            200 | 207 => {
                let items = logic::parse_propfind_backups(&String::from_utf8_lossy(&r.body));
                Ok(items.iter().map(|(n, s)| format!("{n}\t{s}")).collect::<Vec<_>>().join("\n"))
            }
            404 => Ok(String::new()), // directory not created yet: no backups
            401 | 403 => Err("账号或应用密码不对".into()),
            s => Err(format!("服务器返回 {s}")),
        }
    });
}

/// Upload the current original-format backup zip as a new cloud version.
fn start_cloud_upload(tab_id: u64) {
    let (server, dir, user, pass) = webdav_cfg();
    let Some((zip, _b, _s)) = build_backup_zip() else { return };
    let name = cloud_backup_name();
    let auth = logic::basic_auth_header(&user, &pass);
    let dir_url = logic::webdav_url(&server, &dir, "");
    let file_url = logic::webdav_url(&server, &dir, &name);
    with_state_mut(|s| s.cloud_busy = true);
    set_msg("正在上传云备份…", false);
    refresh_active_panel();
    spawn_net("wd_backup_upload", tab_id, name, move || {
        let _ = net::http_request("MKCOL", &dir_url, &[("Authorization".into(), auth.clone())], &[]);
        let headers = vec![
            ("Authorization".to_string(), auth),
            ("Content-Type".to_string(), "application/zip".to_string()),
        ];
        let r = net::http_request("PUT", &file_url, &headers, &zip)?;
        match r.status {
            200 | 201 | 204 => Ok(String::new()),
            401 | 403 => Err("账号或应用密码不对".into()),
            s => Err(format!("上传失败，服务器返回 {s}")),
        }
    });
}

fn start_cloud_delete(tab_id: u64, name: String) {
    let (server, dir, user, pass) = webdav_cfg();
    let auth = logic::basic_auth_header(&user, &pass);
    let file_url = logic::webdav_url(&server, &dir, &name);
    with_state_mut(|s| s.cloud_busy = true);
    set_msg("正在删除云备份…", false);
    refresh_active_panel();
    spawn_net("wd_backup_delete", tab_id, name, move || {
        let r = net::http_request("DELETE", &file_url, &[("Authorization".into(), auth)], &[])?;
        match r.status {
            200 | 202 | 204 | 404 => Ok(String::new()),
            401 | 403 => Err("账号或应用密码不对".into()),
            s => Err(format!("删除失败，服务器返回 {s}")),
        }
    });
}

/// Restore a cloud version: first upload the current data as a new
/// cloud backup (abort if that fails), then download the chosen
/// version and merge-restore it locally.
fn start_cloud_restore(tab_id: u64, name: String) {
    let (server, dir, user, pass) = webdav_cfg();
    let Some((zip, _b, _s)) = build_backup_zip() else { return };
    let pre_name = cloud_backup_name().replace(".zip", "-pre.zip");
    let auth = logic::basic_auth_header(&user, &pass);
    let dir_url = logic::webdav_url(&server, &dir, "");
    let pre_url = logic::webdav_url(&server, &dir, &pre_name);
    let file_url = logic::webdav_url(&server, &dir, &name);
    with_state_mut(|s| s.cloud_busy = true);
    set_msg(&format!("正在恢复 {}：先留一份当前云备份…", logic::cloud_backup_label(&name)), false);
    refresh_active_panel();
    spawn_net("wd_backup_restore", tab_id, name, move || {
        let _ = net::http_request("MKCOL", &dir_url, &[("Authorization".into(), auth.clone())], &[]);
        let headers = vec![
            ("Authorization".to_string(), auth.clone()),
            ("Content-Type".to_string(), "application/zip".to_string()),
        ];
        let r = net::http_request("PUT", &pre_url, &headers, &zip)?;
        match r.status {
            200 | 201 | 204 => {}
            401 | 403 => return Err("账号或应用密码不对".into()),
            s => return Err(format!("恢复前备份上传失败（服务器返回 {s}），已停止恢复，当前数据未动")),
        }
        let r = net::http_request("GET", &file_url, &[("Authorization".into(), auth)], &[])?;
        match r.status {
            200 => Ok(logic::b64_encode(&r.body)),
            404 => Err("这个云备份已不存在，刷新列表再选".into()),
            401 | 403 => Err("账号或应用密码不对".into()),
            s => Err(format!("下载云备份失败，服务器返回 {s}")),
        }
    });
}

fn sync_payload() -> String {
    with_state(|s| {
        serde_json::json!({
            "app": "MedianBrowser",
            "version": VERSION,
            "updated": now_secs(),
            "bookmarks": s.store.bookmarks,
            "shortcuts": s.store.shortcuts,
            "scripts": s.store.scripts,
            "settings": {
                "engine": s.store.settings.engine,
                "adblock": s.store.settings.adblock,
            },
        }).to_string()
    }).unwrap_or_default()
}

/// Merge a remote sync payload into local store. Union semantics:
/// bookmarks by URL, shortcuts by URL, scripts by name (newer wins).
/// Returns (added_bookmarks, added_scripts). Never deletes local data.
fn merge_sync_payload(text: &str) -> std::result::Result<(usize, usize), String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("同步数据解析失败：{e}"))?;
    let mut added_b = 0usize;
    let mut added_s = 0usize;
    with_state_mut(|s| {
        if let Some(arr) = v.get("bookmarks").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(b) = serde_json::from_value::<data::Bookmark>(item.clone()) {
                    if b.url.starts_with("http") && !s.store.bookmarks.iter().any(|x| x.url == b.url) {
                        s.store.bookmarks.push(b);
                        added_b += 1;
                    }
                }
            }
        }
        if let Some(arr) = v.get("shortcuts").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(sc) = serde_json::from_value::<data::Shortcut>(item.clone()) {
                    if !s.store.shortcuts.iter().any(|x| x.url == sc.url) {
                        s.store.shortcuts.push(sc);
                    }
                }
            }
        }
        if let Some(arr) = v.get("scripts").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(sc) = serde_json::from_value::<data::UserScript>(item.clone()) {
                    match s.store.scripts.iter_mut().find(|x| x.name == sc.name) {
                        Some(existing) => {
                            if sc.updated > existing.updated {
                                *existing = sc;
                            }
                        }
                        None => {
                            s.store.scripts.push(sc);
                            added_s += 1;
                        }
                    }
                }
            }
        }
    });
    save_store_quiet();
    Ok((added_b, added_s))
}

fn handle_net_done(done: NetDone) {
    match done.kind.as_str() {
        "sub_update" => {
            let idx: usize = done.extra.parse().unwrap_or(usize::MAX);
            if done.ok {
                let count = logic::parse_rules(&done.body).count();
                if let Some((dir, name)) = with_state(|s| {
                    s.store.subscriptions.get(idx).map(|x| (s.data_dir.clone(), x.name.clone()))
                }).flatten() {
                    let path = sub_rules_path(&dir, &name);
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(&path, &done.body);
                }
                with_state_mut(|s| {
                    if let Some(sub) = s.store.subscriptions.get_mut(idx) {
                        sub.rules_text = done.body.clone();
                        sub.updated = now_secs();
                        sub.rule_count = count;
                        sub.enabled = true;
                    }
                });
                save_store();
                rebuild_rules();
                set_msg(&format!("订阅更新成功，解析规则 {count} 条，已启用。"), false);
            } else {
                set_msg(&format!("订阅更新失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "userscript_fetch" => {
            v13::on_userscript_fetched(done.tab_id, &done.extra, done.ok, &done.msg, &done.body);
        }
        "script_update" => {
            v13::on_script_update_fetched(&done.extra, done.ok, &done.msg, &done.body);
        }
        "script_install" => {
            if done.ok {
                install_script_code(&done.body);
            } else {
                set_msg(&format!("脚本下载失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_test" => {
            if done.ok {
                set_msg("WebDAV 连接成功，可以同步。", false);
            } else {
                set_msg(&format!("WebDAV 连接失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_download" => {
            if done.ok {
                with_state_mut(|s| s.store.webdav.last_sync = now_secs());
                save_store_quiet();
                match merge_sync_payload(&done.body) {
                    Ok((b, s)) => set_msg(&format!("下载合并完成：新增书签 {b} 个、脚本 {s} 个，本地数据未删除。"), false),
                    Err(e) => set_msg(&e, true),
                }
            } else {
                set_msg(&format!("下载同步失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_auto" => {
            with_state_mut(|s| s.sync_busy = false);
            if done.ok {
                with_state_mut(|s| s.store.webdav.last_sync = now_secs());
                save_store_quiet();
                let _ = merge_sync_payload(&done.body);
                log("webdav: auto-sync ok");
            } else {
                // quiet: log only, no message spam; retry on next change
                log(&format!("webdav: auto-sync failed: {}", done.msg));
            }
        }
        "wd_upload" => {
            with_state_mut(|s| s.sync_busy = false);
            if done.ok {
                with_state_mut(|s| s.store.webdav.last_sync = now_secs());
                save_store_quiet();
                // body = merged payload that was uploaded; apply locally too
                let _ = merge_sync_payload(&done.body);
                set_msg("上传同步完成（已先与云端合并再上传，不会覆盖其他设备数据）。", false);
            } else {
                set_msg(&format!("上传同步失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_backup_list" => {
            with_state_mut(|s| s.cloud_busy = false);
            if done.ok {
                let items: Vec<(String, u64)> = done.body.lines()
                    .filter_map(|line| {
                        let (name, size) = line.split_once('\t')?;
                        Some((name.to_string(), size.parse().unwrap_or(0)))
                    })
                    .collect();
                with_state_mut(|s| {
                    s.cloud_backups = items;
                    s.cloud_loaded = true;
                });
            } else {
                set_msg(&format!("读取云备份列表失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_backup_upload" => {
            with_state_mut(|s| s.cloud_busy = false);
            if done.ok {
                set_msg(&format!("云备份已上传：{}。", logic::cloud_backup_label(&done.extra)), false);
                with_state_mut(|s| s.cloud_expanded = true);
                start_cloud_list(done.tab_id);
            } else {
                set_msg(&format!("云备份上传失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_backup_delete" => {
            with_state_mut(|s| s.cloud_busy = false);
            if done.ok {
                set_msg(&format!("云备份 {} 已删除。", logic::cloud_backup_label(&done.extra)), false);
                start_cloud_list(done.tab_id);
            } else {
                set_msg(&format!("云备份删除失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "wd_backup_restore" => {
            with_state_mut(|s| s.cloud_busy = false);
            if done.ok {
                let label = logic::cloud_backup_label(&done.extra);
                match logic::b64_decode(&done.body) {
                    Some(zip) => match import_backup_bytes(&zip) {
                        Ok(msg) => set_msg(&format!("已恢复 {label} 这个版本。{msg}"), false),
                        Err(e) => set_msg(&format!("恢复 {label} 失败：{e}"), true),
                    },
                    None => set_msg("云备份下载内容损坏，恢复未执行。", true),
                }
                start_cloud_list(done.tab_id);
            } else {
                set_msg(&format!("云备份恢复失败：{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "translate_page" => {
            if let Some(wv) = tab_webview(done.tab_id) {
                let js = if done.ok {
                    let parsed: serde_json::Value =
                        serde_json::from_str(&done.body).unwrap_or(serde_json::Value::Null);
                    let engine = parsed.get("engine").and_then(|x| x.as_str()).unwrap_or("");
                    let name = match engine { "bing" => "Bing", "edge" => "Edge", _ => "Google" };
                    format!(
                        "(function(){{var ids={ids};var res={res};                         ids.forEach(function(id,i){{var el=document.querySelector('[data-mb-tid=\"'+id+'\"]');                         if(el&&res[i])el.textContent=res[i];}});                         window.__mbTranslated=true;                         var bar=document.getElementById('__mbTrBar');                         if(bar){{bar.innerHTML='';var sp=document.createElement('span');                         sp.textContent='已翻译（{name}） ';bar.appendChild(sp);                         var btn=document.createElement('button');btn.textContent='恢复原文';                         btn.style.cssText='border:none;border-radius:8px;padding:3px 10px;cursor:pointer';                         btn.onclick=function(){{document.querySelectorAll('[data-mb-orig]').forEach(function(el){{el.innerHTML=el.dataset.mbOrig;}});                         window.__mbTranslated=false;bar.remove();}};bar.appendChild(btn);}}}})();",
                        ids = done.extra,
                        res = parsed.get("results").map(|r| r.to_string()).unwrap_or_else(|| "[]".into()),
                    )
                } else {
                    format!(
                        "(function(){{var bar=document.getElementById('__mbTrBar');if(bar)bar.remove();                         document.querySelectorAll('[data-mb-orig]').forEach(function(el){{delete el.dataset.mbOrig;delete el.dataset.mbTid;}});}})();"
                    )
                };
                let w = wide(&js);
                unsafe {
                    let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
                }
            }
            if !done.ok {
                msg_box(&done.msg, MB_OK | MB_ICONERROR);
            }
        }
        "translate_selection" => {
            if done.ok {
                let (engine, text) = done.body.split_once('\n').unwrap_or(("", &done.body));
                msg_box(&format!("翻译（{engine}）：\n\n{text}"), MB_OK | MB_ICONINFORMATION);
            } else {
                msg_box(&done.msg, MB_OK | MB_ICONERROR);
            }
        }
        "gm_xhr" => {
            // extra = callback id; body = "status\ntext"
            if let Some(wv) = tab_webview(done.tab_id) {
                let (status, text) = done.body.split_once('\n').unwrap_or(("0", ""));
                let js = format!(
                    "window.__mbXhrDone && window.__mbXhrDone({}, {}, {});",
                    done.extra,
                    status.parse::<u32>().unwrap_or(0),
                    serde_json::to_string(text).unwrap_or_default()
                );
                let js_w = wide(&js);
                unsafe {
                    let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
                }
            }
        }
        "update_check" => {
            with_state_mut(|s| s.update_busy = String::new());
            if done.ok {
                let (line, text) = done.body.split_once('\n').unwrap_or(("", &done.body));
                match logic::parse_update_file(text) {
                    Some(info) if logic::version_newer(&info.version, VERSION) => {
                        log(&format!("update: new version {} via {line}", info.version));
                        set_msg(
                            &format!("发现新版本 v{}（{}），点「一键更新安装」升级。", info.version, line),
                            false,
                        );
                        with_state_mut(|s| s.update_info = Some(info));
                    }
                    Some(_) => {
                        with_state_mut(|s| s.update_info = None);
                        set_msg(&format!("已是最新版本（当前 v{VERSION}）。"), false);
                    }
                    None => set_msg("检查更新失败：更新文件内容无法解析。", true),
                }
            } else {
                log(&format!("update: check failed: {}", done.msg));
                set_msg(&format!("检查更新失败，所有线路都不通。{}", done.msg), true);
            }
            refresh_active_panel();
        }
        "update_progress" => {
            let pct: u32 = done.body.parse().unwrap_or(0);
            let changed = with_state_mut(|s| {
                let old = s.update_progress_pct;
                s.update_progress_pct = pct;
                s.update_progress_line = done.extra.clone();
                pct >= old + 2 || pct == 100 || old == 0
            }).unwrap_or(false);
            if changed {
                let is_about = with_state(|s| {
                    s.tabs.get(s.active).map(|t| t.kind == TabKind::Panel("about".into())).unwrap_or(false)
                }).unwrap_or(false);
                if is_about {
                    refresh_active_panel();
                }
            }
        }
        "update_downloaded" => {
            with_state_mut(|s| {
                s.update_busy = String::new();
                s.update_progress_pct = 100;
            });
            log(&format!("update: downloaded v{} via {}, applying", done.extra, done.msg));
            apply_update(&done.body, &done.extra);
        }
        "update_failed" => {
            with_state_mut(|s| s.update_busy = String::new());
            log(&format!("update: failed: {}", done.msg));
            set_msg(&format!("更新失败：{}", done.msg), true);
            refresh_active_panel();
        }
        "dl_progress" | "dl_done" => {
            let id: u64 = done.extra.parse().unwrap_or(0);
            let v: serde_json::Value =
                serde_json::from_str(&done.body).unwrap_or(serde_json::Value::Null);
            with_state_mut(|s| {
                if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                    if let Some(r) = v.get("received").and_then(|x| x.as_i64()) {
                        d.received = r;
                    }
                    if let Some(t) = v.get("total").and_then(|x| x.as_i64()) {
                        if t > 0 { d.total = t; }
                    }
                    if let Some(sp) = v.get("speed").and_then(|x| x.as_i64()) {
                        d.speed = sp;
                    }
                    if let Some(st) = v.get("state").and_then(|x| x.as_str()) {
                        d.state = st.to_string();
                    }
                    if let Some(path) = v.get("path").and_then(|x| x.as_str()) {
                        if !path.is_empty() { d.path = path.to_string(); }
                    }
                }
            });
            if done.kind == "dl_done" {
                DL_CONTROLS.with(|c| {
                    if let Ok(mut c) = c.try_borrow_mut() {
                        c.remove(&id);
                    }
                });
                save_store();
                if !done.ok && !done.msg.is_empty() {
                    set_msg(&done.msg, true);
                }
            }
            let is_dl_panel = with_state(|s| {
                s.tabs.get(s.active).map(|t| t.kind == TabKind::Panel("downloads".into())).unwrap_or(false)
            }).unwrap_or(false);
            if is_dl_panel {
                refresh_active_panel();
            }
        }
        "dl_fallback" => {
            // multi-thread failed mid-download: drop the .part and the
            // record, then re-trigger the download natively in its tab
            // (force-native so it is not probed/asked again).
            let id: u64 = done.extra.parse().unwrap_or(0);
            let v: serde_json::Value =
                serde_json::from_str(&done.body).unwrap_or(serde_json::Value::Null);
            let uri = v.get("uri").and_then(|x| x.as_str()).unwrap_or("").to_string();
            DL_CONTROLS.with(|c| {
                if let Ok(mut c) = c.try_borrow_mut() {
                    c.remove(&id);
                }
            });
            let (path, origin_tab) = with_state(|s| {
                (
                    s.store.downloads.iter().find(|d| d.id == id)
                        .map(|d| d.path.clone()).unwrap_or_default(),
                    s.download_tab.get(&id).copied(),
                )
            }).unwrap_or((String::new(), None));
            let target_tab = origin_tab
                .filter(|t| tab_webview(*t).is_some())
                .or_else(|| active_webview().map(|x| x.0));
            if uri.starts_with("http") && target_tab.is_some() {
                if !path.is_empty() {
                    let dest = PathBuf::from(&path);
                    let _ = std::fs::remove_file(dl_part_path(&dest));
                    let _ = std::fs::remove_file(dl_meta_path(&dest));
                }
                with_state_mut(|s| s.store.downloads.retain(|d| d.id != id));
                save_store();
                DL_FORCE_NATIVE.with(|c| {
                    if let Ok(mut c) = c.try_borrow_mut() {
                        c.push((uri.clone(), path.clone(), Instant::now()));
                    }
                });
                log(&format!("download multithread failed ({}), native fallback uri={uri}", done.msg));
                set_msg("多线程下载失败，已自动改用普通下载重新开始。", false);
                if let Some(tid) = target_tab {
                    if let Some(wv) = tab_webview(tid) {
                        let w = wide(&uri);
                        unsafe { let _ = wv.Navigate(PCWSTR(w.as_ptr())); }
                    }
                }
            } else {
                // nowhere to re-trigger: keep the record + .part for resume
                with_state_mut(|s| {
                    if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                        d.state = "已中断".into();
                        d.speed = 0;
                        if let Some(r) = v.get("received").and_then(|x| x.as_i64()) {
                            d.received = r;
                        }
                    }
                });
                save_store();
                set_msg(&format!("多线程下载中断：{}（.part 已保留，可在下载中心继续）", done.msg), true);
            }
            let is_dl_panel = with_state(|s| {
                s.tabs.get(s.active).map(|t| t.kind == TabKind::Panel("downloads".into())).unwrap_or(false)
            }).unwrap_or(false);
            if is_dl_panel {
                refresh_active_panel();
            }
        }
        _ => {}
    }
}

fn install_script_code(code: &str) {
    let (name, matches, version) = logic::parse_userscript_header(code);
    let name = if name.is_empty() { "未命名脚本".to_string() } else { name };
    let matches = if matches.is_empty() { vec!["*://*/*".to_string()] } else { matches };
    let replaced = with_state_mut(|s| {
        if let Some(existing) = s.store.scripts.iter_mut().find(|x| x.name == name) {
            existing.code = code.to_string();
            existing.matches = matches.clone();
            existing.version = version.clone();
            existing.updated = now_secs();
            existing.enabled = true;
            true
        } else {
            s.store.scripts.push(data::UserScript {
                name: name.clone(),
                matches: matches.clone(),
                code: code.to_string(),
                enabled: true,
                version: version.clone(),
                updated: now_secs(),
                values: String::new(),
            });
            false
        }
    }).unwrap_or(false);
    save_store();
    set_msg(
        &format!("脚本「{name}」{}成功，匹配 {} 条规则。新开标签页生效。", if replaced { "更新" } else { "安装" }, matches.len()),
        false,
    );
}

// ---------- internal page actions ----------
fn js_str(v: &serde_json::Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}
fn js_idx(v: &serde_json::Value) -> usize {
    js_str(v, "idx").parse().unwrap_or(usize::MAX)
}
/// Boolean form field: JSON bool, or "yes/no/on/off/true/false/1/0".
/// None when absent/empty (old page builds keep the stored value).
fn js_bool(v: &serde_json::Value, key: &str) -> Option<bool> {
    match v.get(key) {
        Some(serde_json::Value::Bool(b)) => Some(*b),
        Some(serde_json::Value::String(t)) => match t.trim().to_lowercase().as_str() {
            "yes" | "on" | "true" | "1" => Some(true),
            "no" | "off" | "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn execute_in_active(js: &str) {
    if let Some((_, wv, _, _, _)) = active_webview() {
        let w = wide(js);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
        }
    }
}

/// Delete WebView2 cache folders under profile/EBWebView (Cache,
/// Code Cache, GPUCache...). Cookies/login data and Median data stay.
fn clear_webview_cache() -> usize {
    let Some(dir) = with_state(|s| s.data_dir.clone()) else { return 0 };
    let mut removed = 0usize;
    for rel in [
        "profile/EBWebView/Default/Cache",
        "profile/EBWebView/Default/Code Cache",
        "profile/EBWebView/Default/GPUCache",
        "profile/EBWebView/Default/Service Worker/CacheStorage",
        "profile/EBWebView/GrShaderCache",
        "profile/EBWebView/ShaderCache",
    ] {
        let path = dir.join(rel);
        if path.is_dir() && std::fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    log(&format!("cache: cleared {removed} folders"));
    removed
}

fn handle_action(tab_id: u64, source: String, text: String) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    let action = js_str(&v, "action");
    let internal = source.is_empty() || source.starts_with("about:") || source.starts_with("median:");
    // GM bridge is allowed from real pages; everything else only from
    // internal pages, except host-initiated captures guarded by pending flags.
    let allowed = internal
        || action.starts_with("gm_")
        || ["pw-captured", "pw_captured", "pw-login-detected", "pw_login_detected",
            "pw-fill-request", "pw_fill_request", "pw-filled", "pw_filled", "gesture"]
            .contains(&action.as_str())
        || (action == "pw_save_form" && with_state(|s| s.pending_pw_save).unwrap_or(false))
        || (action == "reading_content" && with_state(|s| s.pending_reading).unwrap_or(false))
        || (action == "offline_content" && with_state(|s| s.pending_offline).unwrap_or(false))
        || (action == "translate_segments"
            && with_state(|s| s.pending_translate == Some(tab_id)).unwrap_or(false))
        || (action == "translate_no_paragraphs"
            && with_state(|s| s.pending_translate == Some(tab_id)).unwrap_or(false))
        || (action == "find_result" && with_state(|s| s.pending_find).unwrap_or(false));
    if !allowed {
        log(&format!("action blocked: {action} from {source}"));
        return;
    }
    // Unified confirm dialog (item 10): internal-page buttons carry
    // data-confirm; ask with the rounded theme window, not JS
    // confirm(). Cancel/×/Esc leaves the page untouched.
    let confirm_text = js_str(&v, "confirm");
    if internal && !confirm_text.trim().is_empty() {
        let choice = v13::show_prompt(
            "请确认", 5, vec![confirm_text],
            vec!["确定".into(), "取消".into()],
        );
        if choice != 0 {
            return;
        }
    }
    match action.as_str() {
        "find_result" => {
            with_state_mut(|s| s.pending_find = false);
            if !v.get("found").and_then(|x| x.as_bool()).unwrap_or(false) {
                msg_box(&format!("没找到：{}", js_str(&v, "q")), MB_OK | MB_ICONINFORMATION);
            }
        }
        "translate_no_paragraphs" => {
            with_state_mut(|s| s.pending_translate = None);
            msg_box("这一页没有可翻译的段落。", MB_OK | MB_ICONINFORMATION);
        }
        "gesture" => v13::handle_gesture(tab_id, &js_str(&v, "dir")),
        "gesture_toggle" => {
            let on = with_state_mut(|s| {
                s.store.settings.mouse_gestures = !s.store.settings.mouse_gestures;
                s.store.settings.mouse_gestures
            }).unwrap_or(true);
            save_store();
            // sync the flag into already-open pages
            let js = format!("window.__mbGesturesOn={};", if on { "true" } else { "false" });
            let webviews: Vec<ICoreWebView2> = with_state(|s| {
                s.tabs.iter().map(|t| t.webview.clone()).collect()
            }).unwrap_or_default();
            for wv in webviews {
                let w = wide(&js);
                unsafe {
                    let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()),
                        None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
                }
            }
            set_msg(if on { "鼠标手势已开启。" } else { "鼠标手势已关闭。" }, false);
            refresh_active_panel();
        }
        "default_browser_open" => {
            v13::open_default_browser_settings();
            set_msg("已打开系统默认应用设置，在列表里选 Median Browser 并确认。回来后重新打开关于页可看到开关状态。", false);
            refresh_active_panel();
        }
        "gm_set" => {
            let (script, key) = (js_str(&v, "script"), js_str(&v, "key"));
            let value = v.get("value").cloned().unwrap_or(serde_json::Value::Null);
            with_state_mut(|s| {
                if let Some(sc) = s.store.scripts.iter_mut().find(|x| x.name == script) {
                    let mut obj = serde_json::from_str::<serde_json::Value>(&sc.values)
                        .unwrap_or_else(|_| serde_json::json!({}));
                    if let Some(map) = obj.as_object_mut() {
                        map.insert(key, value);
                    }
                    sc.values = obj.to_string();
                }
            });
            save_store();
        }
        "gm_del" => {
            let (script, key) = (js_str(&v, "script"), js_str(&v, "key"));
            with_state_mut(|s| {
                if let Some(sc) = s.store.scripts.iter_mut().find(|x| x.name == script) {
                    let mut obj = serde_json::from_str::<serde_json::Value>(&sc.values)
                        .unwrap_or_else(|_| serde_json::json!({}));
                    if let Some(map) = obj.as_object_mut() {
                        map.remove(&key);
                    }
                    sc.values = obj.to_string();
                }
            });
            save_store();
        }
        "gm_xhr" => {
            let id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
            let method = js_str(&v, "method");
            let url = js_str(&v, "url");
            let data = js_str(&v, "data");
            let mut headers: Vec<(String, String)> = Vec::new();
            if let Some(obj) = v.get("headers").and_then(|h| h.as_object()) {
                for (k, val) in obj {
                    if let Some(val) = val.as_str() {
                        headers.push((k.clone(), val.to_string()));
                    }
                }
            }
            spawn_net("gm_xhr", tab_id, id.to_string(), move || {
                match net::http_request(&method, &url, &headers, data.as_bytes()) {
                    Ok(r) => Ok(format!("{}\n{}", r.status, String::from_utf8_lossy(&r.body))),
                    Err(e) => Ok(format!("0\n{e}")),
                }
            });
        }
        "open_panel" => {
            set_msg("", false);
            open_panel(&js_str(&v, "kind"));
        }
        "refresh_panel" => refresh_active_panel(),
        "open_url" => navigate_active(&js_str(&v, "url")),
        "open_url_new" => {
            let _ = create_tab(TabTarget::Url(js_str(&v, "url")), true);
        }
        "home_search" => {
            let engine = js_str(&v, "engine");
            if !engine.is_empty() {
                with_state_mut(|s| s.store.settings.engine = engine);
                save_store();
            }
            navigate_active(&js_str(&v, "q"));
        }
        "shortcut_add" => {
            let name = js_str(&v, "sc_name");
            let url_raw = js_str(&v, "sc_url");
            let engine = with_state(|s| s.store.settings.engine.clone()).unwrap_or_default();
            match (name.trim().is_empty(), logic::normalize_input(&url_raw, &engine)) {
                (false, Some(url)) => {
                    with_state_mut(|s| {
                        if !s.store.shortcuts.iter().any(|x| x.url == url) {
                            s.store.shortcuts.push(data::Shortcut { name: name.trim().to_string(), url });
                        }
                    });
                    save_store();
                    set_msg("常用网站已添加。", false);
                }
                _ => set_msg("名称和网址都要填。", true),
            }
            refresh_active_panel();
        }
        "shortcut_del" => {
            let url = js_str(&v, "url");
            let name = js_str(&v, "name");
            let idx = js_str(&v, "idx").parse::<usize>().ok();
            with_state_mut(|s| {
                // Delete exactly one card: URL+name first, then URL,
                // then the rendered index as fallback.
                let pos = s.store.shortcuts.iter()
                    .position(|x| x.url == url && (name.is_empty() || x.name == name))
                    .or_else(|| s.store.shortcuts.iter().position(|x| x.url == url))
                    .or_else(|| idx.filter(|&i| i < s.store.shortcuts.len()));
                if let Some(i) = pos {
                    s.store.shortcuts.remove(i);
                }
            });
            save_store();
            set_msg("常用网站已删除。", false);
            refresh_active_panel();
        }
        "bookmark-smart-group" | "bookmark_smart_group" => {
            // preview counts first; only folder-empty bookmarks move
            let plan: Vec<(String, &'static str)> = with_state(|s| {
                s.store.bookmarks.iter()
                    .filter(|b| b.folder.trim().is_empty())
                    .map(|b| (b.url.clone(), logic::classify_bookmark(&b.title, &b.url)))
                    .collect()
            }).unwrap_or_default();
            if plan.is_empty() {
                set_msg("没有未分组的书签，不用整理。", false);
                refresh_active_panel();
            } else {
                let count = |name: &str| plan.iter().filter(|(_, c)| *c == name).count();
                let r = msg_box(
                    &format!(
                        "一键智能分组预览（只整理未分组书签，共 {} 个）：\n\n\
                         AI：{} 个\n代码：{} 个\n购物：{} 个\n学习：{} 个\n\n\
                         确定应用吗？应用后可用「撤销分组」恢复。",
                        plan.len(), count("AI"), count("代码"), count("购物"), count("学习")
                    ),
                    MB_YESNO | MB_ICONQUESTION,
                );
                if r == IDYES {
                    let n = plan.len();
                    with_state_mut(|s| {
                        // undo snapshot before applying: (url, old folder)
                        s.store.bookmark_group_undo = s.store.bookmarks.iter()
                            .filter(|b| b.folder.trim().is_empty())
                            .map(|b| (b.url.clone(), b.folder.clone()))
                            .collect();
                        for b in s.store.bookmarks.iter_mut() {
                            if b.folder.trim().is_empty() {
                                b.folder = logic::classify_bookmark(&b.title, &b.url).to_string();
                            }
                        }
                    });
                    save_store();
                    set_msg(&format!("智能分组完成，{n} 个书签已分到 AI/代码/购物/学习。"), false);
                } else {
                    set_msg("已取消智能分组，书签未改动。", false);
                }
                refresh_active_panel();
            }
        }
        "bookmark-custom-group" | "bookmark_custom_group" => {
            let group = js_str(&v, "group_name").trim().to_string();
            if group.is_empty() {
                set_msg("先填自定义组名。", true);
                refresh_active_panel();
            } else {
                let n = with_state_mut(|s| {
                    let ungrouped: Vec<(String, String)> = s.store.bookmarks.iter()
                        .filter(|b| b.folder.trim().is_empty())
                        .map(|b| (b.url.clone(), b.folder.clone()))
                        .collect();
                    let n = ungrouped.len();
                    if n > 0 {
                        s.store.bookmark_group_undo = ungrouped;
                        for b in s.store.bookmarks.iter_mut() {
                            if b.folder.trim().is_empty() {
                                b.folder = group.clone();
                            }
                        }
                    }
                    if !s.store.bookmark_groups.contains(&group) {
                        s.store.bookmark_groups.push(group.clone());
                    }
                    n
                }).unwrap_or(0);
                save_store();
                if n > 0 {
                    set_msg(&format!("已把 {n} 个未分组书签移到「{group}」。"), false);
                } else {
                    set_msg(&format!("组「{group}」已建好，没有未分组书签可移。"), false);
                }
                refresh_active_panel();
            }
        }
        "bookmark-group-undo" | "bookmark_group_undo" => {
            let n = with_state_mut(|s| {
                let snapshot = std::mem::take(&mut s.store.bookmark_group_undo);
                let n = snapshot.len();
                for (url, old_folder) in &snapshot {
                    for b in s.store.bookmarks.iter_mut() {
                        if &b.url == url {
                            b.folder = old_folder.clone();
                        }
                    }
                }
                n
            }).unwrap_or(0);
            save_store();
            if n > 0 {
                set_msg(&format!("已撤销分组，{n} 个书签恢复到分组前。"), false);
            } else {
                set_msg("没有可撤销的分组。", false);
            }
            refresh_active_panel();
        }
        "bookmark_del" => {
            let url = js_str(&v, "url");
            with_state_mut(|s| s.store.bookmarks.retain(|b| b.url != url));
            save_store();
            set_msg("书签已删除。", false);
            refresh_active_panel();
            sync_address_bar();
        }
        "history_del" => {
            let url = js_str(&v, "url");
            with_state_mut(|s| s.store.history.retain(|h| h.url != url));
            save_store();
            refresh_active_panel();
        }
        "history_clear" | "clear_history" => {
            with_state_mut(|s| s.store.history.clear());
            save_store();
            set_msg("历史记录已清空。", false);
            refresh_active_panel();
        }
        "clear_cookies" => {
            if let Some((_, wv, _, _, _)) = active_webview() {
                unsafe {
                    if let Ok(wv2) = wv.cast::<ICoreWebView2_2>() {
                        if let Ok(cm) = wv2.CookieManager() {
                            let _ = cm.DeleteAllCookies();
                        }
                    }
                }
            }
            set_msg("Cookie 已清除，各网站需要重新登录。", false);
            refresh_active_panel();
        }
        "dl_pause" | "dl_resume" | "dl_cancel" | "dl_open" | "dl_folder" | "dl_remove" => {
            let id: u64 = js_str(&v, "id").parse().unwrap_or(0);
            let (op, rec, origin_tab, referer) = with_state(|s| {
                let rec = s.store.downloads.iter().find(|d| d.id == id)
                    .map(|d| (d.url.clone(), d.path.clone(), d.multithread, d.state.clone()));
                let origin = s.download_tab.get(&id).copied();
                let referer = origin
                    .and_then(|tid| s.tabs.iter().find(|t| t.id == tid).map(|t| t.url.clone()))
                    .unwrap_or_default();
                (s.download_ops.get(&id).cloned(), rec, origin, referer)
            }).unwrap_or((None, None, None, String::new()));
            let path = rec.as_ref().map(|r| r.1.clone()).unwrap_or_default();
            let control = DL_CONTROLS.with(|c| {
                c.try_borrow().ok().and_then(|c| c.get(&id).cloned())
            });
            match action.as_str() {
                "dl_pause" => {
                    if let Some(ctrl) = &control {
                        ctrl.paused.store(true, Ordering::Relaxed);
                    } else if let Some(op) = op {
                        unsafe { let _ = op.Pause(); }
                    }
                    with_state_mut(|s| {
                        if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                            d.state = "已暂停".into();
                            d.speed = 0;
                        }
                    });
                }
                "dl_resume" => {
                    let multithread = rec.as_ref().map(|r| r.2).unwrap_or(false);
                    if multithread && control.is_none() {
                        if let Some((url, path, _, _)) = rec.clone() {
                            with_state_mut(|s| {
                                if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                                    d.state = "进行中".into();
                                }
                            });
                            // resume from .part/.part.meta on worker threads
                            start_multithread_download(
                                id,
                                origin_tab.unwrap_or(tab_id),
                                url,
                                PathBuf::from(path),
                                None,
                                referer,
                            );
                        }
                    } else if let Some(op) = op {
                        unsafe { let _ = op.Resume(); }
                        with_state_mut(|s| {
                            if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                                d.state = "进行中".into();
                            }
                        });
                    }
                }
                "dl_cancel" => {
                    if let Some(ctrl) = &control {
                        ctrl.cancelled.store(true, Ordering::Relaxed);
                    }
                    if let Some(op) = op { unsafe { let _ = op.Cancel(); } }
                    with_state_mut(|s| {
                        if let Some(d) = s.store.downloads.iter_mut().find(|d| d.id == id) {
                            d.state = "已取消".into();
                            d.speed = 0;
                        }
                        s.download_ops.remove(&id);
                    });
                }
                "dl_open" => {
                    if !path.is_empty() {
                        let p = wide(&path);
                        let verb = wide("open");
                        unsafe {
                            ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(p.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
                        }
                    }
                }
                "dl_folder" => {
                    if !path.is_empty() {
                        let _ = std::process::Command::new("explorer.exe")
                            .arg(format!("/select,{path}"))
                            .spawn();
                    }
                }
                "dl_remove" => {
                    if let Some(ctrl) = &control {
                        ctrl.cancelled.store(true, Ordering::Relaxed);
                    }
                    // removing an unfinished multi-thread record also
                    // drops its .part/.part.meta (completed file stays)
                    if let Some((_, path, multithread, state)) = &rec {
                        if *multithread && state != "已完成" && !path.is_empty() {
                            let dest = PathBuf::from(path);
                            let _ = std::fs::remove_file(dl_part_path(&dest));
                            let _ = std::fs::remove_file(dl_meta_path(&dest));
                        }
                    }
                    with_state_mut(|s| {
                        s.store.downloads.retain(|d| d.id != id);
                        s.download_ops.remove(&id);
                    });
                }
                _ => {}
            }
            save_store();
            refresh_active_panel();
        }
        "adblock_toggle" => {
            let on = with_state_mut(|s| {
                s.store.settings.adblock = !s.store.settings.adblock;
                s.store.settings.adblock
            }).unwrap_or(true);
            save_store();
            set_msg(if on { "广告过滤已开启。" } else { "广告过滤已关闭，刷新页面生效。" }, false);
            refresh_active_panel();
        }
        "adblock_site_toggle" => {
            let host = with_state(|s| {
                // the panel tab itself has no host; use last web tab
                s.tabs.iter().rev().find(|t| t.kind == TabKind::Web)
                    .map(|t| logic::host_of(&t.url)).unwrap_or_default()
            }).unwrap_or_default();
            if host.is_empty() {
                set_msg("没有正在浏览的网站，先打开一个网页再设置逐站开关。", true);
            } else {
                let now_off = with_state_mut(|s| {
                    if s.store.adblock_off_sites.contains(&host) {
                        s.store.adblock_off_sites.retain(|h| h != &host);
                        false
                    } else {
                        s.store.adblock_off_sites.push(host.clone());
                        true
                    }
                }).unwrap_or(false);
                save_store();
                set_msg(&format!("{}：广告过滤已{}，刷新该页生效。", host, if now_off { "停用" } else { "启用" }), false);
            }
            refresh_active_panel();
        }
        "sub_toggle" => {
            let idx = js_idx(&v);
            with_state_mut(|s| {
                if let Some(sub) = s.store.subscriptions.get_mut(idx) {
                    sub.enabled = !sub.enabled;
                }
            });
            save_store();
            rebuild_rules();
            refresh_active_panel();
        }
        "sub_del" => {
            let idx = js_idx(&v);
            with_state_mut(|s| {
                if idx < s.store.subscriptions.len() {
                    s.store.subscriptions.remove(idx);
                }
            });
            save_store();
            rebuild_rules();
            refresh_active_panel();
        }
        "sub_update" => {
            let idx = js_idx(&v);
            let url = with_state(|s| s.store.subscriptions.get(idx).map(|x| x.url.clone())).flatten().unwrap_or_default();
            if url.is_empty() {
                set_msg("订阅不存在。", true);
                refresh_active_panel();
            } else {
                set_msg("正在下载订阅规则…", false);
                refresh_active_panel();
                spawn_net("sub_update", tab_id, idx.to_string(), move || {
                    let r = net::http_request("GET", &url, &[], &[])?;
                    if r.status >= 400 {
                        return Err(format!("服务器返回 {}", r.status));
                    }
                    Ok(String::from_utf8_lossy(&r.body).to_string())
                });
            }
        }
        "sub_add" => {
            let name = js_str(&v, "sub_name");
            let url = js_str(&v, "sub_url");
            if url.trim().is_empty() {
                set_msg("订阅网址不能为空。", true);
                refresh_active_panel();
                return;
            }
            let idx = with_state_mut(|s| {
                s.store.subscriptions.push(data::Subscription {
                    name: if name.trim().is_empty() { "自定义订阅".into() } else { name.trim().to_string() },
                    url: url.trim().to_string(),
                    enabled: true,
                    rules_text: String::new(),
                    updated: 0,
                    rule_count: 0,
                });
                s.store.subscriptions.len() - 1
            }).unwrap_or(0);
            save_store();
            set_msg("订阅已添加，正在下载规则…", false);
            refresh_active_panel();
            let url2 = url.trim().to_string();
            spawn_net("sub_update", tab_id, idx.to_string(), move || {
                let r = net::http_request("GET", &url2, &[], &[])?;
                if r.status >= 400 {
                    return Err(format!("服务器返回 {}", r.status));
                }
                Ok(String::from_utf8_lossy(&r.body).to_string())
            });
        }
        "custom_rules_save" => {
            let text = js_str(&v, "custom_rules");
            with_state_mut(|s| s.store.custom_rules = text);
            save_store();
            rebuild_rules();
            let total = with_state(|s| s.rules.count()).unwrap_or(0);
            set_msg(&format!("自定义规则已保存，当前生效规则共 {total} 条。"), false);
            refresh_active_panel();
        }
        "script_add" => {
            let code = js_str(&v, "new_code");
            if code.trim().is_empty() {
                set_msg("脚本代码不能为空。", true);
            } else {
                install_script_code(&code);
            }
            refresh_active_panel();
        }
        "script_install_url" => {
            let url = js_str(&v, "script_url");
            if url.trim().is_empty() {
                set_msg("脚本网址不能为空。", true);
                refresh_active_panel();
            } else {
                set_msg("正在下载脚本…", false);
                refresh_active_panel();
                let url = url.trim().to_string();
                spawn_net("script_install", tab_id, String::new(), move || {
                    let r = net::http_request("GET", &url, &[], &[])?;
                    if r.status >= 400 {
                        return Err(format!("服务器返回 {}", r.status));
                    }
                    Ok(String::from_utf8_lossy(&r.body).to_string())
                });
            }
        }
        "script_check_update" => {
            v13::script_check_update(js_idx(&v), tab_id);
        }
        "script_check_all" => {
            v13::script_check_all_updates(tab_id);
        }
        "script_toggle" => {
            let idx = js_idx(&v);
            with_state_mut(|s| {
                if let Some(sc) = s.store.scripts.get_mut(idx) {
                    sc.enabled = !sc.enabled;
                }
            });
            save_store();
            set_msg("脚本开关已更改，新开标签页生效。", false);
            refresh_active_panel();
        }
        "script_del" => {
            let idx = js_idx(&v);
            with_state_mut(|s| {
                if idx < s.store.scripts.len() {
                    s.store.scripts.remove(idx);
                }
            });
            save_store();
            refresh_active_panel();
        }
        "script_save" => {
            let idx = js_idx(&v);
            let name = js_str(&v, "name");
            let code = js_str(&v, "code");
            let matches: Vec<String> = js_str(&v, "matches").lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            // Keep the card version in sync with the edited header.
            let edited_version = logic::parse_userscript_header(&code).2;
            with_state_mut(|s| {
                if let Some(sc) = s.store.scripts.get_mut(idx) {
                    if !name.trim().is_empty() { sc.name = name.trim().to_string(); }
                    if !edited_version.trim().is_empty() { sc.version = edited_version; }
                    sc.code = code;
                    if !matches.is_empty() { sc.matches = matches; }
                    sc.updated = now_secs();
                }
            });
            save_store();
            set_msg("脚本已保存，新开标签页生效。", false);
            refresh_active_panel();
        }
        "pw_add" => {
            let entry = VaultEntry {
                site: js_str(&v, "pw_site").trim().to_string(),
                user: js_str(&v, "pw_user"),
                pass: js_str(&v, "pw_pass"),
                note: js_str(&v, "pw_note"),
                last_used: now_secs(),
            };
            if entry.site.is_empty() || entry.pass.is_empty() {
                set_msg("网站和密码都要填。", true);
            } else {
                with_state_mut(|s| s.vault.push(entry));
                vault_save();
                set_msg("密码已加密保存到本地密码库。", false);
            }
            refresh_active_panel();
        }
        "pw_del" => {
            let idx = js_idx(&v);
            with_state_mut(|s| {
                if idx < s.vault.len() {
                    s.vault.remove(idx);
                }
            });
            vault_save();
            refresh_active_panel();
        }
        "pw_autofill" => {
            let idx = js_idx(&v);
            let entry = with_state(|s| s.vault.get(idx).cloned()).flatten();
            match entry {
                Some(e) => {
                    autofill(&e);
                    let host = pw_entry_host(&e.site);
                    pw_touch_last_used(&host, &e.user);
                    set_msg("已尝试填充到最近打开的网页表单；没填上请先切到登录页再点填充。", false);
                }
                None => set_msg("密码条目不存在。", true),
            }
            refresh_active_panel();
        }
        "pw_export" => {
            let pass = js_str(&v, "backup_pass");
            if pass.len() < 4 {
                set_msg("备份口令至少 4 位。", true);
                refresh_active_panel();
                return;
            }
            let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
            match net::save_file_dialog(hwnd, "导出加密密码备份", "Median 密码备份|*.mbak|所有文件|*.*", "mbak") {
                Some(path) => {
                    let json = with_state(|s| serde_json::to_vec(&s.vault).unwrap_or_default()).unwrap_or_default();
                    let salt_v = random_bytes(16);
                    let nonce_v = random_bytes(12);
                    let mut salt = [0u8; 16];
                    let mut nonce = [0u8; 12];
                    salt.copy_from_slice(&salt_v);
                    nonce.copy_from_slice(&nonce_v);
                    let enc = logic::encrypt_backup(&pass, &json, &salt, &nonce);
                    match std::fs::write(&path, enc) {
                        Ok(()) => set_msg(&format!("加密备份已导出到 {path}"), false),
                        Err(e) => set_msg(&format!("导出失败：{e}"), true),
                    }
                }
                None => set_msg("已取消导出。", false),
            }
            refresh_active_panel();
        }
        "pw_import" => {
            let pass = js_str(&v, "backup_pass");
            let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
            match net::open_file_dialog(hwnd, "导入加密密码备份", "Median 密码备份|*.mbak|所有文件|*.*") {
                Some(path) => match std::fs::read_to_string(&path) {
                    Ok(text) => match logic::decrypt_backup(&pass, &text)
                        .and_then(|b| serde_json::from_slice::<Vec<VaultEntry>>(&b).ok())
                    {
                        Some(entries) => {
                            let mut added = 0;
                            with_state_mut(|s| {
                                for e in entries {
                                    if !s.vault.iter().any(|x| x.site == e.site && x.user == e.user) {
                                        s.vault.push(e);
                                        added += 1;
                                    }
                                }
                            });
                            vault_save();
                            set_msg(&format!("导入完成，新增 {added} 条（重复的已跳过）。"), false);
                        }
                        None => set_msg("导入失败：口令不对或文件损坏。", true),
                    },
                    Err(e) => set_msg(&format!("读取备份文件失败：{e}"), true),
                },
                None => set_msg("已取消导入。", false),
            }
            refresh_active_panel();
        }
        "pw_save_form" => {
            with_state_mut(|s| s.pending_pw_save = false);
            let entry = VaultEntry {
                site: js_str(&v, "site"),
                user: js_str(&v, "user"),
                pass: js_str(&v, "pass"),
                note: String::new(),
                last_used: now_secs(),
            };
            if entry.pass.is_empty() {
                msg_box("当前页没有找到已填写的密码框。先在登录页填好账号密码，再点主菜单「保存当前页密码」。", MB_OK | MB_ICONINFORMATION);
            } else {
                let site = entry.site.clone();
                with_state_mut(|s| {
                    s.vault.retain(|x| !(x.site == entry.site && x.user == entry.user));
                    s.vault.push(entry);
                });
                vault_save();
                msg_box(&format!("已保存 {site} 的账号密码到本地密码库。"), MB_OK | MB_ICONINFORMATION);
            }
        }
        "pw-captured" | "pw_captured" => {
            pw_on_captured(&source, &js_str(&v, "user"), &js_str(&v, "pass"));
        }
        "pw-login-detected" | "pw_login_detected" => {
            pw_on_login_detected(tab_id, &source);
        }
        "pw-fill-request" | "pw_fill_request" => {
            pw_on_fill_request(tab_id, &source, &js_str(&v, "user"));
        }
        "pw-filled" | "pw_filled" => {
            // fill script confirms the fill; bump last_used (no pass here)
            let host = logic::host_of(&source);
            let user = js_str(&v, "user");
            if !host.is_empty() {
                pw_touch_last_used(&host, &user);
            }
        }
        "reading_content" => {
            with_state_mut(|s| s.pending_reading = false);
            let title = js_str(&v, "title");
            let text = js_str(&v, "text");
            let url = js_str(&v, "url");
            if text.trim().chars().count() < 50 {
                msg_box("这个页面没提取到足够正文，阅读模式不适用。", MB_OK | MB_ICONINFORMATION);
            } else {
                let html = pages::reading(&title, &text, &url);
                let _ = create_tab(TabTarget::Html(format!("{title}（阅读）"), html), true);
            }
        }
        "offline_content" => {
            with_state_mut(|s| s.pending_offline = false);
            let title = js_str(&v, "title");
            let html = js_str(&v, "html");
            // Item 11: save into the download folder (follows the
            // download-folder setting; default D:\Downloads, system
            // Downloads without a D: drive), not AppData offline.
            let dir = download_dir();
            let safe: String = title.chars().take(40).map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            let path = unique_path(&dir, &format!("{}-{}.html", if safe.trim().is_empty() { "page".into() } else { safe }, now_secs()));
            match std::fs::write(&path, html) {
                Ok(()) => {
                    let path_str = path.to_string_lossy().to_string();
                    let choice = v13::show_prompt(
                        "离线页面已保存", 1,
                        vec!["已保存到下载目录，完整路径：".to_string(), path_str.clone()],
                        vec!["打开文件夹".into(), "打开离线页".into(), "关闭".into()],
                    );
                    match choice {
                        0 => open_in_explorer_select(&path_str),
                        1 => {
                            let url = logic::file_url(&path_str);
                            if let Err(e) = create_tab(TabTarget::Url(url), true) {
                                msg_box(&e, MB_OK | MB_ICONERROR);
                            }
                        }
                        _ => {}
                    }
                }
                Err(e) => { msg_box(&format!("离线保存失败：{e}"), MB_OK | MB_ICONERROR); }
            }
        }
        "offline_open" => {
            let path = js_str(&v, "path");
            if !path.is_empty() && PathBuf::from(&path).is_file() {
                let url = logic::file_url(&path);
                if let Err(e) = create_tab(TabTarget::Url(url), true) {
                    msg_box(&e, MB_OK | MB_ICONERROR);
                }
            } else {
                msg_box("这个离线文件已经不在了，刷新下载中心可更新列表。", MB_OK | MB_ICONINFORMATION);
                refresh_active_panel();
            }
        }
        "offline_folder" => {
            let path = js_str(&v, "path");
            if !path.is_empty() {
                open_in_explorer_select(&path);
            }
        }
        "translate_segments" => {
            with_state_mut(|s| s.pending_translate = None);
            let items = v.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut ids: Vec<u64> = Vec::new();
            let mut texts: Vec<String> = Vec::new();
            for item in items.iter().take(200) {
                if let (Some(id), Some(text)) = (
                    item.get("id").and_then(|x| x.as_u64()),
                    item.get("text").and_then(|x| x.as_str()),
                ) {
                    ids.push(id);
                    texts.push(text.to_string());
                }
            }
            if texts.is_empty() {
                return;
            }
            let (pref, target) = translate_settings();
            let ids_json = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into());
            spawn_net("translate_page", tab_id, ids_json, move || {
                let (engine, results) = translate_texts(&texts, &pref, &target)?;
                Ok(serde_json::json!({"engine": engine, "results": results}).to_string())
            });
        }
        "theme_set" | "theme_custom_apply" => {
            let color = if action == "theme_set" {
                js_str(&v, "color")
            } else {
                js_str(&v, "theme_custom")
            };
            if logic::parse_hex_color(&color).is_some() {
                with_state_mut(|s| s.store.settings.theme_color = color.to_lowercase());
                save_store();
                apply_theme(&color);
                set_msg("主题色已应用，全软件主色已更新。", false);
                log(&format!("theme: {color}"));
            } else {
                set_msg("颜色格式不对，请重新选择。", true);
            }
            refresh_active_panel();
        }
        "clear_cache_now" => {
            let n = clear_webview_cache();
            set_msg(&format!("缓存已清理（删除 {n} 个缓存文件夹），书签/密码等数据未动。"), false);
            refresh_active_panel();
        }
        "settings_save" => {
            with_state_mut(|s| {
                s.store.settings.engine = js_str(&v, "engine");
                s.store.settings.download_dir = js_str(&v, "download_dir").trim().to_string();
                if let Some(on) = js_bool(&v, "download_ask") {
                    s.store.settings.download_ask = on;
                }
                if let Some(on) = js_bool(&v, "download_multithread") {
                    s.store.settings.download_multithread = on;
                }
                if let Ok(w) = js_str(&v, "sidebar_width").parse::<i32>() {
                    s.store.settings.sidebar_width = logic::sidebar_width_clamp(w);
                }
                let hp = js_str(&v, "homepage").trim().to_string();
                s.store.settings.homepage = if hp.is_empty() { "home".into() } else { hp };
                s.store.settings.restore_tabs = js_str(&v, "restore_tabs") == "yes";
                let suspend = js_str(&v, "suspend_enabled");
                if !suspend.is_empty() {
                    s.store.settings.suspend_enabled = suspend == "yes";
                }
                if let Ok(m) = js_str(&v, "suspend_minutes").parse::<u32>() {
                    s.store.settings.suspend_minutes = logic::suspend_minutes_clamp(m);
                }
                let limit = js_str(&v, "limit_renderer");
                if !limit.is_empty() {
                    s.store.settings.limit_renderer = limit == "yes";
                }
                let wd_auto = js_str(&v, "wd_auto");
                if !wd_auto.is_empty() {
                    s.store.webdav.auto_sync = wd_auto == "yes";
                }
                let eng = js_str(&v, "translate_engine");
                if ["bing", "edge", "google"].contains(&eng.as_str()) {
                    s.store.settings.translate_engine = eng;
                }
                let tgt = js_str(&v, "translate_target");
                if !tgt.is_empty() {
                    s.store.settings.translate_target = tgt;
                }
                for (field, slot) in [
                    ("perf_preheat", 0), ("perf_lazy_images", 1), ("perf_clear_cache", 2),
                ] {
                    let val = js_str(&v, field);
                    if !val.is_empty() {
                        let on = val == "yes";
                        match slot {
                            0 => s.store.settings.perf_preheat = on,
                            1 => s.store.settings.perf_lazy_images = on,
                            _ => s.store.settings.perf_clear_cache_on_exit = on,
                        }
                    }
                }
            });
            save_store();
            if js_str(&v, "sidebar_width").parse::<i32>().is_ok() {
                let w = with_state(|s| s.store.settings.sidebar_width).unwrap_or(170);
                SIDEBAR_WIDTH.with(|c| c.set(logic::sidebar_width_clamp(w)));
                layout();
                refresh_tab_buttons();
            }
            set_msg("设置已保存。", false);
            refresh_active_panel();
        }
        "wd_test" | "wd_upload" | "wd_download" => {
            // save config first (password only if typed)
            save_wd_fields(&v);
            let (server, dir, user, pass) = webdav_cfg();
            if server.is_empty() || user.is_empty() || pass.is_empty() {
                set_msg("服务器、账号、应用密码都要填（密码填过一次后可留空）。", true);
                refresh_active_panel();
                return;
            }
            let auth = logic::basic_auth_header(&user, &pass);
            let dir_url = logic::webdav_url(&server, &dir, "");
            let file_url = logic::webdav_url(&server, &dir, "median-sync.json");
            set_msg("正在连接 WebDAV…", false);
            refresh_active_panel();
            match action.as_str() {
                "wd_test" => {
                    spawn_net("wd_test", tab_id, String::new(), move || {
                        let headers = vec![
                            ("Authorization".to_string(), auth.clone()),
                            ("Depth".to_string(), "0".to_string()),
                        ];
                        let r = net::http_request("PROPFIND", &dir_url, &headers, &[])?;
                        match r.status {
                            200 | 207 => Ok(String::new()),
                            404 => {
                                // create directory then re-check
                                let r2 = net::http_request("MKCOL", &dir_url, &[("Authorization".into(), auth)], &[])?;
                                if r2.status == 201 || r2.status == 405 {
                                    Ok(String::new())
                                } else {
                                    Err(format!("目录不存在且创建失败，服务器返回 {}", r2.status))
                                }
                            }
                            401 | 403 => Err("账号或应用密码不对（坚果云要用应用密码，不是登录密码）".into()),
                            s => Err(format!("服务器返回 {s}")),
                        }
                    });
                }
                "wd_download" => {
                    spawn_net("wd_download", tab_id, String::new(), move || {
                        let r = net::http_request("GET", &file_url, &[("Authorization".into(), auth)], &[])?;
                        match r.status {
                            200 => Ok(String::from_utf8_lossy(&r.body).to_string()),
                            404 => Err("云端还没有同步文件，先在另一台设备上传，或先点上传同步".into()),
                            401 | 403 => Err("账号或应用密码不对".into()),
                            s => Err(format!("服务器返回 {s}")),
                        }
                    });
                }
                _ => {
                    start_wd_upload("wd_upload", tab_id);
                }
            }
        }
        "wd_backup_toggle" => {
            save_wd_fields(&v);
            let expanded = with_state_mut(|s| {
                s.cloud_expanded = !s.cloud_expanded;
                s.cloud_expanded
            }).unwrap_or(false);
            let busy = with_state(|s| s.cloud_busy).unwrap_or(false);
            if expanded && wd_configured() && !busy {
                start_cloud_list(tab_id);
            }
            refresh_active_panel();
        }
        "wd_backup_upload" | "wd_backup_restore" | "wd_backup_delete" => {
            save_wd_fields(&v);
            if !wd_configured() {
                set_msg("先填好服务器、账号和应用密码，再用云备份。", true);
                refresh_active_panel();
                return;
            }
            if with_state(|s| s.cloud_busy).unwrap_or(false) {
                set_msg("正在处理云备份，稍等一下。", false);
                refresh_active_panel();
                return;
            }
            match action.as_str() {
                "wd_backup_upload" => start_cloud_upload(tab_id),
                _ => {
                    let name = js_str(&v, "name");
                    if logic::parse_cloud_backup_name(&name).is_none() {
                        set_msg("云备份文件名不对，已取消。", true);
                        refresh_active_panel();
                    } else if action == "wd_backup_restore" {
                        start_cloud_restore(tab_id, name);
                    } else {
                        start_cloud_delete(tab_id, name);
                    }
                }
            }
        }
        "import_bookmarks_file" | "bookmark_import" => {
            let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
            match net::open_file_dialog(hwnd, "导入书签", "书签文件|*.html;*.htm;*.json|所有文件|*.*") {
                Some(path) => match std::fs::read(&path) {
                    Ok(bytes) => import_bookmarks_any(&String::from_utf8_lossy(&bytes)),
                    Err(e) => set_msg(&format!("读取文件失败：{e}"), true),
                },
                None => set_msg("已取消导入。", false),
            }
            refresh_active_panel();
        }
        "bookmark_export" => {
            export_bookmarks(&js_str(&v, "bookmark_export_format"));
        }
        "backup_export" => export_backup(),
        "backup_import" => import_backup(),
        "import_bookmarks_text" => {
            let html = js_str(&v, "import_html");
            if html.trim().is_empty() {
                set_msg("先粘贴书签文件内容。", true);
            } else {
                import_bookmarks_any(&html);
            }
            refresh_active_panel();
        }
        "about" => {
            set_msg("", false);
            open_panel("about");
        }
        "check_update" => start_update_check(tab_id),
        "install_update" => start_update_install(),
        "onetab_collect" => collect_onetab(),
        "onetab_restore_group" => {
            let gidx: usize = js_str(&v, "gidx").parse().unwrap_or(usize::MAX);
            onetab_restore_group(gidx);
        }
        "onetab_del_group" => {
            let gidx: usize = js_str(&v, "gidx").parse().unwrap_or(usize::MAX);
            with_state_mut(|s| {
                if gidx < s.store.onetab.len() {
                    s.store.onetab.remove(gidx);
                }
            });
            save_store();
            set_msg("这一组已删除。", false);
            refresh_active_panel();
        }
        "onetab_restore_one" => {
            let gidx: usize = js_str(&v, "gidx").parse().unwrap_or(usize::MAX);
            let iidx: usize = js_str(&v, "iidx").parse().unwrap_or(usize::MAX);
            onetab_restore_one(gidx, iidx);
        }
        "onetab_del_one" => {
            let gidx: usize = js_str(&v, "gidx").parse().unwrap_or(usize::MAX);
            let iidx: usize = js_str(&v, "iidx").parse().unwrap_or(usize::MAX);
            with_state_mut(|s| {
                let mut groups: Vec<(u64, Vec<data::OneTabItem>)> = s
                    .store
                    .onetab
                    .drain(..)
                    .map(|g| (g.time, g.items))
                    .collect();
                let _ = logic::onetab_remove_one(&mut groups, gidx, iidx);
                s.store.onetab = groups
                    .into_iter()
                    .map(|(time, items)| data::OneTabGroup { time, items })
                    .collect();
            });
            save_store();
            refresh_active_panel();
        }
        _ => log(&format!("unknown action {action}")),
    }
}

/// Merge two sync payloads (union) without touching local store; used in
/// the upload worker thread. Local entries win on script name ties unless
/// remote is newer.
fn merge_payload_texts(local: &str, remote: &str) -> String {
    let mut l: serde_json::Value = serde_json::from_str(local).unwrap_or_else(|_| serde_json::json!({}));
    let r: serde_json::Value = match serde_json::from_str(remote) {
        Ok(v) => v,
        Err(_) => return local.to_string(),
    };
    for key in ["bookmarks", "shortcuts"] {
        let mut urls: Vec<String> = l.get(key).and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|i| i.get("url").and_then(|u| u.as_str()).map(|s| s.to_string())).collect())
            .unwrap_or_default();
        if let Some(remote_arr) = r.get(key).and_then(|x| x.as_array()) {
            let local_arr = l.get_mut(key).and_then(|x| x.as_array_mut());
            if let Some(local_arr) = local_arr {
                for item in remote_arr {
                    let url = item.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    if !url.is_empty() && !urls.iter().any(|u| u == url) {
                        urls.push(url.to_string());
                        local_arr.push(item.clone());
                    }
                }
            }
        }
    }
    if let Some(remote_scripts) = r.get("scripts").and_then(|x| x.as_array()) {
        if let Some(local_scripts) = l.get_mut("scripts").and_then(|x| x.as_array_mut()) {
            for item in remote_scripts {
                let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("");
                match local_scripts.iter_mut().find(|x| x.get("name").and_then(|n| n.as_str()) == Some(name)) {
                    Some(existing) => {
                        let ru = item.get("updated").and_then(|u| u.as_u64()).unwrap_or(0);
                        let lu = existing.get("updated").and_then(|u| u.as_u64()).unwrap_or(0);
                        if ru > lu {
                            *existing = item.clone();
                        }
                    }
                    None => local_scripts.push(item.clone()),
                }
            }
        }
    }
    l["updated"] = serde_json::json!(now_secs());
    l.to_string()
}

/// Parse bookmarks from any supported format, auto-detected:
/// Netscape HTML (Chrome/Edge/Firefox/360/QQ/Via), Chrome Bookmarks
/// JSON (roots.*), Firefox bookmarks JSON (text/x-moz-place tree),
/// or a plain JSON array / {bookmarks:[...]}.
fn parse_bookmarks_any(text: &str) -> Vec<logic::BookmarkItem> {
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
            let mut out = Vec::new();
            fn walk(v: &serde_json::Value, folder: &str, out: &mut Vec<logic::BookmarkItem>) {
                let title = v.get("name").or_else(|| v.get("title"))
                    .and_then(|x| x.as_str()).unwrap_or("").to_string();
                let url = v.get("url").or_else(|| v.get("uri"))
                    .and_then(|x| x.as_str()).unwrap_or("").to_string();
                if url.starts_with("http://") || url.starts_with("https://") {
                    // Chrome date_added: us since 1601; Firefox dateAdded: us since epoch
                    let added = if let Some(raw) = v.get("date_added").and_then(|x| x.as_str())
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        // Chrome: microseconds since 1601-01-01
                        (raw / 1_000_000).saturating_sub(11644473600)
                    } else if let Some(raw) = v.get("dateAdded").and_then(|x| x.as_u64()) {
                        // Firefox: microseconds since Unix epoch
                        raw / 1_000_000
                    } else {
                        v.get("added").and_then(|x| x.as_u64()).unwrap_or(0)
                    };
                    let own_folder = v.get("folder").and_then(|x| x.as_str()).unwrap_or("");
                    let f = if own_folder.is_empty() { folder.to_string() } else { own_folder.to_string() };
                    out.push((if title.is_empty() { url.clone() } else { title }, url, f, added));
                    return;
                }
                if let Some(children) = v.get("children").and_then(|x| x.as_array()) {
                    // skip browser root names so folders stay clean
                    let skip = matches!(title.as_str(),
                        "" | "Bookmarks bar" | "Other bookmarks" | "Mobile bookmarks"
                        | "书签栏" | "其他书签" | "移动设备书签" | "menu" | "toolbar" | "unfiled" | "mobile");
                    let child_folder = if skip {
                        folder.to_string()
                    } else if folder.is_empty() {
                        title.clone()
                    } else {
                        format!("{folder}/{title}")
                    };
                    for c in children {
                        walk(c, &child_folder, out);
                    }
                }
            }
            if let Some(roots) = v.get("roots") {
                for key in ["bookmark_bar", "other", "synced"] {
                    if let Some(root) = roots.get(key) {
                        walk(root, "", &mut out);
                    }
                }
            } else if let Some(arr) = v.as_array() {
                for item in arr {
                    walk(item, "", &mut out);
                }
            } else if let Some(arr) = v.get("bookmarks").and_then(|x| x.as_array()) {
                for item in arr {
                    walk(item, "", &mut out);
                }
            } else {
                walk(&v, "", &mut out);
            }
            if !out.is_empty() {
                return out;
            }
        }
    }
    logic::parse_bookmarks_html_folders(text)
}

fn import_bookmarks_any(text: &str) {
    let parsed = parse_bookmarks_any(text);
    if parsed.is_empty() {
        set_msg("没解析到书签，确认这是其他浏览器导出的书签文件。", true);
        return;
    }
    let total = parsed.len();
    let mut added = 0;
    with_state_mut(|s| {
        for (title, url, folder, added_at) in parsed {
            match s.store.bookmarks.iter_mut().find(|b| b.url == url) {
                Some(existing) => {
                    if existing.folder.is_empty() && !folder.is_empty() {
                        existing.folder = folder;
                    }
                }
                None => {
                    s.store.bookmarks.push(data::Bookmark {
                        title,
                        url,
                        added: if added_at > 0 { added_at } else { now_secs() },
                        folder,
                    });
                    added += 1;
                }
            }
        }
    });
    save_store();
    set_msg(&format!("导入完成：文件里 {total} 个书签，新增 {added} 个，重复 {} 个已跳过。", total - added), false);
}

fn export_bookmarks(format: &str) {
    let items: Vec<logic::BookmarkItem> = with_state(|s| {
        s.store.bookmarks.iter()
            .map(|b| (b.title.clone(), b.url.clone(), b.folder.clone(), b.added))
            .collect()
    })
    .unwrap_or_default();
    if items.is_empty() {
        set_msg("还没有书签可导出。", true);
        refresh_active_panel();
        return;
    }
    let (content, def_name, filter, ext) = if format == "json" {
        (logic::export_bookmarks_json(&items), "bookmarks.json", "书签文件|*.json|所有文件|*.*", "json")
    } else {
        (logic::export_bookmarks_html(&items), "bookmarks.html", "书签文件|*.html;*.htm|所有文件|*.*", "html")
    };
    let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
    match net::save_file_dialog_named(hwnd, "导出书签", filter, ext, def_name) {
        Some(path) => match std::fs::write(&path, content) {
            Ok(()) => set_msg(&format!("书签已导出 {} 个到 {path}", items.len()), false),
            Err(e) => set_msg(&format!("导出失败：{e}"), true),
        },
        None => set_msg("已取消导出。", false),
    }
    refresh_active_panel();
}

fn backup_file_name() -> String {
    let (y, m, d, hh, mm) = logic::civil_from_unix(now_secs(), net::local_tz_offset_minutes());
    format!("MedianBrowser-backup-{y}{m:02}{d:02}-{hh:02}{mm:02}.zip")
}

/// Cloud backup name: MedianBrowser-YYYYMMDD-HHMMSS.zip (seconds keep
/// same-minute uploads from overwriting each other).
fn cloud_backup_name() -> String {
    let now = now_secs();
    let (y, m, d, hh, mm) = logic::civil_from_unix(now, net::local_tz_offset_minutes());
    let ss = (now % 60) as u32;
    format!("MedianBrowser-{y}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}.zip")
}

/// Build the original-format backup zip (same bytes for local export
/// and cloud backup): bookmarks/history/shortcuts/scripts/OneTab/
/// settings/subscriptions; vault stays DPAPI-encrypted; WebDAV
/// password is never included. Returns (zip, bookmarks, scripts).
fn build_backup_zip() -> Option<(Vec<u8>, usize, usize)> {
    let snapshot = with_state(|s| (s.store.clone(), s.data_dir.clone()));
    let (store, data_dir) = snapshot?;
    let subs_meta: Vec<serde_json::Value> = store.subscriptions.iter().map(|s| {
        serde_json::json!({"name": s.name, "url": s.url, "enabled": s.enabled,
                           "updated": s.updated, "rule_count": s.rule_count})
    }).collect();
    let backup = serde_json::json!({
        "app": "MedianBrowser",
        "kind": "local-backup",
        "version": VERSION,
        "exported": now_secs(),
        "bookmarks": store.bookmarks,
        "history": store.history,
        "shortcuts": store.shortcuts,
        "scripts": store.scripts,
        "onetab": store.onetab,
        "settings": store.settings,
        "subscriptions": subs_meta,
        "custom_rules": store.custom_rules,
        "adblock_off_sites": store.adblock_off_sites,
    });
    let mut entries: Vec<(String, Vec<u8>)> = vec![
        ("manifest.json".into(), serde_json::json!({
            "app": "MedianBrowser", "kind": "local-backup", "version": VERSION,
            "exported": now_secs(),
            "note": "vault.enc is DPAPI-encrypted (same Windows user); WebDAV password not included"
        }).to_string().into_bytes()),
        ("backup.json".into(), backup.to_string().into_bytes()),
        ("vault.enc".into(), store.vault_enc.clone().into_bytes()),
    ];
    for sub in &store.subscriptions {
        let path = sub_rules_path(&data_dir, &sub.name);
        if let Ok(bytes) = std::fs::read(&path) {
            let safe: String = sub.name.chars()
                .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            entries.push((format!("subscriptions/{safe}.txt"), bytes));
        } else if !sub.rules_text.is_empty() {
            let safe: String = sub.name.chars()
                .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            entries.push((format!("subscriptions/{safe}.txt"), sub.rules_text.clone().into_bytes()));
        }
    }
    Some((logic::zip_store(&entries), store.bookmarks.len(), store.scripts.len()))
}

/// Export local backup zip to a user-chosen file (original format).
fn export_backup() {
    let Some((zip, bookmarks, scripts)) = build_backup_zip() else { return };
    let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
    match net::save_file_dialog_named(hwnd, "导出数据到本地", "Median 备份|*.zip|所有文件|*.*", "zip", &backup_file_name()) {
        Some(path) => match std::fs::write(&path, zip) {
            Ok(()) => set_msg(&format!("备份已导出到 {path}（书签 {bookmarks} 个、脚本 {scripts} 个；密码库加密导出，WebDAV 密码未导出）"), false),
            Err(e) => set_msg(&format!("导出失败：{e}"), true),
        },
        None => set_msg("已取消导出。", false),
    }
    refresh_active_panel();
}

/// Import local backup zip with merge semantics: nothing local is deleted.
fn import_backup() {
    let hwnd = with_state(|s| s.hwnd).unwrap_or_default();
    let Some(path) = net::open_file_dialog(hwnd, "从本地导入恢复", "Median 备份|*.zip|所有文件|*.*") else {
        set_msg("已取消导入。", false);
        refresh_active_panel();
        return;
    };
    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            set_msg(&format!("读取备份失败：{e}"), true);
            refresh_active_panel();
            return;
        }
    };
    match import_backup_bytes(&data) {
        Ok(msg) => set_msg(&msg, false),
        Err(e) => set_msg(&e, true),
    }
    refresh_active_panel();
}

/// Merge-restore an original-format backup zip (local import and
/// cloud restore share this): nothing local is deleted.
/// Returns the result message.
fn import_backup_bytes(data: &[u8]) -> std::result::Result<String, String> {
    let entries = logic::zip_read(data)?;
    let get = |name: &str| entries.iter().find(|(n, _)| n == name).map(|(_, b)| b.clone());
    let Some(backup_bytes) = get("backup.json") else {
        return Err("备份里没有 backup.json，不是本程序导出的备份。".into());
    };
    let v: serde_json::Value = serde_json::from_slice(&backup_bytes)
        .map_err(|e| format!("备份数据解析失败：{e}"))?;
    let (mut added_b, mut added_h, mut added_s, mut added_g) = (0usize, 0usize, 0usize, 0usize);
    let mut vault_note = String::new();
    let data_dir = with_state(|s| s.data_dir.clone()).unwrap_or_default();
    with_state_mut(|s| {
        if let Some(arr) = v.get("bookmarks").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(b) = serde_json::from_value::<data::Bookmark>(item.clone()) {
                    match s.store.bookmarks.iter_mut().find(|x| x.url == b.url) {
                        Some(existing) => {
                            if existing.folder.is_empty() && !b.folder.is_empty() {
                                existing.folder = b.folder;
                            }
                        }
                        None => { s.store.bookmarks.push(b); added_b += 1; }
                    }
                }
            }
        }
        if let Some(arr) = v.get("history").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(h) = serde_json::from_value::<data::HistoryItem>(item.clone()) {
                    if !s.store.history.iter().any(|x| x.url == h.url && x.time == h.time) {
                        s.store.history.push(h);
                        added_h += 1;
                    }
                }
            }
            s.store.history.sort_by_key(|h| h.time);
        }
        if let Some(arr) = v.get("shortcuts").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(sc) = serde_json::from_value::<data::Shortcut>(item.clone()) {
                    if !s.store.shortcuts.iter().any(|x| x.url == sc.url) {
                        s.store.shortcuts.push(sc);
                    }
                }
            }
        }
        if let Some(arr) = v.get("scripts").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(sc) = serde_json::from_value::<data::UserScript>(item.clone()) {
                    match s.store.scripts.iter_mut().find(|x| x.name == sc.name) {
                        Some(existing) => {
                            if sc.updated > existing.updated { *existing = sc; }
                        }
                        None => { s.store.scripts.push(sc); added_s += 1; }
                    }
                }
            }
        }
        if let Some(arr) = v.get("onetab").and_then(|x| x.as_array()) {
            for item in arr {
                if let Ok(g) = serde_json::from_value::<data::OneTabGroup>(item.clone()) {
                    let dup = s.store.onetab.iter().any(|x| {
                        x.time == g.time
                            && x.items.first().map(|i| &i.url) == g.items.first().map(|i| &i.url)
                    });
                    if !dup && !g.items.is_empty() {
                        s.store.onetab.push(g);
                        added_g += 1;
                    }
                }
            }
            s.store.onetab.sort_by_key(|g| g.time);
        }
        if let Some(settings) = v.get("settings") {
            if let Ok(parsed) = serde_json::from_value::<data::Settings>(settings.clone()) {
                s.store.settings = parsed;
            }
        }
        if let Some(rules) = v.get("custom_rules").and_then(|x| x.as_str()) {
            if s.store.custom_rules.trim().is_empty() && !rules.trim().is_empty() {
                s.store.custom_rules = rules.to_string();
            }
        }
        if let Some(arr) = v.get("adblock_off_sites").and_then(|x| x.as_array()) {
            for item in arr {
                if let Some(host) = item.as_str() {
                    if !s.store.adblock_off_sites.iter().any(|x| x == host) {
                        s.store.adblock_off_sites.push(host.to_string());
                    }
                }
            }
        }
        if let Some(arr) = v.get("subscriptions").and_then(|x| x.as_array()) {
            for item in arr {
                let name = item.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let url = item.get("url").and_then(|x| x.as_str()).unwrap_or("");
                if !name.is_empty() && !s.store.subscriptions.iter().any(|x| x.name == name) {
                    s.store.subscriptions.push(data::Subscription {
                        name: name.to_string(),
                        url: url.to_string(),
                        enabled: item.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
                        updated: item.get("updated").and_then(|x| x.as_u64()).unwrap_or(0),
                        rule_count: item.get("rule_count").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                        rules_text: String::new(),
                    });
                }
            }
        }
        // Vault: restore only into an empty local vault (DPAPI blob merge
        // is impossible); never overwrite existing passwords.
        if let Some(vault_bytes) = get("vault.enc") {
            let vault_enc = String::from_utf8_lossy(&vault_bytes).trim().to_string();
            if !vault_enc.is_empty() {
                if s.store.vault_enc.is_empty() {
                    s.store.vault_enc = vault_enc;
                    vault_note = "，密码库已恢复".into();
                } else {
                    vault_note = "，本地已有密码库，备份里的密码库未覆盖".into();
                }
            }
        }
    });
    // subscription rule files
    for (name, bytes) in &entries {
        if let Some(rest) = name.strip_prefix("subscriptions/") {
            if rest.ends_with(".txt") && !rest.contains('/') {
                let dir = data_dir.join("subscriptions");
                let _ = std::fs::create_dir_all(&dir);
                let dest = dir.join(rest);
                if !dest.exists() {
                    let _ = std::fs::write(&dest, bytes);
                }
            }
        }
    }
    save_store();
    load_subscription_rules();
    rebuild_rules();
    vault_load();
    Ok(format!(
        "导入恢复完成：新增书签 {added_b} 个、历史 {added_h} 条、脚本 {added_s} 个、OneTab {added_g} 组{vault_note}。本地原有数据未删除。"
    ))
}

// ---------- smart passwords (v1.2.0) ----------
// Capture: an injected script watches login/register form submits
// (button-click fallback for SPA forms) and posts pw-captured over the
// existing WebMessage channel. The host validates the site against the
// message source host, honors pw_never_sites, and prompts save /
// don't save / never for this site (or update when the password
// changed). Offer: the script posts pw-login-detected when an empty
// password field appears; if the vault has accounts for the site the
// host injects an account-picker overlay (usernames only — passwords
// never enter the page until the user picks an account, then the host
// fills and the fill script posts pw-filled to bump last_used).
// Passwords are never written to the log.
thread_local! {
    /// (signature hash, when) of the last save prompt, to dedupe
    /// submit+click double-fires. Hash only, never the password.
    static PW_LAST_PROMPT: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
    /// Last account offer: (tab, site, offered users, when). A fill
    /// request is only honored for an account actually offered.
    static PW_OFFER: RefCell<Option<(u64, String, Vec<String>, Instant)>> =
        const { RefCell::new(None) };
}

fn pw_capture_script() -> &'static str {
    r##"(function(){
if(window.__mbPwInjected)return;window.__mbPwInjected=true;
if(!/^https?:$/.test(location.protocol))return;
function post(o){try{window.chrome.webview.postMessage(JSON.stringify(o));}catch(e){}}
function visible(el){return !!el&&el.offsetParent!==null&&!el.disabled;}
function pwField(scope){var list=(scope||document).querySelectorAll('input[type=password]');
for(var i=0;i<list.length;i++){if(visible(list[i]))return list[i];}return list[0]||null;}
function userCand(scope){return [].slice.call(scope.querySelectorAll('input')).filter(function(i){
var t=(i.type||'text').toLowerCase();
return (t==='text'||t==='email'||t==='tel'||t==='number')&&visible(i);});}
function userField(pw){var scope=pw&&pw.form?pw.form:document;var cand=userCand(scope);
if(!cand.length&&scope!==document)cand=userCand(document);
var pref=cand.filter(function(i){return /user|account|email|phone|mobile|login|账号|帐号|邮箱|手机/i
.test((i.autocomplete||'')+' '+(i.name||'')+' '+(i.id||'')+' '+(i.placeholder||''));});
if(pref.length)return pref[0];
var before=cand.filter(function(i){return pw&&(i.compareDocumentPosition(pw)&4);});
return before[before.length-1]||cand[0]||null;}
var lastCap='',lastCapAt=0;
function capture(){try{var pw=pwField(document);if(!pw||!pw.value)return;
var u=userField(pw);var user=u?u.value:'';
var sig=location.hostname+'\n'+user+'\n'+pw.value;var now=Date.now();
if(sig===lastCap&&now-lastCapAt<8000)return;lastCap=sig;lastCapAt=now;
post({action:'pw-captured',site:location.hostname,user:user,pass:pw.value});}catch(e){}}
document.addEventListener('submit',function(){capture();},true);
document.addEventListener('click',function(e){try{
var el=e.target&&e.target.closest?e.target.closest('button,input[type=submit],input[type=button],[role=button]'):null;
if(!el)return;var type=(el.type||'').toLowerCase();
var text=((el.innerText||el.value||'')+'').trim();
var loginText=/登录|登陆|注册|sign\s*in|log\s*in|register|sign\s*up|提交/i.test(text);
if(type!=='submit'&&!loginText)return;
if(!pwField(document))return;capture();}catch(err){}},true);
var offeredFor='',lastDetect=0;
function detect(){try{var now=Date.now();if(now-lastDetect<800)return;lastDetect=now;
if(document.getElementById('__mbPwOffer'))return;
var pw=pwField(document);if(!pw||pw.value)return;
var key=location.hostname+location.pathname;if(offeredFor===key)return;offeredFor=key;
post({action:'pw-login-detected',site:location.hostname});}catch(e){}}
if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',detect);else detect();
try{new MutationObserver(function(){detect();}).observe(document.documentElement,{childList:true,subtree:true});}catch(e){}
setTimeout(detect,1200);setTimeout(detect,3500);
})();"##
}

/// Host part of a vault entry's site field ("example.com", a URL, ...).
fn pw_entry_host(site: &str) -> String {
    let s = site.trim();
    if s.contains("://") {
        logic::host_of(s)
    } else {
        logic::host_of(&format!("https://{s}/"))
    }
}

/// Does a vault entry belong to this page host? Exact host or a
/// parent/child domain relationship (login.example.com ~ example.com).
fn pw_site_matches(entry_site: &str, host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    let eh = pw_entry_host(entry_site);
    !eh.is_empty()
        && (eh == host
            || host.ends_with(&format!(".{eh}"))
            || eh.ends_with(&format!(".{host}")))
}

fn pw_touch_last_used(host: &str, user: &str) {
    let changed = with_state_mut(|s| {
        let mut changed = false;
        for e in s.vault.iter_mut() {
            if e.user == user && pw_site_matches(&e.site, host) && e.last_used != now_secs() {
                e.last_used = now_secs();
                changed = true;
            }
        }
        changed
    }).unwrap_or(false);
    if changed {
        vault_save();
    }
}

fn pw_on_captured(source: &str, user: &str, pass: &str) {
    // The message source host is authoritative; a page cannot ask to
    // save a password for some other site.
    let host = logic::host_of(source);
    if host.is_empty() || pass.is_empty() {
        return;
    }
    let (private, locked, never, existing) = with_state(|s| {
        (
            s.private,
            s.vault_locked,
            s.store.pw_never_sites.iter().any(|x| pw_site_matches(x, &host)),
            s.vault.iter()
                .find(|e| e.user == user && pw_site_matches(&e.site, &host))
                .map(|e| e.pass.clone()),
        )
    }).unwrap_or((true, true, true, None));
    if private || locked || never {
        return;
    }
    if existing.as_deref() == Some(pass) {
        return; // already saved, unchanged: never prompt
    }
    // dedupe submit+click / redirect double-fires (hash only)
    let sig = logic::hex_encode(&logic::sha256(
        format!("{host}\n{user}\n{pass}").as_bytes(),
    ));
    let dup = PW_LAST_PROMPT.with(|c| {
        c.try_borrow().ok()
            .and_then(|c| c.as_ref().map(|(s, t)| *s == sig && t.elapsed() < Duration::from_secs(60)))
            .unwrap_or(false)
    });
    if dup {
        return;
    }
    PW_LAST_PROMPT.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            *c = Some((sig, Instant::now()));
        }
    });
    let user_label = if user.is_empty() { "（未填账号）" } else { user };
    if existing.is_some() {
        // same site+user, different password: ask to update
        // (centered rounded theme window, v1.3.0)
        let r = v13::show_prompt(
            "更新保存的密码",
            0,
            vec![
                format!("{host} 的密码好像变了"),
                format!("账号：{user_label}"),
                "更新密码库里保存的密码吗？".to_string(),
            ],
            vec!["更新".into(), "不更新".into()],
        );
        if r == 0 {
            with_state_mut(|s| {
                for e in s.vault.iter_mut() {
                    if e.user == user && pw_site_matches(&e.site, &host) {
                        e.pass = pass.to_string();
                        e.last_used = now_secs();
                    }
                }
            });
            vault_save();
            log(&format!("pw: updated saved password for {host}"));
        }
        return;
    }
    // new site+user: 保存 / 这次不保存 / 永不保存这个网站
    // (centered rounded theme window, v1.3.0)
    let r = v13::show_prompt(
        "保存密码",
        0,
        vec![
            format!("保存 {host} 的账号密码吗？"),
            format!("账号：{user_label}"),
            "密码用 Windows DPAPI 加密，只存在本机。".to_string(),
        ],
        vec!["保存".into(), "这次不保存".into(), "永不保存这个网站".into()],
    );
    match r {
        0 => {
            with_state_mut(|s| {
                s.vault.push(VaultEntry {
                    site: host.clone(),
                    user: user.to_string(),
                    pass: pass.to_string(),
                    note: String::new(),
                    last_used: now_secs(),
                });
            });
            vault_save();
            log(&format!("pw: saved password for {host}"));
        }
        2 => {
            with_state_mut(|s| {
                if !s.store.pw_never_sites.contains(&host) {
                    s.store.pw_never_sites.push(host.clone());
                }
            });
            save_store();
            log(&format!("pw: never-save set for {host}"));
        }
        _ => {}
    }
}

fn pw_on_login_detected(tab_id: u64, source: &str) {
    let host = logic::host_of(source);
    if host.is_empty() {
        return;
    }
    let (private, locked, mut accounts) = with_state(|s| {
        (
            s.private,
            s.vault_locked,
            s.vault.iter()
                .filter(|e| pw_site_matches(&e.site, &host))
                .map(|e| (e.user.clone(), e.last_used))
                .collect::<Vec<_>>(),
        )
    }).unwrap_or((true, true, Vec::new()));
    if private || locked || accounts.is_empty() {
        return;
    }
    // most recently used first; one row per user
    accounts.sort_by(|a, b| b.1.cmp(&a.1));
    let mut seen_users: Vec<String> = Vec::new();
    accounts.retain(|(u, _)| {
        if seen_users.contains(u) {
            false
        } else {
            seen_users.push(u.clone());
            true
        }
    });
    // don't re-offer to the same tab+site within 30s (overlay closed)
    let recent = PW_OFFER.with(|c| {
        c.try_borrow().ok()
            .and_then(|c| c.as_ref().map(|(t, h, _, at)| {
                *t == tab_id && *h == host && at.elapsed() < Duration::from_secs(30)
            }))
            .unwrap_or(false)
    });
    if recent {
        return;
    }
    let users: Vec<String> = accounts.iter().map(|(u, _)| u.clone()).collect();
    PW_OFFER.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            *c = Some((tab_id, host.clone(), users, Instant::now()));
        }
    });
    let tz = net::local_tz_offset_minutes();
    let rows: Vec<serde_json::Value> = accounts.iter().map(|(user, last)| {
        let when = if *last == 0 {
            "还没用过".to_string()
        } else {
            format!("最近使用 {}", logic::onetab_group_label(*last, now_secs(), tz))
        };
        serde_json::json!({
            "user": user,
            "initial": user.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
            "when": when,
        })
    }).collect();
    let js = format!(
        r##"(function(){{
if(document.getElementById('__mbPwOffer'))return;
var rows={rows};var host={host};
var box=document.createElement('div');box.id='__mbPwOffer';
box.style.cssText='position:fixed;top:14px;right:14px;z-index:2147483647;background:#fff;color:#1c2330;'
+'border:1px solid #d5dce8;border-radius:14px;box-shadow:0 8px 28px rgba(20,30,50,.22);'
+'font:13px "Microsoft YaHei UI",sans-serif;padding:10px;min-width:230px;max-width:320px';
var head=document.createElement('div');
head.style.cssText='display:flex;justify-content:space-between;align-items:center;margin-bottom:6px';
var title=document.createElement('span');
title.textContent=rows.length>1?('已保存账号 · '+host):('填入已保存账号 · '+host);
title.style.cssText='font-weight:600';
var close=document.createElement('span');close.textContent='✕';
close.style.cssText='cursor:pointer;color:#8a94a6;padding:0 4px';
close.onclick=function(){{box.remove();}};
head.appendChild(title);head.appendChild(close);box.appendChild(head);
rows.forEach(function(r){{
var row=document.createElement('div');
row.style.cssText='display:flex;align-items:center;gap:10px;padding:7px 8px;border-radius:10px;cursor:pointer';
row.onmouseover=function(){{row.style.background='#eef2f9';}};
row.onmouseout=function(){{row.style.background='';}};
var av=document.createElement('div');av.textContent=r.initial;
av.style.cssText='width:32px;height:32px;border-radius:50%;background:#2f7de1;color:#fff;'
+'display:flex;align-items:center;justify-content:center;font-weight:600;flex:none';
var mid=document.createElement('div');mid.style.cssText='min-width:0';
var u=document.createElement('div');u.textContent=r.user||'（未填账号）';
u.style.cssText='white-space:nowrap;overflow:hidden;text-overflow:ellipsis';
var w=document.createElement('div');w.textContent=r.when;
w.style.cssText='color:#8a94a6;font-size:12px';
mid.appendChild(u);mid.appendChild(w);
row.appendChild(av);row.appendChild(mid);
row.onclick=function(){{box.remove();
try{{window.chrome.webview.postMessage(JSON.stringify(
{{action:'pw-fill-request',site:host,user:r.user}}));}}catch(e){{}}}};
box.appendChild(row);}});
(document.body||document.documentElement).appendChild(box);
}})();"##,
        rows = serde_json::to_string(&rows).unwrap_or_else(|_| "[]".into()),
        host = serde_json::to_string(&host).unwrap_or_default(),
    );
    if let Some(wv) = tab_webview(tab_id) {
        let w = wide(&js);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
        }
    }
    log(&format!("pw: offered {} saved account(s) for {host}", accounts.len()));
}

fn pw_on_fill_request(tab_id: u64, source: &str, user: &str) {
    let host = logic::host_of(source);
    if host.is_empty() {
        return;
    }
    // only honor a pick from an offer we actually showed this tab
    let offered = PW_OFFER.with(|c| {
        c.try_borrow().ok()
            .and_then(|c| c.as_ref().map(|(t, h, users, at)| {
                *t == tab_id && *h == host && users.iter().any(|u| u == user)
                    && at.elapsed() < Duration::from_secs(300)
            }))
            .unwrap_or(false)
    });
    if !offered {
        log("pw: fill request without a matching offer, ignored");
        return;
    }
    let entry = with_state(|s| {
        s.vault.iter()
            .find(|e| e.user == user && pw_site_matches(&e.site, &host))
            .cloned()
    }).flatten();
    let Some(entry) = entry else { return };
    if let Some(wv) = tab_webview(tab_id) {
        // fill only, never submit; the script posts pw-filled after
        let js = format!(
            r##"(function(){{var u={user},p={pass},host={host};
var pw=document.querySelector('input[type=password]');
var inputs=[].slice.call(document.querySelectorAll('input'));
var userEl=inputs.filter(function(i){{return /text|email|tel|number/.test(i.type||'text')&&i.offsetParent!==null;}})[0];
function set(el,val){{if(!el)return;el.focus();el.value=val;
el.dispatchEvent(new Event('input',{{bubbles:true}}));
el.dispatchEvent(new Event('change',{{bubbles:true}}));}}
set(userEl,u);set(pw,p);
try{{window.chrome.webview.postMessage(JSON.stringify(
{{action:'pw-filled',site:host,user:u}}));}}catch(e){{}}}})();"##,
            user = serde_json::to_string(&entry.user).unwrap_or_default(),
            pass = serde_json::to_string(&entry.pass).unwrap_or_default(),
            host = serde_json::to_string(&host).unwrap_or_default(),
        );
        let w = wide(&js);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
        }
    }
    pw_touch_last_used(&host, user);
    log(&format!("pw: filled saved account for {host}"));
}

fn autofill(entry: &VaultEntry) {
    // Fill the most recent web tab (panel tab is active when clicked).
    let target = with_state(|s| {
        s.tabs.iter().rev().find(|t| t.kind == TabKind::Web).map(|t| (t.id, t.webview.clone()))
    }).flatten();
    if let Some((tab_id, wv)) = target {
        let js = format!(
            "(function(){{var u={},p={};var pw=document.querySelector('input[type=password]');\
             var inputs=[].slice.call(document.querySelectorAll('input'));\
             var user=inputs.filter(function(i){{return /text|email|tel|number/.test(i.type||'text')&&i.offsetParent!==null;}})[0];\
             function set(el,val){{if(!el)return;el.focus();el.value=val;\
             el.dispatchEvent(new Event('input',{{bubbles:true}}));el.dispatchEvent(new Event('change',{{bubbles:true}}));}}\
             set(user,u);set(pw,p);}})();",
            serde_json::to_string(&entry.user).unwrap_or_default(),
            serde_json::to_string(&entry.pass).unwrap_or_default()
        );
        let w = wide(&js);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
        }
        activate_tab_by_id(tab_id);
    }
}

// ---------- webpage translation (v1.1.0) ----------
// Domestic-verified 2026-12-19 (user, no proxy): Bing ttranslatev3 and
// Edge translatetext connect directly; Google gtx does not (proxy only).
// Order: user pick first, then the rest as automatic fallback. All
// engines failing is reported explicitly, never faked as success.
const TRANSLATE_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

struct BingSession {
    host: String,
    ig: String,
    iid: String,
    key: String,
    token: String,
    expires: Instant,
}
static BING_SESSION: std::sync::Mutex<Option<BingSession>> = std::sync::Mutex::new(None);

fn bing_session() -> std::result::Result<(String, String, String, String, String), String> {
    if let Ok(guard) = BING_SESSION.lock() {
        if let Some(sess) = guard.as_ref() {
            if Instant::now() < sess.expires {
                return Ok((sess.host.clone(), sess.ig.clone(), sess.iid.clone(),
                           sess.key.clone(), sess.token.clone()));
            }
        }
    }
    // cn.bing.com first (domestic), www.bing.com fallback; the POST goes
    // to whichever host served the translator page (final-domain rule).
    let mut last_err = String::new();
    for host in ["cn.bing.com", "www.bing.com"] {
        let url = format!("https://{host}/translator");
        let headers = vec![
            ("User-Agent".to_string(), TRANSLATE_UA.to_string()),
            ("Accept-Language".to_string(), "zh-CN,zh;q=0.9".to_string()),
        ];
        match net::http_request("GET", &url, &headers, &[]) {
            Ok(r) if r.status == 200 => {
                let html = String::from_utf8_lossy(&r.body);
                if let Some(params) = logic::parse_bing_params(&html) {
                    let ttl = Duration::from_millis(params.ttl_ms.min(3_600_000));
                    let out = (host.to_string(), params.ig.clone(), params.iid.clone(),
                               params.key.clone(), params.token.clone());
                    if let Ok(mut guard) = BING_SESSION.lock() {
                        *guard = Some(BingSession {
                            host: host.to_string(),
                            ig: params.ig, iid: params.iid,
                            key: params.key, token: params.token,
                            expires: Instant::now() + ttl,
                        });
                    }
                    return Ok(out);
                }
                last_err = format!("{host} 翻译页没解析到参数");
            }
            Ok(r) => last_err = format!("{host} 返回 {}", r.status),
            Err(e) => last_err = e,
        }
    }
    Err(format!("Bing 连接失败：{last_err}"))
}

fn form_encode(s: &str) -> String {
    logic::url_encode(s).replace("%20", "+")
}

fn bing_translate_one(text: &str, target: &str) -> std::result::Result<String, String> {
    let (host, ig, iid, key, token) = bing_session()?;
    let url = format!(
        "https://{host}/ttranslatev3?isVertical=1&IG={}&IID={}&ref=TThis",
        form_encode(&ig), form_encode(&iid)
    );
    let body = format!(
        "fromLang=auto-detect&to={}&text={}&token={}&key={}&tryFetchingGenderDebiasedTranslations=true",
        form_encode(target), form_encode(text), form_encode(&token), form_encode(&key)
    );
    let headers = vec![
        ("User-Agent".to_string(), TRANSLATE_UA.to_string()),
        ("Referer".to_string(), format!("https://{host}/translator")),
        ("Content-Type".to_string(), "application/x-www-form-urlencoded".to_string()),
    ];
    let r = net::http_request("POST", &url, &headers, body.as_bytes())?;
    if r.status != 200 {
        // stale token: drop the cached session so the next try refetches
        if let Ok(mut guard) = BING_SESSION.lock() { *guard = None; }
        return Err(format!("Bing 返回 {}", r.status));
    }
    let text_body = String::from_utf8_lossy(&r.body);
    logic::parse_bing_translation(&text_body)
        .ok_or_else(|| "Bing 返回内容无法解析（可能参数失效）".to_string())
}

fn translate_with_engine(engine: &str, texts: &[String], target: &str)
    -> std::result::Result<Vec<String>, String> {
    let code = logic::translate_target_code(engine, target);
    match engine {
        "bing" => {
            let mut out: Vec<String> = vec![String::new(); texts.len()];
            for chunk in logic::pack_segments(texts, 2500) {
                let joined = chunk.iter().map(|&i| texts[i].as_str()).collect::<Vec<_>>().join("\n\n");
                let joined: String = joined.chars().take(3000).collect();
                let translated = bing_translate_one(&joined, &code)?;
                match logic::split_packed(&translated, chunk.len()) {
                    Some(parts) => {
                        for (k, &i) in chunk.iter().enumerate() {
                            out[i] = parts[k].clone();
                        }
                    }
                    None => {
                        // paragraph boundaries lost: redo this chunk singly
                        for &i in &chunk {
                            let one: String = texts[i].chars().take(3000).collect();
                            out[i] = bing_translate_one(&one, &code)?;
                        }
                    }
                }
            }
            Ok(out)
        }
        "edge" => {
            let mut out: Vec<String> = Vec::new();
            for chunk in texts.chunks(40) {
                let url = format!("https://edge.microsoft.com/translate/translatetext?from=&to={code}");
                let body = serde_json::to_string(&chunk).unwrap_or_else(|_| "[]".into());
                let headers = vec![
                    ("User-Agent".to_string(), TRANSLATE_UA.to_string()),
                    ("Content-Type".to_string(), "application/json".to_string()),
                ];
                let r = net::http_request("POST", &url, &headers, body.as_bytes())?;
                if r.status != 200 {
                    return Err(format!("Edge 返回 {}", r.status));
                }
                let parts = logic::parse_edge_translations(&String::from_utf8_lossy(&r.body))
                    .ok_or_else(|| "Edge 返回内容无法解析".to_string())?;
                if parts.len() != chunk.len() {
                    return Err("Edge 返回段数对不上".into());
                }
                out.extend(parts);
            }
            Ok(out)
        }
        _ => {
            // google gtx: one request per segment (proxy-only domestically)
            let mut out = Vec::new();
            for text in texts {
                let q: String = text.chars().take(1500).collect();
                let url = format!(
                    "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={code}&dt=t&q={}",
                    logic::url_encode(&q)
                );
                let headers = vec![("User-Agent".to_string(), TRANSLATE_UA.to_string())];
                let r = net::http_request("GET", &url, &headers, &[])?;
                if r.status != 200 {
                    return Err(format!("Google 返回 {}（国内需开代理）", r.status));
                }
                out.push(logic::parse_google_translation(&String::from_utf8_lossy(&r.body))
                    .ok_or_else(|| "Google 返回内容无法解析".to_string())?);
            }
            Ok(out)
        }
    }
}

/// Translate with fallback. Ok((engine_used, results)).
fn translate_texts(texts: &[String], pref: &str, target: &str)
    -> std::result::Result<(String, Vec<String>), String> {
    let mut errors: Vec<String> = Vec::new();
    for engine in logic::translate_engine_order(pref) {
        match translate_with_engine(engine, texts, target) {
            Ok(results) => return Ok((engine.to_string(), results)),
            Err(e) => {
                let name = match engine { "bing" => "Bing", "edge" => "Edge", _ => "Google" };
                errors.push(format!("{name}：{e}"));
            }
        }
    }
    Err(format!("翻译失败，三个引擎都不可用。{}", errors.join("；")))
}

fn translate_settings() -> (String, String) {
    with_state(|s| (s.store.settings.translate_engine.clone(),
                    s.store.settings.translate_target.clone()))
        .unwrap_or_else(|| ("bing".into(), "zh-Hans".into()))
}

/// Alt+T / menu / right-click: collect page segments, host translates,
/// results replace text in place with a restore-original bar.
fn translate_active_page() {
    let Some((tab_id, _, _, url, kind)) = active_webview() else { return };
    if kind != TabKind::Web || !url.starts_with("http") {
        msg_box("先打开一个网页，再点网页翻译。", MB_OK | MB_ICONINFORMATION);
        return;
    }
    with_state_mut(|s| s.pending_translate = Some(tab_id));
    let js = r#"(function(){
if(window.__mbTranslated){return;}
var sel='p,h1,h2,h3,h4,h5,h6,li,td,th,blockquote,figcaption,dt,dd,summary';
var els=[].slice.call(document.querySelectorAll(sel));
var items=[];var seen=new Set();
els.forEach(function(el){
  if(items.length>=200)return;
  if(el.querySelector(sel))return;
  var t=(el.innerText||'').trim();
  if(t.length<2||t.length>1500)return;
  if(!/[A-Za-z\u3040-\u30ff\uac00-\ud7af]/.test(t))return;
  var id=items.length;
  el.dataset.mbTid=id;el.dataset.mbOrig=el.innerHTML;
  items.push({id:id,text:t});
});
if(!items.length){window.chrome.webview.postMessage(JSON.stringify({action:'translate_no_paragraphs'}));return;}
var bar=document.createElement('div');bar.id='__mbTrBar';
bar.style.cssText='position:fixed;top:10px;right:10px;z-index:2147483647;background:#222;color:#fff;border-radius:12px;padding:8px 14px;font-size:13px;box-shadow:0 4px 16px rgba(0,0,0,.25)';
bar.textContent='正在翻译 '+items.length+' 段…';
document.body.appendChild(bar);
window.chrome.webview.postMessage(JSON.stringify({action:'translate_segments',items:items}));
})();"#;
    execute_in_active(js);
}

fn translate_selection_text(text: &str) {
    let text = text.trim().to_string();
    if text.is_empty() {
        return;
    }
    let (pref, target) = translate_settings();
    let tab_id = active_webview().map(|x| x.0).unwrap_or(0);
    spawn_net("translate_selection", tab_id, String::new(), move || {
        let (engine, results) = translate_texts(&[text], &pref, &target)?;
        let name = match engine.as_str() { "bing" => "Bing", "edge" => "Edge", _ => "Google" };
        Ok(format!("{name}\n{}", results.into_iter().next().unwrap_or_default()))
    });
}


// ---------- menu / commands ----------
const MENU_ITEMS: &[&str] = &[
    "书签", "历史", "下载中心", "广告过滤", "用户脚本", "密码库", "OneTab",
    "无痕窗口", "阅读模式", "离线保存", "页内查找", "网页翻译",
    "保存当前页密码", "自动填充密码", "放大", "缩小", "缩放 100%",
    "快捷键与手势", "设置同步", "关于",
];

// Self-drawn main menu (v1.1.0): big rounded corners + soft shadow +
// rounded hover, matching the homepage cards. Native popup menus cannot
// do rounded corners; no comctl32 dependency, supersampled antialiasing.
const MENU_W: i32 = 224;
const MENU_ITEM_H: i32 = 34;
const MENU_SEP_H: i32 = 10;
const MENU_PAD: i32 = 8;
const MENU_SEPS: [usize; 3] = [6, 12, 16];

thread_local! {
    static MENU_WIN: Cell<isize> = const { Cell::new(0) };
    static MENU_HOVER: Cell<i32> = const { Cell::new(-1) };
}

fn menu_height() -> i32 {
    MENU_PAD * 2 + MENU_ITEMS.len() as i32 * MENU_ITEM_H + MENU_SEPS.len() as i32 * MENU_SEP_H
}

/// (top, height) of item i inside the menu window.
fn menu_item_y(index: usize) -> i32 {
    let mut y = MENU_PAD;
    for i in 0..index {
        y += MENU_ITEM_H;
        if MENU_SEPS.contains(&i) {
            y += MENU_SEP_H;
        }
    }
    y
}

fn menu_item_at(y: i32) -> Option<usize> {
    (0..MENU_ITEMS.len()).find(|&i| {
        let top = menu_item_y(i);
        y >= top && y < top + MENU_ITEM_H
    })
}

fn close_main_menu() {
    let win = MENU_WIN.with(|c| c.get());
    MENU_WIN.with(|c| c.set(0));
    MENU_HOVER.with(|c| c.set(-1));
    if win != 0 {
        unsafe { let _ = DestroyWindow(HWND(win as *mut _)); }
    }
}

extern "system" fn menu_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let hover = MENU_HOVER.with(|c| c.get());
                let menu_bg = chrome_bg();
                with_supersample(hdc, &rc, |mem| {
                    fill(mem, &rc, menu_bg);
                    // border
                    let brush = Gdi::CreateSolidBrush(rgb(menu_bg.0, menu_bg.1, menu_bg.2));
                    let old_b = Gdi::SelectObject(mem, Gdi::HGDIOBJ(brush.0));
                    let border_c = if PRIVATE_MODE.with(|c| c.get()) {
                        logic::darken(theme_primary(), 0.4)
                    } else {
                        (0xE2, 0xE7, 0xF0)
                    };
                    let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(1), rgb(border_c.0, border_c.1, border_c.2));
                    let old_p = Gdi::SelectObject(mem, Gdi::HGDIOBJ(pen.0));
                    let r = trect(&rc);
                    let _ = Gdi::RoundRect(mem, r.left, r.top, r.right, r.bottom, 36 * ss(), 36 * ss());
                    let _ = Gdi::SelectObject(mem, old_b);
                    let _ = Gdi::SelectObject(mem, old_p);
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
                    // hover pill + separators
                    for i in 0..MENU_ITEMS.len() {
                        let y = menu_item_y(i);
                        if hover == i as i32 {
                            let pill = RECT {
                                left: MENU_PAD, top: y + 2,
                                right: rc.right - MENU_PAD, bottom: y + MENU_ITEM_H - 2,
                            };
                            // incognito hover must stay dark or the
                            // light menu text vanishes (v1.3.1 bug 12)
                            let hov = if PRIVATE_MODE.with(|c| c.get()) {
                                logic::incognito_palette(theme_primary()).3
                            } else {
                                theme_hover()
                            };
                            let b = Gdi::CreateSolidBrush(rgb(hov.0, hov.1, hov.2));
                            let ob = Gdi::SelectObject(mem, Gdi::HGDIOBJ(b.0));
                            let op = Gdi::SelectObject(mem, Gdi::GetStockObject(Gdi::NULL_PEN));
                            let pr = trect(&pill);
                            let _ = Gdi::RoundRect(mem, pr.left, pr.top, pr.right, pr.bottom, 24 * ss(), 24 * ss());
                            let _ = Gdi::SelectObject(mem, ob);
                            let _ = Gdi::SelectObject(mem, op);
                            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(b.0));
                        }
                        if MENU_SEPS.contains(&i) {
                            let sy = y + MENU_ITEM_H + MENU_SEP_H / 2;
                            fill(mem, &RECT { left: MENU_PAD + 6, top: sy, right: rc.right - MENU_PAD - 6, bottom: sy + 1 },
                                 if PRIVATE_MODE.with(|c| c.get()) {
                                     logic::darken(theme_primary(), 0.45)
                                 } else {
                                     (0xE8, 0xED, 0xF5)
                                 });
                        }
                    }
                });
                // item text at native resolution
                let font = ui_font(13, false);
                let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
                let _ = Gdi::SetBkMode(hdc, Gdi::TRANSPARENT);
                let mc = chrome_text();
                let _ = Gdi::SetTextColor(hdc, rgb(mc.0, mc.1, mc.2));
                for (i, name) in MENU_ITEMS.iter().enumerate() {
                    let y = menu_item_y(i);
                    if i == 7 {
                        // self-drawn sunglasses + label + shortcut,
                        // no emoji font (v1.3.1 bugs 2/12)
                        with_supersample(hdc, &RECT { left: MENU_PAD + 8, top: y, right: MENU_PAD + 36, bottom: y + MENU_ITEM_H }, |mem| {
                            v13::draw_sunglasses(mem, MENU_PAD + 22, y + MENU_ITEM_H / 2, mc);
                        });
                    }
                    let mut buf: Vec<u16> = name.encode_utf16().collect();
                    let left = if i == 7 { MENU_PAD + 40 } else { MENU_PAD + 14 };
                    let mut trc = RECT { left, top: y, right: rc.right - MENU_PAD - 76, bottom: y + MENU_ITEM_H };
                    let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                        Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    if i == 7 {
                        let mut buf: Vec<u16> = "Ctrl+Shift+N".encode_utf16().collect();
                        let font2 = ui_font(11, false);
                        let old_f2 = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font2.0));
                        let sc = if PRIVATE_MODE.with(|c| c.get()) {
                            logic::incognito_palette(theme_primary()).4
                        } else {
                            COL_TAB_TEXT
                        };
                        let _ = Gdi::SetTextColor(hdc, rgb(sc.0, sc.1, sc.2));
                        let mut trc = RECT { left: rc.right - MENU_PAD - 76, top: y, right: rc.right - MENU_PAD - 8, bottom: y + MENU_ITEM_H };
                        let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                            Gdi::DT_RIGHT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                        let _ = Gdi::SelectObject(hdc, old_f2);
                        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font2.0));
                        let _ = Gdi::SetTextColor(hdc, rgb(mc.0, mc.1, mc.2));
                    }
                }
                let _ = Gdi::SelectObject(hdc, old_f);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let hover = menu_item_at(y).map(|i| i as i32).unwrap_or(-1);
                if MENU_HOVER.with(|c| c.get()) != hover {
                    MENU_HOVER.with(|c| c.set(hover));
                    let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                if let Some(i) = menu_item_at(y) {
                    close_main_menu();
                    menu_command(i);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let cur = MENU_HOVER.with(|c| c.get());
                match wparam.0 {
                    0x1B => close_main_menu(), // Esc
                    0x0D => { // Enter
                        if cur >= 0 {
                            close_main_menu();
                            menu_command(cur as usize);
                        }
                    }
                    0x26 => { // Up
                        let next = if cur <= 0 { MENU_ITEMS.len() as i32 - 1 } else { cur - 1 };
                        MENU_HOVER.with(|c| c.set(next));
                        let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                    }
                    0x28 => { // Down
                        let next = if cur < 0 || cur >= MENU_ITEMS.len() as i32 - 1 { 0 } else { cur + 1 };
                        MENU_HOVER.with(|c| c.set(next));
                        let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                // WA_INACTIVE: clicked elsewhere -> close
                if (wparam.0 & 0xffff) == 0 {
                    close_main_menu();
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                if MENU_WIN.with(|c| c.get()) == hwnd.0 as isize {
                    MENU_WIN.with(|c| c.set(0));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn show_main_menu() {
    // toggle: second click on the menu button closes it
    if MENU_WIN.with(|c| c.get()) != 0 {
        close_main_menu();
        return;
    }
    let Some((hwnd, menu_btn)) = with_state(|s| (s.hwnd, s.menu_btn)) else { return };
    unsafe {
        let class_name = wide("MedianMenuWnd");
        let hinstance = GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0x0002_0000), // CS_DROPSHADOW: soft shadow
            lpfnWndProc: Some(menu_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc); // already-registered is fine
        let mut btn_rc = RECT::default();
        let _ = GetWindowRect(menu_btn, &mut btn_rc);
        let h = menu_height();
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = (btn_rc.right - MENU_W).clamp(2, (screen_w - MENU_W - 2).max(2));
        let mut y = btn_rc.bottom + 4;
        if y + h > screen_h {
            y = (btn_rc.top - h - 4).max(2);
        }
        let win = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            x, y, MENU_W, h,
            Some(hwnd),
            None,
            Some(hinstance),
            None,
        );
        let win = match win {
            Ok(w) if !w.0.is_null() => w,
            _ => {
                // fallback: native popup menu, same items/order
                log("menu: self-drawn menu creation failed, native fallback");
                if let Ok(menu) = CreatePopupMenu() {
                    for (i, name) in MENU_ITEMS.iter().enumerate() {
                        let w = wide(name);
                        let _ = AppendMenuW(menu, MF_STRING, ID_MENU_BASE + i, PCWSTR(w.as_ptr()));
                        if MENU_SEPS.contains(&i) {
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                        }
                    }
                    let _ = SetForegroundWindow(hwnd);
                    let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN,
                        btn_rc.left - 140, btn_rc.bottom, Some(0), hwnd, None);
                    let _ = DestroyMenu(menu);
                }
                return;
            }
        };
        // big rounded corners, same radius family as homepage cards
        let rgn = Gdi::CreateRoundRectRgn(0, 0, MENU_W + 1, h + 1, 36, 36);
        let _ = Gdi::SetWindowRgn(win, Some(rgn), true);
        MENU_WIN.with(|c| c.set(win.0 as isize));
        MENU_HOVER.with(|c| c.set(-1));
        let _ = ShowWindow(win, SW_SHOW);
        let _ = SetForegroundWindow(win);
        let _ = SetFocus(Some(win));
        log("menu: self-drawn rounded menu shown");
    }
}

fn menu_command(index: usize) {
    if [8usize, 9, 10, 12, 13].contains(&index) {
        let is_web = active_webview().map(|x| x.4 == TabKind::Web).unwrap_or(false);
        if !is_web {
            msg_box("先打开一个网页，再用这个功能。", MB_OK | MB_ICONINFORMATION);
            return;
        }
    }
    match index {
        0 => { set_msg("", false); open_panel("bookmarks"); }
        1 => { set_msg("", false); open_panel("history"); }
        2 => { set_msg("", false); open_panel("downloads"); }
        3 => { set_msg("", false); open_panel("adblock"); }
        4 => { set_msg("", false); open_panel("scripts"); }
        5 => { set_msg("", false); open_panel("passwords"); }
        6 => { set_msg("", false); open_panel("onetab"); }
        7 => v13::open_new_window(true),
        8 => {
            with_state_mut(|s| s.pending_reading = true);
            execute_in_active(
                "(function(){var el=document.querySelector('article')||document.querySelector('main')||document.body;\
                 var text=(el?el.innerText:'').replace(/\\n{3,}/g,'\\n\\n');\
                 window.chrome.webview.postMessage(JSON.stringify({action:'reading_content',title:document.title,text:text.slice(0,200000),url:location.href}));})();",
            );
        }
        9 => {
            with_state_mut(|s| s.pending_offline = true);
            execute_in_active(
                "(function(){window.chrome.webview.postMessage(JSON.stringify({action:'offline_content',title:document.title,html:'<!DOCTYPE html>\\n'+document.documentElement.outerHTML,url:location.href}));})();",
            );
        }
        10 => do_find(),
        11 => translate_active_page(),
        12 => {
            with_state_mut(|s| s.pending_pw_save = true);
            execute_in_active(
                "(function(){var pw=document.querySelector('input[type=password]');\
                 var inputs=[].slice.call(document.querySelectorAll('input'));\
                 var user=inputs.filter(function(i){return /text|email|tel|number/.test(i.type||'text');})[0];\
                 window.chrome.webview.postMessage(JSON.stringify({action:'pw_save_form',site:location.hostname,user:user?user.value:'',pass:pw?pw.value:''}));})();",
            );
        }
        13 => {
            let host = active_webview().map(|x| logic::host_of(&x.3)).unwrap_or_default();
            let entry = with_state(|s| {
                s.vault.iter()
                    .filter(|e| pw_site_matches(&e.site, &host))
                    .max_by_key(|e| e.last_used)
                    .cloned()
            }).flatten();
            match entry {
                Some(e) => {
                    let js = format!(
                        "(function(){{var u={},p={};var pw=document.querySelector('input[type=password]');\
                         var inputs=[].slice.call(document.querySelectorAll('input'));\
                         var user=inputs.filter(function(i){{return /text|email|tel|number/.test(i.type||'text')&&i.offsetParent!==null;}})[0];\
                         function set(el,val){{if(!el)return;el.focus();el.value=val;\
                         el.dispatchEvent(new Event('input',{{bubbles:true}}));el.dispatchEvent(new Event('change',{{bubbles:true}}));}}\
                         set(user,u);set(pw,p);}})();",
                        serde_json::to_string(&e.user).unwrap_or_default(),
                        serde_json::to_string(&e.pass).unwrap_or_default()
                    );
                    execute_in_active(&js);
                    pw_touch_last_used(&host, &e.user);
                }
                None => { msg_box("密码库里没有这个网站的账号。先在登录页填好后用「保存当前页密码」，或到密码库手动添加。", MB_OK | MB_ICONINFORMATION); }
            }
        }
        14 => set_zoom(1.25),
        15 => set_zoom(0.8),
        16 => set_zoom(0.0),
        17 => { set_msg("", false); open_panel("shortcuts"); }
        18 => { set_msg("", false); open_panel("settings"); }
        19 => { set_msg("", false); open_panel("about"); }
        _ => {}
    }
}

fn set_zoom(factor_mul: f64) {
    if let Some((id, _, controller, _, _)) = active_webview() {
        let zoom = with_state_mut(|s| {
            if let Some(t) = s.tabs.iter_mut().find(|t| t.id == id) {
                t.zoom = if factor_mul == 0.0 { 1.0 } else { (t.zoom * factor_mul).clamp(0.25, 5.0) };
                t.zoom
            } else { 1.0 }
        }).unwrap_or(1.0);
        unsafe { let _ = controller.SetZoomFactor(zoom); }
    }
}

fn do_find() {
    // Rounded theme input window (item 10), not JS prompt()/alert().
    let Some(q) = v13::show_input_prompt("页内查找", "输入要查找的文字（再次查找请再点菜单）")
    else { return };
    with_state_mut(|s| s.pending_find = true);
    let js = format!(
        "(function(){{var q={};var found=window.find(q);\
         window.chrome.webview.postMessage(JSON.stringify({{action:'find_result',q:q,found:!!found}}));}})();",
        serde_json::to_string(&q).unwrap_or_default()
    );
    execute_in_active(&js);
}

#[allow(dead_code)]
fn toggle_bookmark() {
    let Some((_, _, _, url, kind)) = active_webview() else { return };
    if kind != TabKind::Web || !url.starts_with("http") {
        msg_box("当前页不能收藏，先打开一个网页。", MB_OK | MB_ICONINFORMATION);
        return;
    }
    let title = with_state(|s| {
        s.tabs.get(s.active).map(|t| if t.title.is_empty() { url.clone() } else { t.title.clone() }).unwrap_or_default()
    }).unwrap_or_default();
    let added = with_state_mut(|s| {
        if s.store.bookmarks.iter().any(|b| b.url == url) {
            s.store.bookmarks.retain(|b| b.url != url);
            false
        } else {
            s.store.bookmarks.push(data::Bookmark { title, url: url.clone(), added: now_secs(), folder: String::new() });
            true
        }
    }).unwrap_or(false);
    save_store();
    sync_address_bar();
    log(&format!("bookmark {} {url}", if added { "added" } else { "removed" }));
}

fn navigate_from_edit() {
    let edit = with_state(|s| s.edit).unwrap_or_default();
    let mut buf = vec![0u16; 4096];
    let len = unsafe { GetWindowTextW(edit, &mut buf) };
    if len <= 0 {
        return;
    }
    let text = String::from_utf16_lossy(&buf[..len as usize]);
    navigate_active(&text);
}

fn handle_cmd(cmd: &str) {
    if let Some(text) = cmd.strip_prefix("translate_selection:") {
        translate_selection_text(text);
        return;
    }
    match cmd {
        "new_tab" => { let _ = create_tab(TabTarget::Home, true); }
        "close_tab" => {
            let idx = with_state(|s| s.active).unwrap_or(0);
            close_tab(idx);
        }
        "focus_addr" => {
            let edit = with_state(|s| s.edit).unwrap_or_default();
            unsafe {
                let _ = SetFocus(Some(edit));
                let _ = SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            }
        }
        "find" => do_find(),
        "reload" => {
            if let Some((_, wv, _, _, _)) = active_webview() {
                unsafe { let _ = wv.Reload(); }
            }
        }
        "bookmark" => v13::star_clicked(),
        "incognito" => v13::open_new_window(true),
        "new_window" => v13::open_new_window(false),
        "next_tab" | "prev_tab" => {
            let (active, count) = with_state(|s| {
                (s.active, s.tabs.iter().filter(|t| !t.split_pane).count())
            }).unwrap_or((0, 0));
            if count > 1 {
                let idxs: Vec<usize> = with_state(|s| {
                    s.tabs.iter().enumerate()
                        .filter(|(_, t)| !t.split_pane).map(|(i, _)| i).collect()
                }).unwrap_or_default();
                if let Some(pos) = idxs.iter().position(|&i| i == active) {
                    let next = if cmd == "next_tab" {
                        idxs[(pos + 1) % idxs.len()]
                    } else {
                        idxs[(pos + idxs.len() - 1) % idxs.len()]
                    };
                    activate_tab(next);
                }
            }
        }
        "zoom_in" => set_zoom(1.25),
        "zoom_out" => set_zoom(0.8),
        "zoom_reset" => set_zoom(0.0),
        "translate_page" => translate_active_page(),
        _ => {}
    }
}


// ---------- hover tooltips (toolbar + sidebar collapse) ----------
// Self-drawn tip window + cursor polling. The standard TOOLTIPS_CLASSW
// control silently failed to appear on the user's stripped Windows
// (InitCommonControlsEx was never called, creation failure was only
// logged), so the tip no longer depends on comctl32 at all: a 100ms
// timer checks which tracked button the cursor rests on and shows a
// small white bordered window below it after ~0.5s. InitCommonControlsEx
// is still called (dynamically, no static comctl32 import) and logged,
// for any other common-control class the shell may expect.
struct TipState {
    win: isize,
    main: isize,
    targets: Vec<(isize, String)>, // "@star" / "@collapse" = dynamic text
    hover: isize,
    since: Option<Instant>,
    shown_for: isize,
    text: String,
    // v1.2.0 sidebar tab tip: full title (marquee when too wide),
    // URL, and status line.
    is_tab: bool,
    tab_title: String,
    tab_url: String,
    tab_status: String,
    marquee: i32,
    title_w: i32,
    tip_w: i32,
}
thread_local! {
    static TIP: RefCell<TipState> = const { RefCell::new(TipState {
        win: 0, main: 0, targets: Vec::new(), hover: 0, since: None,
        shown_for: 0, text: String::new(),
        is_tab: false, tab_title: String::new(), tab_url: String::new(),
        tab_status: String::new(), marquee: 0, title_w: 0, tip_w: 0,
    }) };
    static COLLAPSE_BTN_HWND: Cell<isize> = const { Cell::new(0) };
}

fn init_common_controls() {
    unsafe {
        let dll = wide("comctl32.dll");
        let Ok(h) = LoadLibraryW(PCWSTR(dll.as_ptr())) else {
            log("tooltip: comctl32 load failed (self-drawn tip still active)");
            return;
        };
        let name = std::ffi::CString::new("InitCommonControlsEx").unwrap();
        let Some(proc_) = GetProcAddress(h, PCSTR(name.as_ptr() as *const u8)) else {
            log("tooltip: InitCommonControlsEx not found (self-drawn tip still active)");
            return;
        };
        #[repr(C)]
        struct InitCommonControlsEx { dw_size: u32, dw_icc: u32 }
        let init: unsafe extern "system" fn(*const InitCommonControlsEx) -> i32 =
            std::mem::transmute(proc_);
        // ICC_WIN95_CLASSES (0xFF) covers the tooltip class among others
        let icc = InitCommonControlsEx { dw_size: 8, dw_icc: 0x0000_00FF };
        let ok = init(&icc);
        log(&format!("tooltip: InitCommonControlsEx ok={ok}"));
    }
}

extern "system" fn tip_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEACTIVATE => LRESULT(3), // MA_NOACTIVATE: never steal focus/clicks
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let brush = Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF));
                let _ = Gdi::FillRect(hdc, &rc, brush);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
                let pen = Gdi::CreatePen(Gdi::PS_SOLID, 1, rgb(0xC9, 0xD3, 0xE2));
                let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                let old_b = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_BRUSH));
                let _ = Gdi::Rectangle(hdc, rc.left, rc.top, rc.right, rc.bottom);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
                let (is_tab, text, tab_title, tab_url, tab_status, marquee) = TIP.with(|t| {
                    t.try_borrow()
                        .map(|t| (t.is_tab, t.text.clone(), t.tab_title.clone(),
                                  t.tab_url.clone(), t.tab_status.clone(), t.marquee))
                        .unwrap_or((false, String::new(), String::new(),
                                    String::new(), String::new(), 0))
                });
                let _ = Gdi::SetBkMode(hdc, Gdi::TRANSPARENT);
                if is_tab {
                    // line 1: full title, scrolling (marquee) if too wide
                    let font = ui_font(13, true);
                    let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
                    let _ = Gdi::SetTextColor(hdc, rgb(0x1C, 0x23, 0x30));
                    let saved = Gdi::SaveDC(hdc);
                    let _ = Gdi::IntersectClipRect(hdc, rc.left + 1, rc.top + 1, rc.right - 1, rc.bottom - 1);
                    let mut buf: Vec<u16> = tab_title.encode_utf16().collect();
                    let mut trc = RECT {
                        left: rc.left + 10 - marquee, top: rc.top + 5,
                        right: rc.left + 10 - marquee + 4000, bottom: rc.top + 27,
                    };
                    let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                        Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    let _ = Gdi::RestoreDC(hdc, saved);
                    let _ = Gdi::SelectObject(hdc, old_f);
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
                    // line 2: URL, line 3: status
                    let font = ui_font(12, false);
                    let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
                    let _ = Gdi::SetTextColor(hdc, rgb(0x4A, 0x54, 0x68));
                    let mut buf: Vec<u16> = tab_url.encode_utf16().collect();
                    let mut trc = RECT {
                        left: rc.left + 10, top: rc.top + 27,
                        right: rc.right - 8, bottom: rc.top + 47,
                    };
                    let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                        Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    let _ = Gdi::SetTextColor(hdc, rgb(0x2F, 0x7D, 0xE1));
                    let mut buf: Vec<u16> = tab_status.encode_utf16().collect();
                    let mut trc = RECT {
                        left: rc.left + 10, top: rc.top + 47,
                        right: rc.right - 8, bottom: rc.bottom - 3,
                    };
                    let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                        Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    let _ = Gdi::SelectObject(hdc, old_f);
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
                } else {
                    let mut buf: Vec<u16> = text.encode_utf16().collect();
                    let font = ui_font(12, false);
                    let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
                    let _ = Gdi::SetTextColor(hdc, rgb(0x1C, 0x23, 0x30));
                    let mut trc = rc;
                    let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                        Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    let _ = Gdi::SelectObject(hdc, old_f);
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
                }
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn create_tooltips() {
    let Some((hwnd, back, forward, reload, home_btn, split_btn, onetab_btn, star, dl_btn,
              incognito_btn, site_btn, menu_btn, collapse_btn)) =
        with_state(|s| (
            s.hwnd, s.back, s.forward, s.reload, s.home_btn, s.split_btn, s.onetab_btn,
            s.star, s.dl_btn, s.incognito_btn, s.site_btn, s.menu_btn, s.collapse_btn,
        ))
    else { return };
    init_common_controls();
    let class_name = wide("MedianTipWnd");
    let hinstance = unsafe { GetModuleHandleW(None) }.map(|h| HINSTANCE(h.0)).unwrap_or_default();
    let wc = WNDCLASSW {
        lpfnWndProc: Some(tip_wnd_proc),
        hInstance: hinstance,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        hbrBackground: unsafe { Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)) },
        ..Default::default()
    };
    let atom = unsafe { RegisterClassW(&wc) };
    let win = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0, 0, 10, 10,
            Some(hwnd),
            None,
            Some(hinstance),
            None,
        )
    };
    let win = match win {
        Ok(h) if !h.0.is_null() => h,
        _ => {
            log(&format!("tooltip: tip window creation failed atom={atom} err={}",
                unsafe { GetLastError().0 }));
            return;
        }
    };
    let targets: Vec<(isize, String)> = [
        (back, "后退"), (forward, "前进"), (reload, "刷新"), (home_btn, "主页"),
        (split_btn, "分屏"), (onetab_btn, "收起标签到 OneTab"), (star, "@star"),
        (dl_btn, "下载中心"), (incognito_btn, "无痕窗口 Ctrl+Shift+N"),
        (site_btn, "查看网站信息"),
        (menu_btn, "主菜单"), (collapse_btn, "@collapse"),
    ].iter().map(|(h, t)| (h.0 as isize, t.to_string())).collect();
    COLLAPSE_BTN_HWND.with(|c| c.set(collapse_btn.0 as isize));
    TIP.with(|t| {
        if let Ok(mut t) = t.try_borrow_mut() {
            t.win = win.0 as isize;
            t.main = hwnd.0 as isize;
            t.targets = targets;
        }
    });
    unsafe { let _ = SetTimer(Some(hwnd), TIMER_TOOLTIP, 100, None); }
    log("tooltip: self-drawn tip ready");
}

fn tip_hide() {
    let win = TIP.with(|t| t.try_borrow().map(|t| t.win).unwrap_or(0));
    TIP.with(|t| {
        if let Ok(mut t) = t.try_borrow_mut() {
            t.shown_for = 0;
            t.is_tab = false;
            t.marquee = 0;
        }
    });
    if win != 0 {
        unsafe { let _ = ShowWindow(HWND(win as *mut _), SW_HIDE); }
    }
}

fn tip_text_for(raw: &str) -> String {
    match raw {
        "@star" => if BOOKMARKED.with(|b| b.get()) { "编辑收藏".into() } else { "收藏此页".into() },
        "@collapse" => if sidebar_icon_mode() { "展开侧栏".into() } else { "折叠侧栏".into() },
        other => other.to_string(),
    }
}

fn tip_text_width(win: isize, text: &str, px: i32, bold: bool) -> i32 {
    unsafe {
        let hdc = Gdi::GetDC(Some(HWND(win as *mut _)));
        if hdc.0.is_null() {
            return text.chars().count() as i32 * px;
        }
        let font = ui_font(px, bold);
        let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
        let buf: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        let _ = Gdi::GetTextExtentPoint32W(hdc, &buf, &mut size);
        let _ = Gdi::SelectObject(hdc, old_f);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
        let _ = Gdi::ReleaseDC(Some(HWND(win as *mut _)), hdc);
        size.cx
    }
}

fn tip_tick() {
    // snapshot state without holding the borrow across Win32 calls
    let (win, main, targets, hover, since, shown_for) = TIP.with(|t| {
        t.try_borrow().map(|t| (t.win, t.main, t.targets.clone(), t.hover, t.since, t.shown_for))
            .unwrap_or((0, 0, Vec::new(), 0, None, 0))
    });
    if win == 0 || main == 0 {
        return;
    }
    // sidebar tab buttons + their full title/url/status (v1.2.0)
    let tab_targets: Vec<(isize, String, String, String)> = with_state(|s| {
        s.tab_btns.iter().filter_map(|(idx, btn, _)| {
            let t = s.tabs.get(*idx)?;
            let title = if t.title.is_empty() { "新标签".to_string() } else { t.title.clone() };
            let url = match &t.kind {
                TabKind::Web => t.url.clone(),
                TabKind::Home => "主页".to_string(),
                TabKind::Panel(k) => panel_title(k).to_string(),
                TabKind::Reading => "阅读模式".to_string(),
            };
            let mut parts: Vec<&str> = Vec::new();
            if *idx == s.active {
                parts.push("当前页");
            }
            if t.suspended {
                parts.push("已挂起（省内存）");
            }
            if s.split_id.is_some() && *idx == s.active {
                parts.push("分屏中");
            }
            if parts.is_empty() {
                parts.push("后台标签");
            }
            Some((btn.0 as isize, title, url, parts.join(" · ")))
        }).collect()
    }).unwrap_or_default();
    unsafe {
        // only while our window is foreground and the cursor is on a button
        let fg = GetForegroundWindow();
        let mut pt = POINT::default();
        // caption overlay / tip / menu are owned popups: hovering
        // still counts while one of them is foreground (bug 5)
        let fg_ok = fg.0 as isize == main
            || GetWindow(fg, GW_OWNER).map(|o| o.0 as isize).unwrap_or(0) == main;
        if !fg_ok || GetCursorPos(&mut pt).is_err() {
            if shown_for != 0 { tip_hide(); }
            TIP.with(|t| { if let Ok(mut t) = t.try_borrow_mut() { t.hover = 0; t.since = None; } });
            return;
        }
        let mut hit: isize = 0;
        let mut hit_rc = RECT::default();
        let mut hit_raw = String::new();
        let mut hit_tab: Option<(String, String, String)> = None;
        for (btn, raw) in &targets {
            let bh = HWND(*btn as *mut _);
            if !IsWindowVisible(bh).as_bool() {
                continue;
            }
            let mut rc = RECT::default();
            if GetWindowRect(bh, &mut rc).is_ok()
                && pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
            {
                hit = *btn;
                hit_rc = rc;
                hit_raw = raw.clone();
                break;
            }
        }
        if hit == 0 {
            for (btn, title, url, status) in &tab_targets {
                let bh = HWND(*btn as *mut _);
                if !IsWindowVisible(bh).as_bool() {
                    continue;
                }
                let mut rc = RECT::default();
                if GetWindowRect(bh, &mut rc).is_ok()
                    && pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
                {
                    hit = *btn;
                    hit_rc = rc;
                    hit_tab = Some((title.clone(), url.clone(), status.clone()));
                    break;
                }
            }
        }
        if hit == 0 {
            if shown_for != 0 { tip_hide(); }
            TIP.with(|t| { if let Ok(mut t) = t.try_borrow_mut() { t.hover = 0; t.since = None; } });
            return;
        }
        if hit != hover {
            if shown_for != 0 { tip_hide(); }
            TIP.with(|t| { if let Ok(mut t) = t.try_borrow_mut() {
                t.hover = hit; t.since = Some(Instant::now());
            } });
            return;
        }
        let rested = since.map(|s| s.elapsed() >= Duration::from_millis(350)).unwrap_or(false);
        if !rested {
            return;
        }
        if shown_for == hit {
            // marquee: scroll an over-wide tab title, then loop
            let advance = TIP.with(|t| {
                t.try_borrow_mut().ok().and_then(|mut t| {
                    if t.is_tab && t.title_w > t.tip_w - 20 {
                        t.marquee += 3;
                        if t.marquee > t.title_w - (t.tip_w - 20) + 36 {
                            t.marquee = 0;
                        }
                        Some(())
                    } else {
                        None
                    }
                })
            });
            if advance.is_some() {
                let _ = Gdi::InvalidateRect(Some(HWND(win as *mut _)), None, false);
            }
            return;
        }
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        if let Some((title, url, status)) = hit_tab {
            // tab tip: right of the sidebar button, three lines
            let title_w = tip_text_width(win, &title, 13, true);
            let url_w = tip_text_width(win, &url, 12, false);
            let w = (title_w.max(url_w) + 24).clamp(240, 300);
            let h = 70;
            let mut x = hit_rc.right + 10;
            if x + w > screen_w {
                x = (hit_rc.left - w - 10).max(2);
            }
            let y = hit_rc.top.clamp(2, (screen_h - h - 2).max(2));
            TIP.with(|t| { if let Ok(mut t) = t.try_borrow_mut() {
                t.is_tab = true;
                t.tab_title = title;
                t.tab_url = url;
                t.tab_status = status;
                t.marquee = 0;
                t.title_w = title_w;
                t.tip_w = w;
                t.shown_for = hit;
            } });
            let _ = SetWindowPos(HWND(win as *mut _), Some(HWND_TOPMOST), x, y, w, h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = Gdi::InvalidateRect(Some(HWND(win as *mut _)), None, true);
            return;
        }
        // toolbar tip: below the button (above it if that would leave the screen)
        let text = tip_text_for(&hit_raw);
        let w = tip_text_width(win, &text, 12, false) + 20;
        let h = 26;
        let mut x = (hit_rc.left + hit_rc.right) / 2 - w / 2;
        x = x.clamp(2, (screen_w - w - 2).max(2));
        let mut y = hit_rc.bottom + 6;
        if y + h > screen_h {
            y = hit_rc.top - h - 6;
        }
        TIP.with(|t| { if let Ok(mut t) = t.try_borrow_mut() {
            t.is_tab = false;
            t.text = text;
            t.shown_for = hit;
        } });
        let _ = SetWindowPos(HWND(win as *mut _), Some(HWND_TOPMOST), x, y, w, h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = Gdi::InvalidateRect(Some(HWND(win as *mut _)), None, true);
    }
}

fn update_collapse_tooltip(_collapsed: bool) {
    // text is resolved dynamically in tip_text_for; just drop a stale tip
    tip_hide();
}

// ---------- window proc ----------
extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_SIZE => {
                layout();
                // caption overlay follows resize/maximize/restore
                // and hides on minimize (item 12)
                v13::sync_caption_overlay();
                LRESULT(0)
            }
            WM_WINDOWPOSCHANGED => {
                let result = DefWindowProcW(hwnd, msg, wparam, lparam);
                // caption overlay follows move/snap/maximize
                v13::sync_caption_overlay();
                result
            }
            WM_NCACTIVATE => {
                v13::set_caption_active(wparam.0 != 0);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED | WM_SETTINGCHANGE => {
                let result = DefWindowProcW(hwnd, msg, wparam, lparam);
                v13::refresh_caption_overlay();
                v13::sync_caption_overlay();
                result
            }
            WM_ERASEBKGND => {
                paint_chrome(hwnd, Gdi::HDC(wparam.0 as *mut _));
                LRESULT(1)
            }
            WM_DRAWITEM => {
                let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
                draw_item(dis);
                LRESULT(1)
            }
            WM_CTLCOLOREDIT => {
                let hdc = Gdi::HDC(wparam.0 as *mut _);
                let focused = EDIT_FOCUS.with(|c| c.get());
                let dark = PRIVATE_MODE.with(|c| c.get());
                let bg = if dark {
                    logic::incognito_palette(theme_primary()).2
                } else if focused { (0xFF, 0xFF, 0xFF) } else { COL_CAPSULE };
                let tc = chrome_text();
                let _ = Gdi::SetTextColor(hdc, rgb(tc.0, tc.1, tc.2));
                let _ = Gdi::SetBkColor(hdc, rgb(bg.0, bg.1, bg.2));
                // leaked brushes: two process-lifetime colors
                thread_local! {
                    static BRUSHES: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
                }
                let (mut b_norm, mut b_focus) = BRUSHES.with(|c| c.get());
                if b_norm == 0 {
                    b_norm = Gdi::CreateSolidBrush(rgb(bg.0, bg.1, bg.2)).0 as isize;
                    b_focus = Gdi::CreateSolidBrush(rgb(bg.0, bg.1, bg.2)).0 as isize;
                    BRUSHES.with(|c| c.set((b_norm, b_focus)));
                }
                LRESULT(if focused { b_focus } else { b_norm })
            }
            WM_LBUTTONDBLCLK => {
                // double-click the sidebar edge: back to default 170px
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let sw = sidebar_w();
                if x >= sw - 6 && x <= sw + 2 {
                    SIDEBAR_DRAG.with(|c| c.set(false));
                    SIDEBAR_COLLAPSED.with(|c| c.set(false));
                    SIDEBAR_WIDTH.with(|c| c.set(170));
                    with_state_mut(|s| {
                        s.store.settings.sidebar_width = 170;
                        s.store.settings.sidebar_collapsed = false;
                    });
                    save_store();
                    layout();
                    refresh_tab_buttons();
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                // sidebar right-edge 6px drag strip (v1.2.0)
                let sw = sidebar_w();
                if x >= sw - 6 && x <= sw + 2 {
                    SIDEBAR_DRAG.with(|c| c.set(true));
                    let _ = SetCapture(hwnd);
                    return LRESULT(0);
                }
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let (_, _, divider_x, _, _, _) = split_geometry(rc.right);
                if divider_x >= 0 && y >= CHROME_H && (x - divider_x - 3).abs() <= 6 {
                    thread_local! {
                        static LAST_DIVIDER_CLICK: Cell<Option<Instant>> = const { Cell::new(None) };
                    }
                    let now = Instant::now();
                    let dbl = LAST_DIVIDER_CLICK.with(|c| {
                        let prev = c.get();
                        c.set(Some(now));
                        prev.map(|t| now.duration_since(t) < Duration::from_millis(400)).unwrap_or(false)
                    });
                    if dbl {
                        with_state_mut(|s| s.split_ratio = 0.5);
                        layout();
                    } else {
                        with_state_mut(|s| s.drag_divider = true);
                        let _ = SetCapture(hwnd);
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                if SIDEBAR_DRAG.with(|c| c.get()) {
                    // live drag: clamp 52..420, <=64 becomes icon mode;
                    // dragging a collapsed sidebar wide re-expands it.
                    // No STATE borrow is held across layout()/Win32 calls.
                    let w = logic::sidebar_width_clamp(x);
                    if SIDEBAR_COLLAPSED.with(|c| c.get()) && w > 64 {
                        SIDEBAR_COLLAPSED.with(|c| c.set(false));
                    }
                    SIDEBAR_WIDTH.with(|c| c.set(w));
                    layout();
                    return LRESULT(0);
                }
                // resize cursor over the sidebar edge strip
                let sw = sidebar_w();
                if x >= sw - 6 && x <= sw + 2 {
                    if let Ok(cur) = LoadCursorW(None, IDC_SIZEWE) {
                        let _ = SetCursor(Some(cur));
                    }
                    return LRESULT(0);
                }
                let dragging = with_state(|s| s.drag_divider).unwrap_or(false);
                if dragging {
                    let x = (lparam.0 & 0xffff) as i16 as i32;
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let sw = sidebar_w();
                    let content_w = (rc.right - sw).max(1) as f64;
                    let ratio = logic::split_ratio_clamp((x - sw) as f64 / content_w);
                    with_state_mut(|s| s.split_ratio = ratio);
                    layout();
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONUP => {
                if SIDEBAR_DRAG.with(|c| c.get()) {
                    SIDEBAR_DRAG.with(|c| c.set(false));
                    let _ = ReleaseCapture();
                    // persist width (+ collapsed flag if drag re-expanded)
                    let w = SIDEBAR_WIDTH.with(|c| c.get());
                    let collapsed = SIDEBAR_COLLAPSED.with(|c| c.get());
                    with_state_mut(|s| {
                        s.store.settings.sidebar_width = logic::sidebar_width_clamp(w);
                        s.store.settings.sidebar_collapsed = collapsed;
                    });
                    save_store();
                    refresh_tab_buttons();
                    return LRESULT(0);
                }
                if with_state(|s| s.drag_divider).unwrap_or(false) {
                    with_state_mut(|s| s.drag_divider = false);
                    let _ = ReleaseCapture();
                    save_last_tabs(); // persist split ratio
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xffff;
                let notify = (wparam.0 >> 16) & 0xffff;
                if notify != 0 {
                    // EN_CHANGE etc.: ignore (reentrant during child creation)
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }
                match id {
                    ID_BACK => {
                        if let Some((_, wv, _, _, _)) = active_webview() { let _ = wv.GoBack(); }
                    }
                    ID_FORWARD => {
                        if let Some((_, wv, _, _, _)) = active_webview() { let _ = wv.GoForward(); }
                    }
                    ID_RELOAD => {
                        if let Some((_, wv, _, _, _)) = active_webview() { let _ = wv.Reload(); }
                    }
                    ID_HOME => open_panel("home"),
                    ID_STAR => v13::star_clicked(),
                    ID_INCOGNITO => v13::open_new_window(true),
                    ID_SITEINFO => v13::site_info_clicked(),
                    ID_DL => { set_msg("", false); open_panel("downloads"); }
                    ID_MENU => show_main_menu(),
                    ID_SPLIT => toggle_split(),
                    ID_ONETAB => collect_onetab(),
                    ID_COLLAPSE => {
                        if sidebar_icon_mode() {
                            // expand: uncollapse, and if the stored width
                            // is icon-narrow restore the default 170
                            SIDEBAR_COLLAPSED.with(|b| b.set(false));
                            if logic::sidebar_is_icon(SIDEBAR_WIDTH.with(|c| c.get())) {
                                SIDEBAR_WIDTH.with(|c| c.set(170));
                            }
                        } else {
                            SIDEBAR_COLLAPSED.with(|b| b.set(true));
                        }
                        let collapsed = SIDEBAR_COLLAPSED.with(|b| b.get());
                        let w = SIDEBAR_WIDTH.with(|c| c.get());
                        with_state_mut(|s| {
                            s.store.settings.sidebar_collapsed = collapsed;
                            s.store.settings.sidebar_width = logic::sidebar_width_clamp(w);
                        });
                        save_store();
                        update_collapse_tooltip(collapsed);
                        layout();
                        refresh_tab_buttons();
                    }
                    ID_PANE_L => {
                        with_state_mut(|s| s.focus_right = false);
                        sync_address_bar();
                    }
                    ID_PANE_R => {
                        with_state_mut(|s| s.focus_right = true);
                        sync_address_bar();
                    }
                    ID_PANE_CLOSE_L => close_pane(false),
                    ID_PANE_CLOSE_R => close_pane(true),
                    ID_PLUS => { let _ = create_tab(TabTarget::Home, true); }
                    _ if (ID_TAB_BASE..ID_TAB_BASE + 200).contains(&id) => {
                        activate_tab(id - ID_TAB_BASE);
                    }
                    _ if (ID_CLOSE_BASE..ID_CLOSE_BASE + 200).contains(&id) => {
                        close_tab(id - ID_CLOSE_BASE);
                    }
                    _ if (ID_MENU_BASE..ID_MENU_BASE + MENU_ITEMS.len()).contains(&id) => {
                        menu_command(id - ID_MENU_BASE);
                    }
                    _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
                }
                LRESULT(0)
            }
            WM_APP_ACTION => {
                let boxed = Box::from_raw(wparam.0 as *mut (u64, String, String));
                let (tab_id, source, text) = *boxed;
                handle_action(tab_id, source, text);
                LRESULT(0)
            }
            WM_APP_NEW_TAB => {
                let boxed = Box::from_raw(wparam.0 as *mut String);
                let _ = create_tab(TabTarget::Url(*boxed), true);
                LRESULT(0)
            }
            WM_APP_NET => {
                let boxed = Box::from_raw(wparam.0 as *mut NetDone);
                handle_net_done(*boxed);
                LRESULT(0)
            }
            WM_APP_SPLIT_OPEN => {
                let boxed = Box::from_raw(wparam.0 as *mut (u64, String));
                open_in_other_side(&boxed.1, boxed.0);
                LRESULT(0)
            }
            WM_APP_CMD => {
                let boxed = Box::from_raw(wparam.0 as *mut String);
                handle_cmd(&boxed);
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_SUSPEND {
                    check_suspend();
                    check_auto_sync();
                } else if wparam.0 == TIMER_TOOLTIP {
                    tip_tick();
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                save_last_tabs();
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                log("window destroyed");
                let (controllers, private, data_dir) = with_state_mut(|s| {
                    let cs: Vec<_> = s.tabs.drain(..).map(|t| t.controller).collect();
                    (cs, s.private, s.data_dir.clone())
                }).unwrap_or((Vec::new(), false, PathBuf::new()));
                for c in controllers {
                    let _ = c.Close();
                }
                if !private
                    && with_state(|s| s.store.settings.perf_clear_cache_on_exit).unwrap_or(false)
                {
                    clear_webview_cache();
                }
                if private && !data_dir.as_os_str().is_empty() {
                    // delete the whole incognito profile (history/
                    // cookies/cache); retry briefly while WebView2
                    // releases file handles after controller close
                    let mut cleaned = false;
                    for _ in 0..10 {
                        if std::fs::remove_dir_all(&data_dir).is_ok() || !data_dir.exists() {
                            cleaned = true;
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    log(&format!("incognito data cleaned={cleaned}"));
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

// ---------- main ----------
fn main() {
    // Crash-dialog child process: show the rounded dialog in a
    // clean process and exit (see crash_dialog).
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--median-crash-dialog") {
        let text = args.get(pos + 1).cloned().unwrap_or_default();
        let store = Store::load(&data::system_data_dir());
        if let Some(c) = logic::parse_hex_color(&store.settings.theme_color) {
            THEME_PRIMARY.with(|t| t.set(c));
        }
        pages::set_theme(&store.settings.theme_color);
        let lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        v13::show_prompt("Median Browser", 6, lines, vec!["确定".to_string()]);
        return;
    }
    install_diagnostics();
    cleanup_update_leftovers();
    let private = std::env::args().any(|a| a == "--private");
    PRIVATE_MODE.with(|c| c.set(private));
    // URL passed by the system when set as default browser (v1.3.0)
    let initial_url = std::env::args().skip(1)
        .find(|a| a.starts_with("http://") || a.starts_with("https://"));
    let co_hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    log(&format!("com: CoInitializeEx hr=0x{:08X} private={private}", co_hr.0 as u32));

    let class_name = wide("MedianBrowser");
    let title = wide(&logic::window_title("", VERSION, private));
    let hinstance = unsafe { GetModuleHandleW(None) }.map(|h| HINSTANCE(h.0)).unwrap_or_default();
    // official Median icon from exe resources (id 1, see app.rc)
    let app_icon = unsafe { LoadIconW(Some(hinstance), PCWSTR(1 as *const u16)) }.unwrap_or_default();
    let wc = WNDCLASSW {
        style: WNDCLASS_STYLES(0x0008), // CS_DBLCLKS (sidebar edge double-click)
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        hIcon: app_icon,
        hbrBackground: unsafe { Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)) },
        ..Default::default()
    };
    let atom = unsafe { RegisterClassW(&wc) };
    log(&format!("window: RegisterClass atom={atom}"));
    if atom == 0 {
        fail("注册窗口类", unsafe { GetLastError().0 as i32 });
        return;
    }
    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT, CW_USEDEFAULT, 1180, 800,
            None, None, Some(hinstance), None,
        )
    } {
        Ok(h) if !h.0.is_null() => h,
        Ok(_) => { fail("创建主窗口", E_FAIL.0); return; }
        Err(e) => { fail("创建主窗口", e.code().0); return; }
    };
    log("window: created");
    unsafe {
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(app_icon.0 as isize)));
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(app_icon.0 as isize)));
    }

    // Children first into locals, no STATE borrow held (reentrancy lesson).
    let back = create_child(hwnd, "BUTTON", "←", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_BACK);
    let forward = create_child(hwnd, "BUTTON", "→", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_FORWARD);
    let reload = create_child(hwnd, "BUTTON", "↻", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_RELOAD);
    let home_btn = create_child(hwnd, "BUTTON", "⌂", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_HOME);
    let edit = create_child(hwnd, "EDIT", "", WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32), ID_EDIT);
    let star = create_child(hwnd, "BUTTON", "", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_STAR);
    let dl_btn = create_child(hwnd, "BUTTON", "⬇", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_DL);
    let incognito_btn = create_child(hwnd, "BUTTON", "", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_INCOGNITO);
    let site_btn = create_child(hwnd, "BUTTON", "", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_SITEINFO);
    let bm_bar = v13::create_bookmark_bar(hwnd);
    let menu_btn = create_child(hwnd, "BUTTON", "", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_MENU);
    let plus_btn = create_child(hwnd, "BUTTON", "＋", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_PLUS);
    let split_btn = create_child(hwnd, "BUTTON", "▦", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_SPLIT);
    let onetab_btn = create_child(hwnd, "BUTTON", "OneTab", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_ONETAB);
    let collapse_btn = create_child(hwnd, "BUTTON", "收起侧栏", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_COLLAPSE);
    let pane_l = create_child(hwnd, "BUTTON", "", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_PANE_L);
    let pane_r = create_child(hwnd, "BUTTON", "", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_PANE_R);
    let pane_close_l = create_child(hwnd, "BUTTON", "×", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_PANE_CLOSE_L);
    let pane_close_r = create_child(hwnd, "BUTTON", "×", WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), ID_PANE_CLOSE_R);
    unsafe {
        let _ = ShowWindow(pane_l, SW_HIDE);
        let _ = ShowWindow(pane_r, SW_HIDE);
        let _ = ShowWindow(pane_close_l, SW_HIDE);
        let _ = ShowWindow(pane_close_r, SW_HIDE);
    }
    log("window: toolbar children created");

    let (data_dir, migrate_note) = data::data_dir(private);
    if let Some(note) = migrate_note { log(&note); }
    let mut store = if private { Store::default() } else { Store::load(&data_dir) };
    if private {
        // Incognito follows the normal window's theme color (dark
        // variant) and gesture setting, read-only: nothing is loaded
        // into or saved from the incognito store itself.
        let normal = Store::load(&data::system_data_dir());
        store.settings.theme_color = normal.settings.theme_color;
        store.settings.mouse_gestures = normal.settings.mouse_gestures;
    }
    SIDEBAR_COLLAPSED.with(|b| b.set(store.settings.sidebar_collapsed));
    SIDEBAR_WIDTH.with(|c| c.set(logic::sidebar_width_clamp(store.settings.sidebar_width)));
    if let Some(c) = logic::parse_hex_color(&store.settings.theme_color) {
        THEME_PRIMARY.with(|t| t.set(c));
    }
    pages::set_theme(&store.settings.theme_color);
    pages::set_private(private);
    log(&format!("data: dir={} bookmarks={} scripts={}", data_dir.display(), store.bookmarks.len(), store.scripts.len()));
    STATE.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            *s = Some(State {
                hwnd, back, forward, reload, home_btn, edit, star, dl_btn,
                incognito_btn, site_btn, bm_bar, menu_btn, plus_btn,
                split_btn, onetab_btn, collapse_btn, pane_l, pane_r, pane_close_l, pane_close_r,
                split_id: None, split_ratio: 0.5, focus_right: false, drag_divider: false,
                pending_same_tab: None,
                tab_btns: Vec::new(),
                env: None,
                tabs: Vec::new(),
                active: 0,
                next_tab_id: 1,
                store,
                data_dir,
                private,
                rules: AdRules::default(),
                builtin_count: 0,
                download_ops: HashMap::new(),
                vault: Vec::new(),
                vault_locked: false,
                last_msg: String::new(),
                last_msg_err: false,
                pending_pw_save: false,
                pending_reading: false,
                pending_offline: false,
                pending_find: false,
                pending_translate: None,
                last_dl_refresh: Instant::now(),
                download_tab: HashMap::new(),
                update_info: None,
                update_busy: String::new(),
                update_progress_pct: 0,
                update_progress_line: String::new(),
                sync_dirty_since: None,
                sync_busy: false,
                sync_last_attempt: None,
                cloud_expanded: false,
                cloud_loaded: false,
                cloud_busy: false,
                cloud_backups: Vec::new(),
            });
        }
    });
    load_subscription_rules();
    rebuild_rules();
    vault_load();
    create_tooltips();
    layout();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = Gdi::UpdateWindow(hwnd);
    }
    log("window: shown");
    // self-drawn caption: left title + right version pill (item 12);
    // created after the window is shown so caption geometry is real
    v13::create_caption_overlay(hwnd);
    if !private {
        // make Median Browser selectable in system default-apps
        v13::register_browser_candidate();
    }

    if !ensure_runtime() {
        log("exit: runtime unavailable");
        unsafe { let _ = DestroyWindow(hwnd); }
        return;
    }
    let env = match create_environment() {
        Ok(env) => env,
        Err((step, code)) => {
            fail(&step, code);
            unsafe { let _ = DestroyWindow(hwnd); }
            return;
        }
    };
    with_state_mut(|s| s.env = Some(env));
    log("webview: environment created");
    // Performance preheat: warm DNS/TLS to the search + translation
    // endpoints in the background so first use is not a cold connect.
    if with_state(|s| s.store.settings.perf_preheat).unwrap_or(true) {
        std::thread::spawn(|| {
            for url in ["https://www.baidu.com/", "https://cn.bing.com/translator"] {
                let _ = net::http_request("HEAD", url, &[], &[]);
            }
        });
        log("perf: preheat thread started");
    }
    // background-tab suspension check every 30 seconds
    unsafe { let _ = SetTimer(Some(hwnd), TIMER_SUSPEND, 30_000, None); }

    // initial tabs: v1.2.0 always restores the last session (tabs +
    // active + split) regardless of the old restore_tabs switch;
    // private windows never restore.
    let (last_tabs, homepage) = with_state(|s| {
        (s.store.last_tabs.clone(), s.store.settings.homepage.clone())
    }).unwrap_or((Vec::new(), "home".into()));
    let mut opened = false;
    if !private && !last_tabs.is_empty() {
        let mut entries: Vec<String> = Vec::new();
        let (mut active_entry, mut split_entry, mut ratio, mut focus) =
            (0usize, String::new(), 0.5f64, false);
        for e in &last_tabs {
            if let Some(meta) = e.strip_prefix("meta:") {
                // split=<entry> is last and may itself contain ';'
                let (head, split_part) = match meta.split_once(";split=") {
                    Some((h, sp)) => (h, Some(sp.to_string())),
                    None => (meta, None),
                };
                if let Some(sp) = split_part {
                    split_entry = sp;
                }
                for part in head.split(';') {
                    if let Some(v) = part.strip_prefix("active=") {
                        active_entry = v.parse().unwrap_or(0);
                    } else if let Some(v) = part.strip_prefix("ratio=") {
                        ratio = logic::split_ratio_clamp(v.parse().unwrap_or(0.5));
                    } else if let Some(v) = part.strip_prefix("focus=") {
                        focus = v == "1";
                    }
                }
            } else if e.starts_with("http") || e == "home" || e.starts_with("panel:") {
                entries.push(e.clone());
            }
        }
        if !entries.is_empty() {
            SESSION_RESTORING.with(|c| c.set(true));
            let mut created_ids: Vec<u64> = Vec::new();
            for entry in entries.iter().take(30) {
                match create_tab(session_target(entry), false) {
                    Ok(id) => created_ids.push(id),
                    Err(e) => log(&format!("session: restore tab failed: {e}")),
                }
            }
            if !split_entry.is_empty() {
                match create_tab_ex(session_target(&split_entry), false, true) {
                    Ok(id) => {
                        with_state_mut(|s| {
                            s.split_id = Some(id);
                            s.split_ratio = ratio;
                            s.focus_right = focus;
                        });
                    }
                    Err(e) => log(&format!("session: restore split failed: {e}")),
                }
            }
            SESSION_RESTORING.with(|c| c.set(false));
            if !created_ids.is_empty() {
                opened = true;
                let active_id = created_ids
                    .get(active_entry.min(created_ids.len() - 1))
                    .copied()
                    .unwrap_or(created_ids[0]);
                activate_tab_by_id(active_id);
                with_state_mut(|s| s.focus_right = focus && s.split_id.is_some());
                layout();
                sync_address_bar();
                refresh_tab_buttons();
                save_last_tabs();
                log(&format!(
                    "session: restored {} tabs, active #{}, split={}",
                    created_ids.len(), active_entry, !split_entry.is_empty()
                ));
            }
        }
    }
    if !opened {
        let target = if homepage == "home" || homepage.is_empty() {
            TabTarget::Home
        } else {
            match logic::normalize_input(&homepage, "baidu") {
                Some(u) => TabTarget::Url(u),
                None => TabTarget::Home,
            }
        };
        if let Err(e) = create_tab(target, true) {
            fail("创建第一个标签", E_FAIL.0);
            log(&format!("first tab failed: {e}"));
            unsafe { let _ = DestroyWindow(hwnd); }
            return;
        }
    }
    if let Some(url) = initial_url {
        // opened via a link in another app (default browser)
        let _ = create_tab(TabTarget::Url(url), true);
    }
    log("tabs: initial opened");
    startup_auto_sync();
    v13::maybe_prompt_default_browser();
    unsafe { let _ = SetFocus(Some(edit)); }

    log("message loop: entered");
    let mut msg = MSG::default();
    loop {
        let r = unsafe { GetMessageW(&mut msg, None, 0, 0).0 };
        if r <= 0 {
            log(&format!("message loop: exit r={r}"));
            break;
        }
        if msg.message == WM_SYSKEYDOWN && msg.wParam.0 == 0x54 {
            translate_active_page();
            continue;
        }
        if msg.message == WM_KEYDOWN && msg.hwnd == edit && msg.wParam.0 == 0x0D {
            navigate_from_edit();
            continue;
        }
        // Ctrl shortcuts when focus is on native controls (webview focus
        // is handled by AcceleratorKeyPressed).
        if msg.message == WM_KEYDOWN && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 {
            let shift = unsafe { GetKeyState(0x10) } < 0;
            let cmd = match msg.wParam.0 {
                0x54 => Some("new_tab"),
                0x57 => Some("close_tab"),
                0x4E if shift => Some("incognito"),
                0x4E => Some("new_window"),
                0x09 if shift => Some("prev_tab"),
                0x09 => Some("next_tab"),
                0x4C => Some("focus_addr"),
                0x46 => Some("find"),
                0x52 => Some("reload"),
                0x44 => Some("bookmark"),
                0xBB | 0x6B => Some("zoom_in"),
                0xBD | 0x6D => Some("zoom_out"),
                0x30 => Some("zoom_reset"),
                _ => None,
            };
            if let Some(cmd) = cmd {
                handle_cmd(cmd);
                continue;
            }
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
