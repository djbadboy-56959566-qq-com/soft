//! 终端识别与编号：自动识别设备型号/安卓版本，编号按接入云端顺序
//! 分配 dj56v01、dj56v02…，云端 `terminals.json` 记编号表，
//! 同一设备（deviceId 相同）重装认回原编号。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TerminalRecord {
    pub device_id: String,
    pub terminal_id: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub android_version: String,
    #[serde(default)]
    pub first_seen: String,
    #[serde(default)]
    pub last_seen: String,
}

pub fn format_terminal_id(n: u64) -> String {
    format!("dj56v{n:02}")
}

fn parse_terminal_num(id: &str) -> Option<u64> {
    id.strip_prefix("dj56v")?.parse().ok()
}

/// 在注册表里为 device_id 找/分配编号。返回 (更新后的注册表, 编号, 是否新分配)。
pub fn assign_terminal(
    mut registry: Vec<TerminalRecord>,
    device_id: &str,
    model: &str,
    android_version: &str,
    now_iso: &str,
) -> (Vec<TerminalRecord>, String, bool) {
    if let Some(rec) = registry.iter_mut().find(|r| r.device_id == device_id) {
        if !model.is_empty() {
            rec.model = model.to_string();
        }
        if !android_version.is_empty() {
            rec.android_version = android_version.to_string();
        }
        rec.last_seen = now_iso.to_string();
        let id = rec.terminal_id.clone();
        return (registry, id, false);
    }
    let next = registry
        .iter()
        .filter_map(|r| parse_terminal_num(&r.terminal_id))
        .max()
        .unwrap_or(0)
        + 1;
    let id = format_terminal_id(next);
    registry.push(TerminalRecord {
        device_id: device_id.to_string(),
        terminal_id: id.clone(),
        model: model.to_string(),
        android_version: android_version.to_string(),
        first_seen: now_iso.to_string(),
        last_seen: now_iso.to_string(),
    });
    (registry, id, true)
}

pub fn parse_registry(json: &str) -> Vec<TerminalRecord> {
    serde_json::from_str(json).unwrap_or_default()
}

/// 从 Android build.prop 读机型（原生桥不可用时的兜底）。
pub fn device_info_from_build_prop() -> (String, String) {
    let mut model = String::new();
    let mut brand = String::new();
    let mut release = String::new();
    for path in ["/system/build.prop", "/vendor/build.prop", "/product/build.prop"] {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "ro.product.model" if model.is_empty() => model = v.trim().to_string(),
                    "ro.product.brand" if brand.is_empty() => brand = v.trim().to_string(),
                    "ro.build.version.release" if release.is_empty() => {
                        release = v.trim().to_string()
                    }
                    _ => {}
                }
            }
        }
    }
    let display = if model.is_empty() {
        String::new()
    } else if !brand.is_empty() && !model.to_lowercase().starts_with(&brand.to_lowercase()) {
        format!("{brand} {model}")
    } else {
        model
    };
    (display, release)
}

/// 显示文案：终端：小米 14（Android 14）· ID dj56v01
pub fn terminal_display(model: &str, android_version: &str, terminal_id: Option<&str>) -> String {
    let model = if model.is_empty() && !android_version.is_empty() {
        "安卓设备"
    } else if model.is_empty() {
        "未知设备"
    } else {
        model
    };
    let ver = if android_version.is_empty() {
        String::new()
    } else {
        format!("（Android {android_version}）")
    };
    // 未同步/未分配时本地先编 dj56v01 显示，不显示「待云端分配」（2026-12-18 用户定）
    let id = terminal_id.filter(|s| !s.trim().is_empty()).unwrap_or("dj56v01");
    format!("终端：{model}{ver}· ID {id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assign_sequential_and_reclaim() {
        let (reg, id1, new1) = assign_terminal(vec![], "dev_a", "小米 14", "14", "2026-12-17T10:00:00.000+08:00");
        assert_eq!(id1, "dj56v01");
        assert!(new1);
        let (reg, id2, _) = assign_terminal(reg, "dev_b", "华为mate30-5G", "12", "2026-12-17T11:00:00.000+08:00");
        assert_eq!(id2, "dj56v02");
        // 同设备重装认回原编号
        let (reg, id1b, new1b) = assign_terminal(reg, "dev_a", "小米 14", "14", "2026-12-18T10:00:00.000+08:00");
        assert_eq!(id1b, "dj56v01");
        assert!(!new1b);
        assert_eq!(reg.len(), 2);
        assert_eq!(
            terminal_display("小米 14", "14", Some("dj56v01")),
            "终端：小米 14（Android 14）· ID dj56v01"
        );
    }
}
