//! Pure logic: URL/search normalization, adblock rule parsing/matching,
//! userscript @match, Via bookmarks.html parsing, base64/hex, SHA-256 +
//! ChaCha20 (password-vault backup encryption), WebDAV URL building.
//! No Windows dependencies so it can be unit-tested on Linux with
//! `rustc --test src/logic.rs`.
#![allow(dead_code)]

use std::collections::HashSet;

// ---------- URL / search ----------
pub fn search_url(engine: &str, query: &str) -> String {
    let q = url_encode(query);
    match engine {
        "google" => format!("https://www.google.com/search?q={q}"),
        "bing" => format!("https://www.bing.com/search?q={q}"),
        "duckduckgo" => format!("https://duckduckgo.com/?q={q}"),
        _ => format!("https://www.baidu.com/s?wd={q}"),
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Address-bar input -> URL. Bare domains get https://, anything that
/// does not look like a host becomes a search with the chosen engine.
pub fn normalize_input(raw: &str, engine: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s.contains("://") || s.starts_with("about:") || s.starts_with("data:") {
        return Some(s.to_string());
    }
    let host_part = s.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_part.split(':').next().unwrap_or("");
    let looks_host = !s.contains(char::is_whitespace)
        && (host == "localhost"
            || (host.contains('.')
                && host
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
                && host.rsplit('.').next().map(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or(false)));
    if looks_host {
        let scheme = if host == "localhost" { "http" } else { "https" };
        Some(format!("{scheme}://{s}"))
    } else {
        Some(search_url(engine, s))
    }
}

pub fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#', '@']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    host.split(':').next().unwrap_or("").to_ascii_lowercase()
}

// ---------- adblock rules ----------
#[derive(Default, Clone)]
pub struct AdRules {
    pub domains: HashSet<String>,
    pub substrings: Vec<String>,
    pub hide_generic: Vec<String>,
    pub hide_by_domain: Vec<(String, String)>, // (domain, selector)
}

impl AdRules {
    pub fn merge(&mut self, other: AdRules) {
        self.domains.extend(other.domains);
        self.substrings.extend(other.substrings);
        self.hide_generic.extend(other.hide_generic);
        self.hide_by_domain.extend(other.hide_by_domain);
    }
    pub fn count(&self) -> usize {
        self.domains.len() + self.substrings.len() + self.hide_generic.len() + self.hide_by_domain.len()
    }
    /// Block if host or any parent domain is listed, or a substring rule
    /// matches the URL. Document navigations are never blocked by the
    /// caller; this is for subresources.
    pub fn blocks(&self, url: &str) -> bool {
        let host = host_of(url);
        if !host.is_empty() {
            let mut h = host.as_str();
            loop {
                if self.domains.contains(h) {
                    return true;
                }
                match h.find('.') {
                    Some(i) => h = &h[i + 1..],
                    None => break,
                }
                if !h.contains('.') {
                    break;
                }
            }
        }
        let lower = url.to_ascii_lowercase();
        self.substrings.iter().any(|s| lower.contains(s.as_str()))
    }
    pub fn hide_selectors_for(&self, url: &str) -> Vec<String> {
        let host = host_of(url);
        let mut out = self.hide_generic.clone();
        for (d, sel) in &self.hide_by_domain {
            if host == *d || host.ends_with(&format!(".{d}")) {
                out.push(sel.clone());
            }
        }
        out.truncate(400);
        out
    }
}

/// Parse ABP / hosts / plain-domain rule text. Unsupported ABP options
/// are tolerated: `||domain^$script` still yields the domain.
pub fn parse_rules(text: &str) -> AdRules {
    let mut r = AdRules::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
            continue;
        }
        if line.starts_with("@@") {
            continue; // exceptions: ignored (documented simplification)
        }
        if let Some(idx) = line.find("##") {
            let (domains, sel) = line.split_at(idx);
            let sel = sel[2..].trim();
            if sel.is_empty() || sel.len() > 300 {
                continue;
            }
            if domains.is_empty() {
                if r.hide_generic.len() < 2000 {
                    r.hide_generic.push(sel.to_string());
                }
            } else {
                for d in domains.split(',') {
                    let d = d.trim().trim_start_matches('~');
                    if !d.is_empty() && r.hide_by_domain.len() < 4000 {
                        r.hide_by_domain.push((d.to_ascii_lowercase(), sel.to_string()));
                    }
                }
            }
            continue;
        }
        if line.contains("#@#") || line.contains("#?#") || line.contains("#$#") {
            continue;
        }
        // hosts format: 0.0.0.0 domain / 127.0.0.1 domain
        let mut parts = line.split_whitespace();
        if let (Some(ip), Some(dom)) = (parts.next(), parts.next()) {
            if (ip == "0.0.0.0" || ip == "127.0.0.1" || ip == "::1")
                && dom.contains('.')
                && !dom.contains('/')
            {
                r.domains.insert(dom.to_ascii_lowercase());
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("||") {
            let dom: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
                .collect();
            if dom.contains('.') {
                r.domains.insert(dom.to_ascii_lowercase());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix('|') {
            let pat = rest.split('$').next().unwrap_or("").trim_end_matches('|');
            if pat.len() >= 6 && r.substrings.len() < 3000 {
                r.substrings.push(pat.to_ascii_lowercase());
            }
            continue;
        }
        // plain domain or url substring rule
        let pat = line.split('$').next().unwrap_or("");
        if pat.contains('.')
            && !pat.contains(char::is_whitespace)
            && pat.chars().all(|c| c.is_ascii_alphanumeric() || ".-_/*".contains(c))
        {
            let clean = pat.trim_matches('*');
            if clean.contains('/') {
                if r.substrings.len() < 3000 {
                    r.substrings.push(clean.to_ascii_lowercase());
                }
            } else if clean.contains('.') {
                r.domains.insert(clean.to_ascii_lowercase());
            }
        }
    }
    r
}

pub const BUILTIN_RULES: &str = "\
||doubleclick.net^\n||googlesyndication.com^\n||googleadservices.com^\n\
||adservice.google.com^\n||pagead2.googlesyndication.com^\n||amazon-adsystem.com^\n\
||adsystem.com^\n||adnxs.com^\n||rubiconproject.com^\n||pubmatic.com^\n\
||openx.net^\n||criteo.com^\n||criteo.net^\n||taboola.com^\n||outbrain.com^\n\
||scorecardresearch.com^\n||quantserve.com^\n||adsrvr.org^\n||bidswitch.net^\n\
||smartadserver.com^\n||adform.net^\n||yieldmo.com^\n||sharethrough.com^\n\
||3lift.com^\n||teads.tv^\n||moatads.com^\n||adsafeprotected.com^\n\
||c.amazon-adsystem.com^\n||pos.baidu.com^\n||cpro.baidu.com^\n||hm.baidu.com^\n\
||tanx.com^\n||alimama.com^\n||mmstat.com^\n||cnzz.com^\n||umeng.com^\n\
||appsflyer.com^\n||adjust.com^\n||branch.io^\n||hotjar.com^\n||fullstory.com^\n\
##.ad-banner\n##.adsbygoogle\n##ins.adsbygoogle\n##[id^=\"google_ads\"]\n\
##.advertisement\n##.ad-container\n";

// ---------- userscript @match ----------
/// Match pattern like `*://*.example.com/*`, `https://example.com/path*`,
/// `*://*/*`. Scheme `*` means http/https.
pub fn match_pattern(pattern: &str, url: &str) -> bool {
    let p = pattern.trim();
    if p == "<all_urls>" || p == "*://*/*" || p == "*" {
        return url.starts_with("http://") || url.starts_with("https://");
    }
    let (pscheme, prest) = match p.split_once("://") {
        Some(v) => v,
        None => return false,
    };
    let (uscheme, urest) = match url.split_once("://") {
        Some(v) => v,
        None => return false,
    };
    if pscheme != "*" && !pscheme.eq_ignore_ascii_case(uscheme) {
        return false;
    }
    if pscheme == "*" && uscheme != "http" && uscheme != "https" {
        return false;
    }
    let (phost, ppath) = match prest.find('/') {
        Some(i) => (&prest[..i], &prest[i..]),
        None => (prest, "/*"),
    };
    let (uhostport, upath) = match urest.find('/') {
        Some(i) => (&urest[..i], &urest[i..]),
        None => (urest, "/"),
    };
    let uhost = uhostport.split(':').next().unwrap_or("").to_ascii_lowercase();
    let phost = phost.to_ascii_lowercase();
    let host_ok = if phost == "*" {
        true
    } else if let Some(suffix) = phost.strip_prefix("*.") {
        uhost == suffix || uhost.ends_with(&format!(".{suffix}"))
    } else {
        uhost == phost
    };
    if !host_ok {
        return false;
    }
    glob_match(ppath, upath)
}

pub fn glob_match(pat: &str, text: &str) -> bool {
    // iterative wildcard match, '*' only
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Extract @name/@match/@include/@version/@description from a
/// ==UserScript== header. Returns (name, matches, version).
pub fn parse_userscript_header(code: &str) -> (String, Vec<String>, String) {
    let mut name = String::new();
    let mut matches = Vec::new();
    let mut version = String::new();
    for line in code.lines().take(80) {
        let l = line.trim().trim_start_matches('/').trim();
        if let Some(v) = l.strip_prefix("@name") {
            if name.is_empty() {
                name = v.trim().to_string();
            }
        } else if let Some(v) = l.strip_prefix("@match") {
            matches.push(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix("@include") {
            matches.push(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix("@version") {
            version = v.trim().to_string();
        }
        if l.contains("==/UserScript==") {
            break;
        }
    }
    (name, matches, version)
}

// ---------- Via / Netscape bookmarks.html ----------
pub fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// Parse `<A HREF="url">title</A>` entries (Via export format).
pub fn parse_bookmarks_html(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(i) = lower[pos..].find("href=") {
        let start = pos + i + 5;
        let rest = &html[start..];
        let (url, adv) = if let Some(r) = rest.strip_prefix('"') {
            match r.find('"') {
                Some(e) => (r[..e].to_string(), e + 2),
                None => break,
            }
        } else if let Some(r) = rest.strip_prefix('\'') {
            match r.find('\'') {
                Some(e) => (r[..e].to_string(), e + 2),
                None => break,
            }
        } else {
            let e = rest.find([' ', '>']).unwrap_or(rest.len());
            (rest[..e].to_string(), e)
        };
        let after = start + adv;
        // title between next '>' and '</a'
        let title = (|| {
            let gt = html[after..].find('>')? + after + 1;
            let end = lower[gt..].find("</a")? + gt;
            Some(html_unescape(html[gt..end].trim()))
        })()
        .unwrap_or_default();
        let url = html_unescape(url.trim());
        if (url.starts_with("http://") || url.starts_with("https://")) && !url.is_empty() {
            out.push((if title.is_empty() { url.clone() } else { title }, url));
        }
        pos = after;
        if pos >= html.len() {
            break;
        }
    }
    out
}

// ---------- encoding ----------
const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(B64[(b[0] >> 2) as usize] as char);
        out.push(B64[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { B64[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::new();
    for c in s.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        vals.push(B64.iter().position(|&x| x == c)? as u8);
    }
    let mut out = Vec::new();
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        out.push((chunk[0] << 2) | (chunk[1] >> 4));
        if chunk.len() > 2 {
            out.push(((chunk[1] & 15) << 4) | (chunk[2] >> 2));
        }
        if chunk.len() > 3 {
            out.push(((chunk[2] & 3) << 6) | chunk[3]);
        }
    }
    Some(out)
}
pub fn hex_encode(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------- SHA-256 ----------
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i*4], block[i*4+1], block[i*4+2], block[i*4+3]]);
        }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].iter().enumerate() {
            h[i] = h[i].wrapping_add(*v);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[i*4..i*4+4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

// ---------- ChaCha20 + password backup ----------
fn chacha_block(key: &[u8; 32], nonce: &[u8; 12], counter: u32) -> [u8; 64] {
    let mut st = [0u32; 16];
    st[0..4].copy_from_slice(&[0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]);
    for i in 0..8 {
        st[4 + i] = u32::from_le_bytes([key[i*4], key[i*4+1], key[i*4+2], key[i*4+3]]);
    }
    st[12] = counter;
    for i in 0..3 {
        st[13 + i] = u32::from_le_bytes([nonce[i*4], nonce[i*4+1], nonce[i*4+2], nonce[i*4+3]]);
    }
    let orig = st;
    macro_rules! qr {
        ($a:expr,$b:expr,$c:expr,$d:expr) => {{
            st[$a] = st[$a].wrapping_add(st[$b]); st[$d] ^= st[$a]; st[$d] = st[$d].rotate_left(16);
            st[$c] = st[$c].wrapping_add(st[$d]); st[$b] ^= st[$c]; st[$b] = st[$b].rotate_left(12);
            st[$a] = st[$a].wrapping_add(st[$b]); st[$d] ^= st[$a]; st[$d] = st[$d].rotate_left(8);
            st[$c] = st[$c].wrapping_add(st[$d]); st[$b] ^= st[$c]; st[$b] = st[$b].rotate_left(7);
        }};
    }
    for _ in 0..10 {
        qr!(0,4,8,12); qr!(1,5,9,13); qr!(2,6,10,14); qr!(3,7,11,15);
        qr!(0,5,10,15); qr!(1,6,11,12); qr!(2,7,8,13); qr!(3,4,9,14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        out[i*4..i*4+4].copy_from_slice(&st[i].wrapping_add(orig[i]).to_le_bytes());
    }
    out
}

pub fn chacha20_xor(key: &[u8; 32], nonce: &[u8; 12], data: &mut [u8]) {
    let mut counter = 0u32;
    for chunk in data.chunks_mut(64) {
        let ks = chacha_block(key, nonce, counter);
        counter += 1;
        for (i, b) in chunk.iter_mut().enumerate() {
            *b ^= ks[i];
        }
    }
}

fn derive_key(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut cur = Vec::new();
    cur.extend_from_slice(salt);
    cur.extend_from_slice(password.as_bytes());
    let mut h = sha256(&cur);
    for _ in 0..50_000 {
        let mut v = Vec::with_capacity(32 + salt.len());
        v.extend_from_slice(&h);
        v.extend_from_slice(salt);
        h = sha256(&v);
    }
    h
}

/// Backup blob: base64( salt16 | nonce12 | mac32 | ciphertext )
/// mac = SHA256(key || ciphertext). Wrong password -> None.
pub fn encrypt_backup(password: &str, plaintext: &[u8], salt: &[u8; 16], nonce: &[u8; 12]) -> String {
    let key = derive_key(password, salt);
    let mut ct = plaintext.to_vec();
    chacha20_xor(&key, nonce, &mut ct);
    let mut mac_in = key.to_vec();
    mac_in.extend_from_slice(&ct);
    let mac = sha256(&mac_in);
    let mut blob = Vec::new();
    blob.extend_from_slice(salt);
    blob.extend_from_slice(nonce);
    blob.extend_from_slice(&mac);
    blob.extend_from_slice(&ct);
    b64_encode(&blob)
}

pub fn decrypt_backup(password: &str, encoded: &str) -> Option<Vec<u8>> {
    let blob = b64_decode(encoded.trim())?;
    if blob.len() < 16 + 12 + 32 {
        return None;
    }
    let (salt, rest) = blob.split_at(16);
    let (nonce, rest) = rest.split_at(12);
    let (mac, ct) = rest.split_at(32);
    let key = derive_key(password, salt);
    let mut mac_in = key.to_vec();
    mac_in.extend_from_slice(ct);
    if sha256(&mac_in).as_slice() != mac {
        return None;
    }
    let mut pt = ct.to_vec();
    let mut n = [0u8; 12];
    n.copy_from_slice(nonce);
    chacha20_xor(&key, &n, &mut pt);
    Some(pt)
}

// ---------- WebDAV ----------
/// Join server base + directory + file, normalizing slashes. Directory
/// segments are percent-encoded (keeps '/' separators).
pub fn webdav_url(server: &str, dir: &str, file: &str) -> String {
    let base = server.trim().trim_end_matches('/');
    let mut out = base.to_string();
    for seg in dir.trim_matches('/').split('/').filter(|s| !s.is_empty()) {
        out.push('/');
        out.push_str(&url_encode(seg));
    }
    if !file.is_empty() {
        out.push('/');
        out.push_str(&url_encode(file));
    }
    out
}

pub fn basic_auth_header(user: &str, pass: &str) -> String {
    format!("Basic {}", b64_encode(format!("{user}:{pass}").as_bytes()))
}

// ---------- cloud backup versions (WebDAV) ----------
/// Cloud backup file name: MedianBrowser-YYYYMMDD-HHMMSS.zip
/// (HHMM without seconds and an optional "-pre" suffix are also
/// accepted when listing, so older/manual names still show).
/// Returns (year, month, day, hour, minute) when the name matches.
pub fn parse_cloud_backup_name(name: &str) -> Option<(i64, u32, u32, u32, u32)> {
    let stem = name.strip_prefix("MedianBrowser-")?.strip_suffix(".zip")?;
    let stem = stem.strip_suffix("-pre").unwrap_or(stem);
    let (date, time) = stem.split_once('-')?;
    if date.len() != 8 || !(time.len() == 4 || time.len() == 6) {
        return None;
    }
    if !date.bytes().all(|b| b.is_ascii_digit()) || !time.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let y: i64 = date[0..4].parse().ok()?;
    let m: u32 = date[4..6].parse().ok()?;
    let d: u32 = date[6..8].parse().ok()?;
    let hh: u32 = time[0..2].parse().ok()?;
    let mm: u32 = time[2..4].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 {
        return None;
    }
    if time.len() == 6 && time[4..6].parse::<u32>().ok()? > 59 {
        return None;
    }
    Some((y, m, d, hh, mm))
}

/// Display label for a cloud backup name: "2026-12-19 12:40".
pub fn cloud_backup_label(name: &str) -> String {
    match parse_cloud_backup_name(name) {
        Some((y, m, d, hh, mm)) => format!("{y}-{m:02}-{d:02} {hh:02}:{mm:02}"),
        None => name.to_string(),
    }
}

/// Parse a WebDAV PROPFIND (Depth: 1) multistatus body into cloud
/// backup versions: (file name, size bytes), newest first. Only
/// MedianBrowser-日期时间.zip entries are kept; the directory itself
/// and the sync file are ignored. Namespace prefixes vary by server
/// (d:, D:, none), so tags are matched by local name.
pub fn parse_propfind_backups(xml: &str) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for chunk in xml.split("response>").skip(1) {
        // href: text between the first href tag pair in this response
        let Some(href) = xml_tag_text(chunk, "href") else { continue };
        let href = href.trim().trim_end_matches('/');
        let base = href.rsplit('/').next().unwrap_or("");
        let name = percent_decode(base);
        if parse_cloud_backup_name(&name).is_none() {
            continue;
        }
        let size = xml_tag_text(chunk, "getcontentlength")
            .and_then(|t| t.trim().parse::<u64>().ok())
            .unwrap_or(0);
        if !out.iter().any(|(n, _)| *n == name) {
            out.push((name, size));
        }
    }
    // Names embed the datetime, so lexical sort is chronological;
    // newest first. "-pre" sorts after the plain same-second name.
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// Text of the first `<prefix:local>text</prefix:local>` in `xml`.
fn xml_tag_text(xml: &str, local: &str) -> Option<String> {
    let mut rest = xml;
    loop {
        let lt = rest.find('<')?;
        let gt = rest[lt..].find('>')? + lt;
        let tag = &rest[lt + 1..gt];
        let tag_name = tag.trim_start_matches('/').split_whitespace().next().unwrap_or("");
        let tag_local = tag_name.rsplit(':').next().unwrap_or("");
        if tag_local == local && !tag.starts_with('/') && !tag.ends_with('/') {
            let end = rest[gt + 1..].find('<')? + gt + 1;
            return Some(xml_unescape(&rest[gt + 1..end]));
        }
        rest = &rest[gt + 1..];
    }
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Sidebar width: expanded shows titles, collapsed icon strip only.
pub fn sidebar_width(collapsed: bool) -> i32 { if collapsed { 52 } else { 170 } }
/// Split divider ratio clamped so neither pane vanishes.
pub fn split_ratio_clamp(r: f64) -> f64 { if r.is_finite() { r.clamp(0.2, 0.8) } else { 0.5 } }
/// NewWindowRequested decision: redirects / non-user-initiated popups and
/// the immediate follow-up of a host-initiated navigation (home search,
/// shortcut, address bar) stay in the same tab; genuine user clicks on
/// target=_blank links open a new tab.
pub fn new_window_same_tab(user_initiated: bool, redirected: bool, pending_host_nav: bool) -> bool {
    pending_host_nav || redirected || !user_initiated
}

// ---------- memory: background tab suspension ----------
/// Decide whether a tab may be suspended now. Never suspend: the active
/// tab, either split pane, internal pages, tabs playing audio, tabs with
/// an in-progress download, or tabs already suspended.
#[allow(clippy::too_many_arguments)]
pub fn should_suspend(
    enabled: bool,
    is_web: bool,
    is_visible: bool, // active tab or split pane
    playing_audio: bool,
    has_active_download: bool,
    already_suspended: bool,
    idle_secs: u64,
    timeout_minutes: u32,
) -> bool {
    enabled
        && is_web
        && !is_visible
        && !playing_audio
        && !has_active_download
        && !already_suspended
        && timeout_minutes > 0
        && idle_secs >= timeout_minutes as u64 * 60
}

/// Clamp the suspend timeout to the offered choices.
pub fn suspend_minutes_clamp(m: u32) -> u32 {
    match m {
        1 | 5 | 15 | 30 => m,
        _ => 5,
    }
}

// ---------- online update ----------
pub const UPDATE_VERSION_URL: &str =
    "https://raw.githubusercontent.com/djbadboy-56959566-qq-com/soft/main/median-browser/update/version.txt";

/// Download lines for a GitHub URL: three acceleration prefixes, then
/// direct. Returns (display name, url) in try order.
pub fn update_lines(url: &str) -> Vec<(String, String)> {
    vec![
        ("加速线路1（gh-proxy.com）".to_string(), format!("https://gh-proxy.com/{url}")),
        ("加速线路2（ghfast.top）".to_string(), format!("https://ghfast.top/{url}")),
        ("加速线路3（ghproxy.net）".to_string(), format!("https://ghproxy.net/{url}")),
        ("直连".to_string(), url.to_string()),
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: Option<u64>,
}

/// Parse update/version.txt: `key=value` lines
/// (version= / url= / sha256= / optional size=). Unknown lines ignored.
pub fn parse_update_file(text: &str) -> Option<UpdateInfo> {
    let mut version = String::new();
    let mut url = String::new();
    let mut sha256 = String::new();
    let mut size = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "version" => version = value.trim_start_matches(['v', 'V']).to_string(),
            "url" => url = value.to_string(),
            "sha256" => sha256 = value.to_ascii_lowercase(),
            "size" => size = value.parse::<u64>().ok(),
            _ => {}
        }
    }
    if version.is_empty()
        || !(url.starts_with("https://") || url.starts_with("http://"))
        || sha256.len() != 64
        || !sha256.chars().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    Some(UpdateInfo { version, url, sha256, size })
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '_'])
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect()
}

/// True when `remote` is strictly newer than `local` (dotted numbers).
pub fn version_newer(remote: &str, local: &str) -> bool {
    let r = version_parts(remote);
    let l = version_parts(local);
    for i in 0..r.len().max(l.len()) {
        let a = r.get(i).copied().unwrap_or(0);
        let b = l.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

/// Verify a downloaded update payload against size (if given) + sha256.
pub fn check_update_payload(data: &[u8], info: &UpdateInfo) -> Result<(), String> {
    if data.is_empty() {
        return Err("下载到的文件是空的".to_string());
    }
    if let Some(size) = info.size {
        if data.len() as u64 != size {
            return Err(format!(
                "文件大小不对：应为 {size} 字节，实际 {} 字节",
                data.len()
            ));
        }
    }
    let got = hex_encode(&sha256(data));
    if got != info.sha256 {
        return Err("文件校验（SHA256）不通过，下载可能损坏或被篡改".to_string());
    }
    Ok(())
}

// ---------- OneTab ----------
/// Pick collectable tabs: ordinary web pages only (http/https).
/// Input rows are (title, url, is_web); internal/home pages are skipped.
/// Returns (title, url) pairs in tab order, title falling back to URL.
pub fn onetab_collect(tabs: &[(String, String, bool)]) -> Vec<(String, String)> {
    tabs.iter()
        .filter(|(_, url, is_web)| {
            *is_web && (url.starts_with("http://") || url.starts_with("https://"))
        })
        .map(|(title, url, _)| {
            (
                if title.trim().is_empty() || title == "加载中…" {
                    url.clone()
                } else {
                    title.clone()
                },
                url.clone(),
            )
        })
        .collect()
}

/// Remove one item from grouped lists; drops the group when it empties.
/// Returns the removed item, if any. Groups are (time, items).
pub fn onetab_remove_one<T: Clone>(
    groups: &mut Vec<(u64, Vec<T>)>,
    group_idx: usize,
    item_idx: usize,
) -> Option<T> {
    let group = groups.get_mut(group_idx)?;
    if item_idx >= group.1.len() {
        return None;
    }
    let item = group.1.remove(item_idx);
    if group.1.is_empty() {
        groups.remove(group_idx);
    }
    Some(item)
}

/// (year, month, day) for days since 1970-01-01 (may be negative).
/// Howard Hinnant's civil-from-days algorithm.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day, hour, minute) for unix seconds at a fixed offset
/// (minutes east of UTC).
pub fn civil_from_unix(secs: u64, offset_minutes: i32) -> (i64, u32, u32, u32, u32) {
    let local = secs as i64 + offset_minutes as i64 * 60;
    let days = local.div_euclid(86400);
    let tod = local.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, (tod / 3600) as u32, ((tod % 3600) / 60) as u32)
}

/// OneTab group heading: "今天 14:32" or "2026-12-18 09:05".
pub fn onetab_group_label(time: u64, now: u64, offset_minutes: i32) -> String {
    let (y, m, d, hh, mm) = civil_from_unix(time, offset_minutes);
    let (ny, nm, nd, _, _) = civil_from_unix(now, offset_minutes);
    if (y, m, d) == (ny, nm, nd) {
        format!("今天 {hh:02}:{mm:02}")
    } else {
        format!("{y}-{m:02}-{d:02} {hh:02}:{mm:02}")
    }
}

// ---------- bookmarks: folders, export, zip backup ----------

/// One bookmark for import/export: (title, url, folder path "A/B", added secs).
pub type BookmarkItem = (String, String, String, u64);

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let i = lower.find(&format!("{name}="))? + name.len() + 1;
    let rest = &tag[i..];
    if let Some(r) = rest.strip_prefix('"') {
        r.find('"').map(|e| r[..e].to_string())
    } else if let Some(r) = rest.strip_prefix('\'') {
        r.find('\'').map(|e| r[..e].to_string())
    } else {
        let e = rest.find([' ', '>']).unwrap_or(rest.len());
        Some(rest[..e].to_string())
    }
}

/// Parse Netscape bookmarks HTML (Chrome/Edge/Firefox/360/QQ/Via export)
/// keeping folder paths and ADD_DATE.
pub fn parse_bookmarks_html_folders(html: &str) -> Vec<BookmarkItem> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut pending_folder: Option<String> = None;
    let mut pos = 0usize;
    while pos < html.len() {
        let rest = &lower[pos..];
        let next = ["<h3", "</dl", "<dl", "<a "]
            .iter()
            .filter_map(|t| rest.find(t).map(|i| (i, *t)))
            .min_by_key(|(i, _)| *i);
        let Some((off, tag)) = next else { break };
        let at = pos + off;
        match tag {
            "<h3" => {
                let gt = lower[at..].find('>').map(|i| at + i + 1).unwrap_or(html.len());
                let end = lower[gt..].find("</h3").map(|i| gt + i).unwrap_or(html.len());
                pending_folder = Some(html_unescape(html[gt..end].trim()));
                pos = end;
            }
            "<dl" => {
                if let Some(f) = pending_folder.take() {
                    stack.push(f);
                } else if !stack.is_empty() || at > 0 {
                    // nested DL without H3 keeps depth balanced with a blank level
                    // only when already inside a folder; root DL pushes nothing.
                    if !stack.is_empty() {
                        stack.push(String::new());
                    }
                }
                pos = at + 3;
            }
            "</dl" => {
                stack.pop();
                pos = at + 4;
            }
            _ => {
                // <a ...>title</a>
                let gt = lower[at..].find('>').map(|i| at + i).unwrap_or(html.len());
                let tag_text = &html[at..gt];
                let url = attr_value(tag_text, "href").map(|u| html_unescape(u.trim())).unwrap_or_default();
                let added = attr_value(tag_text, "add_date")
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .unwrap_or(0);
                let title_start = (gt + 1).min(html.len());
                let end = lower[title_start..].find("</a").map(|i| title_start + i).unwrap_or(html.len());
                let title = html_unescape(html[title_start..end].trim());
                if url.starts_with("http://") || url.starts_with("https://") {
                    let folder = stack.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("/");
                    out.push((if title.is_empty() { url.clone() } else { title }, url, folder, added));
                }
                pos = end;
            }
        }
        if pos <= at {
            pos = at + 1;
        }
    }
    out
}

struct FolderNode {
    name: String,
    folders: Vec<FolderNode>,
    items: Vec<BookmarkItem>,
}
impl FolderNode {
    fn child_mut(&mut self, name: &str) -> &mut FolderNode {
        if let Some(i) = self.folders.iter().position(|f| f.name == name) {
            &mut self.folders[i]
        } else {
            self.folders.push(FolderNode { name: name.into(), folders: Vec::new(), items: Vec::new() });
            self.folders.last_mut().unwrap()
        }
    }
}
fn folder_tree(items: &[BookmarkItem]) -> FolderNode {
    let mut root = FolderNode { name: String::new(), folders: Vec::new(), items: Vec::new() };
    for item in items {
        let mut node = &mut root;
        for part in item.2.split('/').filter(|s| !s.trim().is_empty()) {
            node = node.child_mut(part.trim());
        }
        node.items.push(item.clone());
    }
    root
}

/// Standard Netscape bookmark file other browsers can import.
pub fn export_bookmarks_html(items: &[BookmarkItem]) -> String {
    fn write_node(node: &FolderNode, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        for f in &node.folders {
            out.push_str(&format!("{pad}<DT><H3>{}</H3>\n{pad}<DL><p>\n", html_escape(&f.name)));
            write_node(f, depth + 1, out);
            out.push_str(&format!("{pad}</DL><p>\n"));
        }
        for (title, url, _, added) in &node.items {
            out.push_str(&format!(
                "{pad}<DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>\n",
                html_escape(url), added, html_escape(title)
            ));
        }
    }
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<!-- This is an automatically generated file.\n     It will be read and overwritten.\n     DO NOT EDIT! -->\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    write_node(&folder_tree(items), 1, &mut out);
    out.push_str("</DL><p>\n");
    out
}

/// Chrome "Bookmarks" JSON structure (roots.bookmark_bar) with folders.
pub fn export_bookmarks_json(items: &[BookmarkItem]) -> String {
    fn write_node(node: &FolderNode, out: &mut String) {
        let mut first = true;
        for f in &node.folders {
            if !first { out.push(','); }
            first = false;
            out.push_str(&format!("{{\"type\":\"folder\",\"name\":\"{}\",\"children\":[", json_escape(&f.name)));
            write_node(f, out);
            out.push_str("]}");
        }
        for (title, url, _, added) in &node.items {
            if !first { out.push(','); }
            first = false;
            // Chrome date_added: microseconds since 1601-01-01
            let chrome_date = if *added > 0 { (added + 11644473600) * 1_000_000 } else { 0 };
            out.push_str(&format!(
                "{{\"type\":\"url\",\"name\":\"{}\",\"url\":\"{}\",\"date_added\":\"{}\"}}",
                json_escape(title), json_escape(url), chrome_date
            ));
        }
    }
    let mut children = String::new();
    write_node(&folder_tree(items), &mut children);
    format!(
        "{{\"checksum\":\"\",\"roots\":{{\"bookmark_bar\":{{\"type\":\"folder\",\"name\":\"Bookmarks bar\",\"children\":[{children}]}},\"other\":{{\"type\":\"folder\",\"name\":\"Other bookmarks\",\"children\":[]}},\"synced\":{{\"type\":\"folder\",\"name\":\"Mobile bookmarks\",\"children\":[]}}}},\"version\":1}}"
    )
}

// ---------- minimal ZIP (stored entries; our own backup format) ----------
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Build a ZIP with stored (uncompressed) entries: (name, bytes).
pub fn zip_store(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let name_b = name.as_bytes();
        let crc = crc32(data);
        let offset = out.len() as u32;
        let size = data.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0x21u16.to_le_bytes()); // date 1980-01-01
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0u8; 12]); // extra/comment/disk/attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Read stored entries from a ZIP built by zip_store (or any stored ZIP).
/// Deflate entries are reported as an error naming the entry.
pub fn zip_read(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let u16le = |o: usize| -> Result<u16, String> {
        data.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("备份文件损坏".to_string())
    };
    let u32le = |o: usize| -> Result<u32, String> {
        data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or("备份文件损坏".to_string())
    };
    if data.len() < 22 || u32le(data.len() - 22)? != 0x0605_4b50 {
        return Err("不是有效的备份 zip 文件".into());
    }
    let count = u16le(data.len() - 22 + 10)? as usize;
    let mut pos = u32le(data.len() - 22 + 16)? as usize;
    let mut out = Vec::new();
    for _ in 0..count {
        if u32le(pos)? != 0x0201_4b50 {
            return Err("备份文件损坏".into());
        }
        let method = u16le(pos + 10)?;
        let crc = u32le(pos + 16)?;
        let size = u32le(pos + 24)? as usize;
        let name_len = u16le(pos + 28)? as usize;
        let extra_len = u16le(pos + 30)? as usize;
        let comment_len = u16le(pos + 32)? as usize;
        let offset = u32le(pos + 42)? as usize;
        let name = String::from_utf8_lossy(
            data.get(pos + 46..pos + 46 + name_len).ok_or("备份文件损坏")?,
        ).to_string();
        if method != 0 {
            return Err(format!("备份里的 {name} 是压缩条目，本程序只认自己导出的备份"));
        }
        if u32le(offset)? != 0x0403_4b50 {
            return Err("备份文件损坏".into());
        }
        let lname = u16le(offset + 26)? as usize;
        let lextra = u16le(offset + 28)? as usize;
        let start = offset + 30 + lname + lextra;
        let bytes = data.get(start..start + size).ok_or("备份文件损坏")?.to_vec();
        if crc32(&bytes) != crc {
            return Err(format!("备份里的 {name} 校验失败，文件可能损坏"));
        }
        out.push((name, bytes));
        pos += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

// ---------- theme color (v1.1.0) ----------
/// Parse "#rrggbb" / "rrggbb" into (r,g,b). None on bad input.
pub fn parse_hex_color(s: &str) -> Option<(u32, u32, u32)> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(((v >> 16) & 0xff, (v >> 8) & 0xff, v & 0xff))
}

pub fn hex_color(c: (u32, u32, u32)) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0.min(255), c.1.min(255), c.2.min(255))
}

/// Mix a color toward white by `t` (0 = color, 1 = white).
pub fn mix_white(c: (u32, u32, u32), t: f64) -> (u32, u32, u32) {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u32| ((x as f64) + (255.0 - x as f64) * t).round() as u32;
    (m(c.0), m(c.1), m(c.2))
}

/// (primary, accent, hover, press, strip) derived from one primary color.
pub fn theme_palette(primary: (u32, u32, u32))
    -> ((u32, u32, u32), (u32, u32, u32), (u32, u32, u32), (u32, u32, u32), (u32, u32, u32)) {
    (primary, primary, mix_white(primary, 0.90), mix_white(primary, 0.78), mix_white(primary, 0.93))
}

// ---------- webpage translation (v1.1.0) ----------
// Engines (domestic-verified 2026-12-19, no proxy): Bing ttranslatev3
// works, Edge translatetext works, Google gtx does not (proxy only).
// Default order Bing -> Edge -> Google; the user's pick goes first.
pub fn translate_engine_order(pref: &str) -> Vec<&'static str> {
    match pref {
        "edge" => vec!["edge", "bing", "google"],
        "google" => vec!["google", "bing", "edge"],
        _ => vec!["bing", "edge", "google"],
    }
}

/// Target language code per engine (Google uses zh-CN, Bing/Edge zh-Hans).
pub fn translate_target_code(engine: &str, target: &str) -> String {
    match (engine, target) {
        ("google", "zh-Hans") => "zh-CN".into(),
        ("google", "zh-Hant") => "zh-TW".into(),
        (_, t) => t.to_string(),
    }
}

pub struct BingParams {
    pub ig: String,
    pub iid: String,
    pub key: String,
    pub token: String,
    pub ttl_ms: u64,
}

fn scrape_between<'a>(html: &'a str, start: &str, end: char) -> Option<&'a str> {
    let i = html.find(start)? + start.len();
    let rest = &html[i..];
    let j = rest.find(end)?;
    Some(&rest[..j])
}

/// Scrape IG / IID / abuse-prevention key+token from the Bing translator
/// page. Missing any piece means the ttranslatev3 POST would 205.
pub fn parse_bing_params(html: &str) -> Option<BingParams> {
    let ig = scrape_between(html, "IG:\"", '"')?.to_string();
    let iid = scrape_between(html, "data-iid=\"", '"')?.to_string();
    let marker = "params_AbusePreventionHelper = [";
    let i = html.find(marker)? + marker.len();
    let rest = &html[i..];
    let end = rest.find(']')?;
    let inner = &rest[..end];
    // [key, "token", ttl]
    let mut parts = inner.splitn(3, ',');
    let key = parts.next()?.trim().trim_matches('"').to_string();
    let token = parts.next()?.trim().trim_matches('"').to_string();
    let ttl_ms: u64 = parts.next().and_then(|t| t.trim().parse().ok()).unwrap_or(3_600_000);
    if ig.is_empty() || iid.is_empty() || key.is_empty() || token.is_empty() {
        return None;
    }
    Some(BingParams { ig, iid, key, token, ttl_ms })
}

/// Bing ttranslatev3 response: [{"translations":[{"text":"..."}]}]
/// or {"statusCode":205} on bad params.
pub fn parse_bing_translation(body: &str) -> Option<String> {
    if body.contains("\"statusCode\"") {
        return None;
    }
    let marker = "\"text\":\"";
    let i = body.find(marker)? + marker.len();
    json_unescape_until(&body[i..])
}

/// Edge translatetext response: [{"translations":[{"text":"..."}]}, ...]
/// one entry per submitted string, in order.
pub fn parse_edge_translations(body: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("\"text\":\"") {
        let after = &rest[i + 8..];
        let text = json_unescape_until(after)?;
        // advance past this string literal
        let mut idx = 0usize;
        let bytes = after.as_bytes();
        while idx < bytes.len() {
            match bytes[idx] {
                b'\\' => idx += 2,
                b'"' => break,
                _ => idx += 1,
            }
        }
        out.push(text);
        rest = &after[idx.min(after.len())..];
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Google gtx response: [[["译文","原文",...],...],...] — join segment texts.
pub fn parse_google_translation(body: &str) -> Option<String> {
    let trimmed = body.trim_start();
    if !trimmed.starts_with("[[[\"") {
        return None;
    }
    let mut out = String::new();
    let mut rest = trimmed;
    // each segment: ["text","orig",...]
    while let Some(i) = rest.find("[\"") {
        let after = &rest[i + 2..];
        let text = json_unescape_until(after)?;
        out.push_str(&text);
        // skip to end of this segment's second string to avoid picking
        // the original text up as another segment
        let mut idx = 0usize;
        let bytes = after.as_bytes();
        let mut strings_seen = 0;
        while idx < bytes.len() && strings_seen < 3 {
            match bytes[idx] {
                b'\\' => idx += 2,
                b'"' => { strings_seen += 1; idx += 1; }
                _ => idx += 1,
            }
        }
        rest = &after[idx.min(after.len())..];
        if !rest.starts_with(',') && !rest.starts_with(']') {
            break;
        }
        // stop when the outer segment list closes: "]]" right after
        if rest.starts_with("]]") {
            break;
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Unescape a JSON string body starting right after the opening quote,
/// stopping at the closing quote.
fn json_unescape_until(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let mut code = u32::from_str_radix(&hex, 16).ok()?;
                    if (0xD800..0xDC00).contains(&code) {
                        // surrogate pair
                        let save: String = chars.by_ref().take(6).collect();
                        if let Some(low_hex) = save.strip_prefix("\\u") {
                            if let Ok(low) = u32::from_str_radix(low_hex, 16) {
                                code = 0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
                            }
                        }
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
}

/// Pack segment indices into request chunks whose joined text (segments
/// separated by a blank line) stays within `max_chars`. A single segment
/// longer than the limit forms its own chunk (caller truncates).
pub fn pack_segments(texts: &[String], max_chars: usize) -> Vec<Vec<usize>> {
    let mut chunks: Vec<Vec<usize>> = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    let mut cur_len = 0usize;
    for (i, t) in texts.iter().enumerate() {
        let n = t.chars().count();
        if !cur.is_empty() && cur_len + 2 + n > max_chars {
            chunks.push(std::mem::take(&mut cur));
            cur_len = 0;
        }
        if !cur.is_empty() {
            cur_len += 2;
        }
        cur.push(i);
        cur_len += n;
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    chunks
}

/// Split a packed translation back into per-segment texts. Returns None
/// when the piece count does not match (caller falls back per segment).
pub fn split_packed(translated: &str, count: usize) -> Option<Vec<String>> {
    if count == 1 {
        return Some(vec![translated.trim().to_string()]);
    }
    let parts: Vec<String> = translated.split("\n\n").map(|p| p.trim().to_string()).collect();
    if parts.len() == count && parts.iter().all(|p| !p.is_empty()) {
        Some(parts)
    } else {
        None
    }
}


// ---------- v1.2.0: sidebar drag / bookmark groups / history / downloads ----------

/// Drag-adjustable sidebar width clamp: 52 (icon strip) .. 420.
pub fn sidebar_width_clamp(w: i32) -> i32 { w.clamp(52, 420) }
/// At or below this width the sidebar shows icons only.
pub fn sidebar_is_icon(w: i32) -> bool { w <= 64 }

/// One-click smart bookmark grouping into the user's four categories.
/// Rule-based on host + title keywords; unmatched goes to 学习 (the
/// catch-all the user picked) only when nothing else fits — callers
/// preview counts before applying, and only ungrouped bookmarks move.
pub fn classify_bookmark(title: &str, url: &str) -> &'static str {
    let host = host_of(url).to_lowercase();
    let text = format!("{} {}", title.to_lowercase(), host);
    let has = |keys: &[&str]| keys.iter().any(|k| text.contains(k));
    if has(&["openai", "chatgpt", "claude", "gemini", "deepseek", "kimi", "qwen",
             "tongyi", "doubao", "ernie", "huggingface", "midjourney", "stable-diffusion",
             "ai.", ".ai", "人工智能", "大模型", "gpt", "llm", "copilot", "perplexity",
             "muse.ai", "poe.com", "grok", "智谱", "文心", "通义", "豆包"]) {
        return "AI";
    }
    if has(&["github", "gitlab", "gitee", "stackoverflow", "stackexchange", "npmjs",
             "crates.io", "docs.rs", "developer", "dev.", "code", "coding", "program",
             "rust", "python", "javascript", "typescript", "golang", "docker",
             "kubernetes", "linux", "vps", "server", "ssh", "api", "sdk", "git",
             "代码", "编程", "开发", "服务器", "部署", "源码", "脚本", "nezha",
             "panel", "cloudflare", "dpdns", "pp.ua", "nyc.mn", "小鸡", "探针"]) {
        return "代码";
    }
    if has(&["taobao", "tmall", "jd.com", "jingdong", "pinduoduo", "amazon", "ebay",
             "aliexpress", "shop", "store", "buy", "mall", "1688", "suning", "vip.com",
             "购物", "淘宝", "京东", "拼多多", "商城", "优惠", "券", "闲鱼", "xianyu"]) {
        return "购物";
    }
    // 学习: courses, docs, wiki, video learning, news reading, default.
    "学习"
}

/// History day-group label for a visit time (local). time=0 (old
/// records without a timestamp) groups under 更早.
pub fn history_day_label(time: u64, now: u64, tz_offset_minutes: i32) -> String {
    if time == 0 {
        return "更早（旧记录）".into();
    }
    let day = |t: u64| (t as i64 + tz_offset_minutes as i64 * 60).div_euclid(86400);
    let (d, today) = (day(time), day(now));
    if d == today {
        let (_, mo, da) = civil_from_days(d);
        format!("今天 · {mo}月{da}日")
    } else if d == today - 1 {
        let (_, mo, da) = civil_from_days(d);
        format!("昨天 · {mo}月{da}日")
    } else {
        let (y, mo, da) = civil_from_days(d);
        let (ty, _, _) = civil_from_days(today);
        if y == ty { format!("{mo}月{da}日") } else { format!("{y}年{mo}月{da}日") }
    }
}

/// "HH:MM" local time for a history entry; empty for time=0.
pub fn history_time_label(time: u64, tz_offset_minutes: i32) -> String {
    if time == 0 {
        return String::new();
    }
    let local = time as i64 + tz_offset_minutes as i64 * 60;
    let secs = local.rem_euclid(86400);
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

/// History search match: title or URL contains the query,
/// case-insensitive; empty query matches everything.
pub fn history_matches(title: &str, url: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || title.to_lowercase().contains(&q) || url.to_lowercase().contains(&q)
}

/// Plan multi-thread download segments: (start, end_inclusive) ranges.
/// Small files stay single-segment. At most 8 connections.
pub fn download_segments(total: i64, max_conn: usize) -> Vec<(i64, i64)> {
    if total <= 0 {
        return Vec::new();
    }
    let conn = if total < 2 * 1024 * 1024 {
        1
    } else {
        max_conn.clamp(1, 8).min((total / (512 * 1024)).max(1) as usize)
    };
    let chunk = (total + conn as i64 - 1) / conn as i64;
    let mut out = Vec::new();
    let mut start = 0i64;
    while start < total {
        let end = (start + chunk - 1).min(total - 1);
        out.push((start, end));
        start = end + 1;
    }
    out
}

/// Parse "bytes start-end/total" from a Content-Range header value.
pub fn parse_content_range(v: &str) -> Option<(i64, i64, i64)> {
    let rest = v.trim().strip_prefix("bytes ")?.trim();
    let (range, total) = rest.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?, total.trim().parse().ok()?))
}



// ---------- v1.3.0: paste-and-go, incognito palette, gestures ----------

/// Does clipboard text look like a URL / bare domain (vs plain text
/// that should be searched)? Single token, scheme or host-like.
pub fn clipboard_is_url(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.contains(char::is_whitespace) {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return host_of(s).contains('.') || host_of(s) == "localhost";
    }
    if s.contains("://") {
        return false; // other schemes: treat as search text, never launch
    }
    let host_part = s.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_part.split(':').next().unwrap_or("");
    if host == "localhost" {
        return true;
    }
    // IPv4 literal, optionally with port/path.
    let octets: Vec<&str> = host.split('.').collect();
    if octets.len() == 4
        && octets.iter().all(|o| !o.is_empty() && o.len() <= 3
            && o.chars().all(|c| c.is_ascii_digit())
            && o.parse::<u32>().map(|v| v <= 255).unwrap_or(false))
    {
        return true;
    }
    host.contains('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && host.rsplit('.').next()
            .map(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic()))
            .unwrap_or(false)
}

/// Address-bar context-menu first item for clipboard content:
/// "粘贴并转到 <网址>" for URLs, "粘贴并搜索 <文字>" for plain text,
/// None when the clipboard is empty/blank (item hidden).
pub fn paste_menu_label(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let one_line: String = s.chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
    let shown: String = if one_line.chars().count() > 40 {
        one_line.chars().take(40).collect::<String>() + "…"
    } else {
        one_line
    };
    if clipboard_is_url(s) {
        Some(format!("粘贴并转到 {shown}"))
    } else {
        Some(format!("粘贴并搜索 {shown}"))
    }
}

/// Mix a color toward black by `t` (0 = color, 1 = black).
pub fn darken(c: (u32, u32, u32), t: f64) -> (u32, u32, u32) {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u32| ((x as f64) * (1.0 - t)).round() as u32;
    (m(c.0), m(c.1), m(c.2))
}

/// Incognito (dark) palette derived from the theme primary color:
/// (window bg, sidebar strip, hover, press, accent-on-dark).
/// The dark window still follows the user's theme color (v1.3.0).
pub fn incognito_palette(primary: (u32, u32, u32))
    -> ((u32, u32, u32), (u32, u32, u32), (u32, u32, u32), (u32, u32, u32), (u32, u32, u32))
{
    (
        darken(primary, 0.86),          // bg: near-black tint of theme
        darken(primary, 0.78),          // strip: slightly lighter
        darken(primary, 0.62),          // hover
        darken(primary, 0.48),          // press
        mix_white(primary, 0.35),       // accent readable on dark
    )
}

/// Mouse-gesture recognition from a right-drag point trail.
/// Segments are dominant-axis runs of at least 24px; consecutive
/// same-direction segments merge. Returns the action name:
/// left=back, right=forward, up=top, down=refresh,
/// down+right / down+left (L shape)=close_tab. Short trails
/// (a plain right-click) return None so the context menu still opens.
pub fn gesture_action(points: &[(i32, i32)]) -> Option<&'static str> {
    const SEG: i32 = 24;
    if points.len() < 2 {
        return None;
    }
    let mut dirs: Vec<char> = Vec::new();
    let (mut ax, mut ay) = points[0];
    for &(x, y) in &points[1..] {
        let (dx, dy) = (x - ax, y - ay);
        if dx.abs() < SEG && dy.abs() < SEG {
            continue;
        }
        let d = if dx.abs() >= dy.abs() {
            if dx > 0 { 'R' } else { 'L' }
        } else if dy > 0 {
            'D'
        } else {
            'U'
        };
        if dirs.last() != Some(&d) {
            dirs.push(d);
        }
        ax = x;
        ay = y;
        if dirs.len() > 3 {
            break;
        }
    }
    match dirs.as_slice() {
        ['L'] => Some("back"),
        ['R'] => Some("forward"),
        ['U'] => Some("top"),
        ['D'] => Some("refresh"),
        ['D', 'R'] | ['D', 'L'] => Some("close_tab"),
        _ => None,
    }
}

/// Bookmark-bar folder chips: user-created groups first (in their
/// saved order), then any other folder found on bookmarks, deduped,
/// blanks dropped. Order is stable for the bar layout.
pub fn bookmark_folders(groups: &[String], bookmark_folder_values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in groups.iter().chain(bookmark_folder_values.iter()) {
        let name = name.trim();
        if !name.is_empty() && !out.iter().any(|x| x == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// Display label for a bookmark folder on the bar / in dropdowns:
/// only the last path segment ("书签栏/常用/ai" -> "ai"), never the
/// full imported path. The stored folder value is unchanged.
pub fn bookmark_folder_label(folder: &str) -> &str {
    let f = folder.trim().trim_end_matches(['/', '\\']);
    match f.rsplit(['/', '\\']).next() {
        Some(last) if !last.trim().is_empty() => last.trim(),
        _ => f,
    }
}

/// Rough text width estimate for bookmark-bar chip layout without a
/// device context: CJK/fullwidth ~1em, ASCII ~0.55em at `px` font.
pub fn text_width_est(s: &str, px: i32) -> i32 {
    let mut w = 0f64;
    for c in s.chars() {
        w += if (c as u32) >= 0x2E80 {
            px as f64
        } else if c == ' ' {
            px as f64 * 0.32
        } else {
            px as f64 * 0.55
        };
    }
    w.ceil() as i32
}

/// Wrap dialog text to `max_width` px (at `px` font) for the unified
/// rounded prompt window: explicit newlines and blank lines are kept,
/// ASCII words stay whole when they fit, CJK breaks per character,
/// over-long tokens (paths/URLs) hard-split. No line exceeds the
/// width estimate except a single character wider than the box.
pub fn wrap_dialog_text(text: &str, max_width: i32, px: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        if para.is_empty() {
            out.push(String::new());
            continue;
        }
        // tokens: runs of ASCII non-space, single other chars, spaces
        let mut tokens: Vec<String> = Vec::new();
        let mut cur = String::new();
        for c in para.chars() {
            if c.is_ascii() && !c.is_whitespace() {
                cur.push(c);
            } else {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
                tokens.push(c.to_string());
            }
        }
        if !cur.is_empty() {
            tokens.push(cur);
        }
        let mut line = String::new();
        for tok in tokens {
            if tok == " " && line.is_empty() {
                continue;
            }
            if text_width_est(&line, px) + text_width_est(&tok, px) <= max_width {
                line.push_str(&tok);
                continue;
            }
            if !line.trim().is_empty() {
                out.push(line.trim_end().to_string());
            }
            line = String::new();
            if tok == " " {
                continue;
            }
            // hard-split a token wider than the whole box
            let mut rest = tok.as_str();
            while text_width_est(rest, px) > max_width && rest.chars().count() > 1 {
                let mut cut = 0usize;
                let mut w = 0i32;
                for (i, c) in rest.char_indices() {
                    let cw = text_width_est(&c.to_string(), px);
                    if w + cw > max_width && i > 0 {
                        break;
                    }
                    w += cw;
                    cut = i + c.len_utf8();
                }
                if cut == 0 {
                    break;
                }
                out.push(rest[..cut].to_string());
                rest = &rest[cut..];
            }
            line = rest.to_string();
        }
        if !line.is_empty() || para.trim().is_empty() {
            out.push(line.trim_end().to_string());
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Local path -> file:// URL for opening an offline page in a tab
/// (drive letter kept, other segments percent-encoded).
pub fn file_url(path: &str) -> String {
    let mut parts = path.split(['\\', '/']).filter(|s| !s.is_empty());
    let mut out = String::from("file:///");
    if let Some(first) = parts.next() {
        if first.len() == 2 && first.ends_with(':') {
            out.push_str(first);
        } else {
            out.push_str(&url_encode(first));
        }
        for seg in parts {
            out.push('/');
            out.push_str(&url_encode(seg));
        }
    }
    out
}

/// Main window title (item 12): "网页标题 - Median Browser v1.3.0",
/// incognito windows append "（无痕）". Empty page title shows just
/// the app name + version; whitespace is collapsed and very long
/// titles are capped so the taskbar text stays sane.
pub fn window_title(page_title: &str, version: &str, private: bool) -> String {
    let mut title: String = page_title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.chars().count() > 120 {
        title = title.chars().take(119).collect::<String>() + "…";
    }
    let suffix = if private { "（无痕）" } else { "" };
    if title.is_empty() {
        format!("Median Browser v{version}{suffix}")
    } else {
        format!("{title} - Median Browser v{version}{suffix}")
    }
}

/// Visual caption left text: normal windows show the page title,
/// incognito "无痕模式 | 网页标题". The official app icon (and the
/// self-drawn sunglasses in incognito) are drawn by the caption
/// overlay beside this text; no emoji/symbol-font dependency.
/// Empty page title falls back to the app name.
pub fn caption_left_text(page_title: &str, private: bool) -> String {
    let mut title: String = page_title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.chars().count() > 120 {
        title = title.chars().take(119).collect::<String>() + "…";
    }
    if title.is_empty() {
        title = "Median Browser".to_string();
    }
    if private {
        format!("无痕模式 | {title}")
    } else {
        title
    }
}

/// Visual caption right text: plain text (no pill) right-aligned
/// immediately left of the minimize/maximize/close buttons.
pub fn caption_right_text(version: &str) -> String {
    format!("Median Browser-v{version}")
}

/// Blend color `a` toward `b` by `t` (0 = a, 1 = b).
pub fn blend(a: (u32, u32, u32), b: (u32, u32, u32), t: f64) -> (u32, u32, u32) {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u32, y: u32| ((x as f64) + (y as f64 - x as f64) * t).round() as u32;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// Caption version-pill colors (bg, border, text) from the theme
/// primary: normal = light theme tint + theme-dark text, incognito
/// = dark theme-tinted bg + white text. Very light custom themes
/// are darkened harder so the text stays readable.
pub fn caption_pill_colors(primary: (u32, u32, u32), private: bool)
    -> ((u32, u32, u32), (u32, u32, u32), (u32, u32, u32))
{
    let lum = (0.299 * primary.0 as f64 + 0.587 * primary.1 as f64
        + 0.114 * primary.2 as f64) / 255.0;
    if private {
        let bg = darken(primary, if lum > 0.6 { 0.82 } else { 0.68 });
        (bg, darken(primary, 0.45), (0xFF, 0xFF, 0xFF))
    } else {
        (mix_white(primary, 0.88), mix_white(primary, 0.55),
         darken(primary, if lum > 0.6 { 0.65 } else { 0.35 }))
    }
}

/// Self-drawn caption overlay geometry (item 12), screen coords:
/// the strip covers the caption from the left frame edge up to the
/// caption buttons; the version pill sits right-aligned inside it,
/// 8px left of the buttons, vertically centered in the caption.
/// Returns (strip, pill) as (left, top, right, bottom), or None
/// when the window is too narrow/short to show it without covering
/// the buttons or squeezing out the left title (the system caption
/// then shows the full window title as the graceful fallback).
pub fn caption_overlay_geometry(
    win: (i32, i32, i32, i32),
    caption_top: i32,
    caption_bottom: i32,
    buttons_left: i32,
    pill_w: i32,
) -> Option<((i32, i32, i32, i32), (i32, i32, i32, i32))> {
    let caption_h = caption_bottom - caption_top;
    if caption_h < 18 || pill_w <= 0 {
        return None;
    }
    // Left frame thickness ≈ how far the caption sits below the
    // window top (also lands on the screen edge when maximized,
    // where the window rect extends past it by the frame width).
    let frame = (caption_top - win.1).clamp(0, 16);
    let strip = (win.0 + frame, caption_top, buttons_left, caption_bottom);
    let strip_w = strip.2 - strip.0;
    // Keep at least ~110px for the left title next to the pill.
    if strip_w < pill_w + 118 {
        return None;
    }
    let pill_h = if caption_h >= 28 { 22 } else { caption_h - 6 };
    let pill_right = strip.2 - 8;
    let pill_top = caption_top + (caption_h - pill_h) / 2;
    let pill = (pill_right - pill_w, pill_top, pill_right, pill_top + pill_h);
    Some((strip, pill))
}

/// Is this UserChoice ProgId ours? We register "MedianBrowserHTML".
pub fn is_our_prog_id(prog_id: &str) -> bool {
    prog_id.trim().eq_ignore_ascii_case("MedianBrowserHTML")
        || prog_id.to_ascii_lowercase().contains("medianbrowser")
}


// ---------- v1.3.0: one-click userscript install ----------
/// True when the URL path ends in .user.js (query/fragment ignored).
/// Plain .js URLs are NOT intercepted.
pub fn is_userscript_url(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or("");
    path.to_ascii_lowercase().ends_with(".user.js")
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserscriptMeta {
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub matches: Vec<String>,
    pub grants: Vec<String>,
    /// @updateURL: version-check address (often a .meta.js header).
    pub update_url: String,
    /// @downloadURL: full-script download address for updating.
    pub download_url: String,
}

/// Validate + parse a userscript header. A real userscript must have
/// a ==UserScript== ... ==/UserScript== block near the top with a
/// non-empty @name and at least one @match/@include. Anything else
/// is rejected with a human-readable reason (never installed).
pub fn parse_userscript_meta(code: &str) -> Result<UserscriptMeta, String> {
    let mut in_block = false;
    let mut saw_block = false;
    let mut closed = false;
    let mut name = String::new();
    let mut name_localized = String::new();
    let mut meta = UserscriptMeta {
        name: String::new(),
        version: String::new(),
        author: String::new(),
        description: String::new(),
        matches: Vec::new(),
        grants: Vec::new(),
        update_url: String::new(),
        download_url: String::new(),
    };
    for (i, line) in code.lines().enumerate() {
        if i > 200 && !in_block {
            break;
        }
        let l = line.trim().trim_start_matches('/').trim();
        if l.contains("==UserScript==") && !l.contains("==/UserScript==") {
            in_block = true;
            saw_block = true;
            continue;
        }
        if l.contains("==/UserScript==") {
            closed = true;
            break;
        }
        if !in_block {
            continue;
        }
        let Some(rest) = l.strip_prefix('@') else { continue };
        let (key, value) = match rest.split_once(char::is_whitespace) {
            Some((k, v)) => (k.trim(), v.trim()),
            None => (rest.trim(), ""),
        };
        match key {
            "name" => {
                if name.is_empty() {
                    name = value.to_string();
                }
            }
            k if k.starts_with("name:") => {
                if name_localized.is_empty() {
                    name_localized = value.to_string();
                }
            }
            "version" => meta.version = value.to_string(),
            "author" => meta.author = value.to_string(),
            "description" => {
                if meta.description.is_empty() {
                    meta.description = value.to_string();
                }
            }
            "match" | "include" => {
                if !value.is_empty() {
                    meta.matches.push(value.to_string());
                }
            }
            "grant" => {
                if !value.is_empty() {
                    meta.grants.push(value.to_string());
                }
            }
            "updateURL" | "updateurl" => meta.update_url = value.to_string(),
            "downloadURL" | "downloadurl" => meta.download_url = value.to_string(),
            _ => {}
        }
    }
    if !saw_block {
        return Err("没有 ==UserScript== 脚本头，不是用户脚本".into());
    }
    if !closed {
        return Err("脚本头没有 ==/UserScript== 结尾，元数据不完整".into());
    }
    meta.name = if !name.is_empty() { name } else { name_localized };
    if meta.name.trim().is_empty() {
        return Err("脚本头缺少 @name（脚本名）".into());
    }
    if meta.matches.is_empty() {
        return Err("脚本头缺少 @match（匹配站点），不知道该在哪些网站运行".into());
    }
    Ok(meta)
}

/// Compare two @version strings segment by segment: numeric segments
/// compare numerically (1.10 > 1.9), missing segments count as 0,
/// a leading "v" is ignored, other segments compare as text.
pub fn compare_script_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn segments(v: &str) -> Vec<String> {
        let v = v.trim().trim_start_matches(['v', 'V']);
        v.split(['.', '-', '_', '+'])
            .map(|s| s.trim().to_string())
            .collect()
    }
    let (sa, sb) = (segments(a), segments(b));
    for i in 0..sa.len().max(sb.len()) {
        let x = sa.get(i).map(|s| s.as_str()).unwrap_or("0");
        let y = sb.get(i).map(|s| s.as_str()).unwrap_or("0");
        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(nx), Ok(ny)) => nx.cmp(&ny),
            _ => x.cmp(y),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}

/// True when the fetched text carries real code after the
/// ==/UserScript== header. A bare .meta.js version file (header
/// only) must never overwrite an installed script.
pub fn userscript_has_code(code: &str) -> bool {
    let mut past_header = false;
    for line in code.lines() {
        if !past_header {
            if line.contains("==/UserScript==") {
                past_header = true;
            }
            continue;
        }
        let l = line.trim();
        if !l.is_empty() && !l.starts_with("//") {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_normalization() {
        assert_eq!(normalize_input("example.com", "baidu").unwrap(), "https://example.com");
        assert_eq!(normalize_input("www.baidu.com/s?wd=x", "baidu").unwrap(), "https://www.baidu.com/s?wd=x");
        assert!(normalize_input("天气 预报", "baidu").unwrap().contains("baidu.com/s?wd="));
        assert!(normalize_input("hello", "google").unwrap().contains("google.com/search?q=hello"));
        assert_eq!(normalize_input("localhost:8080/a", "baidu").unwrap(), "http://localhost:8080/a");
        assert!(normalize_input("  ", "baidu").is_none());
    }

    #[test]
    fn rules_parse_and_block() {
        let r = parse_rules("! comment\n||doubleclick.net^$third-party\n0.0.0.0 ads.example.com\n@@||good.com^\n##.ad-box\nexample.com##.promo\n|https://tracker.example/pixel\nplain-ads.com\n");
        assert!(r.blocks("https://stats.doubleclick.net/x.js"));
        assert!(r.blocks("https://ads.example.com/a.png"));
        assert!(r.blocks("https://plain-ads.com/x"));
        assert!(r.blocks("https://tracker.example/pixel.gif"));
        assert!(!r.blocks("https://www.baidu.com/"));
        assert!(!r.blocks("https://notdoubleclick.net.evil.com/"));
        let sel = r.hide_selectors_for("https://www.example.com/page");
        assert!(sel.contains(&".ad-box".to_string()));
        assert!(sel.contains(&".promo".to_string()));
        assert!(!r.hide_selectors_for("https://other.com/").contains(&".promo".to_string()));
    }

    #[test]
    fn match_patterns() {
        assert!(match_pattern("*://*.example.com/*", "https://www.example.com/a"));
        assert!(match_pattern("*://*.example.com/*", "https://example.com/a"));
        assert!(!match_pattern("*://*.example.com/*", "https://example.org/a"));
        assert!(match_pattern("https://example.com/foo*", "https://example.com/foobar"));
        assert!(!match_pattern("https://example.com/foo*", "http://example.com/foobar"));
        assert!(match_pattern("*://*/*", "https://anything.com/x"));
        assert!(!match_pattern("*://*/*", "about:blank"));
    }

    #[test]
    fn userscript_header() {
        let (name, matches, ver) = parse_userscript_header(
            "// ==UserScript==\n// @name 测试脚本\n// @match *://*.example.com/*\n// @version 1.2\n// ==/UserScript==\nconsole.log(1)");
        assert_eq!(name, "测试脚本");
        assert_eq!(matches.len(), 1);
        assert_eq!(ver, "1.2");
    }

    #[test]
    fn bookmarks_html() {
        let html = r#"<DL><DT><A HREF="https://www.baidu.com/" ADD_DATE="1">百度 &amp; 搜索</A>
        <DT><A HREF='https://example.com/a?x=1&amp;y=2'>Example</A>
        <DT><A HREF="javascript:void(0)">bad</A></DL>"#;
        let v = parse_bookmarks_html(html);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].0, "百度 & 搜索");
        assert_eq!(v[1].1, "https://example.com/a?x=1&y=2");
    }


    #[test]
    fn bookmarks_folders_and_export() {
        let html = "<DL><p><DT><H3>书签栏</H3><DL><p><DT><A HREF=\"https://a.com/\" ADD_DATE=\"1700000000\">A站</A><DT><H3>子夹</H3><DL><p><DT><A HREF=\"https://b.com/\">B站</A></DL><p></DL><p><DT><A HREF=\"https://c.com/\">C站</A></DL>";
        let v = parse_bookmarks_html_folders(html);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].2, "书签栏");
        assert_eq!(v[0].3, 1700000000);
        assert_eq!(v[1].2, "书签栏/子夹");
        assert_eq!(v[2].2, "");
        // export HTML keeps folders and re-parses to the same set
        let exported = export_bookmarks_html(&v);
        assert!(exported.contains("NETSCAPE-Bookmark-file-1"));
        let back = parse_bookmarks_html_folders(&exported);
        assert_eq!(back.len(), 3);
        assert!(back.iter().any(|b| b.1 == "https://b.com/" && b.2 == "书签栏/子夹"));
        // export JSON is Chrome-shaped with nested folder
        let json = export_bookmarks_json(&v);
        assert!(json.contains("\"bookmark_bar\""));
        assert!(json.contains("\"name\":\"子夹\""));
        assert!(json.contains("\"url\":\"https://a.com/\""));
    }

    #[test]
    fn zip_backup_roundtrip() {
        let entries = vec![
            ("backup.json".to_string(), "{\"a\":1}".as_bytes().to_vec()),
            ("subscriptions/规则.txt".to_string(), "||ads.example^".as_bytes().to_vec()),
        ];
        let zip = zip_store(&entries);
        let back = zip_read(&zip).unwrap();
        assert_eq!(back, entries);
        assert!(zip_read(b"not a zip").is_err());
        let mut bad = zip.clone();
        bad[45] ^= 0xFF;
        assert!(zip_read(&bad).is_err());
    }

    #[test]
    fn crypto_roundtrip() {
        assert_eq!(hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let salt = [7u8; 16];
        let nonce = [3u8; 12];
        let enc = encrypt_backup("口令123", "秘密数据".as_bytes(), &salt, &nonce);
        assert_eq!(decrypt_backup("口令123", &enc).unwrap(), "秘密数据".as_bytes());
        assert!(decrypt_backup("错口令", &enc).is_none());
        assert_eq!(b64_decode(&b64_encode(b"hello world")).unwrap(), b"hello world");
    }

    #[test]
    fn sidebar_split_and_same_tab() {
        assert_eq!(sidebar_width(false), 170);
        assert_eq!(sidebar_width(true), 52);
        assert_eq!(split_ratio_clamp(0.5), 0.5);
        assert_eq!(split_ratio_clamp(0.05), 0.2);
        assert_eq!(split_ratio_clamp(0.95), 0.8);
        assert_eq!(split_ratio_clamp(f64::NAN), 0.5);
        assert!(new_window_same_tab(true, false, true));
        assert!(new_window_same_tab(true, true, false));
        assert!(new_window_same_tab(false, false, false));
        assert!(!new_window_same_tab(true, false, false));
    }

    #[test]
    fn suspend_decision() {
        // enabled, web, hidden, silent, no download, not suspended, idle 300s, 5min
        assert!(should_suspend(true, true, false, false, false, false, 300, 5));
        assert!(!should_suspend(true, true, false, false, false, false, 299, 5));
        assert!(!should_suspend(false, true, false, false, false, false, 9999, 5)); // off
        assert!(!should_suspend(true, false, false, false, false, false, 9999, 5)); // internal
        assert!(!should_suspend(true, true, true, false, false, false, 9999, 5)); // visible/split
        assert!(!should_suspend(true, true, false, true, false, false, 9999, 5)); // audio
        assert!(!should_suspend(true, true, false, false, true, false, 9999, 5)); // download
        assert!(!should_suspend(true, true, false, false, false, true, 9999, 5)); // already
        assert!(should_suspend(true, true, false, false, false, false, 60, 1));
        assert_eq!(suspend_minutes_clamp(15), 15);
        assert_eq!(suspend_minutes_clamp(7), 5);
    }

    #[test]
    fn update_parse_and_version() {
        let sha = "a".repeat(64);
        let text = format!("# comment\nversion=v0.2.0\nurl=https://example.com/MedianBrowser.exe\nsha256={}\nsize=12345\nextra=x\n", sha.to_uppercase());
        let info = parse_update_file(&text).unwrap();
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.sha256, sha);
        assert_eq!(info.size, Some(12345));
        assert!(parse_update_file("version=0.2.0\nurl=https://x/y.exe\n").is_none()); // no sha
        assert!(parse_update_file("garbage\n").is_none());
        assert!(version_newer("0.1.1", "0.1.0"));
        assert!(version_newer("v1.0.0", "0.9.9"));
        assert!(version_newer("0.2", "0.1.9"));
        assert!(!version_newer("0.1.0", "0.1.0"));
        assert!(!version_newer("0.1.0", "0.1.1"));
        assert!(!version_newer("0.1", "0.1.0"));
        // payload verification
        let data = b"hello update";
        let good = UpdateInfo {
            version: "0.2.0".into(),
            url: "https://example.com/x.exe".into(),
            sha256: hex_encode(&sha256(data)),
            size: Some(data.len() as u64),
        };
        assert!(check_update_payload(data, &good).is_ok());
        let mut bad = good.clone();
        bad.size = Some(999);
        assert!(check_update_payload(data, &bad).is_err());
        bad.size = None;
        bad.sha256 = "0".repeat(64);
        assert!(check_update_payload(data, &bad).is_err());
        assert!(check_update_payload(&[], &good).is_err());
    }

    #[test]
    fn update_line_rotation() {
        let lines = update_lines("https://raw.githubusercontent.com/a/b/main/version.txt");
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].1, "https://gh-proxy.com/https://raw.githubusercontent.com/a/b/main/version.txt");
        assert!(lines[1].1.starts_with("https://ghfast.top/https://"));
        assert!(lines[2].1.starts_with("https://ghproxy.net/https://"));
        assert_eq!(lines[3].0, "直连");
        assert_eq!(lines[3].1, "https://raw.githubusercontent.com/a/b/main/version.txt");
    }

    #[test]
    fn onetab_collect_and_remove() {
        let tabs = vec![
            ("百度".to_string(), "https://www.baidu.com/".to_string(), true),
            ("主页".to_string(), String::new(), false),
            ("设置同步".to_string(), String::new(), false),
            ("".to_string(), "https://example.com/".to_string(), true),
            ("加载中…".to_string(), "https://news.example/a".to_string(), true),
            ("本地".to_string(), "file:///c:/x.html".to_string(), true),
        ];
        let got = onetab_collect(&tabs);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].0, "百度");
        assert_eq!(got[1].0, "https://example.com/");
        assert_eq!(got[2].1, "https://news.example/a");
        // remove one / group cleanup
        let mut groups: Vec<(u64, Vec<String>)> = vec![
            (100, vec!["a".into(), "b".into()]),
            (200, vec!["c".into()]),
        ];
        assert_eq!(onetab_remove_one(&mut groups, 0, 0).unwrap(), "a");
        assert_eq!(groups.len(), 2);
        assert_eq!(onetab_remove_one(&mut groups, 1, 0).unwrap(), "c");
        assert_eq!(groups.len(), 1); // empty group dropped
        assert!(onetab_remove_one(&mut groups, 9, 0).is_none());
        assert!(onetab_remove_one(&mut groups, 0, 9).is_none());
    }

    #[test]
    fn onetab_group_labels() {
        // 2026-12-19 11:03:16 +08:00 == unix 1766113396? compute via civil roundtrip:
        // use known: 1970-01-01 00:00 UTC = 0; +8h offset -> 08:00 same day.
        assert_eq!(civil_from_unix(0, 480), (1970, 1, 1, 8, 0));
        assert_eq!(civil_from_unix(0, 0), (1970, 1, 1, 0, 0));
        // 2024-02-29 12:00 UTC = 1709208000 (leap day)
        assert_eq!(civil_from_unix(1709208000, 0), (2024, 2, 29, 12, 0));
        let now = 1709208000 + 3600; // same day 13:00 UTC
        assert_eq!(onetab_group_label(1709208000, now, 0), "今天 12:00");
        assert_eq!(onetab_group_label(1709208000 - 86400, now, 0), "2024-02-28 12:00");
    }

    #[test]
    fn webdav_join() {
        assert_eq!(
            webdav_url("https://dav.jianguoyun.com/dav/", "/median sync/", "median-sync.json"),
            "https://dav.jianguoyun.com/dav/median%20sync/median-sync.json");
        assert_eq!(basic_auth_header("u", "p"), "Basic dTpw");
    }

    #[test]
    fn cloud_backup_names() {
        assert_eq!(parse_cloud_backup_name("MedianBrowser-20261219-124005.zip"),
            Some((2026, 12, 19, 12, 40)));
        assert_eq!(parse_cloud_backup_name("MedianBrowser-20261219-1240.zip"),
            Some((2026, 12, 19, 12, 40)));
        assert_eq!(parse_cloud_backup_name("MedianBrowser-20261219-124005-pre.zip"),
            Some((2026, 12, 19, 12, 40)));
        assert_eq!(cloud_backup_label("MedianBrowser-20261219-124005.zip"), "2026-12-19 12:40");
        for bad in ["median-sync.json", "MedianBrowser-backup-20261219-1240.zip",
                    "MedianBrowser-20261319-1240.zip", "MedianBrowser-20261219-2460.zip",
                    "MedianBrowser-20261219.zip", "other-20261219-1240.zip"] {
            assert!(parse_cloud_backup_name(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn propfind_backup_list() {
        // Jianguoyun-style multistatus: directory, sync file, backups
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
<d:response><d:href>/dav/MedianBrowser/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
<d:response><d:href>/dav/MedianBrowser/median-sync.json</d:href><d:propstat><d:prop><d:getcontentlength>4096</d:getcontentlength></d:prop></d:propstat></d:response>
<d:response><d:href>/dav/MedianBrowser/MedianBrowser-20261218-220500.zip</d:href><d:propstat><d:prop><d:getcontentlength>163840</d:getcontentlength></d:prop></d:propstat></d:response>
<d:response><d:href>/dav/MedianBrowser/MedianBrowser-20261219-124005.zip</d:href><d:propstat><d:prop><d:getcontentlength>186368</d:getcontentlength></d:prop></d:propstat></d:response>
<d:response><d:href>/dav/MedianBrowser/MedianBrowser-20261219-112000.zip</d:href><d:propstat><d:prop><d:getcontentlength>180224</d:getcontentlength></d:prop></d:propstat></d:response>
</d:multistatus>"#;
        let got = parse_propfind_backups(xml);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], ("MedianBrowser-20261219-124005.zip".to_string(), 186368));
        assert_eq!(got[1].0, "MedianBrowser-20261219-112000.zip");
        assert_eq!(got[2].0, "MedianBrowser-20261218-220500.zip");
        // no-prefix variant + missing size
        let xml2 = "<multistatus><response><href>/MedianBrowser-20261219-0900.zip</href></response></multistatus>";
        assert_eq!(parse_propfind_backups(xml2),
            vec![("MedianBrowser-20261219-0900.zip".to_string(), 0)]);
        assert!(parse_propfind_backups("").is_empty());
    }

    #[test]
    fn theme_color_parse_and_palette() {
        assert_eq!(parse_hex_color("#2f7de1"), Some((0x2f, 0x7d, 0xe1)));
        assert_eq!(parse_hex_color("22C55E"), Some((0x22, 0xc5, 0x5e)));
        assert!(parse_hex_color("#12345").is_none());
        assert!(parse_hex_color("red").is_none());
        assert_eq!(hex_color((0x2f, 0x7d, 0xe1)), "#2f7de1");
        let (primary, accent, hover, press, strip) = theme_palette((0x22, 0xc5, 0x5e));
        assert_eq!(primary, accent);
        // hover/press/strip are lighter than primary
        assert!(hover.0 > primary.0 && press.0 > primary.0 && strip.0 > primary.0);
        assert!(hover.0 > press.0);
    }

    #[test]
    fn translate_engine_order_and_codes() {
        assert_eq!(translate_engine_order("bing"), vec!["bing", "edge", "google"]);
        assert_eq!(translate_engine_order("edge")[0], "edge");
        assert_eq!(translate_engine_order("google")[0], "google");
        assert_eq!(translate_engine_order(""), vec!["bing", "edge", "google"]);
        assert_eq!(translate_target_code("google", "zh-Hans"), "zh-CN");
        assert_eq!(translate_target_code("bing", "zh-Hans"), "zh-Hans");
        assert_eq!(translate_target_code("edge", "en"), "en");
    }

    #[test]
    fn bing_params_and_response_parse() {
        let html = r#"<script>var IG:"ABC123DEF";</script><div data-iid="translator.5023"></div>
        <script>var params_AbusePreventionHelper = [1700000000000, "tok-xyz", 3600000];</script>"#;
        let p = parse_bing_params(html).unwrap();
        assert_eq!(p.ig, "ABC123DEF");
        assert_eq!(p.iid, "translator.5023");
        assert_eq!(p.key, "1700000000000");
        assert_eq!(p.token, "tok-xyz");
        assert_eq!(p.ttl_ms, 3600000);
        assert!(parse_bing_params("<html>no params</html>").is_none());
        let body = r#"[{"detectedLanguage":{"language":"en"},"translations":[{"text":"你好，世界","to":"zh-Hans"}]}]"#;
        assert_eq!(parse_bing_translation(body).unwrap(), "你好，世界");
        assert!(parse_bing_translation(r#"{"statusCode":205}"#).is_none());
        assert!(parse_bing_translation("").is_none());
    }

    #[test]
    fn edge_and_google_response_parse() {
        let edge = r#"[{"detectedLanguage":{"language":"en","score":1.0},"translations":[{"text":"世界好，这是免费测试。","to":"zh-Hans"}]},{"translations":[{"text":"第二段 \"引号\"","to":"zh-Hans"}]}]"#;
        assert_eq!(parse_edge_translations(edge).unwrap(),
            vec!["世界好，这是免费测试。".to_string(), "第二段 \"引号\"".to_string()]);
        assert!(parse_edge_translations("{}").is_none());
        let g = r#"[[["你好世界，","Hello world, ",null,null,3],["这是一个测试。","this is a test.",null,null,3]],null,"en"]"#;
        assert_eq!(parse_google_translation(g).unwrap(), "你好世界，这是一个测试。");
        assert!(parse_google_translation("<html>blocked</html>").is_none());
    }

    #[test]
    fn pack_and_split_segments() {
        let texts: Vec<String> = vec!["aaa".into(), "bbbb".into(), "cc".into(), "dddddddddd".into()];
        let chunks = pack_segments(&texts, 10);
        assert_eq!(chunks, vec![vec![0, 1], vec![2], vec![3]]);
        assert_eq!(split_packed("甲\n\n乙", 2).unwrap(), vec!["甲".to_string(), "乙".to_string()]);
        assert!(split_packed("甲乙合并了", 2).is_none());
        assert_eq!(split_packed(" 只有一段 ", 1).unwrap(), vec!["只有一段".to_string()]);
        assert!(pack_segments(&[], 100).is_empty());
    }

    #[test]
    fn civil_from_days_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        // 2024-02-29 00:00 UTC = 1709164800 = day 19782.
        assert_eq!(civil_from_days(19782), (2024, 2, 29));
        // Consistent with civil_from_unix at UTC midnight.
        assert_eq!(civil_from_unix(19782 * 86400, 0), (2024, 2, 29, 0, 0));
    }

    #[test]
    fn classify_bookmark_four_groups() {
        assert_eq!(classify_bookmark("ChatGPT", "https://chatgpt.com/"), "AI");
        assert_eq!(classify_bookmark("通义千问", "https://tongyi.aliyun.com/"), "AI");
        assert_eq!(classify_bookmark("soft 仓库", "https://github.com/djkyc/soft"), "代码");
        assert_eq!(classify_bookmark("Rust 编程", "https://www.rust-lang.org/"), "代码");
        assert_eq!(classify_bookmark("淘宝网", "https://www.taobao.com/"), "购物");
        assert_eq!(classify_bookmark("京东", "https://www.jd.com/"), "购物");
        assert_eq!(classify_bookmark("维基百科", "https://zh.wikipedia.org/"), "学习");
        assert_eq!(classify_bookmark("示例站", "https://example.com/"), "学习");
    }

    #[test]
    fn history_labels_and_matches() {
        // now = 2024-02-29 12:00 UTC (1709208000), tz = UTC.
        let now = 1709208000u64;
        assert_eq!(history_day_label(now, now, 0), "今天 · 2月29日");
        assert_eq!(history_day_label(now - 86400, now, 0), "昨天 · 2月28日");
        assert_eq!(history_day_label(now - 10 * 86400, now, 0), "2月19日");
        // 2023-01-01 00:00 UTC = 1672531200 (previous year shows the year).
        assert_eq!(history_day_label(1672531200, now, 0), "2023年1月1日");
        assert_eq!(history_day_label(0, now, 0), "更早（旧记录）");
        // Timezone shifts the day boundary: 20:00 UTC is next day at +8.
        assert_eq!(history_day_label(now + 8 * 3600, now + 8 * 3600, 480), "今天 · 3月1日");
        assert_eq!(history_time_label(now, 0), "12:00");
        assert_eq!(history_time_label(now, 480), "20:00");
        assert_eq!(history_time_label(0, 480), "");
        assert!(history_matches("GitHub 仓库", "https://github.com/", "github"));
        assert!(history_matches("标题", "https://Example.COM/Path", "example.com/path"));
        assert!(history_matches("标题", "https://example.com/", "  "));
        assert!(!history_matches("标题", "https://example.com/", "淘宝"));
    }

    #[test]
    fn download_segments_plan() {
        assert!(download_segments(0, 8).is_empty());
        assert!(download_segments(-5, 8).is_empty());
        // Small files stay single-segment.
        assert_eq!(download_segments(1000, 8), vec![(0, 999)]);
        assert_eq!(download_segments(1024 * 1024, 8), vec![(0, 1024 * 1024 - 1)]);
        // Large file: contiguous, gapless, covers [0, total), at most 8.
        let total = 64 * 1024 * 1024i64;
        let segs = download_segments(total, 8);
        assert_eq!(segs.len(), 8);
        assert_eq!(segs[0].0, 0);
        assert_eq!(segs.last().unwrap().1, total - 1);
        for w in segs.windows(2) {
            assert_eq!(w[1].0, w[0].1 + 1);
        }
        // max_conn is clamped to 8, and small-ish files use fewer.
        assert_eq!(download_segments(total, 100).len(), 8);
        assert_eq!(download_segments(total, 1), vec![(0, total - 1)]);
        assert_eq!(download_segments(3 * 1024 * 1024, 8).len(), 6);
        // Odd total still covers exactly.
        let segs = download_segments(10 * 1024 * 1024 + 7, 4);
        assert_eq!(segs.last().unwrap().1, 10 * 1024 * 1024 + 6);
        for w in segs.windows(2) {
            assert_eq!(w[1].0, w[0].1 + 1);
        }
    }

    #[test]
    fn parse_content_range_header() {
        assert_eq!(parse_content_range("bytes 0-1023/2048"), Some((0, 1023, 2048)));
        assert_eq!(parse_content_range("bytes 1024-2047/2048"), Some((1024, 2047, 2048)));
        assert!(parse_content_range("bytes */2048").is_none());
        assert!(parse_content_range("").is_none());
        assert!(parse_content_range("0-1023/2048").is_none());
    }

    #[test]
    fn sidebar_width_clamp_bounds() {
        assert_eq!(sidebar_width_clamp(10), 52);
        assert_eq!(sidebar_width_clamp(52), 52);
        assert_eq!(sidebar_width_clamp(170), 170);
        assert_eq!(sidebar_width_clamp(420), 420);
        assert_eq!(sidebar_width_clamp(9999), 420);
        assert!(sidebar_is_icon(52));
        assert!(sidebar_is_icon(64));
        assert!(!sidebar_is_icon(65));
        assert!(!sidebar_is_icon(170));
    }

    #[test]
    fn paste_menu_label_url_vs_search() {
        assert_eq!(paste_menu_label("https://example.com/a").unwrap(),
                   "粘贴并转到 https://example.com/a");
        assert_eq!(paste_menu_label("www.baidu.com").unwrap(),
                   "粘贴并转到 www.baidu.com");
        assert_eq!(paste_menu_label("192.168.2.80:8080/x").unwrap(),
                   "粘贴并转到 192.168.2.80:8080/x");
        assert_eq!(paste_menu_label("今天天气怎么样").unwrap(),
                   "粘贴并搜索 今天天气怎么样");
        assert_eq!(paste_menu_label("hello world").unwrap(),
                   "粘贴并搜索 hello world");
        assert!(paste_menu_label("").is_none());
        assert!(paste_menu_label("  \n ").is_none());
        // long clipboard text is truncated with an ellipsis
        let long = "词".repeat(60);
        let label = paste_menu_label(&long).unwrap();
        assert!(label.ends_with('…') && label.chars().count() < 60);
        assert!(!clipboard_is_url("ftp://example.com"));
        assert!(clipboard_is_url("localhost:3000"));
    }

    #[test]
    fn dialog_wrap_and_file_url() {
        // explicit newlines + blank line kept, long CJK wraps
        let lines = wrap_dialog_text("第一行\n\n这是一段比较长的中文提示文字用来测试换行效果是否正常", 130, 13);
        assert_eq!(lines[0], "第一行");
        assert_eq!(lines[1], "");
        assert!(lines.len() > 3);
        assert!(lines.iter().all(|l| text_width_est(l, 13) <= 130));
        // ASCII words stay whole; over-long path hard-splits
        let lines = wrap_dialog_text("saved to D:\\Downloads\\a-very-long-offline-file-name.html ok", 130, 13);
        assert!(lines.iter().all(|l| text_width_est(l, 13) <= 130));
        assert_eq!(wrap_dialog_text("", 130, 13), vec!["".to_string()]);
        assert_eq!(file_url("D:\\Downloads\\我的 页面.html"),
                   "file:///D:/Downloads/%E6%88%91%E7%9A%84%20%E9%A1%B5%E9%9D%A2.html");
        assert_eq!(window_title("示例网页", "1.3.0", false),
                   "示例网页 - Median Browser v1.3.0");
        assert_eq!(window_title("示例网页", "1.3.0", true),
                   "示例网页 - Median Browser v1.3.0（无痕）");
        assert_eq!(window_title("  ", "1.3.0", false), "Median Browser v1.3.0");
        assert_eq!(window_title("a\n b", "1.3.0", true),
                   "a b - Median Browser v1.3.0（无痕）");
    }

    #[test]
    fn gesture_recognition() {
        // plain right-click jitter: no gesture, menu still opens
        assert_eq!(gesture_action(&[(100, 100), (104, 102), (98, 101)]), None);
        assert_eq!(gesture_action(&[(200, 100), (150, 104), (100, 98)]), Some("back"));
        assert_eq!(gesture_action(&[(100, 100), (160, 96), (220, 102)]), Some("forward"));
        assert_eq!(gesture_action(&[(100, 300), (104, 220), (98, 140)]), Some("top"));
        assert_eq!(gesture_action(&[(100, 100), (96, 180), (104, 260)]), Some("refresh"));
        // L shape: down then right (or left) closes the tab
        assert_eq!(gesture_action(&[(100, 100), (102, 190), (200, 196)]), Some("close_tab"));
        assert_eq!(gesture_action(&[(300, 100), (298, 190), (200, 196)]), Some("close_tab"));
        assert_eq!(gesture_action(&[]), None);
    }

    #[test]
    fn incognito_palette_follows_theme() {
        let (bg, strip, hover, press, accent) = incognito_palette((0x2f, 0x7d, 0xe1));
        // dark but still blue-tinted, ordered dark -> light
        assert!(bg.2 > bg.0 && strip.2 > bg.2 && hover.2 > strip.2 && press.2 > hover.2);
        assert!(bg.0 < 40 && bg.1 < 60 && bg.2 < 90);
        assert!(accent.2 > 0xe1 - 40);
        assert_eq!(darken((100, 150, 200), 0.0), (100, 150, 200));
        assert_eq!(darken((100, 150, 200), 1.0), (0, 0, 0));
    }

    #[test]
    fn bookmark_bar_folders_and_prog_id() {
        assert_eq!(bookmark_folder_label("书签栏/常用/ai"), "ai");
        assert_eq!(bookmark_folder_label("常用"), "常用");
        assert_eq!(bookmark_folder_label("书签栏/常用/自建作品"), "自建作品");
        let groups = vec!["工作".to_string(), "AI".to_string(), " ".to_string()];
        let vals = vec!["AI".to_string(), "购物".to_string(), "".to_string(), "工作".to_string()];
        assert_eq!(bookmark_folders(&groups, &vals),
                   vec!["工作".to_string(), "AI".to_string(), "购物".to_string()]);
        assert!(is_our_prog_id("MedianBrowserHTML"));
        assert!(is_our_prog_id("medianbrowserhtml"));
        assert!(!is_our_prog_id("MSEdgeHTM"));
        assert!(!is_our_prog_id(""));
        assert!(text_width_est("书签栏", 13) > text_width_est("abc", 13));
    }

    #[test]
    fn userscript_url_detection() {
        assert!(is_userscript_url("https://scriptcat.org/scripts/code/123/LinkSwift.user.js"));
        assert!(is_userscript_url("https://example.com/a/b.USER.JS?x=1"));
        assert!(!is_userscript_url("https://example.com/app.js"));
        assert!(!is_userscript_url("https://example.com/user.js"));
        assert!(!is_userscript_url("https://example.com/page.html"));
    }

    #[test]
    fn userscript_meta_validation() {
        let good = "// ==UserScript==\n// @name LinkSwift\n// @version 1.2.3\n\
                    // @author dj\n// @match *://*.example.com/*\n\
                    // @grant GM_getValue\n// @grant GM_setValue\n\
                    // ==/UserScript==\nconsole.log(1);";
        let meta = parse_userscript_meta(good).unwrap();
        assert_eq!(meta.name, "LinkSwift");
        assert_eq!(meta.version, "1.2.3");
        assert_eq!(meta.author, "dj");
        assert_eq!(meta.matches.len(), 1);
        assert_eq!(meta.grants, vec!["GM_getValue".to_string(), "GM_setValue".to_string()]);
        // plain JS: no header -> rejected
        assert!(parse_userscript_meta("console.log(1);").is_err());
        // header without @name / without @match -> rejected
        assert!(parse_userscript_meta(
            "// ==UserScript==\n// @match *://*/*\n// ==/UserScript==\n").is_err());
        assert!(parse_userscript_meta(
            "// ==UserScript==\n// @name X\n// ==/UserScript==\n").is_err());
        // unclosed header -> rejected
        assert!(parse_userscript_meta(
            "// ==UserScript==\n// @name X\n// @match *://*/*\n").is_err());
        // online-update addresses + version comparison (v1.3.0 item 9)
        let upd = parse_userscript_meta(
            "// ==UserScript==\n// @name LinkSwift\n// @version 1.10.0\n\
             // @match *://*.example.com/*\n\
             // @updateURL https://example.com/linkswift.meta.js\n\
             // @downloadURL https://example.com/linkswift.user.js\n\
             // ==/UserScript==\nconsole.log(2);").unwrap();
        assert_eq!(upd.update_url, "https://example.com/linkswift.meta.js");
        assert_eq!(upd.download_url, "https://example.com/linkswift.user.js");
        assert_eq!(compare_script_versions("1.10.0", "1.9.9"), std::cmp::Ordering::Greater);
        assert_eq!(compare_script_versions("v1.2", "1.2.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare_script_versions("1.2", "1.2.1"), std::cmp::Ordering::Less);
        assert_eq!(compare_script_versions("", "1.0"), std::cmp::Ordering::Less);
        // header-only .meta.js has no code and must not overwrite
        assert!(userscript_has_code(good));
        assert!(!userscript_has_code(
            "// ==UserScript==\n// @name X\n// @match *://*/*\n// ==/UserScript==\n"));
    }

    #[test]
    fn caption_overlay_format_and_geometry() {
        // final item-12 format, both window kinds
        assert_eq!(caption_left_text("示例网页", false), "示例网页");
        assert_eq!(caption_left_text("示例网页", true),
                   "无痕模式 | 示例网页");
        assert_eq!(caption_left_text("  ", false), "Median Browser");
        assert_eq!(caption_left_text("", true),
                   "无痕模式 | Median Browser");
        assert_eq!(caption_right_text("1.3.1"), "Median Browser-v1.3.1");
        // normal window: strip up to the buttons, pill 8px left of
        // them and vertically centered in the 32px caption
        let (strip, pill) = caption_overlay_geometry(
            (100, 50, 1280, 850), 51, 83, 1142, 150).unwrap();
        assert_eq!(strip, (101, 51, 1142, 83));
        assert_eq!(pill, (984, 56, 1134, 78));
        // maximized: window rect extends past the screen by the
        // frame; the strip still starts at the screen edge
        let (strip, pill) = caption_overlay_geometry(
            (-8, -8, 1928, 1048), 0, 32, 1790, 150).unwrap();
        assert_eq!(strip.0, 0);
        assert_eq!(pill.2, 1782);
        // too narrow / too short: hide, system caption is the fallback
        assert!(caption_overlay_geometry((0, 0, 360, 600), 1, 33, 222, 150).is_none());
        assert!(caption_overlay_geometry((0, 0, 1180, 800), 1, 15, 1042, 150).is_none());
        // pill styles: normal light tint + dark text, incognito
        // dark bg + white text, both following the theme color
        let (bg, _, text) = caption_pill_colors((0x2f, 0x7d, 0xe1), false);
        assert!(bg.0 > 200 && text.2 < 0xe1 && text.2 > text.0);
        let (bg, _, text) = caption_pill_colors((0x2f, 0x7d, 0xe1), true);
        assert!(bg.0 < 40 && bg.2 > bg.0 && text == (0xFF, 0xFF, 0xFF));
        // very light custom theme still gets readable text / dark bg
        let (_, _, text) = caption_pill_colors((0xF5, 0xE6, 0x6B), false);
        assert!(text.0 < 120);
        let (bg, _, _) = caption_pill_colors((0xF5, 0xE6, 0x6B), true);
        assert!(bg.0 < 80);
    }
}
