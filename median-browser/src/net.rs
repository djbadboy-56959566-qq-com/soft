//! Dynamic-loaded system services (no risky static imports on stripped
//! Windows): WinHTTP for WebDAV / rule subscriptions / GM_xmlhttpRequest,
//! DPAPI (crypt32) for password encryption, comdlg32 file dialogs.
#![allow(dead_code)]
use std::ffi::c_void;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn load(dll: &str, name: &[u8]) -> Option<*const c_void> {
    let d = wide(dll);
    let module = unsafe { LoadLibraryW(PCWSTR(d.as_ptr())) }.ok()?;
    let proc = unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) }?;
    Some(proc as *const c_void)
}

// ---------- DPAPI ----------
#[repr(C)]
struct DataBlob {
    cb: u32,
    pb: *mut u8,
}
type CryptFn = unsafe extern "system" fn(
    *const DataBlob,
    PCWSTR,
    *const DataBlob,
    *mut c_void,
    *mut c_void,
    u32,
    *mut DataBlob,
) -> i32;
type LocalFreeFn = unsafe extern "system" fn(*mut c_void) -> *mut c_void;

fn dpapi(protect: bool, data: &[u8]) -> Option<Vec<u8>> {
    let name: &[u8] = if protect { b"CryptProtectData\0" } else { b"CryptUnprotectData\0" };
    let f: CryptFn = unsafe { std::mem::transmute(load("crypt32.dll", name)?) };
    let entropy = b"MedianBrowser-v1";
    let in_blob = DataBlob { cb: data.len() as u32, pb: data.as_ptr() as *mut u8 };
    let ent_blob = DataBlob { cb: entropy.len() as u32, pb: entropy.as_ptr() as *mut u8 };
    let mut out = DataBlob { cb: 0, pb: std::ptr::null_mut() };
    let ok = unsafe {
        f(&in_blob, PCWSTR::null(), &ent_blob, std::ptr::null_mut(), std::ptr::null_mut(), 0, &mut out)
    };
    if ok == 0 || out.pb.is_null() {
        return None;
    }
    let result = unsafe { std::slice::from_raw_parts(out.pb, out.cb as usize) }.to_vec();
    if let Some(lf) = load("kernel32.dll", b"LocalFree\0") {
        let lf: LocalFreeFn = unsafe { std::mem::transmute(lf) };
        unsafe { lf(out.pb as *mut c_void) };
    }
    Some(result)
}

pub fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(true, data)
}
pub fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(false, data)
}

// ---------- WinHTTP ----------
type HInternet = *mut c_void;
type WinHttpOpenFn = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, u32) -> HInternet;
type WinHttpConnectFn = unsafe extern "system" fn(HInternet, PCWSTR, u16, u32) -> HInternet;
type WinHttpOpenRequestFn =
    unsafe extern "system" fn(HInternet, PCWSTR, PCWSTR, PCWSTR, PCWSTR, *const PCWSTR, u32) -> HInternet;
type WinHttpSendRequestFn =
    unsafe extern "system" fn(HInternet, PCWSTR, u32, *mut c_void, u32, u32, usize) -> i32;
type WinHttpReceiveResponseFn = unsafe extern "system" fn(HInternet, *mut c_void) -> i32;
type WinHttpQueryHeadersFn =
    unsafe extern "system" fn(HInternet, u32, PCWSTR, *mut c_void, *mut u32, *mut u32) -> i32;
type WinHttpReadDataFn = unsafe extern "system" fn(HInternet, *mut c_void, u32, *mut u32) -> i32;
type WinHttpCloseHandleFn = unsafe extern "system" fn(HInternet) -> i32;
type WinHttpSetTimeoutsFn = unsafe extern "system" fn(HInternet, i32, i32, i32, i32) -> i32;

pub struct HttpResult {
    pub status: u32,
    pub body: Vec<u8>,
}

struct WinHttp {
    open: WinHttpOpenFn,
    connect: WinHttpConnectFn,
    open_req: WinHttpOpenRequestFn,
    send: WinHttpSendRequestFn,
    receive: WinHttpReceiveResponseFn,
    query: WinHttpQueryHeadersFn,
    read: WinHttpReadDataFn,
    close: WinHttpCloseHandleFn,
    timeouts: Option<WinHttpSetTimeoutsFn>,
}

fn winhttp() -> Option<WinHttp> {
    unsafe {
        Some(WinHttp {
            open: std::mem::transmute(load("winhttp.dll", b"WinHttpOpen\0")?),
            connect: std::mem::transmute(load("winhttp.dll", b"WinHttpConnect\0")?),
            open_req: std::mem::transmute(load("winhttp.dll", b"WinHttpOpenRequest\0")?),
            send: std::mem::transmute(load("winhttp.dll", b"WinHttpSendRequest\0")?),
            receive: std::mem::transmute(load("winhttp.dll", b"WinHttpReceiveResponse\0")?),
            query: std::mem::transmute(load("winhttp.dll", b"WinHttpQueryHeaders\0")?),
            read: std::mem::transmute(load("winhttp.dll", b"WinHttpReadData\0")?),
            close: std::mem::transmute(load("winhttp.dll", b"WinHttpCloseHandle\0")?),
            timeouts: load("winhttp.dll", b"WinHttpSetTimeouts\0").map(|p| std::mem::transmute(p)),
        })
    }
}

/// Blocking HTTP(S) request. Call from a worker thread.
/// Returns Err(message) on transport failure; HTTP error statuses are Ok.
pub fn http_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<HttpResult, String> {
    let (scheme, rest) = url.split_once("://").ok_or("网址格式不对")?;
    let https = scheme.eq_ignore_ascii_case("https");
    if !https && !scheme.eq_ignore_ascii_case("http") {
        return Err("只支持 http/https".into());
    }
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => {
            (h.to_string(), p.parse::<u16>().unwrap_or(if https { 443 } else { 80 }))
        }
        _ => (hostport.to_string(), if https { 443 } else { 80 }),
    };
    let wh = winhttp().ok_or("系统缺少 winhttp.dll，无法联网请求")?;
    unsafe {
        let agent = wide("MedianBrowser/1.0");
        let session = (wh.open)(PCWSTR(agent.as_ptr()), 1 /*AUTOMATIC_PROXY*/, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return Err("WinHttpOpen 失败".into());
        }
        if let Some(t) = wh.timeouts {
            t(session, 10000, 10000, 30000, 60000);
        }
        let host_w = wide(&host);
        let conn = (wh.connect)(session, PCWSTR(host_w.as_ptr()), port, 0);
        if conn.is_null() {
            (wh.close)(session);
            return Err(format!("连接 {host} 失败"));
        }
        let method_w = wide(method);
        let path_w = wide(path);
        let flags = if https { 0x0080_0000 } else { 0 }; // WINHTTP_FLAG_SECURE
        let req = (wh.open_req)(
            conn,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            (wh.close)(conn);
            (wh.close)(session);
            return Err("WinHttpOpenRequest 失败".into());
        }
        let header_text: String = headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}\r\n"))
            .collect();
        let header_w = wide(&header_text);
        let sent = (wh.send)(
            req,
            if header_text.is_empty() { PCWSTR::null() } else { PCWSTR(header_w.as_ptr()) },
            header_text.encode_utf16().count() as u32,
            if body.is_empty() { std::ptr::null_mut() } else { body.as_ptr() as *mut c_void },
            body.len() as u32,
            body.len() as u32,
            0,
        );
        if sent == 0 {
            let code = windows::Win32::Foundation::GetLastError().0;
            (wh.close)(req);
            (wh.close)(conn);
            (wh.close)(session);
            return Err(format!("发送请求失败，错误 {code}（网络不通或服务器拒绝）"));
        }
        if (wh.receive)(req, std::ptr::null_mut()) == 0 {
            let code = windows::Win32::Foundation::GetLastError().0;
            (wh.close)(req);
            (wh.close)(conn);
            (wh.close)(session);
            return Err(format!("等待响应失败，错误 {code}"));
        }
        // status code: WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER
        let mut status: u32 = 0;
        let mut len: u32 = 4;
        (wh.query)(req, 19 | 0x2000_0000, PCWSTR::null(), &mut status as *mut u32 as *mut c_void, &mut len, std::ptr::null_mut());
        let mut out = Vec::new();
        let mut buf = vec![0u8; 65536];
        loop {
            let mut read: u32 = 0;
            let ok = (wh.read)(req, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read);
            if ok == 0 || read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() > 32 * 1024 * 1024 {
                break;
            }
        }
        (wh.close)(req);
        (wh.close)(conn);
        (wh.close)(session);
        Ok(HttpResult { status, body: out })
    }
}

/// Streaming GET download with progress callback (received, total).
/// Call from a worker thread. Unlike http_request this errors on a
/// truncated body instead of returning partial data, and allows up to
/// 128MB (update package). Redirects are followed by WinHTTP itself.
pub fn http_download(
    url: &str,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    let (scheme, rest) = url.split_once("://").ok_or("网址格式不对")?;
    let https = scheme.eq_ignore_ascii_case("https");
    if !https && !scheme.eq_ignore_ascii_case("http") {
        return Err("只支持 http/https".into());
    }
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => {
            (h.to_string(), p.parse::<u16>().unwrap_or(if https { 443 } else { 80 }))
        }
        _ => (hostport.to_string(), if https { 443 } else { 80 }),
    };
    let wh = winhttp().ok_or("系统缺少 winhttp.dll，无法联网下载")?;
    unsafe {
        let agent = wide("MedianBrowser/1.0.0");
        let session = (wh.open)(PCWSTR(agent.as_ptr()), 1, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return Err("WinHttpOpen 失败".into());
        }
        if let Some(t) = wh.timeouts {
            t(session, 10000, 10000, 30000, 60000);
        }
        let cleanup = |req: HInternet, conn: HInternet| {
            if !req.is_null() {
                (wh.close)(req);
            }
            if !conn.is_null() {
                (wh.close)(conn);
            }
            (wh.close)(session);
        };
        let host_w = wide(&host);
        let conn = (wh.connect)(session, PCWSTR(host_w.as_ptr()), port, 0);
        if conn.is_null() {
            cleanup(std::ptr::null_mut(), std::ptr::null_mut());
            return Err(format!("连接 {host} 失败"));
        }
        let method_w = wide("GET");
        let path_w = wide(path);
        let flags = if https { 0x0080_0000 } else { 0 };
        let req = (wh.open_req)(
            conn,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            cleanup(std::ptr::null_mut(), conn);
            return Err("WinHttpOpenRequest 失败".into());
        }
        if (wh.send)(req, PCWSTR::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0 {
            let code = windows::Win32::Foundation::GetLastError().0;
            cleanup(req, conn);
            return Err(format!("发送请求失败，错误 {code}（网络不通或服务器拒绝）"));
        }
        if (wh.receive)(req, std::ptr::null_mut()) == 0 {
            let code = windows::Win32::Foundation::GetLastError().0;
            cleanup(req, conn);
            return Err(format!("等待响应失败，错误 {code}"));
        }
        let mut status: u32 = 0;
        let mut len: u32 = 4;
        (wh.query)(req, 19 | 0x2000_0000, PCWSTR::null(), &mut status as *mut u32 as *mut c_void, &mut len, std::ptr::null_mut());
        if status >= 400 {
            cleanup(req, conn);
            return Err(format!("服务器返回 {status}"));
        }
        // WINHTTP_QUERY_CONTENT_LENGTH(5) | FLAG_NUMBER
        let mut total: u32 = 0;
        let mut tlen: u32 = 4;
        let has_total = (wh.query)(
            req, 5 | 0x2000_0000, PCWSTR::null(),
            &mut total as *mut u32 as *mut c_void, &mut tlen, std::ptr::null_mut(),
        ) != 0 && total > 0;
        let total_opt = if has_total { Some(total as u64) } else { None };
        let mut out: Vec<u8> = Vec::new();
        if let Some(t) = total_opt {
            out.reserve((t as usize).min(128 * 1024 * 1024));
        }
        let mut buf = vec![0u8; 65536];
        loop {
            let mut read: u32 = 0;
            let ok = (wh.read)(req, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read);
            if ok == 0 {
                let code = windows::Win32::Foundation::GetLastError().0;
                cleanup(req, conn);
                return Err(format!("下载中断，错误 {code}（已收到 {} 字节）", out.len()));
            }
            if read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() > 128 * 1024 * 1024 {
                cleanup(req, conn);
                return Err("下载文件超过 128MB 上限，已中止".into());
            }
            progress(out.len() as u64, total_opt);
        }
        cleanup(req, conn);
        if let Some(t) = total_opt {
            if (out.len() as u64) < t {
                return Err(format!("下载不完整：应为 {t} 字节，实际 {} 字节", out.len()));
            }
        }
        progress(out.len() as u64, total_opt);
        Ok(out)
    }
}

// ---------- process-tree memory / timezone (dynamic kernel32) ----------
#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCountersEx {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
}

/// Sum of working-set bytes for this process and all its descendants
/// (the WebView2 browser/renderer/GPU child processes). None when the
/// toolhelp APIs are unavailable.
pub fn process_tree_memory_bytes() -> Option<u64> {
    type SnapshotFn = unsafe extern "system" fn(u32, u32) -> *mut c_void;
    type Process32Fn = unsafe extern "system" fn(*mut c_void, *mut ProcessEntry32W) -> i32;
    type OpenProcessFn = unsafe extern "system" fn(u32, i32, u32) -> *mut c_void;
    type MemInfoFn =
        unsafe extern "system" fn(*mut c_void, *mut ProcessMemoryCountersEx, u32) -> i32;
    type CloseFn = unsafe extern "system" fn(*mut c_void) -> i32;
    unsafe {
        let snapshot: SnapshotFn =
            std::mem::transmute(load("kernel32.dll", b"CreateToolhelp32Snapshot\0")?);
        let first: Process32Fn =
            std::mem::transmute(load("kernel32.dll", b"Process32FirstW\0")?);
        let next: Process32Fn =
            std::mem::transmute(load("kernel32.dll", b"Process32NextW\0")?);
        let open: OpenProcessFn =
            std::mem::transmute(load("kernel32.dll", b"OpenProcess\0")?);
        let meminfo: MemInfoFn =
            std::mem::transmute(load("kernel32.dll", b"K32GetProcessMemoryInfo\0")?);
        let close: CloseFn = std::mem::transmute(load("kernel32.dll", b"CloseHandle\0")?);
        // TH32CS_SNAPPROCESS = 0x2
        let snap = snapshot(0x2, 0);
        if snap.is_null() || snap as isize == -1 {
            return None;
        }
        let mut procs: Vec<(u32, u32)> = Vec::new(); // (pid, parent pid)
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };
        if first(snap, &mut entry) != 0 {
            loop {
                procs.push((entry.th32_process_id, entry.th32_parent_process_id));
                entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
                if next(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        close(snap);
        if procs.is_empty() {
            return None;
        }
        // descendants of self (inclusive), breadth-first over parent links
        let me = std::process::id();
        let mut mine: Vec<u32> = vec![me];
        let mut frontier: Vec<u32> = vec![me];
        while let Some(parent) = frontier.pop() {
            for (pid, ppid) in &procs {
                if *ppid == parent && !mine.contains(pid) {
                    mine.push(*pid);
                    frontier.push(*pid);
                }
            }
        }
        let mut total: u64 = 0;
        let mut counted = 0u32;
        for pid in mine {
            // PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
            let handle = open(0x1000, 0, pid);
            if handle.is_null() {
                continue;
            }
            let mut counters = ProcessMemoryCountersEx {
                cb: std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
                ..Default::default()
            };
            if meminfo(handle, &mut counters, counters.cb) != 0 {
                total += counters.working_set_size as u64;
                counted += 1;
            }
            close(handle);
        }
        if counted == 0 {
            None
        } else {
            Some(total)
        }
    }
}

/// Local timezone offset in minutes east of UTC (for OneTab dates).
/// Falls back to +8h only if the API is unavailable.
pub fn local_tz_offset_minutes() -> i32 {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTime,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTime,
        daylight_bias: i32,
    }
    type TzFn = unsafe extern "system" fn(*mut TimeZoneInformation) -> u32;
    let Some(ptr) = load("kernel32.dll", b"GetTimeZoneInformation\0") else {
        return 480;
    };
    let f: TzFn = unsafe { std::mem::transmute(ptr) };
    let mut tzi = TimeZoneInformation {
        bias: 0,
        standard_name: [0; 32],
        standard_date: SystemTime::default(),
        standard_bias: 0,
        daylight_name: [0; 32],
        daylight_date: SystemTime::default(),
        daylight_bias: 0,
    };
    // return: 0 unknown, 1 standard, 2 daylight, 0xFFFFFFFF error.
    // UTC = local + bias (+ standard/daylight bias), so east offset is
    // the negation.
    match unsafe { f(&mut tzi) } {
        1 => -(tzi.bias + tzi.standard_bias),
        2 => -(tzi.bias + tzi.daylight_bias),
        0 => -tzi.bias,
        _ => 480,
    }
}

// ---------- comdlg32 file dialogs ----------
#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: HWND,
    h_instance: *mut c_void,
    lpstr_filter: PCWSTR,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: PCWSTR,
    lpstr_title: PCWSTR,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: PCWSTR,
    l_cust_data: isize,
    lpfn_hook: *mut c_void,
    lp_template_name: PCWSTR,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}
type FileDialogFn = unsafe extern "system" fn(*mut OpenFileNameW) -> i32;

fn file_dialog(owner: HWND, save: bool, title: &str, filter: &str, def_ext: &str, def_name: &str) -> Option<String> {
    let name: &[u8] = if save { b"GetSaveFileNameW\0" } else { b"GetOpenFileNameW\0" };
    let f: FileDialogFn = unsafe { std::mem::transmute(load("comdlg32.dll", name)?) };
    // filter: "说明\0*.ext\0" pairs, double-null terminated
    let mut filter_w: Vec<u16> = Vec::new();
    for part in filter.split('|') {
        filter_w.extend(part.encode_utf16());
        filter_w.push(0);
    }
    filter_w.push(0);
    let title_w = wide(title);
    let ext_w = wide(def_ext);
    let mut file_buf = vec![0u16; 4096];
    for (i, c) in def_name.encode_utf16().take(4000).enumerate() {
        file_buf[i] = c;
    }
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner,
        h_instance: std::ptr::null_mut(),
        lpstr_filter: PCWSTR(filter_w.as_ptr()),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: PCWSTR::null(),
        lpstr_title: PCWSTR(title_w.as_ptr()),
        flags: 0x0008_0000 | 0x0000_1000 | if save { 0x0000_0002 } else { 0 }, // EXPLORER|FILEMUSTEXIST / OVERWRITEPROMPT
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: PCWSTR(ext_w.as_ptr()),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null_mut(),
        lp_template_name: PCWSTR::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { f(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let end = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&file_buf[..end]))
}

pub fn open_file_dialog(owner: HWND, title: &str, filter: &str) -> Option<String> {
    file_dialog(owner, false, title, filter, "", "")
}
pub fn save_file_dialog(owner: HWND, title: &str, filter: &str, def_ext: &str) -> Option<String> {
    file_dialog(owner, true, title, filter, def_ext, "")
}
pub fn save_file_dialog_named(owner: HWND, title: &str, filter: &str, def_ext: &str, def_name: &str) -> Option<String> {
    file_dialog(owner, true, title, filter, def_ext, def_name)
}

// ---------- Range probe / segment download (v1.2.0 multi-thread) ----------
// Low-level WinHTTP request that stops after headers (probe) or streams
// one byte range to a callback (segment). Used by the multi-thread
// downloader; any failure here makes the caller fall back to the
// native WebView2 download path, so errors are plain messages.

pub struct RangeProbe {
    pub status: u32,
    /// Total size from Content-Range (206) or Content-Length, if known.
    pub total: Option<i64>,
    pub accept_ranges: bool,
    pub content_range: String,
    pub content_type: String,
}

struct RawReq {
    wh: WinHttp,
    session: HInternet,
    conn: HInternet,
    req: HInternet,
    status: u32,
}

impl RawReq {
    fn close(self) {
        unsafe {
            if !self.req.is_null() {
                (self.wh.close)(self.req);
            }
            if !self.conn.is_null() {
                (self.wh.close)(self.conn);
            }
            if !self.session.is_null() {
                (self.wh.close)(self.session);
            }
        }
    }
    /// Query a response header by name (WINHTTP_QUERY_CUSTOM = 65535).
    fn header(&self, name: &str) -> Option<String> {
        let name_w = wide(name);
        let mut buf = vec![0u16; 1024];
        let mut len: u32 = (buf.len() * 2) as u32;
        let ok = unsafe {
            (self.wh.query)(
                self.req,
                65535,
                PCWSTR(name_w.as_ptr()),
                buf.as_mut_ptr() as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        let chars = (len as usize / 2).min(buf.len());
        let text = String::from_utf16_lossy(&buf[..chars]);
        let text = text.trim_end_matches('\0').trim().to_string();
        if text.is_empty() { None } else { Some(text) }
    }
}

fn parse_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let url = url.split('#').next().unwrap_or(url);
    let (scheme, rest) = url.split_once("://").ok_or("网址格式不对")?;
    let https = scheme.eq_ignore_ascii_case("https");
    if !https && !scheme.eq_ignore_ascii_case("http") {
        return Err("只支持 http/https".into());
    }
    // strip any userinfo; credentialed URLs fall back to native download
    let rest = match rest.rsplit_once('@') {
        Some((_, after)) if !after.contains('/') || after.find('/').unwrap_or(usize::MAX) > 0 => {
            // only treat as userinfo when @ is before the first '/'
            let at = rest.find('@').unwrap_or(usize::MAX);
            let slash = rest.find('/').unwrap_or(usize::MAX);
            if at < slash { after } else { rest }
        }
        _ => rest,
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if hostport.is_empty() || hostport.contains('[') {
        return Err("网址主机无法解析".into());
    }
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            (h.to_string(), p.parse::<u16>().unwrap_or(if https { 443 } else { 80 }))
        }
        _ => (hostport.to_string(), if https { 443 } else { 80 }),
    };
    Ok((https, host, port, path.to_string()))
}

/// Open a request and receive response headers. Redirects are followed
/// by WinHTTP itself. timeout_ms bounds resolve/connect/send/receive.
fn open_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    timeout_ms: i32,
) -> Result<RawReq, String> {
    let (https, host, port, path) = parse_url(url)?;
    let wh = winhttp().ok_or("系统缺少 winhttp.dll，无法联网请求")?;
    unsafe {
        let agent = wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0");
        let session = (wh.open)(PCWSTR(agent.as_ptr()), 1, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return Err("WinHttpOpen 失败".into());
        }
        if let Some(t) = wh.timeouts {
            t(session, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        }
        let fail = |req: HInternet, conn: HInternet, msg: String| -> String {
            if !req.is_null() {
                (wh.close)(req);
            }
            if !conn.is_null() {
                (wh.close)(conn);
            }
            (wh.close)(session);
            msg
        };
        let host_w = wide(&host);
        let conn = (wh.connect)(session, PCWSTR(host_w.as_ptr()), port, 0);
        if conn.is_null() {
            return Err(fail(std::ptr::null_mut(), std::ptr::null_mut(), format!("连接 {host} 失败")));
        }
        let method_w = wide(method);
        let path_w = wide(&path);
        let flags = if https { 0x0080_0000 } else { 0 };
        let req = (wh.open_req)(
            conn,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            return Err(fail(std::ptr::null_mut(), conn, "WinHttpOpenRequest 失败".into()));
        }
        let header_text: String = headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
        let header_w = wide(&header_text);
        let sent = (wh.send)(
            req,
            if header_text.is_empty() { PCWSTR::null() } else { PCWSTR(header_w.as_ptr()) },
            header_text.encode_utf16().count() as u32,
            std::ptr::null_mut(),
            0,
            0,
            0,
        );
        if sent == 0 {
            let code = windows::Win32::Foundation::GetLastError().0;
            return Err(fail(req, conn, format!("发送请求失败，错误 {code}")));
        }
        if (wh.receive)(req, std::ptr::null_mut()) == 0 {
            let code = windows::Win32::Foundation::GetLastError().0;
            return Err(fail(req, conn, format!("等待响应失败，错误 {code}")));
        }
        let mut status: u32 = 0;
        let mut len: u32 = 4;
        (wh.query)(req, 19 | 0x2000_0000, PCWSTR::null(), &mut status as *mut u32 as *mut c_void, &mut len, std::ptr::null_mut());
        Ok(RawReq { wh, session, conn, req, status })
    }
}

/// Probe Range support with `Range: bytes=0-0`; the body is never read
/// (closing right after headers aborts a 200 full-body response).
/// Short timeout: this runs synchronously in the download-starting
/// event to decide multi-thread vs native, so it must not hang the UI.
pub fn http_probe_range(url: &str, headers: &[(String, String)]) -> Result<RangeProbe, String> {
    let mut hdrs: Vec<(String, String)> = headers.to_vec();
    hdrs.push(("Range".into(), "bytes=0-0".into()));
    let raw = open_request("GET", url, &hdrs, 4000)?;
    let content_range = raw.header("Content-Range").unwrap_or_default();
    let content_type = raw.header("Content-Type").unwrap_or_default();
    let accept_ranges = raw.status == 206 && !content_range.is_empty();
    let total = crate::logic::parse_content_range(&content_range)
        .map(|(_, _, t)| t)
        .filter(|t| *t > 0)
        .or_else(|| raw.header("Content-Length").and_then(|v| v.parse::<i64>().ok()).filter(|t| *t > 0 && raw.status == 200));
    let status = raw.status;
    raw.close();
    Ok(RangeProbe { status, total, accept_ranges, content_range, content_type })
}

/// Stream one byte range [start, end] to `sink`. The sink returns
/// Ok(false) to abort early (pause/cancel). Returns bytes delivered.
/// Errors on non-206 status (server ignored Range / needs login),
/// a Content-Range that does not start where asked, or a short body.
pub fn http_range_download(
    url: &str,
    headers: &[(String, String)],
    start: i64,
    end: i64,
    sink: &mut dyn FnMut(&[u8]) -> Result<bool, String>,
) -> Result<i64, String> {
    let mut hdrs: Vec<(String, String)> = headers.to_vec();
    hdrs.push(("Range".into(), format!("bytes={start}-{end}")));
    let raw = open_request("GET", url, &hdrs, 15000)?;
    if raw.status != 206 {
        let status = raw.status;
        raw.close();
        return Err(format!("服务器不支持分段下载（返回 {status}）"));
    }
    if let Some(cr) = raw.header("Content-Range") {
        if let Some((s, _, _)) = crate::logic::parse_content_range(&cr) {
            if s != start {
                raw.close();
                return Err("服务器返回的分段位置不对".into());
            }
        }
    }
    let want = end - start + 1;
    let mut got: i64 = 0;
    let mut buf = vec![0u8; 65536];
    let result = loop {
        if got >= want {
            break Ok(got);
        }
        let mut read: u32 = 0;
        let ok = unsafe {
            (raw.wh.read)(raw.req, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read)
        };
        if ok == 0 {
            let code = unsafe { windows::Win32::Foundation::GetLastError().0 };
            break Err(format!("分段下载中断，错误 {code}（已收到 {got}/{want} 字节）"));
        }
        if read == 0 {
            break if got >= want {
                Ok(got)
            } else {
                Err(format!("分段下载不完整：应为 {want} 字节，实际 {got} 字节"))
            };
        }
        let take = ((read as i64).min(want - got)) as usize;
        match sink(&buf[..take]) {
            Ok(true) => got += take as i64,
            Ok(false) => break Ok(got), // aborted by caller (pause/cancel)
            Err(e) => break Err(e),
        }
    };
    raw.close();
    result
}
