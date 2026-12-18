//! Lite's own logic that needs no window: the WebDAV sync envelope
//! (encryption, versioning, conflict choice), Telegram/WeChat push
//! payloads, attachment file naming, and the online-update decision.
//! The app crate wires these to the network and the UI; everything here
//! is pure and unit-tested.
//!
//! # WebDAV sync design
//!
//! One file, `flectar-mail-lite/sync.json`, on every configured server
//! （主坚果云 / 备 TeraCloud / 自定义）. The file is a JSON envelope:
//!
//! ```json
//! { "format": 1, "version": 7, "updatedAtMs": 1765900000000,
//!   "deviceId": "…", "salt": "<base64>", "nonce": "<base64>",
//!   "ciphertext": "<base64>" }
//! ```
//!
//! `ciphertext` is AES-256-GCM over the payload JSON. The key is
//! PBKDF2-HMAC-SHA256 (210,000 rounds, the OWASP figure for SHA-256)
//! over the sync password with a fresh 16-byte salt per write, so the
//! DAV server only ever stores ciphertext. `version` counts writes
//! from the last state both sides agreed on; `updatedAtMs` is the
//! writer's wall clock.
//!
//! Conflict policy: every sync reads all configured servers and takes
//! the newest envelope by `(updatedAtMs, version, deviceId)`. If that
//! envelope is newer than the last agreed state and this device also
//! changed since, the side with the later change time wins whole —
//! the payload is one document (accounts, settings, templates, rules,
//! theme, order, colors), so a field-level merge would invent states
//! neither device chose. The loser is overwritten on the next write
//! to every server, which also heals a stale backup. Mail itself is
//! never in the payload.

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// PBKDF2 rounds for the sync key. Stored in the envelope so a future
/// raise still reads older files.
pub const PBKDF2_ROUNDS: u32 = 210_000;
const SALT_LEN: usize = 16;

/// The encrypted sync file as it sits on a DAV server. The stamp fields
/// are plaintext so a device can pick the newest copy before asking
/// for the password's key; they reveal only when and how often the
/// user synced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncEnvelope {
    pub format: u32,
    /// Writes since the last agreed state, as the writer counted.
    pub version: u64,
    pub updated_at_ms: i64,
    pub device_id: String,
    /// Human-readable device label for the cloud-backup list
    /// (platform + host name). Empty in envelopes written before
    /// v0.1.3; the list then shows the device id's short form.
    #[serde(default)]
    pub device_name: String,
    /// Accounts inside the payload, so the backup list can show a
    /// count without decrypting. 0 in pre-v0.1.3 envelopes.
    #[serde(default)]
    pub account_count: u32,
    #[serde(default = "default_rounds")]
    pub rounds: u32,
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

fn default_rounds() -> u32 {
    PBKDF2_ROUNDS
}

impl SyncEnvelope {
    /// Ordering key for "newest wins": later write first, then the
    /// higher version, then device id so two devices writing in the
    /// same millisecond still agree on one winner.
    pub fn stamp(&self) -> (i64, u64, &str) {
        (self.updated_at_ms, self.version, self.device_id.as_str())
    }
}

/// Which side of a sync wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDecision {
    /// Nothing configured or nothing to do: local and remote agree.
    UpToDate,
    /// The remote envelope is the newest state: apply it here.
    ApplyRemote,
    /// This device holds the newest state: write it everywhere.
    PushLocal,
}

/// Decide a sync round.
///
/// * `base` — stamp of the last state this device agreed with the
///   servers (`None` before the first sync).
/// * `remote` — newest envelope found, if any server had one.
/// * `local_changed_at_ms` — when this device's payload last changed
///   after `base`, or `None` when it still matches `base`.
/// * `local_matches_remote` — the local payload already equals the
///   remote one (same hash), so only the stamp needs adopting.
///
/// Newer wins whole: a remote written after the local change is
/// applied; a local change after the remote write is pushed. Equal
/// times go to the remote, because its write already reached a
/// server and other devices may have taken it.
pub fn decide_sync(
    base: Option<(i64, u64)>,
    remote: Option<&SyncEnvelope>,
    local_changed_at_ms: Option<i64>,
    local_matches_remote: bool,
) -> SyncDecision {
    let Some(remote) = remote else {
        // No server has a copy yet: seed them from here.
        return SyncDecision::PushLocal;
    };
    if local_matches_remote {
        return SyncDecision::UpToDate;
    }
    let remote_is_new = base.is_none_or(|(at, version)| {
        remote.updated_at_ms > at || (remote.updated_at_ms == at && remote.version > version)
    });
    match (remote_is_new, local_changed_at_ms) {
        (false, None) => SyncDecision::UpToDate,
        (false, Some(_)) => SyncDecision::PushLocal,
        (true, None) => SyncDecision::ApplyRemote,
        (true, Some(changed_at)) => {
            if changed_at > remote.updated_at_ms {
                SyncDecision::PushLocal
            } else {
                SyncDecision::ApplyRemote
            }
        }
    }
}

fn derive_key(password: &str, salt: &[u8], rounds: u32) -> Result<LessSafeKey, String> {
    let rounds = NonZeroU32::new(rounds).ok_or("同步文件损坏：迭代次数为 0")?;
    let mut key = [0u8; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        rounds,
        salt,
        password.as_bytes(),
        &mut key,
    );
    let unbound = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| "无法派生同步密钥")?;
    Ok(LessSafeKey::new(unbound))
}

/// Encrypt `payload` (JSON bytes) into an envelope stamped with
/// `version`/`updated_at_ms`/`device_id`.
pub fn seal(
    payload: &[u8],
    password: &str,
    version: u64,
    updated_at_ms: i64,
    device_id: &str,
) -> Result<SyncEnvelope, String> {
    let random = SystemRandom::new();
    let mut salt = [0u8; SALT_LEN];
    random.fill(&mut salt).map_err(|_| "无法生成随机盐")?;
    let mut nonce = [0u8; NONCE_LEN];
    random.fill(&mut nonce).map_err(|_| "无法生成随机数")?;
    let key = derive_key(password, &salt, PBKDF2_ROUNDS)?;
    let mut sealed = payload.to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::empty(),
        &mut sealed,
    )
    .map_err(|_| "加密同步数据失败")?;
    Ok(SyncEnvelope {
        format: 1,
        version,
        updated_at_ms,
        device_id: device_id.to_owned(),
        device_name: String::new(),
        account_count: 0,
        rounds: PBKDF2_ROUNDS,
        salt: BASE64.encode(salt),
        nonce: BASE64.encode(nonce),
        ciphertext: BASE64.encode(sealed),
    })
}

/// Decrypt an envelope. A wrong password and a tampered file look the
/// same to AES-GCM; the message names both so the user checks the
/// sync password first.
pub fn open(envelope: &SyncEnvelope, password: &str) -> Result<Vec<u8>, String> {
    if envelope.format != 1 {
        return Err(format!(
            "同步文件格式 {} 不认识，请先更新应用",
            envelope.format
        ));
    }
    let salt = BASE64
        .decode(&envelope.salt)
        .map_err(|_| "同步文件损坏（盐）")?;
    let nonce = BASE64
        .decode(&envelope.nonce)
        .map_err(|_| "同步文件损坏（随机数）")?;
    let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| "同步文件损坏（随机数长度）")?;
    let mut sealed = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| "同步文件损坏（密文）")?;
    let key = derive_key(password, &salt, envelope.rounds)?;
    let opened = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut sealed,
        )
        .map_err(|_| "解密失败：同步密码不对，或同步文件已损坏")?;
    Ok(opened.to_vec())
}

/// A stable fingerprint of a payload, to notice local changes and to
/// tell "already the same as remote" without decrypting twice.
pub fn payload_hash(payload: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(payload);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Push （新邮件推送 Telegram + 微信）
// ---------------------------------------------------------------------------

/// What a push says about one new message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushMail {
    pub account: String,
    pub sender: String,
    pub subject: String,
    pub verification_code: Option<String>,
    /// The pinned keyword the mail matched, if any.
    pub keyword: Option<String>,
}

/// Whether this mail is pushed at all: the account's switch, and the
/// "only verification-code or keyword mail" filter.
pub fn should_push(account_enabled: bool, only_code_or_keyword: bool, mail: &PushMail) -> bool {
    account_enabled
        && (!only_code_or_keyword || mail.verification_code.is_some() || mail.keyword.is_some())
}

/// The first pinned keyword in the subject or preview.
pub fn matched_keyword<'a>(
    keywords: &'a [String],
    subject: &str,
    preview: &str,
) -> Option<&'a str> {
    keywords
        .iter()
        .map(|word| word.trim())
        .filter(|word| !word.is_empty())
        .find(|word| subject.contains(word) || preview.contains(word))
}

/// Push title and body, shared by both channels.
pub fn push_text(mail: &PushMail) -> (String, String) {
    let title = match &mail.verification_code {
        Some(code) => format!("验证码 {code}"),
        None => "新邮件".to_owned(),
    };
    let mut lines = vec![
        format!("账号：{}", mail.account),
        format!("发件人：{}", mail.sender),
        format!("主题：{}", mail.subject),
    ];
    if let Some(code) = &mail.verification_code {
        lines.push(format!("验证码：{code}"));
    }
    if let Some(keyword) = &mail.keyword {
        lines.push(format!("关键词：{keyword}"));
    }
    (title, lines.join("\n"))
}

/// Telegram Bot API `sendMessage` JSON body. The token goes in the
/// request URL path (`/bot<token>/sendMessage`), never in the body.
pub fn telegram_body(chat_id: &str, mail: &PushMail) -> serde_json::Value {
    let (title, body) = push_text(mail);
    serde_json::json!({
        "chat_id": chat_id,
        "text": format!("{title}\n{body}"),
        "disable_web_page_preview": true,
    })
}

/// How a WXPush-style address is called. The common shapes:
/// * `https://…/wxsend?token=XXX` — token already in the address;
///   POST JSON `{title, content}`.
/// * address + separate token field — POST JSON
///   `{token, title, content}` and also append `?token=` when the
///   address has no query, covering servers that read either place.
pub fn wechat_request(url: &str, token: &str, mail: &PushMail) -> (String, serde_json::Value) {
    let (title, body) = push_text(mail);
    let url = url.trim();
    let token = token.trim();
    let address = if !token.is_empty() && !url.contains("token=") {
        let separator = if url.contains('?') { '&' } else { '?' };
        format!("{url}{separator}token={}", percent_encode(token))
    } else {
        url.to_owned()
    };
    let mut payload = serde_json::json!({
        "title": title,
        "content": body,
        // Some WXPush servers read `msg` instead of `content`.
        "msg": body,
    });
    if !token.is_empty() {
        payload["token"] = serde_json::Value::String(token.to_owned());
    }
    (address, payload)
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

// ---------------------------------------------------------------------------
// Attachment auto-download naming
// ---------------------------------------------------------------------------

/// A file name safe to write on Windows and elsewhere: path separators
/// and reserved characters become `_`, trailing dots/spaces go, and an
/// empty or dot-only name becomes `attachment`.
pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut safe: String = base
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            ch if (ch as u32) < 0x20 => '_',
            ch => ch,
        })
        .collect();
    while safe.ends_with(['.', ' ']) {
        safe.pop();
    }
    let stem = safe.split('.').next().unwrap_or_default();
    if safe.is_empty()
        || matches!(
            stem.to_ascii_uppercase().as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
    {
        if safe.is_empty() {
            return "attachment".to_owned();
        }
        safe.insert(0, '_');
    }
    safe
}

/// `name`, or `name (2)`, `name (3)`… — the first one `exists` says is
/// free, so an auto-download never overwrites an earlier file.
pub fn unused_file_name(name: &str, exists: impl Fn(&str) -> bool) -> String {
    let safe = safe_file_name(name);
    if !exists(&safe) {
        return safe;
    }
    let (stem, extension) = match safe.rfind('.') {
        Some(dot) if dot > 0 => (&safe[..dot], &safe[dot..]),
        _ => (safe.as_str(), ""),
    };
    for number in 2.. {
        let candidate = format!("{stem} ({number}){extension}");
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!("the counter always finds a free name")
}

// ---------------------------------------------------------------------------
// Online update decision
// ---------------------------------------------------------------------------

/// Whether the newest Lite release is an update for this build.
///
/// Rebuilds may keep the same version, so version alone cannot tell. A release counts as new when any of these hold:
/// its version is higher, or its Windows ZIP asset was uploaded after
/// this build was made (`build_stamp_ms`, injected by the release
/// workflow; 0 for builds without one) by more than the upload slack,
/// and that asset is not the one already installed
/// (`installed_asset_ms`, remembered after a successful update).
/// The slack keeps the build's own release — uploaded minutes after
/// the build — from prompting an update to itself, while the
/// remembered asset time stops repeat prompts after updating.
pub fn update_available(
    running_version: &str,
    release_version: &str,
    asset_updated_ms: i64,
    build_stamp_ms: i64,
    installed_asset_ms: i64,
) -> bool {
    if asset_updated_ms > 0 && asset_updated_ms <= installed_asset_ms {
        return false;
    }
    if version_newer(release_version, running_version) {
        return true;
    }
    // The Windows build itself takes the better part of an hour
    // before its ZIP can be uploaded, so the slack must cover the
    // whole build-plus-upload window, not just the upload.
    const UPLOAD_SLACK_MS: i64 = 3 * 60 * 60 * 1000;
    asset_updated_ms > build_stamp_ms.saturating_add(UPLOAD_SLACK_MS)
}

/// Whether `name` is the Windows ZIP for `arch` (`std::env::consts::ARCH`).
/// A release carries both x64 and arm64 ZIPs and their order is not
/// guaranteed, so matching plain "windows" can download the wrong
/// architecture. Unknown architectures accept any Windows ZIP.
pub fn is_windows_asset_for_arch(name: &str, arch: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".zip") {
        return false;
    }
    let hints: &[&str] = match arch {
        "x86_64" => &["windows-x64", "windows-x86_64", "windows-amd64"],
        "aarch64" => &["windows-arm64", "windows-aarch64"],
        _ => &["windows"],
    };
    hints.iter().any(|hint| lower.contains(hint))
}

/// `a` is a newer dotted version than `b` (`0.1.0-beta.2` > `0.1.0-beta.1`
/// by comparing the numeric runs in order).
pub fn version_newer(a: &str, b: &str) -> bool {
    fn runs(version: &str) -> Vec<u64> {
        version
            .split(|ch: char| !ch.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    }
    runs(a) > runs(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(version: u64, at: i64, device: &str) -> SyncEnvelope {
        SyncEnvelope {
            format: 1,
            version,
            updated_at_ms: at,
            device_id: device.into(),
            device_name: String::new(),
            account_count: 0,
            rounds: 1,
            salt: String::new(),
            nonce: String::new(),
            ciphertext: String::new(),
        }
    }

    #[test]
    fn seal_open_round_trip_and_wrong_password() {
        let payload = br#"{"accounts":["a@example.com"]}"#;
        let sealed = seal(payload, "同步密码", 3, 1_700_000_000_000, "device-1").unwrap();
        assert_eq!(sealed.version, 3);
        assert!(!sealed.ciphertext.contains("example"));
        assert_eq!(open(&sealed, "同步密码").unwrap(), payload);
        assert!(open(&sealed, "别的密码").is_err());
        // A tampered ciphertext is rejected, not silently mangled.
        let mut tampered = sealed.clone();
        let mut bytes = BASE64.decode(&tampered.ciphertext).unwrap();
        bytes[0] ^= 1;
        tampered.ciphertext = BASE64.encode(bytes);
        assert!(open(&tampered, "同步密码").is_err());
    }

    #[test]
    fn pre_v013_envelope_without_list_metadata_still_reads() {
        // The single sync.json copies already on users' drives have no
        // deviceName/accountCount; they must keep listing and opening.
        let old = br#"{"format":1,"version":7,"updatedAtMs":1765900000000,"deviceId":"abc123","rounds":1,"salt":"","nonce":"","ciphertext":""}"#;
        let envelope: SyncEnvelope = serde_json::from_slice(old).unwrap();
        assert_eq!(envelope.version, 7);
        assert!(envelope.device_name.is_empty());
        assert_eq!(envelope.account_count, 0);
    }

    #[test]
    fn newest_envelope_wins_by_time_then_version_then_device() {
        let older = envelope(9, 100, "b");
        let newer = envelope(1, 200, "a");
        assert!(newer.stamp() > older.stamp());
        assert!(envelope(2, 100, "a").stamp() > envelope(1, 100, "z").stamp());
        assert!(envelope(1, 100, "b").stamp() > envelope(1, 100, "a").stamp());
    }

    #[test]
    fn conflict_policy_newer_change_wins_whole() {
        let remote = envelope(5, 1_000, "other");
        // First sync, server empty: seed it.
        assert_eq!(
            decide_sync(None, None, None, false),
            SyncDecision::PushLocal
        );
        // Remote newer, local untouched: apply.
        assert_eq!(
            decide_sync(Some((900, 4)), Some(&remote), None, false),
            SyncDecision::ApplyRemote
        );
        // Both changed, local later: push.
        assert_eq!(
            decide_sync(Some((900, 4)), Some(&remote), Some(1_100), false),
            SyncDecision::PushLocal
        );
        // Both changed, remote later (or equal): apply.
        assert_eq!(
            decide_sync(Some((900, 4)), Some(&remote), Some(950), false),
            SyncDecision::ApplyRemote
        );
        assert_eq!(
            decide_sync(Some((900, 4)), Some(&remote), Some(1_000), false),
            SyncDecision::ApplyRemote
        );
        // Only local changed: push. Neither: nothing.
        assert_eq!(
            decide_sync(Some((1_000, 5)), Some(&remote), Some(1_100), false),
            SyncDecision::PushLocal
        );
        assert_eq!(
            decide_sync(Some((1_000, 5)), Some(&remote), None, false),
            SyncDecision::UpToDate
        );
        // Same payload already: adopt the stamp, do nothing.
        assert_eq!(
            decide_sync(None, Some(&remote), Some(2_000), true),
            SyncDecision::UpToDate
        );
    }

    fn mail(code: Option<&str>, keyword: Option<&str>) -> PushMail {
        PushMail {
            account: "me@qq.com".into(),
            sender: "银行 <bank@example.com>".into(),
            subject: "您的验证码".into(),
            verification_code: code.map(str::to_owned),
            keyword: keyword.map(str::to_owned),
        }
    }

    #[test]
    fn push_filter_and_payloads() {
        assert!(should_push(true, false, &mail(None, None)));
        assert!(!should_push(false, false, &mail(Some("123456"), None)));
        assert!(!should_push(true, true, &mail(None, None)));
        assert!(should_push(true, true, &mail(Some("123456"), None)));
        assert!(should_push(true, true, &mail(None, Some("账单"))));

        let body = telegram_body("-1001", &mail(Some("123456"), None));
        assert_eq!(body["chat_id"], "-1001");
        assert!(body["text"].as_str().unwrap().contains("验证码：123456"));
        assert!(body["text"].as_str().unwrap().contains("账号：me@qq.com"));

        // Token in the address already: left alone, not in the body.
        let (url, payload) = wechat_request(
            "https://push.example.com/wxsend?token=abc",
            "",
            &mail(None, Some("到期")),
        );
        assert_eq!(url, "https://push.example.com/wxsend?token=abc");
        assert!(payload.get("token").is_none());
        assert!(
            payload["content"]
                .as_str()
                .unwrap()
                .contains("关键词：到期")
        );
        // Separate token: appended to the address and sent in the body.
        let (url, payload) =
            wechat_request("https://push.example.com/wxsend", "a b", &mail(None, None));
        assert_eq!(url, "https://push.example.com/wxsend?token=a%20b");
        assert_eq!(payload["token"], "a b");
    }

    #[test]
    fn keyword_matching_trims_and_skips_empty() {
        let keywords = vec![" 到期 ".to_owned(), String::new(), "账单".to_owned()];
        assert_eq!(
            matched_keyword(&keywords, "域名续期提醒", ""),
            None,
            "续期 is not in this list"
        );
        assert_eq!(matched_keyword(&keywords, "服务到期通知", ""), Some("到期"));
        assert_eq!(
            matched_keyword(&keywords, "月结", "本月账单已出"),
            Some("账单")
        );
    }

    #[test]
    fn attachment_names_are_safe_and_never_overwrite() {
        assert_eq!(safe_file_name("报告:2026/终版?.pdf"), "终版_.pdf");
        assert_eq!(safe_file_name("..\\evil.exe"), "evil.exe");
        assert_eq!(safe_file_name(""), "attachment");
        assert_eq!(safe_file_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_file_name("a.pdf "), "a.pdf");
        let taken = ["a.pdf", "a (2).pdf"];
        assert_eq!(
            unused_file_name("a.pdf", |name| taken.contains(&name)),
            "a (3).pdf"
        );
        assert_eq!(unused_file_name("b", |_| false), "b");
        assert_eq!(unused_file_name("b", |name| name == "b"), "b (2)");
    }

    #[test]
    fn update_decision_handles_same_version_rebuilds() {
        let build = 1_700_000_000_000;
        // Own release uploaded 10 minutes after the build: no prompt.
        assert!(!update_available(
            "0.1.0-beta.1",
            "0.1.0-beta.1",
            build + 10 * 60 * 1000,
            build,
            0
        ));
        // A rebuild uploaded a day later, same version: prompt.
        assert!(update_available(
            "0.1.0-beta.1",
            "0.1.0-beta.1",
            build + 24 * 3600 * 1000,
            build,
            0
        ));
        // Already installed that asset: no repeat prompt.
        assert!(!update_available(
            "0.1.0-beta.1",
            "0.1.0-beta.1",
            build + 24 * 3600 * 1000,
            build,
            build + 24 * 3600 * 1000
        ));
        // Higher version always counts, even without asset times.
        assert!(update_available(
            "0.1.0-beta.1",
            "0.1.0-beta.2",
            0,
            build,
            0
        ));
        assert!(!update_available(
            "0.1.0-beta.2",
            "0.1.0-beta.1",
            0,
            build,
            0
        ));
        // The installed 0.1.0-beta.1 must see 0.1.1 as an update even
        // without asset times, and 0.1.1 must not see beta.1 as one.
        assert!(version_newer("0.1.1", "0.1.0-beta.1"));
        assert!(!version_newer("0.1.0-beta.1", "0.1.1"));
        assert!(update_available("0.1.0-beta.1", "0.1.1", 0, build, 0));
        assert!(!update_available("0.1.1", "0.1.0-beta.1", 0, build, 0));
    }

    #[test]
    fn windows_asset_matches_architecture() {
        // arm64 listed first must not be picked on an x64 machine.
        let names = [
            "flectar-mail-lite-0.1.1-windows-arm64.zip",
            "flectar-mail-lite-0.1.1-windows-x64.zip",
            "flectar-mail-lite-0.1.1-macos-arm64.zip",
            "OEM-flectar-mail-lite-v0.10-B.7z",
        ];
        let pick = |arch| {
            names
                .iter()
                .find(|name| is_windows_asset_for_arch(name, arch))
        };
        assert_eq!(pick("x86_64"), Some(&names[1]));
        assert_eq!(pick("aarch64"), Some(&names[0]));
        assert!(!is_windows_asset_for_arch(names[2], "aarch64"));
        assert!(!is_windows_asset_for_arch(names[3], "x86_64"));
    }
}
