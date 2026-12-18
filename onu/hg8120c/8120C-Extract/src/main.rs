// 8120C-Extract v1.2: slim read-only extraction of only the data needed
// to replace the user's own Huawei HG8120C ONT, plus the management
// account/password the user enters (saved only in the local output file).
// GET-only except the single Huawei login POST pair. Never modifies the ONT.
use std::collections::BTreeSet;
use std::io::{self, BufRead, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

// ---------- Windows console helpers ----------
#[cfg(windows)]
mod win {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleOutputCP(cp: u32) -> i32;
        fn SetConsoleCP(cp: u32) -> i32;
        fn GetStdHandle(which: i32) -> isize;
        fn GetConsoleMode(handle: isize, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: isize, mode: u32) -> i32;
    }
    pub fn setup_utf8() {
        unsafe {
            SetConsoleOutputCP(65001);
            SetConsoleCP(65001);
        }
    }
    /// Run f with console echo disabled (password prompt).
    pub fn without_echo<F: FnOnce() -> String>(f: F) -> String {
        const STD_INPUT_HANDLE: i32 = -10;
        const ENABLE_ECHO_INPUT: u32 = 0x0004;
        unsafe {
            let h = GetStdHandle(STD_INPUT_HANDLE);
            let mut mode: u32 = 0;
            let ok = h != 0 && h != -1 && GetConsoleMode(h, &mut mode) != 0;
            if ok {
                SetConsoleMode(h, mode & !ENABLE_ECHO_INPUT);
            }
            let s = f();
            if ok {
                SetConsoleMode(h, mode);
            }
            println!();
            s
        }
    }
}
#[cfg(not(windows))]
mod win {
    pub fn setup_utf8() {}
    pub fn without_echo<F: FnOnce() -> String>(f: F) -> String {
        f()
    }
}

// ---------- small utilities ----------
fn base64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn mask_middle(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 8 {
        return "***".to_string();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{}****{}", head, tail)
}

fn mask_mac(s: &str) -> String {
    let parts: Vec<&str> = s.split(|c| c == ':' || c == '-').collect();
    if parts.len() == 6 {
        let sep = if s.contains(':') { ":" } else { "-" };
        format!("{}{}**{}**{}**{}**{}{}", parts[0], sep, sep, sep, sep, sep, parts[5])
    } else {
        mask_middle(s)
    }
}

fn read_line_prompt(prompt: &str) -> String {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().lock().read_line(&mut s);
    s.trim_end_matches(|c| c == '\r' || c == '\n').to_string()
}

fn pause_if_needed() {
    if std::env::var("ONT_NO_PAUSE").is_ok() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = read_line_prompt("\n按回车键退出...");
    }
}

// ---------- raw HTTP client ----------
struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}
impl Response {
    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

struct Conn {
    stream: TcpStream,
    buf: Vec<u8>,
}
impl Conn {
    fn fill(&mut self) -> io::Result<usize> {
        let mut tmp = [0u8; 8192];
        let n = self.stream.read(&mut tmp)?;
        self.buf.extend_from_slice(&tmp[..n]);
        Ok(n)
    }
    fn read_response(&mut self) -> io::Result<Response> {
        // headers
        let header_end = loop {
            if let Some(pos) = find_subslice(&self.buf, b"\r\n\r\n") {
                break pos + 4;
            }
            if self.buf.len() > 65536 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "header too large"));
            }
            if self.fill()? == 0 {
                if self.buf.is_empty() {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "empty response"));
                }
                break self.buf.len();
            }
        };
        let header_text = String::from_utf8_lossy(&self.buf[..header_end]).into_owned();
        let mut lines = header_text.lines();
        let status_line = lines.next().unwrap_or("");
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut headers = Vec::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        self.buf.drain(..header_end);
        let resp = Response { status, headers, body: Vec::new() };
        let chunked = resp
            .header("transfer-encoding")
            .map(|v| v.to_ascii_lowercase().contains("chunked"))
            .unwrap_or(false);
        let content_length: Option<usize> = resp
            .header("content-length")
            .and_then(|v| v.trim().parse().ok());
        let mut body = Vec::new();
        if chunked {
            loop {
                // need a chunk-size line
                let line_end = loop {
                    if let Some(p) = find_subslice(&self.buf, b"\r\n") {
                        break p;
                    }
                    if self.fill()? == 0 {
                        break self.buf.len();
                    }
                };
                let size_str = String::from_utf8_lossy(&self.buf[..line_end]).into_owned();
                let size = usize::from_str_radix(size_str.trim().split(';').next().unwrap_or("0").trim(), 16)
                    .unwrap_or(0);
                self.buf.drain(..(line_end + 2).min(self.buf.len()));
                if size == 0 {
                    // consume trailers up to blank line if present (best effort, non-blocking-ish)
                    break;
                }
                while self.buf.len() < size + 2 {
                    if self.fill()? == 0 {
                        break;
                    }
                }
                let take = size.min(self.buf.len());
                body.extend_from_slice(&self.buf[..take]);
                self.buf.drain(..(size + 2).min(self.buf.len()));
            }
        } else if let Some(len) = content_length {
            while self.buf.len() < len {
                if self.fill()? == 0 {
                    break;
                }
            }
            let take = len.min(self.buf.len());
            body.extend_from_slice(&self.buf[..take]);
            self.buf.drain(..take);
        } else {
            // close-delimited
            body.extend_from_slice(&self.buf);
            self.buf.clear();
            loop {
                match self.fill() {
                    Ok(0) => break,
                    Ok(_) => {
                        body.extend_from_slice(&self.buf);
                        self.buf.clear();
                    }
                    Err(_) => break,
                }
            }
        }
        Ok(Response { body, ..resp })
    }
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

struct Client {
    host: String,
    port: u16,
    cookie: Option<String>,
}
impl Client {
    fn connect(&self) -> io::Result<Conn> {
        let addr = format!("{}:{}", self.host, self.port);
        let sock = addr
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "bad address"))?;
        let stream = TcpStream::connect_timeout(&sock, Duration::from_secs(3))?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        Ok(Conn { stream, buf: Vec::new() })
    }
    fn send_on(
        &self,
        conn: &mut Conn,
        method: &str,
        path: &str,
        body: Option<&str>,
        keep_alive: bool,
        cookie_override: Option<&str>,
    ) -> io::Result<Response> {
        let mut req = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Mozilla/5.0\r\nAccept: */*\r\nReferer: http://{}/\r\n",
            method, path, self.host, self.host
        );
        if let Some(c) = cookie_override.or(self.cookie.as_deref()) {
            req.push_str(&format!("Cookie: {}\r\n", c));
        }
        if let Some(b) = body {
            req.push_str(&format!(
                "Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n",
                b.len()
            ));
        }
        req.push_str(if keep_alive {
            "Connection: keep-alive\r\n\r\n"
        } else {
            "Connection: close\r\n\r\n"
        });
        if let Some(b) = body {
            req.push_str(b);
        }
        conn.stream.write_all(req.as_bytes())?;
        conn.read_response()
    }
    fn get(&self, path: &str) -> io::Result<Response> {
        let mut conn = self.connect()?;
        self.send_on(&mut conn, "GET", path, None, false, None)
    }
}

// ---------- extraction ----------
struct Page {
    url: String,
    text: String,
}

#[derive(Default)]
struct Extracted {
    loids: BTreeSet<String>,
    exact_loid: Option<String>,
    loid_password: Option<String>,
    sns: BTreeSet<String>,
    macs: BTreeSet<String>,
    vlans: BTreeSet<String>,
    versions: BTreeSet<String>,
    models: BTreeSet<String>,
    pon_mode: Option<String>,
    pon_state: Option<String>,
    ont_id: Option<String>,
    rx_dbm: Option<String>,
    tx_dbm: Option<String>,
    super_password_found: Option<String>,
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')
}
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        if is_token_char(c) {
            cur.push(c);
        } else {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn quoted_strings(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' || c == '\'' {
            let quote = c;
            let mut s = String::new();
            let mut escaped = false;
            for ch in chars.by_ref() {
                if escaped {
                    s.push(ch);
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == quote {
                    break;
                } else {
                    s.push(ch);
                }
            }
            out.push(s);
        }
    }
    out
}

fn window_around<'a>(text: &'a str, at: usize, before: usize, after: usize) -> &'a str {
    let mut s = at.saturating_sub(before);
    while s > 0 && !text.is_char_boundary(s) {
        s -= 1;
    }
    let mut e = (at + after).min(text.len());
    while e < text.len() && !text.is_char_boundary(e) {
        e += 1;
    }
    &text[s..e]
}

const LOID_STOP: &[&str] = &[
    "loid", "password", "passwd", "authentication", "auth", "value", "input", "type", "text",
    "name", "id", "class", "style", "function", "return", "var", "document", "getelementbyid",
    "maxlength", "size", "disabled", "readonly", "true", "false", "null", "undefined", "asp",
    "html", "body", "form", "table", "width", "height", "align", "center", "font", "color",
    "register", "registration", "status", "loidreg", "loidcfg", "ontauth", "checkcode",
];

fn extract(pages: &[Page]) -> Extracted {
    let mut ex = Extracted::default();
    for page in pages {
        let text = &page.text;
        let lower = text.to_ascii_lowercase();
        // Exact LOID + LOID password pair, e.g.
        // new stAuthGetLoidPwd("LOID...", "password", ...)
        if let Some(at) = lower.find("stauthgetloidpwd") {
            let args = quoted_strings(window_around(text, at, 0, 400));
            if args.len() >= 2 && args[0].len() >= 8 {
                ex.loids.insert(args[0].clone());
                ex.exact_loid = Some(args[0].clone());
                if ex.loid_password.is_none() {
                    ex.loid_password = Some(args[1].clone());
                }
            }
        }

        // Original-device info: PON mode/state, ONT ID, optical power.
        for kw in ["ontponmode", "ponmode", "pon mode"] {
            if ex.pon_mode.is_some() { break; }
            if let Some(at) = lower.find(kw) {
                for q in quoted_strings(window_around(text, at, 0, 120)) {
                    let ql = q.to_ascii_lowercase();
                    if ["gpon", "epon", "xg-pon", "xgpon", "xgs-pon"].contains(&ql.as_str()) {
                        ex.pon_mode = Some(ql.to_ascii_uppercase());
                        break;
                    }
                }
            }
        }
        for state in ["o5", "o4", "o3", "o2", "o1"] {
            if ex.pon_state.is_some() { break; }
            let mut from = 0usize;
            while let Some(rel) = lower[from..].find(state) {
                let at = from + rel;
                let window = window_around(&lower, at, 60, 60);
                if ["state", "status", "operation", "register", "pon", "ont", "状态", "注册"]
                    .iter().any(|k| window.contains(k))
                {
                    ex.pon_state = Some(state.to_ascii_uppercase());
                    break;
                }
                from = at + 2;
                if from >= lower.len() { break; }
            }
        }
        if ex.ont_id.is_none() {
            for kw in ["ont id", "ontid", "onu id", "onuid"] {
                if let Some(at) = lower.find(kw) {
                    let window = window_around(text, at + kw.len(), 0, 60);
                    if let Some(tok) = tokens(window).into_iter().find(|t| {
                        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) && t.len() <= 4
                    }) {
                        ex.ont_id = Some(tok);
                        break;
                    }
                }
            }
        }
        {
            let mut from = 0usize;
            while let Some(rel) = lower[from..].find("dbm") {
                let at = from + rel;
                let before = &text[..at];
                let num: String = before.chars().rev()
                    .skip_while(|c| c.is_whitespace())
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect::<String>().chars().rev().collect();
                if num.chars().any(|c| c.is_ascii_digit()) && num.len() >= 3 {
                    let value = format!("{} dBm", num.trim_start_matches('.'));
                    let ctx = window_around(&lower, at, 100, 0);
                    let last_pos = |keys: &[&str]| keys.iter().filter_map(|k| ctx.rfind(k)).max();
                    let rx_pos = last_pos(&["rx", "receive", "接收", "收光"]);
                    let tx_pos = last_pos(&["tx", "transmit", "发送", "发光"]);
                    match (rx_pos, tx_pos) {
                        (Some(r), Some(t)) if t > r => {
                            if ex.tx_dbm.is_none() { ex.tx_dbm = Some(value); }
                        }
                        (Some(_), _) => {
                            if ex.rx_dbm.is_none() { ex.rx_dbm = Some(value); }
                        }
                        (None, Some(_)) => {
                            if ex.tx_dbm.is_none() { ex.tx_dbm = Some(value); }
                        }
                        (None, None) => {}
                    }
                }
                from = at + 3;
                if from >= lower.len() { break; }
            }
        }
        // Super-admin password only if an account page exposes it in plain
        // text next to telecomadmin. Normal useradmin pages do not.
        if page.url.to_ascii_lowercase().contains("account")
            || page.url.to_ascii_lowercase().contains("accout")
        {
            if let Some(at) = lower.find("telecomadmin") {
                let window = window_around(text, at, 0, 500);
                let wl = window.to_ascii_lowercase();
                if let Some(pat) = wl.find("password") {
                    for q in quoted_strings(&window[pat..]) {
                        if q.len() >= 4
                            && q.len() <= 64
                            && !q.chars().all(|c| c == '*')
                            && !q.eq_ignore_ascii_case("telecomadmin")
                            && !q.to_ascii_lowercase().contains("password")
                        {
                            ex.super_password_found = Some(q);
                            break;
                        }
                    }
                }
            }
        }
        // LOID candidates near "loid"
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find("loid") {
            let at = search_from + rel;
            let start = at.saturating_sub(40);
            let end = (at + 260).min(text.len());
            // snap to char boundaries (lossy text may hold multibyte)
            let mut s = start;
            while s > 0 && !text.is_char_boundary(s) { s -= 1; }
            let mut e = end;
            while e < text.len() && !text.is_char_boundary(e) { e += 1; }
            let window = &text[s..e];
            for tok in tokens(window) {
                let t = tok.trim_matches(|c| c == '.' || c == ':' || c == '-');
                let lt = t.to_ascii_lowercase();
                let junk = [
                    "menu", "table", "add", "conf", "height", "margin", "padding",
                    "weight", "font", "color", "style", "class", "function",
                    "document", "element", "width", "border", "align",
                ]
                .iter()
                .any(|j| lt.contains(j));
                if t.len() >= 10
                    && t.len() <= 32
                    && !junk
                    && !LOID_STOP.contains(&lt.as_str())
                    && (!lt.contains("loid")
                        || (t.len() >= 12
                            && t.chars().filter(|c| c.is_ascii_digit()).count() >= 4))
                    && t.chars().filter(|c| c.is_ascii_digit()).count() >= 4
                    && t.chars().any(|c| c.is_ascii_alphabetic())
                    && !lt.ends_with(".asp")
                    && !is_hex(t) // 16-hex is SN, handled below
                {
                    ex.loids.insert(t.to_string());
                }
            }
            search_from = at + 4;
            if search_from >= lower.len() {
                break;
            }
        }
        for tok in tokens(text) {
            let t = tok.trim_matches(|c| c == '.' || c == ':');
            // SN: 16 hex, or HWTC + 8
            if t.len() == 16 && is_hex(t) && t.chars().any(|c| c.is_ascii_alphabetic()) {
                ex.sns.insert(t.to_ascii_uppercase());
            }
            if t.len() == 12
                && t[..4].eq_ignore_ascii_case("HWTC")
                && is_hex(&t[4..])
            {
                ex.sns.insert(t.to_ascii_uppercase());
            }
            // MAC
            let parts: Vec<&str> = t.split(|c| c == ':' || c == '-').collect();
            if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && is_hex(p)) {
                ex.macs.insert(t.to_ascii_uppercase());
            }
            // WAN connection names
            let up = t.to_ascii_uppercase();
            if up.contains("_VID_") {
                if let Some(pos) = up.find("_VID_") {
                    let num: String = up[pos + 5..].chars().take_while(|c| c.is_ascii_digit()).collect();
                    if !num.is_empty() {
                        ex.vlans.insert(format!("{} -> VLAN {}", up, num));
                    }
                }
            }
            // software version V3R017C10S102 style
            if t.len() >= 8
                && (t.starts_with("V3R") || t.starts_with("V5R") || t.starts_with("V2R"))
                && t.chars().filter(|c| c.is_ascii_digit()).count() >= 5
            {
                ex.versions.insert(t.to_string());
            }
            // hardware version like 393.A / AF6.E
            if t.len() == 5 {
                let b = t.as_bytes();
                if b[3] == b'.'
                    && b[4].is_ascii_alphabetic()
                    && b[..3].iter().all(|c| c.is_ascii_alphanumeric())
                    && b[..3].iter().any(|c| c.is_ascii_digit())
                {
                    ex.versions.insert(format!("硬件版本 {}", t));
                }
            }
            if up == "HG8120C" || up == "HG8120" {
                ex.models.insert(up.clone());
            }
        }
    }
    ex
}

fn sn_letter_form(sn: &str) -> Option<String> {
    if sn.len() == 16 && is_hex(sn) {
        let mut out = String::new();
        for i in 0..4 {
            let byte = u8::from_str_radix(&sn[i * 2..i * 2 + 2], 16).ok()?;
            if byte.is_ascii_graphic() {
                out.push(byte as char);
            } else {
                return None;
            }
        }
        out.push_str(&sn[8..]);
        Some(out)
    } else {
        None
    }
}

// ---------- crawling ----------
const BLACKLIST: &[&str] = &[
    "reboot", "reset", "restore", "delete", "del", "set.cgi", "apply", "logout",
    "upgrade", "enabletelnet", "telnetenable", "backupcfg", "save",
];
fn blacklisted(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    BLACKLIST.iter().any(|b| l.contains(b))
}

const CANDIDATES: &[&str] = &[
    "/html/ssmp/loid/loid.asp",
    "/html/bbsp/loid/loid.asp",
    "/html/amp/ontauth/password.asp",
    "/html/ssmp/deviceinfo/e8cdeviceinfo.asp",
    "/html/ssmp/deviceinfo/deviceinfo.asp",
    "/html/bbsp/waninfo/waninfoe8c.asp",
    "/html/bbsp/waninfo/waninfo.asp",
    "/html/amp/opticinfo/e8ceponlink_user.asp",
    "/html/amp/opticinfo/opticinfo.asp",
    "/html/ssmp/accoutcfg/e8caccount.asp",
];

fn output_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // probe writability
            let probe = dir.join(".ont-extract-probe");
            if std::fs::write(&probe, b"").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return dir.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn print_unreachable_help(ip: &str) {
    println!("\n[失败] 连不上光猫管理页 http://{}/ ，或打开的不是华为光猫。", ip);
    println!("请按下面检查后重新双击本程序：");
    println!("  1. 关掉电脑 WiFi（不然可能连到主路由，不是光猫）；");
    println!("  2. 电脑网线插光猫 LAN2 口，看 LAN2 灯亮不亮；");
    println!("  3. 有线网卡手动设 IP：192.168.1.2，掩码 255.255.255.0，网关 192.168.1.1；");
    println!("  4. 还不行就临时拔下主路由，电脑网线改插光猫 LAN1 口再试；");
    println!("  5. 光纤不要拔、光猫不要断电、不要按复位键。");
}

fn main() {
    win::setup_utf8();
    let args: Vec<String> = std::env::args().collect();
    let target = args.get(1).cloned().unwrap_or_else(|| "192.168.1.1".to_string());
    let (host, port) = match target.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => {
            (h.to_string(), p.parse::<u16>().unwrap_or(80))
        }
        _ => (target.clone(), 80),
    };
    println!("8120C 换猫数据提取 v1.2（只读，十一样 + 原机信息）");
    println!("目标光猫: {}:{}", host, port);

    let mut client = Client { host: host.clone(), port, cookie: None };
    let mut pages: Vec<Page> = Vec::new();
    let mut fetch_log: Vec<String> = Vec::new();

    // 1. verify it is a Huawei ONT
    let root = match client.get("/") {
        Ok(r) => r,
        Err(e) => {
            println!("连接失败: {}", e);
            print_unreachable_help(&host);
            pause_if_needed();
            std::process::exit(2);
        }
    };
    let root_text = root.text();
    let root_lower = root_text.to_ascii_lowercase();
    let markers = ["huawei", "echolife", "useradmin", "telecomadmin", "hg8120", "login"];
    let hits = markers.iter().filter(|m| root_lower.contains(**m)).count();
    fetch_log.push(format!("GET / -> {} ({} bytes)", root.status, root.body.len()));
    if hits == 0 {
        println!("打开的页面不像华为光猫（可能是主路由页面）。");
        print_unreachable_help(&host);
        pause_if_needed();
        std::process::exit(2);
    }
    println!("已确认是华为光猫页面（特征命中 {} 项）。", hits);
    pages.push(Page { url: "/".into(), text: root_text });

    // 2. unauthenticated pages that sometimes expose LOID
    for path in ["/loidreg.asp", "/asp/GetRegStatusInfo.asp"] {
        match client.get(path) {
            Ok(r) => {
                fetch_log.push(format!("GET {} -> {} ({} bytes)", path, r.status, r.body.len()));
                pages.push(Page { url: path.into(), text: r.text() });
            }
            Err(e) => fetch_log.push(format!("GET {} -> 失败 {}", path, e)),
        }
    }
    // 3. One login attempt. Default to the super-admin account so the
    // entered super password can be saved in the local output file.
    let env_user = std::env::var("ONT_USER").ok();
    let env_pass = std::env::var("ONT_PASS").ok();
    let (username, password) = if let (Some(u), Some(p)) = (env_user, env_pass) {
        (u, p)
    } else {
        println!("\n保存超密：账号直接回车 = telecomadmin，密码填超级密码。");
        println!("只有标签上的普通账号时，账号请输入 useradmin（超密将标为未获取）。");
        let u = read_line_prompt("光猫账号: ");
        let u = if u.is_empty() { "telecomadmin".to_string() } else { u };
        println!("请输入对应密码（输入时不显示；会保存到本机输出文件；直接回车 = 跳过登录）");
        let p = win::without_echo(|| read_line_prompt("密码: "));
        (u, p)
    };

    let login_note: String;
    let mut login_ok = false;
    if password.is_empty() {
        login_note = "已跳过登录（未输入密码）".to_string();
        println!("{}", login_note);
    } else {
        println!("正在登录（只试一次，失败不重试，避免锁定）...");
        match do_login(&mut client, &username, &password) {
            Ok(note) => {
                login_ok = true;
                login_note = note.clone();
                println!("{}", note);
            }
            Err(e) => {
                login_note = format!("登录失败: {}。不再重试，避免锁定账号。", e);
                println!("{}", login_note);
            }
        }
    }

    // 4. Fetch only the pages that carry the eleven replacement items.
    for path in CANDIDATES {
        if blacklisted(path) {
            continue;
        }
        match client.get(path) {
            Ok(r) => {
                fetch_log.push(format!("{} -> {}", path, r.status));
                pages.push(Page {
                    url: path.to_string(),
                    text: r.text(),
                });
            }
            Err(e) => fetch_log.push(format!("{} -> 失败 {}", path, e)),
        }
    }

    // 5. Pick one value per item and write one local file.
    let ex = extract(&pages);
    let dir = output_dir();
    let missing = "（未取到）".to_string();

    let loid = ex
        .exact_loid
        .clone()
        .or_else(|| {
            ex.loids
                .iter()
                .max_by_key(|l| {
                    let digits = l.chars().filter(|c| c.is_ascii_digit()).count();
                    (digits, l.len())
                })
                .cloned()
        })
        .unwrap_or_else(|| missing.clone());
    let loid_password = match &ex.loid_password {
        Some(p) if p.is_empty() => "（空）".to_string(),
        Some(p) => p.clone(),
        None => missing.clone(),
    };
    let sn_hex = ex
        .sns
        .iter()
        .find(|s| s.len() == 16)
        .cloned()
        .or_else(|| ex.sns.iter().next().cloned())
        .unwrap_or_else(|| missing.clone());
    let sn_letter = sn_letter_form(&sn_hex).unwrap_or_else(|| {
        if sn_hex.len() == 12 { sn_hex.clone() } else { missing.clone() }
    });
    let vendor = if sn_letter.len() >= 4 && sn_letter != missing {
        sn_letter[..4].to_string()
    } else {
        missing.clone()
    };
    let mac = ex.macs.iter().next().cloned().unwrap_or_else(|| missing.clone());
    let equipment = ex
        .models
        .iter()
        .find(|m| *m == "HG8120C")
        .cloned()
        .or_else(|| ex.models.iter().next().cloned())
        .unwrap_or_else(|| missing.clone());
    let hw_version = ex
        .versions
        .iter()
        .find(|v| v.starts_with("硬件版本 "))
        .map(|v| v.trim_start_matches("硬件版本 ").to_string())
        .unwrap_or_else(|| missing.clone());
    let sw_version = ex
        .versions
        .iter()
        .find(|v| v.starts_with('V'))
        .cloned()
        .unwrap_or_else(|| missing.clone());
    let vlan_of = |keys: &[&str]| -> String {
        ex.vlans
            .iter()
            .find(|v| keys.iter().any(|k| v.contains(k)))
            .and_then(|v| v.rsplit("VLAN ").next().map(|n| n.to_string()))
            .unwrap_or_else(|| missing.clone())
    };
    let internet_vlan = vlan_of(&["INTERNET"]);
    let iptv_vlan = vlan_of(&["OTHER_B", "IPTV"]);

    let (super_account, super_password) = if let Some(p) = &ex.super_password_found {
        ("telecomadmin".to_string(), p.clone())
    } else if username.eq_ignore_ascii_case("telecomadmin") && login_ok {
        (username.clone(), password.clone())
    } else if username.eq_ignore_ascii_case("telecomadmin") {
        (
            username.clone(),
            "（未保存：登录未成功，不能确认密码正确）".to_string(),
        )
    } else {
        (
            "telecomadmin".to_string(),
            "（未获取：普通账号网页里读不到超密，用 telecomadmin 登录运行一次即可保存）"
                .to_string(),
        )
    };

    let mut out = String::new();
    out.push_str("8120C 换猫数据（本地保存，不要外发）\n");
    out.push_str(&format!("光猫地址: {}:{}  登录: {}\n\n", host, port, login_note));
    out.push_str(&format!("1. LOID: {}\n", loid));
    out.push_str(&format!("2. LOID 密码: {}\n", loid_password));
    out.push_str(&format!("3. SN: {}（字母形式 {}）\n", sn_hex, sn_letter));
    out.push_str(&format!("4. MAC: {}\n", mac));
    out.push_str(&format!("5. Vendor ID: {}\n", vendor));
    out.push_str(&format!("6. Equipment ID: {}\n", equipment));
    out.push_str(&format!("7. 硬件版本: {}\n", hw_version));
    out.push_str(&format!("8. 软件版本: {}\n", sw_version));
    out.push_str(&format!("9. 上网 VLAN: {}\n", internet_vlan));
    out.push_str(&format!("10. IPTV VLAN: {}\n", iptv_vlan));
    out.push_str(&format!("11. 超密账号: {}\n", super_account));
    out.push_str(&format!("    超级密码: {}\n", super_password));
    let ordinary_password = if username.eq_ignore_ascii_case("useradmin") && login_ok {
        password.clone()
    } else if username.eq_ignore_ascii_case("useradmin") {
        "（未保存：登录未成功，不能确认密码正确）".to_string()
    } else {
        "（未保存：本次用超密登录）".to_string()
    };
    out.push_str("\n[原机信息]\n");
    out.push_str(&format!("原机型号: {}\n", equipment));
    out.push_str(&format!("管理 IP: {}:{}\n", host, port));
    out.push_str(&format!("PON 模式: {}\n", ex.pon_mode.clone().unwrap_or_else(|| missing.clone())));
    out.push_str(&format!("PON 状态: {}\n", ex.pon_state.clone().unwrap_or_else(|| missing.clone())));
    out.push_str(&format!("ONT ID: {}\n", ex.ont_id.clone().unwrap_or_else(|| missing.clone())));
    out.push_str(&format!("接收光功率: {}\n", ex.rx_dbm.clone().unwrap_or_else(|| missing.clone())));
    out.push_str(&format!("发送光功率: {}\n", ex.tx_dbm.clone().unwrap_or_else(|| missing.clone())));
    out.push_str("全部业务 VLAN:\n");
    if ex.vlans.is_empty() {
        out.push_str(&format!("  {}\n", missing));
    } else {
        for v in &ex.vlans {
            out.push_str(&format!("  {}\n", v));
        }
    }
    out.push_str("普通账号: useradmin\n");
    out.push_str(&format!("普通密码: {}\n", ordinary_password));
    out.push_str("\n抓取记录:\n");
    for l in &fetch_log {
        out.push_str(&format!("  {}\n", l));
    }

    let out_path = dir.join("8120C-11items-local-only.txt");
    let write_result = std::fs::write(&out_path, &out);

    let masked_password = |p: &str| -> String {
        if p.starts_with('（') {
            p.to_string()
        } else {
            format!("***（{} 位）", p.chars().count())
        }
    };
    println!("\n========== 换猫数据（脱敏显示） ==========");
    println!("1. LOID: {}", mask_middle(&loid));
    println!("2. LOID 密码: {}", masked_password(&loid_password));
    println!("3. SN: {}（字母形式 {}）", mask_middle(&sn_hex), mask_middle(&sn_letter));
    println!("4. MAC: {}", mask_mac(&mac));
    println!("5. Vendor ID: {}", vendor);
    println!("6. Equipment ID: {}", equipment);
    println!("7. 硬件版本: {}", hw_version);
    println!("8. 软件版本: {}", sw_version);
    println!("9. 上网 VLAN: {}", internet_vlan);
    println!("10. IPTV VLAN: {}", iptv_vlan);
    println!("11. 超密账号: {}", super_account);
    println!("    超级密码: {}", masked_password(&super_password));
    println!("[原机信息]");
    println!("原机型号: {}  管理 IP: {}:{}", equipment, host, port);
    println!(
        "PON 模式: {}  PON 状态: {}  ONT ID: {}",
        ex.pon_mode.clone().unwrap_or_else(|| missing.clone()),
        ex.pon_state.clone().unwrap_or_else(|| missing.clone()),
        ex.ont_id.clone().unwrap_or_else(|| missing.clone())
    );
    println!(
        "接收光功率: {}  发送光功率: {}",
        ex.rx_dbm.clone().unwrap_or_else(|| missing.clone()),
        ex.tx_dbm.clone().unwrap_or_else(|| missing.clone())
    );
    println!("全部业务 VLAN: {}", if ex.vlans.is_empty() { missing.clone() } else { ex.vlans.iter().cloned().collect::<Vec<_>>().join("; ") });
    println!("普通账号: useradmin  普通密码: {}", masked_password(&ordinary_password));
    println!("==========================================");
    match write_result {
        Ok(()) => println!("已保存到: {}（含完整数据和超密，不要外发）", out_path.display()),
        Err(e) => println!("[警告] 文件写入失败: {}。完整数据未保存。", e),
    }
    if loid == missing {
        println!("\n[提示] 这次没取到 LOID，不要反复登录重试，避免锁定。");
    }
    pause_if_needed();
}

fn do_login(client: &mut Client, username: &str, password: &str) -> Result<String, String> {
    let mut conn = client.connect().map_err(|e| e.to_string())?;
    let init_cookie = "Cookie=body:Language:chinese:id=-1";
    let token_resp = client
        .send_on(&mut conn, "POST", "/asp/GetRandCount.asp", Some(""), true, Some(init_cookie))
        .map_err(|e| format!("取登录令牌失败 {}", e))?;
    let token_raw = token_resp.text();
    let token = token_raw
        .trim_start_matches('\u{feff}')
        .trim()
        .to_string();
    if token.is_empty() {
        return Err("登录令牌为空（固件登录方式可能不同）".to_string());
    }
    let body = format!(
        "UserName={}&PassWord={}&Language=chinese&x.X_HW_Token={}",
        username,
        base64_encode(password.as_bytes()),
        token
    );
    let resp = client
        .send_on(&mut conn, "POST", "/login.cgi", Some(&body), false, Some(init_cookie))
        .map_err(|e| format!("提交登录失败 {}", e))?;
    // capture session cookie
    let mut cookies: Vec<String> = Vec::new();
    for (k, v) in &resp.headers {
        if k.eq_ignore_ascii_case("set-cookie") {
            if let Some(first) = v.split(';').next() {
                let first = first.trim();
                if !first.is_empty() {
                    cookies.push(first.to_string());
                }
            }
        }
    }
    if !cookies.is_empty() {
        client.cookie = Some(cookies.join("; "));
    }
    let text = resp.text();
    let lower = text.to_ascii_lowercase();
    let looks_logged_in = resp.status == 302
        || lower.contains("frame.asp")
        || lower.contains("index.asp")
        || lower.contains("logout")
        || !cookies.is_empty();
    if looks_logged_in {
        Ok(format!("登录请求完成（HTTP {}），继续只读抓取页面。", resp.status))
    } else {
        Err(format!("光猫未确认登录（HTTP {}），可能密码不对或固件不同", resp.status))
    }
}
