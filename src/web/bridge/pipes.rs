//! Chrome Bridge named-pipe discovery and explicit-target validation.
use std::fs;

use base64::Engine;
use serde_json::json;

use crate::runtime::{BackendError, Res};
use crate::web::browser::{self, BrowserTarget};

pub(crate) const CHROME_BRIDGE_PREFIX: &str = "9F5EDA99-AA91-4278-A19C-3F0227CD119B";
pub(crate) const SHADOWBOT_BROWSER_BRIDGE_PREFIX: &str = "b99c93f4-6881-4d74-af43-2f3463fe1cc5";
pub(crate) const ALT_BROWSER_BRIDGE_PREFIX: &str = "678D1584-66CD-4D54-BFE1-B8D4200147B4";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BridgePipeInfo {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) family: &'static str,
    pub(crate) current_user: bool,
    pub(crate) multi_profile: bool,
}

pub(crate) fn assert_pipe_target(path: &str, target: Option<&BrowserTarget>) -> Res<()> {
    if let Some(target) = target {
        if !browser::matches_pipe(path, &target.pipe_prefix) {
            return Err(BackendError::new(
                "WEB_BROWSER_CONFLICT",
                "显式管道或已有会话不属于指定浏览器",
            )
            .with_data(json!({"browser":target.id,"pipe":path}))
            .with_hint(
                "检查 XBOT_WEB_PIPE 或重新用 web active --browser <id> 绑定；未执行网页操作",
            ));
        }
    }
    Ok(())
}

pub(crate) fn resolve_pipes(target: Option<&BrowserTarget>) -> Res<Vec<BridgePipeInfo>> {
    if let Ok(pipe) = std::env::var("XBOT_WEB_PIPE") {
        if !pipe.trim().is_empty() {
            let path = normalize_pipe_path(pipe.trim());
            assert_pipe_target(&path, target)?;
            let name = path.trim_start_matches(r"\\.\pipe\").to_owned();
            let family = pipe_family(&name);
            return Ok(vec![BridgePipeInfo {
                name,
                path,
                family,
                current_user: true,
                multi_profile: true,
            }]);
        }
    }
    let mut candidates = discover_bridge_pipes(target);
    let first = candidates.first().cloned().ok_or_else(|| {
        BackendError::new(
            "WEB_BRIDGE_UNAVAILABLE",
            match target {
                Some(target) => format!("未发现指定浏览器 {} 的影刀插件管道", target.id),
                None => "未发现影刀 Chrome Bridge 管道".into(),
            },
        )
        .with_hint(
            "先打开带影刀扩展的目标浏览器并访问普通页面；已安装不代表已连接，不会回退到其他浏览器",
        )
    })?;
    // A fresh binding may use another endpoint for this browser/user. Never
    // turn a busy Chrome pipe into an implicit switch to Edge or another user.
    candidates.retain(|p| p.family == first.family && p.current_user == first.current_user);
    Ok(candidates)
}

fn discover_bridge_pipes(target: Option<&BrowserTarget>) -> Vec<BridgePipeInfo> {
    let current_suffix = current_user_bridge_suffix();
    let Ok(entries) = fs::read_dir(r"\\.\pipe\") else {
        return Vec::new();
    };
    let mut pipes = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| {
            let mut family = pipe_family(&name);
            if let Some(target) = target {
                if !browser::matches_pipe(&name, &target.pipe_prefix) {
                    return None;
                }
                if family.is_empty() {
                    family = "shadowbot.browser.bridge.selected";
                }
            } else if family.is_empty() {
                return None;
            }
            let current_user = current_suffix
                .as_ref()
                .map(|suffix| name.contains(suffix))
                .unwrap_or(false);
            if target.is_some() && current_suffix.is_some() && !current_user {
                return None;
            }
            let multi_profile = name.split('-').count() > 6;
            Some(BridgePipeInfo {
                path: format!(r"\\.\pipe\{name}"),
                name,
                family,
                current_user,
                multi_profile,
            })
        })
        .collect::<Vec<_>>();
    pipes.sort_by(|a, b| {
        bridge_priority(a)
            .cmp(&bridge_priority(b))
            .then_with(|| a.name.cmp(&b.name))
    });
    pipes
}

pub(crate) fn pipe_family(name: &str) -> &'static str {
    if name.starts_with(CHROME_BRIDGE_PREFIX) {
        "chrome.bridge"
    } else if name.starts_with(SHADOWBOT_BROWSER_BRIDGE_PREFIX) {
        "shadowbot.browser.bridge"
    } else if name.starts_with(ALT_BROWSER_BRIDGE_PREFIX) {
        "shadowbot.browser.bridge.alt"
    } else {
        ""
    }
}

pub(crate) fn bridge_priority(pipe: &BridgePipeInfo) -> u8 {
    match (
        pipe.family == "chrome.bridge",
        pipe.current_user,
        pipe.multi_profile,
    ) {
        (true, true, true) => 0,
        (true, true, false) => 1,
        (true, false, true) => 2,
        (true, false, false) => 3,
        (false, true, true) => 4,
        (false, true, false) => 5,
        _ => 6,
    }
}

fn current_user_bridge_suffix() -> Option<String> {
    let username = std::env::var("USERNAME")
        .ok()
        .or_else(|| std::env::var("USER").ok())?;
    if username.trim().is_empty() {
        return None;
    }
    Some(base64::engine::general_purpose::STANDARD.encode(username.as_bytes()))
}

pub(crate) fn normalize_pipe_path(pipe: &str) -> String {
    const PREFIX: &str = r"\\.\pipe\";
    pipe.strip_prefix(PREFIX)
        .map(|name| format!("{PREFIX}{name}"))
        .unwrap_or_else(|| format!("{PREFIX}{pipe}"))
}
