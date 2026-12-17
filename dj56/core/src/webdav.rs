//! Minimal WebDAV client (PROPFIND/MKCOL/PUT/GET) matching the legacy
//! mobile gateway semantics: 30s timeout, any-namespace href parsing,
//! parse failure aborts instead of treating the cloud as empty.

use std::time::Duration;

#[derive(Debug, Clone)]
pub struct WebdavOpts {
    pub url: String,
    pub user: String,
    pub password: String,
    pub dir: String,
}

impl WebdavOpts {
    fn cloud_dir(&self) -> String {
        let cleaned = self.dir.trim().trim_matches('/');
        format!("/{}", if cleaned.is_empty() { "56" } else { cleaned })
    }
    fn build_url(&self, path: &str) -> String {
        format!("{}{}", self.url.trim_end_matches('/'), path)
    }
    pub fn with_dir(&self, dir: &str) -> WebdavOpts {
        WebdavOpts { dir: dir.to_string(), ..self.clone() }
    }
    fn auth_header(&self) -> String {
        format!(
            "Basic {}",
            base64_encode(format!("{}:{}", self.user, self.password).as_bytes())
        )
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .build()
}

struct Resp {
    status: u16,
    body: String,
}

fn request(opts: &WebdavOpts, method: &str, url: &str, body: Option<&str>) -> Result<Resp, String> {
    let mut req = agent()
        .request(method, url)
        .set("Authorization", &opts.auth_header());
    if method == "PROPFIND" {
        req = req.set("Depth", if url.ends_with('/') || url == opts.url.trim_end_matches('/') { "0" } else { "1" });
    }
    let result = match body {
        Some(content) => req
            .set("Content-Type", "application/json; charset=utf-8")
            .send_string(content),
        None => req.call(),
    };
    match result {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.into_string().unwrap_or_default();
            Ok(Resp { status, body })
        }
        Err(ureq::Error::Status(status, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Ok(Resp { status, body })
        }
        Err(ureq::Error::Transport(t)) => Err(format!("网络请求失败：{t}")),
    }
}

fn propfind(opts: &WebdavOpts, path: &str, depth: &str) -> Result<Resp, String> {
    let url = opts.build_url(path);
    let req = agent()
        .request("PROPFIND", &url)
        .set("Authorization", &opts.auth_header())
        .set("Depth", depth);
    match req.call() {
        Ok(resp) => Ok(Resp {
            status: resp.status(),
            body: resp.into_string().unwrap_or_default(),
        }),
        Err(ureq::Error::Status(status, resp)) => Ok(Resp {
            status,
            body: resp.into_string().unwrap_or_default(),
        }),
        Err(ureq::Error::Transport(t)) => Err(format!("网络请求失败：{t}")),
    }
}

pub fn webdav_test(opts: &WebdavOpts) -> Result<bool, String> {
    let resp = propfind(opts, "", "0")?;
    if (200..300).contains(&resp.status) || resp.status == 207 {
        Ok(true)
    } else {
        Err(if resp.body.trim().is_empty() {
            format!("连接失败（HTTP {}）", resp.status)
        } else {
            resp.body
        })
    }
}

pub fn webdav_mkdir(opts: &WebdavOpts) -> Result<(), String> {
    ensure_dir(opts, &opts.cloud_dir())
}

fn ensure_dir(opts: &WebdavOpts, path: &str) -> Result<(), String> {
    let resp = request(opts, "MKCOL", &opts.build_url(path), None)?;
    if (200..300).contains(&resp.status) || resp.status == 405 {
        Ok(())
    } else {
        Err(if resp.body.trim().is_empty() {
            format!("同步目录创建失败（HTTP {}）", resp.status)
        } else {
            resp.body
        })
    }
}

/// List one remote directory; Ok(None) on 404, Err on parse failure.
fn list_remote_dir(opts: &WebdavOpts, path: &str) -> Result<Option<Vec<String>>, String> {
    let resp = propfind(opts, path, "1")?;
    if resp.status == 404 {
        return Ok(None);
    }
    if !(200..300).contains(&resp.status) && resp.status != 207 {
        return Err(if resp.body.trim().is_empty() {
            format!("PROPFIND {path} 失败（{}）", resp.status)
        } else {
            resp.body
        });
    }
    let files = parse_href_list(&resp.body);
    if !resp.body.trim().is_empty() && files.is_empty() {
        return Err("WebDAV 文件列表解析失败，已中止以免覆盖云端数据".to_string());
    }
    Ok(Some(files))
}

pub fn webdav_list(opts: &WebdavOpts) -> Result<Vec<String>, String> {
    let cloud_dir = opts.cloud_dir();
    let dir_name = cloud_dir.trim_start_matches('/').to_string();
    match list_remote_dir(opts, &cloud_dir)? {
        None => Err(format!("云端目录 {dir_name} 不存在")),
        Some(files) => Ok(files.into_iter().filter(|n| n != &dir_name).collect()),
    }
}

pub fn webdav_upload(opts: &WebdavOpts, file_name: &str, content: &str) -> Result<(), String> {
    let path = format!("{}/{file_name}", opts.cloud_dir());
    let resp = request(opts, "PUT", &opts.build_url(&path), Some(content))?;
    if (200..300).contains(&resp.status) {
        Ok(())
    } else {
        Err(if resp.body.trim().is_empty() {
            format!("HTTP {}", resp.status)
        } else {
            resp.body
        })
    }
}

pub fn webdav_download(opts: &WebdavOpts, file_name: &str) -> Result<String, String> {
    let path = format!("{}/{file_name}", opts.cloud_dir());
    download_path(opts, &path)
}

fn download_path(opts: &WebdavOpts, path: &str) -> Result<String, String> {
    let resp = request(opts, "GET", &opts.build_url(path), None)?;
    if (200..300).contains(&resp.status) {
        Ok(resp.body)
    } else {
        Err(if resp.body.trim().is_empty() {
            format!("HTTP {}", resp.status)
        } else {
            resp.body
        })
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub path: String,
    pub time_ms: i64,
}

pub fn list_backups(opts: &WebdavOpts) -> Vec<BackupInfo> {
    let cloud_dir = opts.cloud_dir();
    let mut by_name: std::collections::BTreeMap<String, BackupInfo> = Default::default();
    // 新版快照在同步目录根下：56-时间.zip
    if let Ok(Some(files)) = list_remote_dir(opts, &cloud_dir) {
        for name in files {
            if name.starts_with("56-") && name.ends_with(".zip") {
                by_name.insert(
                    name.clone(),
                    BackupInfo {
                        time_ms: crate::backup::parse_backup_time_ms(&name),
                        path: format!("{cloud_dir}/{name}"),
                        name,
                    },
                );
            }
        }
    }
    for dir_name in ["backups", "backup"] {
        let dir_path = format!("{cloud_dir}/{dir_name}");
        if let Ok(Some(files)) = list_remote_dir(opts, &dir_path) {
            for name in files {
                if name == dir_name || !name.starts_with("backup-") || !name.ends_with(".json") {
                    continue;
                }
                by_name.insert(
                    name.clone(),
                    BackupInfo {
                        time_ms: crate::backup::parse_backup_time_ms(&name),
                        path: format!("{dir_path}/{name}"),
                        name,
                    },
                );
            }
        }
    }
    let mut list: Vec<BackupInfo> = by_name.into_values().collect();
    list.sort_by(|a, b| b.time_ms.cmp(&a.time_ms));
    list
}

pub fn create_backup(opts: &WebdavOpts, content: &str) -> Result<BackupInfo, String> {
    let cloud_dir = opts.cloud_dir();
    ensure_dir(opts, &cloud_dir)?;
    let backup_dir = format!("{cloud_dir}/backup");
    ensure_dir(opts, &backup_dir)?;
    let name = crate::backup::format_backup_name();
    let path = format!("{backup_dir}/{name}");
    let resp = request(opts, "PUT", &opts.build_url(&path), Some(content))?;
    if (200..300).contains(&resp.status) {
        Ok(BackupInfo {
            time_ms: crate::backup::parse_backup_time_ms(&name),
            name,
            path,
        })
    } else {
        Err(format!("备份上传失败（HTTP {}）", resp.status))
    }
}

pub fn restore_backup(opts: &WebdavOpts, backup_path: &str) -> Result<String, String> {
    let cloud_dir = opts.cloud_dir();
    let candidates: Vec<String> = if backup_path.starts_with('/') {
        vec![backup_path.to_string()]
    } else {
        vec![
            format!("{cloud_dir}/backup/{backup_path}"),
            format!("{cloud_dir}/backups/{backup_path}"),
        ]
    };
    let mut last_error = String::new();
    for path in candidates {
        match download_path(opts, &path) {
            Ok(content) => return Ok(content),
            Err(e) => last_error = e,
        }
    }
    Err(if last_error.is_empty() {
        "备份文件下载失败".to_string()
    } else {
        last_error
    })
}

fn request_bytes(
    opts: &WebdavOpts,
    method: &str,
    url: &str,
    body: Option<&[u8]>,
    content_type: &str,
) -> Result<(u16, Vec<u8>), String> {
    let req = agent()
        .request(method, url)
        .set("Authorization", &opts.auth_header());
    let result = match body {
        Some(content) => req.set("Content-Type", content_type).send_bytes(content),
        None => req.call(),
    };
    match result {
        Ok(resp) => {
            let status = resp.status();
            let mut buf = Vec::new();
            let _ = std::io::Read::read_to_end(&mut resp.into_reader(), &mut buf);
            Ok((status, buf))
        }
        Err(ureq::Error::Status(status, resp)) => {
            let mut buf = Vec::new();
            let _ = std::io::Read::read_to_end(&mut resp.into_reader(), &mut buf);
            Ok((status, buf))
        }
        Err(ureq::Error::Transport(t)) => Err(format!("网络请求失败：{t}")),
    }
}

pub fn webdav_upload_bytes(opts: &WebdavOpts, file_name: &str, content: &[u8]) -> Result<(), String> {
    let path = format!("{}/{file_name}", opts.cloud_dir());
    let (status, _) = request_bytes(opts, "PUT", &opts.build_url(&path), Some(content), "application/zip")?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(format!("HTTP {status}"))
    }
}

pub fn webdav_download_bytes(opts: &WebdavOpts, path: &str) -> Result<Vec<u8>, String> {
    let full = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{}/{path}", opts.cloud_dir())
    };
    let (status, body) = request_bytes(opts, "GET", &opts.build_url(&full), None, "")?;
    if (200..300).contains(&status) {
        Ok(body)
    } else {
        Err(format!("HTTP {status}"))
    }
}

pub fn webdav_delete_path(opts: &WebdavOpts, path: &str) -> Result<(), String> {
    let full = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{}/{path}", opts.cloud_dir())
    };
    let (status, _) = request_bytes(opts, "DELETE", &opts.build_url(&full), None, "")?;
    if (200..300).contains(&status) || status == 404 {
        Ok(())
    } else {
        Err(format!("删除失败（HTTP {status}）"))
    }
}

/// 列任意云端目录；Ok(None) = 目录不存在。
pub fn webdav_list_dir(opts: &WebdavOpts, dir_name: &str) -> Result<Option<Vec<String>>, String> {
    let path = format!("/{}", dir_name.trim().trim_matches('/'));
    match list_remote_dir(opts, &path)? {
        None => Ok(None),
        Some(files) => Ok(Some(
            files.into_iter().filter(|n| n != dir_name.trim_matches('/')).collect(),
        )),
    }
}

/// 云端快照：56-时间.zip 直接存同步目录根下，保留最近 keep 份。
pub fn create_snapshot(opts: &WebdavOpts, zip_bytes: &[u8]) -> Result<BackupInfo, String> {
    ensure_dir(opts, &opts.cloud_dir())?;
    let name = crate::backup::format_snapshot_name();
    webdav_upload_bytes(opts, &name, zip_bytes)
        .map_err(|e| format!("快照上传失败：{e}"))?;
    Ok(BackupInfo {
        time_ms: crate::backup::parse_backup_time_ms(&name),
        path: format!("{}/{name}", opts.cloud_dir()),
        name,
    })
}

pub fn prune_snapshots(opts: &WebdavOpts, keep: usize) -> usize {
    let mut snaps: Vec<BackupInfo> = list_backups(opts)
        .into_iter()
        .filter(|b| b.name.starts_with("56-") && b.name.ends_with(".zip"))
        .collect();
    snaps.sort_by(|a, b| b.time_ms.cmp(&a.time_ms));
    let mut deleted = 0;
    for old in snaps.into_iter().skip(keep) {
        if webdav_delete_path(opts, &old.path).is_ok() {
            deleted += 1;
        }
    }
    deleted
}

/// Parse basenames out of a PROPFIND multistatus body, tolerating any
/// namespace prefix/casing: <d:href>, <D:href>, <href>, ...
pub fn parse_href_list(xml: &str) -> Vec<String> {
    let lower = xml.to_lowercase();
    let mut names = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("href") {
        let start = pos + rel;
        // opening tag must end with '>' after href (allow attributes)
        let Some(gt_rel) = xml[start..].find('>') else { break };
        let gt = start + gt_rel;
        // ensure this is an opening tag: previous '<' with optional prefix
        let before = &xml[..start];
        let Some(lt) = before.rfind('<') else { break };
        if before[lt..].contains('>') || before[lt..].starts_with("</") {
            pos = start + 4;
            continue;
        }
        let close = lower[gt..].find("</");
        let Some(close_rel) = close else { break };
        let raw = &xml[gt + 1..gt + close_rel];
        if !lower[gt + close_rel..].starts_with("</") {
            break;
        }
        let decoded = percent_decode(&xml_unescape(raw.trim()));
        let name = decoded.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if !name.is_empty() {
            names.push(name.to_string());
        }
        pos = gt + close_rel + 2;
    }
    names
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
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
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

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(TABLE[(b[0] >> 2) as usize] as char);
        out.push(TABLE[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b[2] & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn href_parsing_any_prefix() {
        let xml = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">
        <d:response><d:href>/dav/logistics_station_ledger/</d:href></d:response>
        <D:response><D:href>/dav/logistics_station_ledger/shared-settings.json</D:href></D:response>
        <response><href>/dav/logistics_station_ledger/ledger-2024-03.json</href></response>
        </d:multistatus>"#;
        assert_eq!(
            parse_href_list(xml),
            vec![
                "logistics_station_ledger",
                "shared-settings.json",
                "ledger-2024-03.json"
            ]
        );
        assert!(parse_href_list("<html>nope</html>").is_empty());
    }

    #[test]
    fn base64() {
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64_encode(b"a"), "YQ==");
    }
}
