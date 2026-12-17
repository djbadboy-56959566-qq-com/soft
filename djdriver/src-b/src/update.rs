// 在线更新: WinINet 动态加载 FFI, 三镜像+直连轮换, sha256 校验, bat 替换重启
use crate::*;
use std::sync::Mutex as StdMutex;

pub const CUR_VER: &str = "1.0.1";
pub const WM_APP_UPDATE: u32 = 0x8002;
const MIRRORS: [&str; 4] = [
    "https://gh-proxy.com/",
    "https://ghfast.top/",
    "https://ghproxy.net/",
    "",
];
const VERSION_URL: &str =
    "https://raw.githubusercontent.com/djbadboy-56959566-qq-com/soft/main/djdriver/update/version-b.txt";

#[derive(Clone, Default)]
pub struct UpdInfo {
    pub ver: String,
    pub url: String,
    pub sha: String,
    pub log: String,
    pub avail: bool,
}
pub static UPD: StdMutex<UpdInfo> = StdMutex::new(UpdInfo {
    ver: String::new(), url: String::new(), sha: String::new(),
    log: String::new(), avail: false,
});

type HInternet = *mut core::ffi::c_void;
type FnIOpen = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> HInternet;
type FnIOpenUrl = unsafe extern "system" fn(HInternet, *const u16, *const u16, u32, u32, usize) -> HInternet;
type FnIRead = unsafe extern "system" fn(HInternet, *mut u8, u32, *mut u32) -> BOOL;
type FnIClose = unsafe extern "system" fn(HInternet) -> BOOL;
type FnISetOpt = unsafe extern "system" fn(HInternet, u32, *mut core::ffi::c_void, u32) -> BOOL;
type FnIQuery = unsafe extern "system" fn(HInternet, u32, *mut core::ffi::c_void, *mut u32, *mut u32) -> BOOL;

struct WinInet {
    open: FnIOpen,
    open_url: FnIOpenUrl,
    read: FnIRead,
    close: FnIClose,
    set_opt: Option<FnISetOpt>,
    query: Option<FnIQuery>,
}
fn load_wininet() -> Option<WinInet> {
    unsafe {
        let m = LoadLibraryW(wide("wininet.dll").as_ptr());
        if m.is_null() { return None; }
        let get = |name: &[u8]| GetProcAddress(m, name.as_ptr());
        let open = get(b"InternetOpenW\0");
        let open_url = get(b"InternetOpenUrlW\0");
        let read = get(b"InternetReadFile\0");
        let close = get(b"InternetCloseHandle\0");
        let set_opt = get(b"InternetSetOptionW\0");
        let query = get(b"HttpQueryInfoW\0");
        if open.is_null() || open_url.is_null() || read.is_null() || close.is_null() {
            return None;
        }
        Some(WinInet {
            open: std::mem::transmute(open),
            open_url: std::mem::transmute(open_url),
            read: std::mem::transmute(read),
            close: std::mem::transmute(close),
            set_opt: if set_opt.is_null() { None } else { Some(std::mem::transmute(set_opt)) },
            query: if query.is_null() { None } else { Some(std::mem::transmute(query)) },
        })
    }
}
/// 下载到内存或文件, 镜像轮换; 返回 (数据, 是否404未发布)
fn http_get2(url: &str, save: Option<&Path>) -> (Option<Vec<u8>>, bool) {
    let net = match load_wininet() { Some(n) => n, None => return (None, false) };
    let mut saw_404 = false;
    for mirror in MIRRORS {
        let full = format!("{}{}", mirror, url);
        unsafe {
            let h = (net.open)(wide("DjDriver").as_ptr(), 1,
                std::ptr::null(), std::ptr::null(), 0);
            if h.is_null() { continue; }
            if let Some(set) = net.set_opt {
                let mut to: u32 = 6000;
                for opt in [2u32, 5, 6] {
                    set(h, opt, &mut to as *mut u32 as *mut _, 4);
                }
            }
            let u = (net.open_url)(h, wide(&full).as_ptr(), std::ptr::null(), 0,
                0x8400_0000, 0);
            if u.is_null() {
                (net.close)(h);
                continue;
            }
            if let Some(q) = net.query {
                let mut status: u32 = 0;
                let mut len: u32 = 4;
                // HTTP_QUERY_STATUS_CODE|HTTP_QUERY_FLAG_NUMBER
                if q(u, 19 | 0x2000_0000, &mut status as *mut u32 as *mut _, &mut len,
                     std::ptr::null_mut()) != 0 {
                    if status == 404 {
                        saw_404 = true;
                        (net.close)(u);
                        (net.close)(h);
                        continue;
                    }
                    if status >= 400 {
                        (net.close)(u);
                        (net.close)(h);
                        continue;
                    }
                }
            }
            let mut data: Vec<u8> = Vec::new();
            let mut file = save.and_then(|p| std::fs::File::create(p).ok());
            let mut ok = save.is_none() || file.is_some();
            let mut chunk = [0u8; 16384];
            while ok {
                let mut rd: u32 = 0;
                if (net.read)(u, chunk.as_mut_ptr(), chunk.len() as u32, &mut rd) == 0 {
                    ok = false;
                    break;
                }
                if rd == 0 { break; }
                let part = &chunk[..rd as usize];
                if let Some(f) = file.as_mut() {
                    use std::io::Write;
                    if f.write_all(part).is_err() { ok = false; }
                } else {
                    data.extend_from_slice(part);
                }
                if data.len() > 64 * 1024 * 1024 { ok = false; }
            }
            drop(file);
            (net.close)(u);
            (net.close)(h);
            if ok && (save.is_some() || !data.is_empty()) {
                return (Some(data), false);
            }
        }
    }
    (None, saw_404)
}
fn http_get(url: &str, save: Option<&Path>) -> Option<Vec<u8>> {
    http_get2(url, save).0
}
fn ver_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<u32> = a.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let pb: Vec<u32> = b.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or(0), pb.get(i).copied().unwrap_or(0));
        if x != y { return x.cmp(&y); }
    }
    std::cmp::Ordering::Equal
}
static CHECKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PENDING_MANUAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn finish_check() {
    CHECKING.store(false, std::sync::atomic::Ordering::SeqCst);
}
pub fn check_update(hwnd: usize, manual: bool) {
    // 防并发检查: 已在查时手动点击只升级为手动(结果弹窗), 不再开第二个线程
    if CHECKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        if manual { PENDING_MANUAL.store(true, std::sync::atomic::Ordering::SeqCst); }
        return;
    }
    std::thread::spawn(move || {
        if !manual {
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        let (data_opt, saw_404) = http_get2(VERSION_URL, None);
        let had_data = data_opt.is_some();
        let result = data_opt.and_then(|data| {
            let text = String::from_utf8_lossy(&data).into_owned();
            let mut lines = text.lines();
            let ver = lines.next()?.trim().to_string();
            let url = lines.next()?.trim().to_string();
            let sha = lines.next().unwrap_or("").trim().to_string();
            let log = lines.collect::<Vec<_>>().join("\n").trim().to_string();
            let valid = ver.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                && ver.contains('.')
                && url.starts_with("https://github.com/")
                && sha.len() == 64
                && sha.chars().all(|c| c.is_ascii_hexdigit());
            if !valid { return None; }
            Some(UpdInfo { ver, url, sha, log, avail: false })
        });
        let code: WPARAM = match result {
            Some(mut info) => {
                if ver_cmp(&info.ver, CUR_VER) == std::cmp::Ordering::Greater {
                    info.avail = true;
                    *UPD.lock().unwrap() = info;
                    1
                } else { 0 }
            }
            // 404 或版本文件内容无效(未发布) -> 2; 真网络失败 -> MAX
            None => if saw_404 || had_data { 2 } else { usize::MAX },
        };
        unsafe {
            let manual = manual
                || PENDING_MANUAL.swap(false, std::sync::atomic::Ordering::SeqCst);
            PostMessageW(hwnd as HWND, WM_APP_UPDATE, code, manual as LPARAM);
        }
    });
}
pub fn do_update(h_main: usize, h_status: usize) {
    let info = UPD.lock().unwrap().clone();
    let mut msg = format!("发现新版 {} (当前 {})", info.ver, CUR_VER);
    if !info.log.is_empty() {
        msg.push_str(&format!("\r\n\r\n更新内容: {}", info.log));
    }
    msg.push_str("\r\n\r\n立即更新吗? 更新后程序会自动重启。");
    if msg_box(h_main, &msg, 0x24) != 6 { return; }
    unsafe { SetWindowTextW(h_status as HWND, wide("正在下载新版...").as_ptr()); }
    unsafe { UpdateWindow(h_main as HWND); }
    let tmp = exe_dir().join("dj-driver-update.tmp.exe");
    if http_get(&info.url, Some(&tmp)).is_none() {
        msg_box(h_main, "下载失败, 请检查网络后重试。", 0x30);
        unsafe { SetWindowTextW(h_status as HWND, wide("更新下载失败").as_ptr()); }
        return;
    }
    if !info.sha.is_empty() {
        match sha256_file(&tmp) {
            Some(hex) if hex.eq_ignore_ascii_case(&info.sha) => {}
            _ => {
                let _ = std::fs::remove_file(&tmp);
                msg_box(h_main, "下载文件校验失败(sha256不一致), 已放弃更新。", 0x30);
                unsafe { SetWindowTextW(h_status as HWND, wide("更新校验失败").as_ptr()); }
                return;
            }
        }
    }
    let self_exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return,
    };
    let bat = exe_dir().join("dj-driver-update.bat");
    let content = format!(
        "@echo off\r\n:wait\r\nping -n 2 127.0.0.1 >nul\r\ncopy /y \"{}\" \"{}\" >nul\r\nif errorlevel 1 goto wait\r\ndel \"{}\"\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
        tmp.display(), self_exe.display(), tmp.display(), self_exe.display());
    if std::fs::write(&bat, content).is_err() { return; }
    let spawned = std::process::Command::new("cmd")
        .args(["/C", &bat.to_string_lossy()])
        .spawn();
    if spawned.is_ok() {
        unsafe { PostQuitMessage(0); }
    } else {
        msg_box(h_main, "启动更新脚本失败。", 0x30);
    }
}
// SHA256 (无外部库)
pub fn sha256_file(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
    fn block(h: &mut [u32; 8], p: &[u8], k: &[u32; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([p[i*4], p[i*4+1], p[i*4+2], p[i*4+3]]);
        }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f2, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f2) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let mj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(mj);
            hh = g; g = f2; f2 = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f2, g, hh].iter().enumerate() {
            h[i] = h[i].wrapping_add(*v);
        }
    }
    let mut buf = [0u8; 65536];
    let mut tail: Vec<u8> = Vec::new();
    let mut total: u64 = 0;
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 { break; }
        total += n as u64;
        tail.extend_from_slice(&buf[..n]);
        while tail.len() >= 64 {
            let chunk: Vec<u8> = tail.drain(..64).collect();
            block(&mut h, &chunk, &K);
        }
    }
    let bits = total * 8;
    tail.push(0x80);
    while tail.len() % 64 != 56 { tail.push(0); }
    tail.extend_from_slice(&bits.to_be_bytes());
    for chunk in tail.chunks_exact(64) {
        block(&mut h, chunk, &K);
    }
    Some(h.iter().map(|v| format!("{:08x}", v)).collect())
}
