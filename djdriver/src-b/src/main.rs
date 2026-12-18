// Dj驱动备份1.0.2 B版 64位现代版
// Rust + 原生Win32界面, 无WebView2/.NET, 单文件, Win7-11(含精简)
#![windows_subsystem = "windows"]
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Mutex;
mod update;

type HWND = *mut core::ffi::c_void;
type HINSTANCE = *mut core::ffi::c_void;
type HMENU = *mut core::ffi::c_void;
type HDC = *mut core::ffi::c_void;
type HFONT = *mut core::ffi::c_void;
type HKEY = *mut core::ffi::c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type BOOL = i32;

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: *mut core::ffi::c_void,
    h_cursor: *mut core::ffi::c_void,
    hbr_background: *mut core::ffi::c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
struct Msg {
    hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM,
    time: u32, pt_x: i32, pt_y: i32,
}
#[repr(C)]
struct NmHdr { hwnd_from: HWND, id_from: usize, code: u32 }
#[repr(C)]
struct NmListView {
    hdr: NmHdr, i_item: i32, i_sub_item: i32, u_new_state: u32,
    u_old_state: u32, u_changed: u32, pt_x: i32, pt_y: i32, l_param: LPARAM,
}
#[repr(C)]
struct NmCustomDraw {
    hdr: NmHdr, dw_draw_stage: u32, hdc: HDC, rc: Rect,
    dw_item_spec: usize, u_item_state: u32, l_item_l_param: LPARAM,
}
#[repr(C)]
struct NmLvCustomDraw {
    nmcd: NmCustomDraw, clr_text: u32, clr_text_bk: u32,
    i_sub_item: i32, dw_item_type: u32, clr_face: u32, i_icon_effect: i32,
    i_icon_phase: i32, i_part_id: i32, i_state_id: i32,
    rc_text: Rect, u_align: u32,
}
#[repr(C)]
struct LvItemW {
    mask: u32, i_item: i32, i_sub_item: i32, state: u32, state_mask: u32,
    psz_text: *mut u16, cch_text_max: i32, i_image: i32, l_param: LPARAM,
    i_indent: i32, i_group_id: i32, c_columns: u32, pu_columns: *mut u32,
    pi_col_fmt: *mut i32, i_group: i32,
}
#[repr(C)]
struct LvColumnW {
    mask: u32, fmt: i32, cx: i32, psz_text: *mut u16, cch_text_max: i32,
    i_sub_item: i32, i_image: i32, i_order: i32, cx_min: i32, cx_default: i32, cx_ideal: i32,
}
#[repr(C)]
struct DrawItemStruct {
    ctl_type: u32, ctl_id: u32, item_id: u32, item_action: u32, item_state: u32,
    hwnd_item: HWND, hdc: HDC, rc_item: Rect, item_data: usize,
}
#[repr(C)]
struct PaintStruct {
    hdc: HDC, f_erase: BOOL, rc_paint: Rect, f_restore: BOOL, f_inc_update: BOOL,
    rgb_reserved: [u8; 32],
}
#[repr(C)]
struct InitCommonControlsEx { dw_size: u32, dw_icc: u32 }

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const WndClassW) -> u16;
    fn CreateWindowExW(ex: u32, cls: *const u16, name: *const u16, style: u32,
        x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HMENU,
        inst: HINSTANCE, param: *mut core::ffi::c_void) -> HWND;
    fn DefWindowProcW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    fn ShowWindow(h: HWND, cmd: i32) -> BOOL;
    fn UpdateWindow(h: HWND) -> BOOL;
    fn GetMessageW(m: *mut Msg, h: HWND, min: u32, max: u32) -> BOOL;
    fn TranslateMessage(m: *const Msg) -> BOOL;
    fn DispatchMessageW(m: *const Msg) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> BOOL;
    fn SendMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    fn SetWindowTextW(h: HWND, s: *const u16) -> BOOL;
    fn MoveWindow(h: HWND, x: i32, y: i32, w: i32, ht: i32, repaint: BOOL) -> BOOL;
    fn GetClientRect(h: HWND, r: *mut Rect) -> BOOL;
    fn GetDlgItem(h: HWND, id: i32) -> HWND;
    fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> *mut core::ffi::c_void;
    fn LoadIconW(inst: HINSTANCE, name: *const u16) -> *mut core::ffi::c_void;
    fn MessageBoxW(h: HWND, text: *const u16, cap: *const u16, ty: u32) -> i32;
    fn BeginPaint(h: HWND, ps: *mut PaintStruct) -> HDC;
    fn EndPaint(h: HWND, ps: *const PaintStruct) -> BOOL;
    fn FillRect(hdc: HDC, r: *const Rect, brush: *mut core::ffi::c_void) -> i32;
    fn DrawTextW(hdc: HDC, s: *const u16, n: i32, r: *mut Rect, fmt: u32) -> i32;
    fn DrawIconEx(hdc: HDC, x: i32, y: i32, icon: *mut core::ffi::c_void,
        w: i32, h: i32, step: u32, brush: *mut core::ffi::c_void, flags: u32) -> BOOL;
    fn InvalidateRect(h: HWND, r: *const Rect, erase: BOOL) -> BOOL;
    fn SetWindowLongPtrW(h: HWND, idx: i32, val: isize) -> isize;
    fn CallWindowProcW(prev: isize, h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    fn GetDlgCtrlID(h: HWND) -> i32;
    fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, ew: i32, eh: i32) -> *mut core::ffi::c_void;
    fn SetWindowRgn(h: HWND, rgn: *mut core::ffi::c_void, redraw: BOOL) -> i32;
    fn SetTimer(h: HWND, id: usize, elapse: u32, proc_: *mut core::ffi::c_void) -> usize;
    fn KillTimer(h: HWND, id: usize) -> BOOL;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, italic: u32,
        underline: u32, strike: u32, charset: u32, out_p: u32, clip_p: u32,
        quality: u32, pitch: u32, face: *const u16) -> HFONT;
    fn CreateSolidBrush(color: u32) -> *mut core::ffi::c_void;
    fn DeleteObject(o: *mut core::ffi::c_void) -> BOOL;
    fn SelectObject(hdc: HDC, o: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn GetStockObject(i: i32) -> *mut core::ffi::c_void;
    fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, ew: i32, eh: i32) -> BOOL;
    fn CreatePen(style: i32, w: i32, color: u32) -> *mut core::ffi::c_void;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, pt: *mut core::ffi::c_void) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> *mut core::ffi::c_void;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bpp: u32, bits: *const u8) -> *mut core::ffi::c_void;
    fn GetDC(h: HWND) -> HDC;
    fn ReleaseDC(h: HWND, hdc: HDC) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
    fn GetProcAddress(m: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
    fn FreeLibrary(m: *mut core::ffi::c_void) -> BOOL;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(k: HKEY, sub: *const u16, opt: u32, sam: u32, out: *mut HKEY) -> i32;
    fn RegEnumKeyExW(k: HKEY, idx: u32, name: *mut u16, len: *mut u32,
        res: *mut u32, cls: *mut u16, cls_len: *mut u32, time: *mut u64) -> i32;
    fn RegQueryValueExW(k: HKEY, name: *const u16, res: *mut u32, ty: *mut u32,
        data: *mut u8, len: *mut u32) -> i32;
    fn RegCloseKey(k: HKEY) -> i32;
}
#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(icc: *const InitCommonControlsEx) -> BOOL;
    fn ImageList_Create(cx: i32, cy: i32, flags: u32, initial: i32, grow: i32) -> *mut core::ffi::c_void;
    fn ImageList_Add(himl: *mut core::ffi::c_void, bmp: *mut core::ffi::c_void, mask: *mut core::ffi::c_void) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> BOOL;
    fn ShellExecuteW(h: HWND, op: *const u16, file: *const u16, params: *const u16,
        dir: *const u16, show: i32) -> *mut core::ffi::c_void;
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}
fn rgb(r: u32, g: u32, b: u32) -> u32 { r | (g << 8) | (b << 16) }

const WS_CHILD: u32 = 0x40000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_NOTIFY: u32 = 0x004E;
const WM_DRAWITEM: u32 = 0x002B;
const WM_CREATE: u32 = 0x0001;
const WM_APP_SCAN: u32 = 0x8001;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;
const LVM_FIRST: u32 = 0x1000;
const LVM_INSERTITEMW: u32 = LVM_FIRST + 77;
const LVM_SETITEMTEXTW: u32 = LVM_FIRST + 116;
const LVM_INSERTCOLUMNW: u32 = LVM_FIRST + 97;
const LVM_DELETEALLITEMS: u32 = LVM_FIRST + 9;
const LVM_GETITEMW: u32 = LVM_FIRST + 75;
const LVM_GETITEMCOUNT: u32 = LVM_FIRST + 4;
const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = LVM_FIRST + 54;
const LVM_SETITEMSTATE: u32 = LVM_FIRST + 43;
const LVM_GETITEMSTATE: u32 = LVM_FIRST + 44;
const LVN_ITEMCHANGED: u32 = 0xFFFFFE0F; // -101 as u32
const NM_CUSTOMDRAW: u32 = 0xFFFFFFF4; // -12
const LVIF_TEXT: u32 = 1;
const LVIF_PARAM: u32 = 4;
const LVIF_STATE: u32 = 8;
const LVIS_SELECTED: u32 = 2;
const LVIS_FOCUSED: u32 = 1;
const LVIS_STATEIMAGEMASK: u32 = 0xF000;

#[derive(Clone, Default)]
struct Dev {
    typ: String, name: String, inf: String, provider: String,
    dir: PathBuf, checked: bool, third: bool, compat: bool,
}
struct App {
    devs: Vec<Dev>,
    restore_mode: bool,
    h_main: usize, h_list: usize, h_chk_ms: usize, h_chk_all: usize,
    h_btn_bk: usize, h_btn_rs: usize, h_status: usize,
    h_info: [usize; 4], h_font: usize, h_font_bold: usize, h_font_title: usize, h_icon: usize, h_inst: usize, h_upd_link: usize,
}
static APP: Mutex<Option<App>> = Mutex::new(None);
// fill_list 期间 ListView 同步发 LVN_ITEMCHANGED, 必须跳过, 否则重入 APP 锁死锁
static FILLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// 更新结果到达时若 APP 锁被占(模态框期间), 暂存后用定时器重试, 不阻塞 UI
static UPD_PENDING: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(-1);
static UPD_PENDING_MANUAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    let mut g = APP.lock().unwrap();
    f(g.as_mut().unwrap())
}
fn exe_dir() -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}
fn win_dir() -> PathBuf {
    PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
}

// ---------- INF 解析 ----------
fn read_inf_text(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0xFE {
        let units: Vec<u16> = data[2..].chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&units))
    } else if data.len() >= 3 && data[0] == 0xEF && data[1] == 0xBB && data[2] == 0xBF {
        Some(String::from_utf8_lossy(&data[3..]).into_owned())
    } else {
        // ANSI/GBK: 按字节转, ASCII 键名不受影响
        Some(data.iter().map(|&b| b as char).collect())
    }
}
fn inf_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut cur = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') { continue; }
        if line.starts_with('[') {
            cur = line.trim_start_matches('[').trim_end_matches(']').trim().to_string();
            continue;
        }
        if !cur.eq_ignore_ascii_case(section) { continue; }
        if let Some(eq) = line.find('=') {
            let k = line[..eq].trim();
            let kmatch = k.eq_ignore_ascii_case(key)
                || (k.len() > key.len() && k[..key.len()].eq_ignore_ascii_case(key)
                    && k.as_bytes()[key.len()] == b'.');
            if kmatch {
                let mut v = line[eq + 1..].trim().to_string();
                // 去行尾注释
                let mut inq = false;
                for (i, c) in v.char_indices() {
                    if c == '"' { inq = !inq; }
                    if c == ';' && !inq { v.truncate(i); break; }
                }
                return Some(v.trim().to_string());
            }
        }
    }
    None
}
fn inf_resolve(text: &str, val: &str) -> String {
    let v = val.trim();
    if v.starts_with('%') {
        if let Some(end) = v[1..].find('%') {
            let var = &v[1..1 + end];
            if let Some(r) = inf_get(text, "Strings", var)
                .or_else(|| inf_get(text, "Strings.0804", var)) {
                return r.trim().trim_matches('"').to_string();
            }
        }
    }
    v.trim_matches('"').to_string()
}
#[derive(Default)]
struct InfInfo { provider: String, date: String, ver: String, catalog: String }
fn parse_inf_info(path: &Path) -> InfInfo {
    let mut info = InfInfo::default();
    if let Some(text) = read_inf_text(path) {
        if let Some(v) = inf_get(&text, "Version", "Provider") { info.provider = inf_resolve(&text, &v); }
        if let Some(v) = inf_get(&text, "Version", "CatalogFile") { info.catalog = inf_resolve(&text, &v); }
        if let Some(v) = inf_get(&text, "Version", "DriverVer") {
            let v = inf_resolve(&text, &v);
            if let Some(c) = v.find(',') {
                info.date = v[..c].trim().to_string();
                info.ver = v[c + 1..].trim().to_string();
            } else { info.ver = v; }
        }
    }
    info
}
fn inf_file_list(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') { continue; }
        if line.starts_with('[') {
            cur = line.trim_start_matches('[').trim_end_matches(']').trim().to_string();
            continue;
        }
        let low = cur.to_ascii_lowercase();
        if !low.starts_with("sourcedisksfiles") { continue; }
        if low.contains(".x86") || low.contains(".arm64") { continue; } // B版64位
        let name = line.split('=').next().unwrap_or("").trim();
        if name.is_empty() { continue; }
        let base = name.rsplit(['\\', '/']).next().unwrap_or(name).to_string();
        if !out.iter().any(|f| f.eq_ignore_ascii_case(&base)) { out.push(base); }
    }
    out
}
fn inf_compat(path: &Path) -> bool {
    // B版运行在64位系统: 只有 NTx86 装饰的包不兼容
    if let Some(text) = read_inf_text(path) {
        let low = text.to_ascii_lowercase();
        let amd = low.contains("ntamd64");
        let x86 = low.contains("ntx86");
        let arm = low.contains("ntarm64");
        if x86 && !amd { return false; }
        if arm && !amd && !x86 { return false; }
    }
    true
}
fn is_oem_inf(inf: &str) -> bool {
    let b = inf.rsplit(['\\', '/']).next().unwrap_or(inf).to_ascii_lowercase();
    if !b.starts_with("oem") || !b.ends_with(".inf") { return false; }
    let mid = &b[3..b.len() - 4];
    !mid.is_empty() && mid.chars().all(|c| c.is_ascii_digit())
}

// ---------- 枚举驱动 ----------
fn type_name(cls: &str) -> String {
    let cn = match cls.to_ascii_lowercase().as_str() {
        "display" => "显示适配器", "net" => "网络适配器", "media" => "声音设备",
        "system" => "系统设备", "usb" => "USB控制器", "scsiadapter" | "hdc" => "存储控制器",
        "printer" => "打印机", "bluetooth" => "蓝牙", "hidclass" => "人体学输入设备",
        "keyboard" => "键盘", "mouse" => "鼠标", "monitor" => "监视器",
        "diskdrive" => "磁盘驱动器", "cdrom" => "光驱", "battery" => "电池",
        "computer" => "计算机", "processor" => "处理器", "image" => "图像设备",
        "ports" => "端口", "modem" => "调制解调器", "camera" => "摄像头",
        "softwaredevice" => "软件设备", "netservice" => "网络服务",
        "netclient" => "网络客户端", "nettrans" => "网络协议", "wpd" => "便携设备",
        _ => return if cls.is_empty() { "其他设备".into() } else { cls.into() },
    };
    cn.into()
}
unsafe fn reg_str(key: HKEY, name: &str) -> String {
    let mut buf = [0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let mut ty = 0u32;
    let r = RegQueryValueExW(key, wide(name).as_ptr(), null_mut(), &mut ty,
        buf.as_mut_ptr() as *mut u8, &mut len);
    if r != 0 { return String::new(); }
    let n = (len as usize / 2).min(buf.len());
    let s: Vec<u16> = buf[..n].iter().cloned().take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&s)
}
unsafe fn reg_subkeys(key: HKEY) -> Vec<String> {
    let mut out = Vec::new();
    let mut idx = 0u32;
    loop {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let r = RegEnumKeyExW(key, idx, buf.as_mut_ptr(), &mut len,
            null_mut(), null_mut(), null_mut(), null_mut());
        if r != 0 { break; }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        idx += 1;
    }
    out
}
fn scan_devices() -> Vec<Dev> {
    let mut devs = Vec::new();
    unsafe {
        let mut h_class: HKEY = null_mut();
        let path = wide("SYSTEM\\CurrentControlSet\\Control\\Class");
        if RegOpenKeyExW(0x80000002usize as HKEY, path.as_ptr(), 0, 0x20019, &mut h_class) != 0 {
            return devs;
        }
        for sub in reg_subkeys(h_class) {
            if !sub.starts_with('{') { continue; }
            let mut h_cls: HKEY = null_mut();
            if RegOpenKeyExW(h_class, wide(&sub).as_ptr(), 0, 0x20019, &mut h_cls) != 0 { continue; }
            let cls = reg_str(h_cls, "Class");
            for inst in reg_subkeys(h_cls) {
                let mut h_dev: HKEY = null_mut();
                if RegOpenKeyExW(h_cls, wide(&inst).as_ptr(), 0, 0x20019, &mut h_dev) != 0 { continue; }
                let name = reg_str(h_dev, "DriverDesc");
                let provider = reg_str(h_dev, "ProviderName");
                let inf = reg_str(h_dev, "InfPath");
                RegCloseKey(h_dev);
                if name.is_empty() || inf.is_empty() { continue; }
                let third = is_oem_inf(&inf)
                    || !provider.to_ascii_lowercase().contains("microsoft");
                devs.push(Dev {
                    typ: type_name(&cls), name, inf, provider,
                    dir: PathBuf::new(), checked: third, third, compat: true,
                });
                if devs.len() >= 1024 { break; }
            }
            RegCloseKey(h_cls);
        }
        RegCloseKey(h_class);
    }
    devs
}
fn scan_backup() -> Vec<Dev> {
    let mut devs = Vec::new();
    let root = exe_dir().join("DriversBackUp");
    if let Ok(entries) = std::fs::read_dir(&root) {
        for e in entries.flatten() {
            let dir = e.path();
            if !dir.is_dir() { continue; }
            if let Ok(files) = std::fs::read_dir(&dir) {
                for f in files.flatten() {
                    let p = f.path();
                    if p.extension().map(|x| x.eq_ignore_ascii_case("inf")).unwrap_or(false) {
                        let inf = p.file_name().unwrap().to_string_lossy().into_owned();
                        let info = parse_inf_info(&p);
                        devs.push(Dev {
                            typ: "驱动包".into(),
                            name: dir.file_name().unwrap().to_string_lossy().into_owned(),
                            inf, provider: info.provider, dir: dir.clone(),
                            checked: true, third: true, compat: inf_compat(&p),
                        });
                    }
                }
            }
        }
    }
    devs
}

// ---------- 备份 / 还原 ----------
fn sanitize(s: &str) -> String {
    let mut out: String = s.chars().map(|c| {
        if "\\/:*?\"<>|".contains(c) { '_' } else { c }
    }).collect();
    out = out.trim().chars().take(60).collect();
    if out.is_empty() { "driver".into() } else { out }
}
fn copy_dir_rec(src: &Path, dst: &Path, depth: u32, count: &mut u32) {
    if depth > 4 { return; }
    let _ = std::fs::create_dir_all(dst);
    if let Ok(entries) = std::fs::read_dir(src) {
        for e in entries.flatten() {
            let p = e.path();
            let d = dst.join(e.file_name());
            if p.is_dir() { copy_dir_rec(&p, &d, depth + 1, count); }
            else if std::fs::copy(&p, &d).is_ok() { *count += 1; }
        }
    }
}
fn find_driver_store(inf: &str) -> Option<PathBuf> {
    let base = inf.rsplit(['\\', '/']).next().unwrap_or(inf);
    let stem = base.strip_suffix(".inf").or_else(|| base.strip_suffix(".INF")).unwrap_or(base);
    let repo = win_dir().join("System32\\DriverStore\\FileRepository");
    let entries = std::fs::read_dir(&repo).ok()?;
    let prefix1 = format!("{}.inf_", stem.to_ascii_lowercase());
    let prefix2 = format!("{}_", stem.to_ascii_lowercase());
    let mut fallback = None;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if e.path().is_dir() {
            if name.starts_with(&prefix1) { return Some(e.path()); }
            if name.starts_with(&prefix2) && fallback.is_none() { fallback = Some(e.path()); }
        }
    }
    fallback
}
fn write_bat(root: &Path) {
    let bat = "@echo off\r\nchcp 936 >nul\r\nnet session >nul 2>&1\r\n\
        if errorlevel 1 (echo 请右键以管理员身份运行本文件 & pause & exit /b)\r\n\
        echo 正在还原驱动, 请稍候...\r\n\
        pnputil /add-driver \"%~dp0*.inf\" /subdirs /install\r\n\
        if not errorlevel 1 goto done\r\n\
        echo pnputil 不可用, 改用 setupapi 逐个安装...\r\n\
        for /r \"%~dp0\" %%i in (*.inf) do rundll32 setupapi,InstallHinfSection DefaultInstall 132 \"%%i\"\r\n\
        :done\r\necho 还原完成, 请重启电脑。\r\npause\r\n";
    // bat 用 GBK 写, 中文提示在 cmd 里不乱码
    let _ = std::fs::write(root.join("一键还原.bat"), gbk_encode(bat));
}
fn gbk_encode(s: &str) -> Vec<u8> {
    // 极简 GBK 编码: ASCII 直通, 常用汉字查表外一律用 UTF-8 字节兜底不可行,
    // 这里只处理 bat/报告里的固定中文, 用内置小表
    let mut out = Vec::new();
    for c in s.chars() {
        if (c as u32) < 0x80 { out.push(c as u8); }
        else if let Some(b) = gbk_char(c) { out.extend_from_slice(&b); }
        else { out.push(b'?'); }
    }
    out
}
fn gbk_char(c: char) -> Option<[u8; 2]> {
    // 仅覆盖本程序固定文案用到的汉字 (由脚本生成核对)
    let table: &[(char, [u8; 2])] = &[
        ('请',[0xC7,0xEB]),('右',[0xD3,0xD2]),('键',[0xBC,0xFC]),('以',[0xD2,0xD4]),
        ('管',[0xB9,0xDC]),('理',[0xC0,0xED]),('员',[0xD4,0xB1]),('身',[0xC9,0xED]),
        ('份',[0xB7,0xDD]),('运',[0xD4,0xCB]),('行',[0xD0,0xD0]),('本',[0xB1,0xBE]),
        ('文',[0xCE,0xC4]),('件',[0xBC,0xFE]),('正',[0xD5,0xFD]),('在',[0xD4,0xDA]),
        ('还',[0xBB,0xB9]),('原',[0xD4,0xAD]),('驱',[0xC7,0xFD]),('动',[0xB6,0xAF]),
        ('稍',[0xC9,0xD4]),('候',[0xBA,0xF2]),('不',[0xB2,0xBB]),('可',[0xBF,0xC9]),
        ('用',[0xD3,0xC3]),('改',[0xB8,0xC4]),('逐',[0xD6,0xF0]),('个',[0xB8,0xF6]),
        ('安',[0xB0,0xB2]),('装',[0xD7,0xB0]),('完',[0xCD,0xEA]),('成',[0xB3,0xC9]),
        ('重',[0xD6,0xD8]),('启',[0xC6,0xF4]),('电',[0xB5,0xE7]),('脑',[0xC4,0xD4]),
    ];
    table.iter().find(|(ch, _)| *ch == c).map(|(_, b)| *b)
}
fn do_backup(app: &mut App) {
    let root = exe_dir().join("DriversBackUp");
    let _ = std::fs::create_dir_all(&root);
    let third_only = unsafe {
        SendMessageW(app.h_chk_ms as HWND, BM_GETCHECK, 0, 0) == BST_CHECKED as LRESULT
    };
    let mut report = String::from("Dj驱动备份1.0.2 备份报告\r\n\r\n");
    let (mut done, mut missing, mut skipped) = (0u32, 0u32, 0u32);
    let mut done_inf: Vec<String> = Vec::new();
    let devs = app.devs.clone();
    for d in &devs {
        if !d.checked || (third_only && !d.third) { continue; }
        if done_inf.iter().any(|x| x.eq_ignore_ascii_case(&d.inf)) { skipped += 1; continue; }
        done_inf.push(d.inf.clone());
        let dest = root.join(sanitize(&d.name));
        let _ = std::fs::create_dir_all(&dest);
        let mut cnt = 0u32;
        let mut miss: Vec<String> = Vec::new();
        if let Some(store) = find_driver_store(&d.inf) {
            copy_dir_rec(&store, &dest, 0, &mut cnt);
        } else {
            let inf_name = d.inf.rsplit(['\\', '/']).next().unwrap_or(&d.inf).to_string();
            let inf_src = win_dir().join("inf").join(&inf_name);
            if std::fs::copy(&inf_src, dest.join(&inf_name)).is_ok() { cnt += 1; }
            else { miss.push(inf_name.clone()); }
            if let Some(text) = read_inf_text(&inf_src) {
                let mut files = inf_file_list(&text);
                if let Some(cat) = inf_get(&text, "Version", "CatalogFile") {
                    let cat = inf_resolve(&text, &cat);
                    let base = cat.rsplit(['\\', '/']).next().unwrap_or(&cat).to_string();
                    if !files.iter().any(|f| f.eq_ignore_ascii_case(&base)) { files.push(base); }
                }
                let sys = win_dir().join("System32");
                let search = [
                    sys.join("drivers"), sys.clone(), win_dir().join("inf"),
                    win_dir().join("help"), win_dir().join("system"), win_dir(),
                    sys.join("spool\\drivers\\x64"), sys.join("spool\\drivers\\w32x86"),
                ];
                for f in &files {
                    if f.eq_ignore_ascii_case(&inf_name) { continue; }
                    let mut got = false;
                    for dir in &search {
                        let src = dir.join(f);
                        if src.is_file() && std::fs::copy(&src, dest.join(f)).is_ok() {
                            cnt += 1; got = true; break;
                        }
                    }
                    if !got { miss.push(f.clone()); }
                }
            }
        }
        let inf_name = d.inf.rsplit(['\\', '/']).next().unwrap_or(&d.inf);
        let info = parse_inf_info(&dest.join(inf_name));
        let txt = format!(
            "设备名称: {}\r\n设备类型: {}\r\n配置文件: {}\r\n驱动发布厂商: {}\r\n驱动发布日期: {}\r\n驱动程序版本: {}\r\n微软数字签名: {}\r\n",
            d.name, d.typ, d.inf,
            if info.provider.is_empty() { &d.provider } else { &info.provider },
            info.date, info.ver,
            if info.catalog.is_empty() { "无" } else { &info.catalog });
        let _ = std::fs::write(dest.join("驱动信息.txt"), txt);
        report.push_str(&format!("{} ({}) 复制 {} 个文件", d.name, d.inf, cnt));
        if !miss.is_empty() {
            report.push_str(&format!(", 缺失: {}", miss.join(" ")));
            missing += miss.len() as u32;
        }
        report.push_str("\r\n");
        done += 1;
    }
    write_bat(&root);
    report.push_str(&format!("\r\n共备份 {} 个驱动", done));
    if skipped > 0 { report.push_str(&format!(", 去重跳过 {} 个重复设备", skipped)); }
    if missing > 0 { report.push_str(&format!(", 缺失文件 {} 个(见上)", missing)); }
    report.push_str("\r\n");
    let _ = std::fs::write(root.join("备份报告.txt"), &report);
    let mut msg = format!("备份完成: {} 个驱动", done);
    if skipped > 0 { msg.push_str(&format!(", 去重 {} 个", skipped)); }
    if missing > 0 { msg.push_str(&format!("\r\n缺失文件 {} 个, 详见备份报告.txt", missing)); }
    msg.push_str(&format!("\r\n位置: {}", root.display()));
    set_status(app, "备份完成");
    msg_box(app.h_main, &msg, 0x40);
}
fn msg_box(hwnd: usize, text: &str, ty: u32) -> i32 {
    unsafe {
        MessageBoxW(hwnd as HWND, wide(text).as_ptr(),
            wide("Dj驱动备份1.0.2").as_ptr(), ty)
    }
}
fn set_status(app: &App, s: &str) {
    unsafe { SetWindowTextW(app.h_status as HWND, wide(s).as_ptr()); }
}
fn do_restore(app: &mut App) {
    let sel: Vec<Dev> = app.devs.iter().filter(|d| d.checked).cloned().collect();
    if sel.is_empty() {
        msg_box(app.h_main, "请先勾选要还原的驱动包。", 0x40);
        return;
    }
    let incompat = sel.iter().filter(|d| !d.compat).count();
    if incompat > 0 {
        let m = format!("有 {} 个驱动包与当前系统位数/版本不兼容, 将跳过不安装。\r\n继续还原其余驱动吗?", incompat);
        if msg_box(app.h_main, &m, 0x24) != 6 { return; } // MB_YESNO|ICONWARNING, IDYES=6
    }
    if unsafe { IsUserAnAdmin() } == 0 {
        if msg_box(app.h_main, "还原驱动需要管理员权限。\r\n点「是」以管理员身份重新打开本程序, 再进入还原。", 0x24) == 6 {
            if let Ok(self_exe) = std::env::current_exe() {
                unsafe {
                    let r = ShellExecuteW(app.h_main as HWND, wide("runas").as_ptr(),
                        wide(&self_exe.to_string_lossy()).as_ptr(),
                        std::ptr::null(), std::ptr::null(), 5);
                    if r as usize > 32 { PostQuitMessage(0); }
                }
            }
        }
        return;
    }
    type DiInstall = unsafe extern "system" fn(HWND, *const u16, u32, *mut BOOL) -> BOOL;
    let (mut ok, mut fail) = (0u32, 0u32);
    unsafe {
        let setup = LoadLibraryW(wide("setupapi.dll").as_ptr());
        let di: Option<DiInstall> = if setup.is_null() { None } else {
            let p = GetProcAddress(setup, b"DiInstallDriverW\0".as_ptr());
            if p.is_null() { None } else { Some(std::mem::transmute(p)) }
        };
        for d in &sel {
            if !d.compat { continue; }
            set_status(app, &format!("正在还原: {}", d.name));
            UpdateWindow(app.h_main as HWND);
            let inf_path = d.dir.join(&d.inf);
            let mut r = false;
            if let Some(f) = di {
                r = f(app.h_main as HWND, wide(&inf_path.to_string_lossy()).as_ptr(), 0, null_mut()) != 0;
            }
            if !r {
                let cmd = format!("rundll32 setupapi,InstallHinfSection DefaultInstall 132 \"{}\"",
                    inf_path.display());
                r = std::process::Command::new("cmd").args(["/C", &cmd])
                    .status().map(|s| s.success()).unwrap_or(false);
            }
            if r { ok += 1; } else { fail += 1; }
        }
        if !setup.is_null() { FreeLibrary(setup); }
    }
    let mut msg = format!("还原完成: 成功 {} 个", ok);
    if fail > 0 { msg.push_str(&format!(", 失败 {} 个\r\n失败的可用设备管理器手动指向备份文件夹安装", fail)); }
    if incompat > 0 { msg.push_str(&format!("\r\n跳过不兼容 {} 个", incompat)); }
    msg.push_str("\r\n建议重启电脑使驱动生效。");
    set_status(app, "还原完成");
    msg_box(app.h_main, &msg, 0x40);
}

// ---------- 界面 ----------
const IDC_LIST: usize = 1001;
const IDC_CHKMS: usize = 1002;
const IDC_CHKALL: usize = 1003;
const IDC_BK: usize = 1004;
const IDC_RS: usize = 1005;
const BANNER_H: i32 = 0;

unsafe fn mk_ctrl(app: &App, cls: &str, txt: &str, style: u32,
    x: i32, y: i32, w: i32, h: i32, id: usize) -> usize {
    let c = CreateWindowExW(0, wide(cls).as_ptr(), wide(txt).as_ptr(),
        WS_CHILD | WS_VISIBLE | style, x, y, w, h,
        app.h_main as HWND, id as HMENU, app.h_inst as HINSTANCE, null_mut());
    SendMessageW(c, WM_SETFONT, app.h_font, 1);
    c as usize
}
fn fill_list(app: &mut App) {
    FILLING.store(true, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        let third_only = SendMessageW(app.h_chk_ms as HWND, BM_GETCHECK, 0, 0)
            == BST_CHECKED as LRESULT;
        SendMessageW(app.h_list as HWND, 0x000B, 0, 0); // WM_SETREDRAW
        SendMessageW(app.h_list as HWND, LVM_DELETEALLITEMS, 0, 0);
        let mut shown = 0i32;
        for (i, d) in app.devs.iter().enumerate() {
            if third_only && !app.restore_mode && !d.third { continue; }
            let mut t = wide(&d.typ);
            let mut item: LvItemW = std::mem::zeroed();
            item.mask = LVIF_TEXT | LVIF_PARAM;
            item.i_item = shown;
            item.l_param = i as LPARAM;
            item.psz_text = t.as_mut_ptr();
            let row = SendMessageW(app.h_list as HWND, LVM_INSERTITEMW, 0,
                &item as *const _ as LPARAM) as i32;
            for (col, val) in [(1, &d.name), (2, &d.inf)] {
                let mut v = wide(val);
                let mut it: LvItemW = std::mem::zeroed();
                it.i_sub_item = col;
                it.psz_text = v.as_mut_ptr();
                SendMessageW(app.h_list as HWND, LVM_SETITEMTEXTW, row as WPARAM,
                    &it as *const _ as LPARAM);
            }
            let state = if d.checked { 0x2000 } else { 0x1000 };
            let mut it: LvItemW = std::mem::zeroed();
            it.mask = LVIF_STATE;
            it.state = state;
            it.state_mask = LVIS_STATEIMAGEMASK;
            SendMessageW(app.h_list as HWND, LVM_SETITEMSTATE, row as WPARAM,
                &it as *const _ as LPARAM);
            shown += 1;
        }
        SendMessageW(app.h_list as HWND, 0x000B, 1, 0);
        InvalidateRect(app.h_list as HWND, std::ptr::null(), 1);
        let all = shown > 0 && app.devs.iter()
            .filter(|d| !(third_only && !app.restore_mode && !d.third))
            .all(|d| d.checked);
        SendMessageW(app.h_chk_all as HWND, BM_SETCHECK,
            if all { BST_CHECKED } else { 0 }, 0);
        let s = if app.restore_mode {
            format!("还原模式: 共 {} 个驱动包, 勾选后点「还原」安装; 点「备份」返回设备列表", shown)
        } else if third_only {
            format!("就绪: 共 {} 个设备 (仅非微软驱动), 勾选后点「备份」", shown)
        } else {
            format!("就绪: 共 {} 个设备, 勾选后点「备份」", shown)
        };
        set_status(app, &s);
    }
    FILLING.store(false, std::sync::atomic::Ordering::SeqCst);
}
fn show_info(app: &App, idx: usize) {
    if idx >= app.devs.len() { return; }
    let d = &app.devs[idx];
    let inf_path = if app.restore_mode {
        d.dir.join(&d.inf)
    } else {
        win_dir().join("inf").join(&d.inf)
    };
    let info = parse_inf_info(&inf_path);
    let prov = if info.provider.is_empty() { &d.provider } else { &info.provider };
    let lines = [
        format!("驱动发布厂商: {}", if prov.is_empty() { "(未知)" } else { prov }),
        format!("驱动发布日期: {}", if info.date.is_empty() { "(未知)" } else { &info.date }),
        format!("驱动程序版本: {}", if info.ver.is_empty() { "(未知)" } else { &info.ver }),
        format!("微软数字签名: {}{}",
            if info.catalog.is_empty() { "无" } else { &info.catalog },
            if app.restore_mode && !d.compat { "  [不兼容当前系统]" } else { "" }),
    ];
    unsafe {
        for (i, line) in lines.iter().enumerate() {
            SetWindowTextW(app.h_info[i] as HWND, wide(line).as_ptr());
        }
    }
}
fn layout(app: &App) {
    unsafe {
        let mut rc = Rect::default();
        GetClientRect(app.h_main as HWND, &mut rc);
        let (w, h) = (rc.right, rc.bottom);
        MoveWindow(app.h_list as HWND, 10, 10, w - 20, h - 206, 1);
        let by = h - 186;
        MoveWindow(app.h_chk_ms as HWND, 14, by, 110, 24, 1);
        MoveWindow(app.h_chk_all as HWND, 130, by, 70, 24, 1);
        MoveWindow(app.h_btn_bk as HWND, 55, by + 36, 115, 32, 1);
        MoveWindow(app.h_btn_rs as HWND, 55, by + 76, 115, 32, 1);
        let grp = GetDlgItem(app.h_main as HWND, 1010);
        if !grp.is_null() { MoveWindow(grp, 235, by, w - 247, 136, 1); }
        for i in 0..4 {
            MoveWindow(app.h_info[i] as HWND, 252, by + 28 + i as i32 * 27, w - 280, 24, 1);
        }
        let ver = GetDlgItem(app.h_main as HWND, 1011);
        if !ver.is_null() { MoveWindow(ver, 14, by + 116, 200, 22, 1); }
        MoveWindow(app.h_status as HWND, 0, h - 26, w - 132, 26, 1);
        if app.h_upd_link != 0 { MoveWindow(app.h_upd_link as HWND, w - 132, h - 26, 132, 26, 1); }
    }
}
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            with_app(|app| {
                app.h_main = hwnd as usize;
                app.h_font = CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 134, 0, 0, 0, 0,
                    wide("Microsoft YaHei").as_ptr()) as usize;
                app.h_font_bold = CreateFontW(-15, 0, 0, 0, 700, 0, 0, 0, 134, 0, 0, 0, 0,
                    wide("Microsoft YaHei").as_ptr()) as usize;
                app.h_font_title = CreateFontW(-19, 0, 0, 0, 700, 0, 0, 0, 134, 0, 0, 0, 0,
                    wide("Microsoft YaHei").as_ptr()) as usize;
                let icc = InitCommonControlsEx { dw_size: 8, dw_icc: 1 };
                InitCommonControlsEx(&icc);
                let list = CreateWindowExW(0x200, wide("SysListView32").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | 0x0001 | 0x0004 | 0x0008, // REPORT|SINGLESEL|SHOWSELALWAYS
                    10, 10, 660, 320, hwnd, IDC_LIST as HMENU,
                    app.h_inst as HINSTANCE, null_mut());
                app.h_list = list as usize;
                SendMessageW(list, WM_SETFONT, app.h_font, 1);
                // CHECKBOXES|FULLROWSELECT|GRIDLINES
                SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, 0x4 | 0x20 | 0x1);
                for (i, (title, width)) in [("设备类型", 135), ("设备名称", 390), ("配置文件", 125)]
                    .iter().enumerate() {
                    let mut t = wide(title);
                    let mut col: LvColumnW = std::mem::zeroed();
                    col.mask = 0x4 | 0x2; // LVCF_TEXT|LVCF_WIDTH
                    col.cx = *width;
                    col.psz_text = t.as_mut_ptr();
                    SendMessageW(list, LVM_INSERTCOLUMNW, i, &col as *const _ as LPARAM);
                }
                app.h_chk_ms = mk_ctrl(app, "BUTTON", "非微软驱动", 0x0003, 14, 400, 110, 24, IDC_CHKMS);
                app.h_chk_all = mk_ctrl(app, "BUTTON", "全选", 0x0003, 130, 400, 70, 24, IDC_CHKALL);
                SendMessageW(app.h_chk_ms as HWND, BM_SETCHECK, BST_CHECKED, 0);
                SendMessageW(app.h_chk_all as HWND, BM_SETCHECK, BST_CHECKED, 0);
                app.h_btn_bk = mk_ctrl(app, "BUTTON", "备份", 0x000B, 55, 436, 115, 32, IDC_BK);
                app.h_btn_rs = mk_ctrl(app, "BUTTON", "还原", 0x0000, 55, 476, 115, 32, IDC_RS);
                mk_ctrl(app, "BUTTON", "驱动信息", 0x0007, 235, 400, 440, 136, 1010);
                for i in 0..4 {
                    app.h_info[i] = mk_ctrl(app, "STATIC", "", 0, 252, 428 + i as i32 * 27, 410, 24, 1020 + i);
                }
                mk_ctrl(app, "STATIC", "B版·64位现代版", 0, 14, 516, 200, 22, 1011);
                app.h_status = mk_ctrl(app, "STATIC", "正在扫描驱动...", 0x1000, 0, 560, 560, 26, 1030);
                app.h_upd_link = mk_ctrl(app, "STATIC", "检查更新", 0x1000 | 0x0001 | 0x0100, 560, 560, 128, 26, 1032);
                
                layout(app);
            });
            0
        }
        WM_SIZE => {
            if let Ok(mut g) = APP.try_lock() {
                if let Some(app) = g.as_mut() { layout(app); }
            }
            0
        }
        WM_APP_SCAN => {
            with_app(|app| {
                app.devs = scan_devices();
                fill_list(app);
                if SendMessageW(app.h_list as HWND, LVM_GETITEMCOUNT, 0, 0) > 0 {
                    let mut it: LvItemW = std::mem::zeroed();
                    it.mask = LVIF_STATE;
                    it.state = LVIS_SELECTED | LVIS_FOCUSED;
                    it.state_mask = LVIS_SELECTED | LVIS_FOCUSED;
                    SendMessageW(app.h_list as HWND, LVM_SETITEMSTATE, 0, &it as *const _ as LPARAM);
                }
                if !app.devs.is_empty() {
                    let first = app.devs.iter().position(|d| d.third).unwrap_or(0);
                    show_info(app, first);
                }
                update::check_update(app.h_main, false);
            });
            0
        }
        update::WM_APP_UPDATE => {
            // 不持 APP 锁弹窗: MessageBox 模态循环会派发主窗口消息,
            // 持锁弹窗+关框后 fill_list 触发 LVN_ITEMCHANGED 重入锁 = 假死
            let handles = {
                match APP.try_lock() {
                    Ok(mut g) => match g.as_mut() {
                        Some(app) => {
                            if wp == 1 {
                                let ver = update::UPD.lock().unwrap().ver.clone();
                                set_status(app, &format!("发现新版 {}, 点击右侧更新", ver));
                                SetWindowTextW(app.h_upd_link as HWND, wide("点击更新").as_ptr());
                                InvalidateRect(app.h_status as HWND, std::ptr::null(), 1);
                                InvalidateRect(app.h_upd_link as HWND, std::ptr::null(), 1);
                            }
                            Some((app.h_main, app.h_status))
                        }
                        None => None,
                    },
                    Err(_) => {
                        // 锁被占(其他模态框期间): 暂存结果, 定时器重试, 不阻塞
                        UPD_PENDING.store(if wp == usize::MAX { -2 } else { wp as i64 },
                            std::sync::atomic::Ordering::SeqCst);
                        UPD_PENDING_MANUAL.store(lp != 0, std::sync::atomic::Ordering::SeqCst);
                        SetTimer(hwnd, 99, 250, null_mut());
                        None
                    }
                }
            };
            if let Some((h_main, h_status)) = handles {
                if wp == 1 {
                    if lp != 0 { update::do_update(h_main, h_status); }
                } else if lp != 0 {
                    if wp == 0 {
                        msg_box(h_main, &format!("已是最新版 {}。", update::CUR_VER), 0x40);
                    } else if wp == 2 {
                        msg_box(h_main, "暂未发布更新信息, 当前已是最新版。", 0x40);
                    } else {
                        msg_box(h_main, "检查更新失败, 请检查网络。", 0x30);
                    }
                    with_app(|app| fill_list(app)); // 状态栏恢复就绪文案
                }
                update::finish_check();
            }
            0
        }
        0x0113 => { // WM_TIMER: 重试暂存的更新结果
            if wp == 99 {
                KillTimer(hwnd, 99);
                let code = UPD_PENDING.swap(-1, std::sync::atomic::Ordering::SeqCst);
                if code != -1 {
                    let manual = UPD_PENDING_MANUAL.load(std::sync::atomic::Ordering::SeqCst);
                    PostMessageW(hwnd, update::WM_APP_UPDATE,
                        if code == -2 { usize::MAX } else { code as usize },
                        manual as LPARAM);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        0x0138 => { // WM_CTLCOLORSTATIC
            let avail = update::UPD.lock().unwrap().avail;
            let mut hit = false;
            if let Ok(g) = APP.try_lock() {
                if let Some(app) = g.as_ref() {
                    hit = avail && (lp as usize == app.h_status || lp as usize == app.h_upd_link);
                }
            }
            if hit {
                extern "system" { fn SetBkColor(hdc: HDC, c: u32) -> u32; }
                SetBkColor(wp as HDC, rgb(255, 243, 180));
                SetTextColor(wp as HDC, rgb(120, 80, 0));
                static mut BRUSH: usize = 0;
                if BRUSH == 0 { BRUSH = CreateSolidBrush(rgb(255, 243, 180)) as usize; }
                return BRUSH as LRESULT;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        0x00A3 => { // WM_NCLBUTTONDBLCLK 双击标题手动检查
            if wp == 2 {
                with_app(|app| {
                    set_status(app, "正在检查更新...");
                    update::check_update(app.h_main, true);
                });
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            if id == 1032 {
                // 检查更新/更新弹窗不持 APP 锁
                let (h_main, h_status) = with_app(|app| {
                    if !update::UPD.lock().unwrap().avail {
                        set_status(app, "正在检查更新...");
                    }
                    (app.h_main, app.h_status)
                });
                if update::UPD.lock().unwrap().avail {
                    update::do_update(h_main, h_status);
                } else {
                    update::check_update(h_main, true);
                }
                return 0;
            }
            with_app(|app| {
                if id == IDC_CHKMS && !app.restore_mode {
                    // 切换筛选后显示的设备全部勾上, 与全选保持一致
                    let third_only = SendMessageW(app.h_chk_ms as HWND, BM_GETCHECK, 0, 0)
                        == BST_CHECKED as LRESULT;
                    for d in app.devs.iter_mut() {
                        if !third_only || d.third { d.checked = true; }
                    }
                    fill_list(app);
                    InvalidateRect(app.h_chk_ms as HWND, std::ptr::null(), 1);
                    InvalidateRect(app.h_chk_all as HWND, std::ptr::null(), 1);
                } else if id == IDC_CHKALL {
                    let chk = SendMessageW(app.h_chk_all as HWND, BM_GETCHECK, 0, 0)
                        == BST_CHECKED as LRESULT;
                    let cnt = SendMessageW(app.h_list as HWND, LVM_GETITEMCOUNT, 0, 0) as i32;
                    for r in 0..cnt {
                        let mut it: LvItemW = std::mem::zeroed();
                        it.mask = LVIF_PARAM;
                        it.i_item = r;
                        SendMessageW(app.h_list as HWND, LVM_GETITEMW, 0, &it as *const _ as LPARAM);
                        let idx = it.l_param as usize;
                        if idx < app.devs.len() { app.devs[idx].checked = chk; }
                        let mut st: LvItemW = std::mem::zeroed();
                        st.mask = LVIF_STATE;
                        st.state = if chk { 0x2000 } else { 0x1000 };
                        st.state_mask = LVIS_STATEIMAGEMASK;
                        SendMessageW(app.h_list as HWND, LVM_SETITEMSTATE, r as WPARAM,
                            &st as *const _ as LPARAM);
                    }
                } else if id == IDC_BK {
                    if app.restore_mode {
                        app.restore_mode = false;
                        app.devs = scan_devices();
                        fill_list(app);
                    } else {
                        do_backup(app);
                    }
                } else if id == IDC_RS {
                    if !app.restore_mode {
                        app.restore_mode = true;
                        app.devs = scan_backup();
                        fill_list(app);
                        if app.devs.is_empty() {
                            msg_box(app.h_main,
                                "没有找到备份。\r\n请把 DriversBackUp 文件夹放在本程序旁边再点还原。", 0x40);
                        } else {
                            show_info(app, 0);
                            let mut it: LvItemW = std::mem::zeroed();
                            it.mask = LVIF_STATE;
                            it.state = LVIS_SELECTED | LVIS_FOCUSED;
                            it.state_mask = LVIS_SELECTED | LVIS_FOCUSED;
                            SendMessageW(app.h_list as HWND, LVM_SETITEMSTATE, 0,
                                &it as *const _ as LPARAM);
                        }
                    } else {
                        do_restore(app);
                    }
                }
            });
            0
        }
        WM_NOTIFY => {
            let nm = &*(lp as *const NmHdr);
            if nm.id_from == IDC_LIST && nm.code == LVN_ITEMCHANGED {
                if FILLING.load(std::sync::atomic::Ordering::SeqCst) { return 0; }
                let lv = &*(lp as *const NmListView);
                if lv.u_changed & LVIF_STATE != 0 {
                    let idx = lv.l_param as usize;
                    let state = SendMessageW(nm.hwnd_from, LVM_GETITEMSTATE,
                        lv.i_item as WPARAM, LVIS_STATEIMAGEMASK as LPARAM) as u32;
                    let chk = (state >> 12) == 2;
                    with_app(|app| {
                        if idx < app.devs.len() { app.devs[idx].checked = chk; }
                        if lv.u_new_state & LVIS_SELECTED != 0 { show_info(app, idx); }
                        let cnt = SendMessageW(app.h_list as HWND, LVM_GETITEMCOUNT, 0, 0) as i32;
                        let mut all = cnt > 0;
                        for r in 0..cnt {
                            let st = SendMessageW(app.h_list as HWND, LVM_GETITEMSTATE,
                                r as WPARAM, LVIS_STATEIMAGEMASK as LPARAM) as u32;
                            if (st >> 12) != 2 { all = false; }
                        }
                        SendMessageW(app.h_chk_all as HWND, BM_SETCHECK,
                            if all { BST_CHECKED } else { 0 }, 0);
                    });
                }
            } else if nm.id_from == IDC_LIST && nm.code == NM_CUSTOMDRAW {
                let cd = &mut *(lp as *mut NmLvCustomDraw);
                if cd.nmcd.dw_draw_stage == 1 {
                    return 0x20; // CDRF_NOTIFYITEMDRAW
                }
                if cd.nmcd.dw_draw_stage == 0x10001 {
                    let row = cd.nmcd.dw_item_spec;
                    if cd.nmcd.u_item_state & 0x0001 != 0 {
                        cd.clr_text_bk = rgb(205, 234, 228);
                        cd.clr_text = rgb(0, 0, 0);
                    } else if row % 2 == 1 {
                        cd.clr_text_bk = rgb(244, 247, 247);
                        cd.clr_text = rgb(34, 34, 34);
                    } else {
                        cd.clr_text_bk = rgb(255, 255, 255);
                        cd.clr_text = rgb(34, 34, 34);
                    }
                    return 0x02; // CDRF_NEWFONT
                }
            }
            0
        }
        WM_DRAWITEM => {
            let di = &*(lp as *const DrawItemStruct);
            if di.ctl_id as usize == IDC_BK {
                let color = if di.item_state & 0x0001 != 0 {
                    rgb(11, 94, 84)
                } else { rgb(15, 118, 110) };
                let brush = CreateSolidBrush(color);
                FillRect(di.hdc, &di.rc_item, brush);
                DeleteObject(brush);
                SetBkMode(di.hdc, 1);
                SetTextColor(di.hdc, rgb(255, 255, 255));
                if let Ok(g) = APP.try_lock() {
                    if let Some(app) = g.as_ref() {
                        if app.h_font != 0 { SelectObject(di.hdc, app.h_font as *mut _); }
                    }
                }
                let mut rc = di.rc_item;
                DrawTextW(di.hdc, wide("备  份").as_ptr(), -1, &mut rc, 0x25);
                return 1;
            }
            0
        }
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
fn main() {
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let icon = LoadIconW(inst, 1 as *const u16);
        *APP.lock().unwrap() = Some(App {
            devs: Vec::new(), restore_mode: false,
            h_main: 0, h_list: 0, h_chk_ms: 0, h_chk_all: 0,
            h_btn_bk: 0, h_btn_rs: 0, h_status: 0,
            h_info: [0; 4], h_font: 0, h_font_bold: 0, h_font_title: 0, h_icon: icon as usize, h_inst: inst as usize, h_upd_link: 0,
        });
        let cls = wide("DjDriverB");
        let wc = WndClassW {
            style: 0, lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: inst,
            h_icon: icon, h_cursor: LoadCursorW(null_mut(), 32512 as *const u16),
            hbr_background: (16usize) as *mut _, // COLOR_BTNFACE+1
            lpsz_menu_name: std::ptr::null(), lpsz_class_name: cls.as_ptr(),
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(0, cls.as_ptr(), wide("Dj驱动备份1.0.2 · B版 WX:adjlevis").as_ptr(),
            WS_OVERLAPPEDWINDOW, 0x80000000u32 as i32, 0x80000000u32 as i32,
            712, 558, null_mut(), null_mut(), inst, null_mut());
        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);
        PostMessageW(hwnd, WM_APP_SCAN, 0, 0); // 窗口先出, 列表后填
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// Win7 兼容: 自带 WaitOnAddress/WakeByAddress 实现(轮询), 不依赖 Win8+ 的 synchronization
#[link(name = "kernel32")]
extern "system" { fn Sleep(ms: u32); }
#[no_mangle]
pub unsafe extern "system" fn WaitOnAddress(
    addr: *const core::ffi::c_void, compare: *const core::ffi::c_void,
    size: usize, timeout_ms: u32,
) -> BOOL {
    let start = std::time::Instant::now();
    loop {
        let cur = match size {
            1 => *(addr as *const u8) as u64,
            2 => *(addr as *const u16) as u64,
            4 => *(addr as *const u32) as u64,
            _ => *(addr as *const u64),
        };
        let cmp = match size {
            1 => *(compare as *const u8) as u64,
            2 => *(compare as *const u16) as u64,
            4 => *(compare as *const u32) as u64,
            _ => *(compare as *const u64),
        };
        if cur != cmp { return 1; }
        if timeout_ms != 0xFFFF_FFFF
            && start.elapsed().as_millis() as u64 >= timeout_ms as u64 {
            return 0;
        }
        Sleep(1);
    }
}
#[no_mangle]
pub unsafe extern "system" fn WakeByAddressSingle(_addr: *mut core::ffi::c_void) {}
#[no_mangle]
pub unsafe extern "system" fn WakeByAddressAll(_addr: *mut core::ffi::c_void) {}
