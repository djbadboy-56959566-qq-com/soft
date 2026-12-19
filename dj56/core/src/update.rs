//! 在线更新：从 GitHub 仓库 soft 检查 dj56 新版，下载走多源加速。
//!
//! 加速策略（不写死单一镜像）：
//! - 内置多个 GitHub 加速前缀 + GitHub 直连兜底，列表可在设置里改
//!   （LocalConfig.updateSources，前缀模板，空字符串 = 直连）。
//! - 下载前并行探测每条线路的首字节响应时间，哪个快用哪个；
//! - 下载中途失败自动切下一条线路，支持 Range 断点续传；
//! - 全部线路失败才报错。下载完成校验文件大小后由上层拉起安装。

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const REPO: &str = "djbadboy-56959566-qq-com/soft";
pub const CURRENT_VERSION: &str = "0.1.06";

/// 内置加速源（前缀 + 完整 GitHub 下载地址）。顺序仅为初始偏好，
/// 实际按探测速度排序；直连永远在列表里兜底。
pub fn default_sources() -> Vec<String> {
    [
        "https://gh-proxy.com/",
        "https://ghfast.top/",
        "https://ghproxy.net/",
        "", // GitHub 直连
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub fn source_label(prefix: &str) -> String {
    if prefix.is_empty() {
        "GitHub 直连".to_string()
    } else {
        prefix
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string()
    }
}

pub fn parse_version(v: &str) -> (u64, u64, u64) {
    let v = v.trim().trim_start_matches('v');
    let mut parts = v.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub asset_name: String,
    pub download_url: String,
    pub size: u64,
    pub notes: String,
}

fn arch_suffix() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "arm" => "arm32v7",
        "x86_64" => "x86_64",
        other => other,
    }
}

/// 从 releases JSON 里挑最新 dj56 资产（纯函数，可测）。
pub fn pick_update(releases_json: &str, current: &str, arch: &str) -> Option<UpdateInfo> {
    let releases: serde_json::Value = serde_json::from_str(releases_json).ok()?;
    let cur = parse_version(current);
    let mut best: Option<UpdateInfo> = None;
    for rel in releases.as_array()? {
        if rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let notes = rel
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        for asset in rel.get("assets").and_then(|v| v.as_array()).into_iter().flatten() {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let lower = name.to_lowercase();
            if !lower.ends_with(".apk") {
                continue;
            }
            // dj56v-v0.1.02-arm64.apk / dj56-v2.0.1-x86_64.apk
            let ver = lower
                .strip_prefix("dj56v-v")
                .or_else(|| lower.strip_prefix("dj56-v"))
                .or_else(|| lower.strip_prefix("dj56v-"))
                .map(|rest| {
                    rest.trim_end_matches(".apk")
                        .trim_end_matches(&format!("-{arch}"))
                        .trim_end_matches("-arm64")
                        .trim_end_matches("-arm32v7")
                        .trim_end_matches("-x86_64")
                        .to_string()
                });
            let Some(ver) = ver else { continue };
            // 架构匹配：带架构后缀的只选本机架构；无后缀通用包也可
            let has_arch = lower.contains("-arm64") || lower.contains("-arm32v7") || lower.contains("-x86_64");
            if has_arch && !lower.contains(&format!("-{arch}")) {
                continue;
            }
            if parse_version(&ver) <= cur {
                continue;
            }
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if url.is_empty() {
                continue;
            }
            let info = UpdateInfo {
                version: ver,
                asset_name: name.to_string(),
                download_url: url,
                size: asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
                notes: notes.clone(),
            };
            if best
                .as_ref()
                .map(|b| parse_version(&info.version) > parse_version(&b.version))
                .unwrap_or(true)
            {
                best = Some(info);
            }
        }
    }
    best
}

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("dj56-ledger-updater")
        .build()
}

/// 检查更新：查版本也走加速线路（三个加速前缀 + 直连兜底），
/// 不能直连 api.github.com 裸奔（2026-12-17 用户实测报错）。
pub fn check_update(current: &str) -> Result<Option<UpdateInfo>, String> {
    check_update_with_sources(current, &default_sources())
}

pub fn check_update_with_sources(
    current: &str,
    sources: &[String],
) -> Result<Option<UpdateInfo>, String> {
    let api = format!("https://api.github.com/repos/{REPO}/releases?per_page=30");
    let prefixes: Vec<String> = if sources.is_empty() {
        default_sources()
    } else {
        sources.to_vec()
    };
    let mut last_err = String::new();
    for prefix in &prefixes {
        let url = if prefix.is_empty() {
            api.clone()
        } else {
            format!("{prefix}{api}")
        };
        match agent(15)
            .get(&url)
            .set("Accept", "application/vnd.github+json")
            .call()
        {
            Ok(resp) => match resp.into_string() {
                Ok(body) if body.trim_start().starts_with('[') => {
                    return Ok(pick_update(&body, current, arch_suffix()));
                }
                Ok(_) => last_err = format!("{} 返回内容不是发布列表", source_label(prefix)),
                Err(e) => last_err = format!("{} 读取响应失败：{e}", source_label(prefix)),
            },
            Err(e) => last_err = format!("{}：{e}", source_label(prefix)),
        }
    }
    Err(format!("检查更新失败（全部线路）：{last_err}"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub phase: String, // probing | downloading | done | error
    pub source: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: u32,
    pub message: String,
}

/// 探测一条线路首字节耗时；None = 不可用。
fn probe(url: &str) -> Option<Duration> {
    let start = Instant::now();
    let resp = agent(8).get(url).set("Range", "bytes=0-0").call().ok()?;
    if !(200..300).contains(&resp.status()) {
        return None;
    }
    let mut reader = resp.into_reader();
    let mut buf = [0u8; 1];
    reader.read_exact(&mut buf).ok()?;
    Some(start.elapsed())
}

/// 多源竞速下载到 dest；progress 回调汇报线路与进度。
pub fn download_update(
    info: &UpdateInfo,
    sources: &[String],
    dest: &std::path::Path,
    cancel: &Arc<AtomicBool>,
    progress: &dyn Fn(DownloadProgress),
) -> Result<(), String> {
    let prefixes: Vec<String> = if sources.is_empty() {
        default_sources()
    } else {
        sources.to_vec()
    };
    let urls: Vec<(String, String)> = prefixes
        .iter()
        .map(|p| {
            let url = if p.is_empty() {
                info.download_url.clone()
            } else {
                format!("{}{}", p, info.download_url)
            };
            (source_label(p), url)
        })
        .collect();

    progress(DownloadProgress {
        phase: "probing".into(),
        source: String::new(),
        downloaded: 0,
        total: info.size,
        percent: 0,
        message: format!("正在探测 {} 条加速线路，哪个快用哪个…", urls.len()),
    });

    // 并行探测，按首字节耗时排序；探测失败的排最后仍作兜底尝试。
    let mut probed: Vec<(Option<Duration>, String, String)> = std::thread::scope(|scope| {
        let handles: Vec<_> = urls
            .iter()
            .map(|(label, url)| scope.spawn(move || (probe(url), label.clone(), url.clone())))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or((None, String::new(), String::new())))
            .filter(|(_, label, _)| !label.is_empty())
            .collect()
    });
    probed.sort_by_key(|(d, _, _)| d.unwrap_or(Duration::MAX));

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建下载目录失败：{e}"))?;
    }

    let mut last_error = String::new();
    for (probe_time, label, url) in &probed {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消下载".to_string());
        }
        if probe_time.is_none() {
            // 探测都失败的线路只在全部失败时才轮到，这里仍尝试一次
            last_error = format!("{label} 线路探测无响应");
        }
        match download_from(url, label, info, dest, cancel, progress) {
            Ok(()) => {
                let got = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                if info.size > 0 && got != info.size {
                    last_error = format!("{label} 下载文件大小不对（{got}/{}）", info.size);
                    let _ = std::fs::remove_file(dest);
                    continue;
                }
                progress(DownloadProgress {
                    phase: "done".into(),
                    source: label.clone(),
                    downloaded: got,
                    total: info.size.max(got),
                    percent: 100,
                    message: format!("下载完成（{label}），正在打开安装…"),
                });
                return Ok(());
            }
            Err(e) => {
                last_error = format!("{label}：{e}");
                progress(DownloadProgress {
                    phase: "downloading".into(),
                    source: label.clone(),
                    downloaded: std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0),
                    total: info.size,
                    percent: 0,
                    message: format!("{label} 线路中断，自动切换下一条…"),
                });
            }
        }
    }
    Err(format!("全部加速线路下载失败，最后错误：{last_error}"))
}

fn download_from(
    url: &str,
    label: &str,
    info: &UpdateInfo,
    dest: &std::path::Path,
    cancel: &Arc<AtomicBool>,
    progress: &dyn Fn(DownloadProgress),
) -> Result<(), String> {
    let existing = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    let mut req = agent(120).get(url);
    if existing > 0 && info.size > existing {
        req = req.set("Range", &format!("bytes={existing}-"));
    }
    let resp = req.call().map_err(|e| format!("连接失败：{e}"))?;
    let status = resp.status();
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}"));
    }
    let resumed = status == 206 && existing > 0;
    let mut downloaded: u64 = if resumed { existing } else { 0 };
    let total = if info.size > 0 {
        info.size
    } else {
        resp.header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .map(|n| n + downloaded)
            .unwrap_or(0)
    };
    let mut file = if resumed {
        std::fs::OpenOptions::new()
            .append(true)
            .open(dest)
            .map_err(|e| format!("打开文件失败：{e}"))?
    } else {
        std::fs::File::create(dest).map_err(|e| format!("创建文件失败：{e}"))?
    };
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut last_report = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".to_string());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("下载中断：{e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("写入失败：{e}"))?;
        downloaded += n as u64;
        if last_report.elapsed() > Duration::from_millis(300) {
            last_report = Instant::now();
            progress(DownloadProgress {
                phase: "downloading".into(),
                source: label.to_string(),
                downloaded,
                total,
                percent: if total > 0 {
                    (downloaded * 100 / total).min(100) as u32
                } else {
                    0
                },
                message: format!("正在通过 {label} 加速下载…"),
            });
        }
    }
    file.flush().ok();
    if total > 0 && downloaded < total {
        return Err(format!("下载不完整（{downloaded}/{total}）"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    #[test]
    fn version_compare() {
        assert_eq!(parse_version("0.1.01"), (0, 1, 1));
        assert!(parse_version("0.1.02") > parse_version("0.1.01"));
        assert!(parse_version("v2.0.1") > parse_version("0.1.01"));
    }

    #[test]
    fn pick_latest_matching_arch() {
        let json = r#"[
          {"tag_name":"dj-notepad-v1.5.14","assets":[
            {"name":"DjNotepad-v1.5.14-A.exe","browser_download_url":"https://x/a.exe","size":1}]},
          {"tag_name":"dj56v-v0.1.02","body":"修复","assets":[
            {"name":"dj56v-v0.1.02-arm64.apk","browser_download_url":"https://x/arm.apk","size":100},
            {"name":"dj56v-v0.1.02-arm32v7.apk","browser_download_url":"https://x/arm32.apk","size":95},
            {"name":"dj56v-v0.1.02-x86_64.apk","browser_download_url":"https://x/x86.apk","size":110}]},
          {"tag_name":"dj56v-v0.1.01","assets":[
            {"name":"dj56v-v0.1.01-arm64.apk","browser_download_url":"https://x/old.apk","size":90}]}
        ]"#;
        let info = pick_update(json, "0.1.01", "arm64").unwrap();
        assert_eq!(info.version, "0.1.02");
        assert_eq!(info.asset_name, "dj56v-v0.1.02-arm64.apk");
        assert!(pick_update(json, "0.1.02", "arm64").is_none());
        // 三架构按本机选包：arm32v7 只选 arm32v7 包，x86_64 只选 x86_64 包
        assert_eq!(pick_update(json, "0.1.01", "arm32v7").unwrap().asset_name,
            "dj56v-v0.1.02-arm32v7.apk");
        assert_eq!(pick_update(json, "0.1.01", "x86_64").unwrap().asset_name,
            "dj56v-v0.1.02-x86_64.apk");
        assert!(pick_update("[]", "0.1.01", "arm64").is_none());
    }

    fn serve_once(status: u16, body: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(4) {
                let mut s = stream.unwrap();
                let mut req = [0u8; 2048];
                let _ = s.read(&mut req);
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(body);
            }
        });
        format!("http://{addr}/dj56v-v0.1.02-arm64.apk")
    }

    #[test]
    fn download_falls_back_to_next_source() {
        let payload: &'static [u8] = b"fake-apk-content-0123456789";
        let bad = serve_once(500, b"err");
        let good = serve_once(200, payload);
        let info = UpdateInfo {
            version: "0.1.02".into(),
            asset_name: "dj56v-v0.1.02-arm64.apk".into(),
            download_url: good.clone(),
            size: payload.len() as u64,
            notes: String::new(),
        };
        // 第一源指向坏服务器（用前缀拼接技巧：bad 前缀 + 空路径不成立，
        // 改为直接传两个完整 URL 形态的源：坏源用自定义前缀覆盖）
        let sources = vec![
            format!("{}#", bad.trim_end_matches("dj56v-v0.1.02-arm64.apk")),
            String::new(),
        ];
        // 上面拼出的坏 URL 实际请求 bad 服务器路径，返回 500；
        // 直连 good 服务器应成功。download_url 需为 good 的完整地址，
        // 坏源前缀拼接后 host 不同，请求落到坏服务器。
        let dest = std::env::temp_dir().join(format!("dj56-upd-test-{}.apk", std::process::id()));
        let cancel = Arc::new(AtomicBool::new(false));
        let seen = std::sync::Mutex::new(Vec::new());
        let result = download_update(&info, &sources, &dest, &cancel, &|p| {
            seen.lock().unwrap().push(p.phase);
        });
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(std::fs::read(&dest).unwrap(), payload);
        let _ = std::fs::remove_file(&dest);
    }
}
