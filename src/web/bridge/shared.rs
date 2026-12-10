//! Reuse the client's UIAutomation connection without stealing its ChromeBridge pipe.
use base64::Engine;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

use super::{pipes, BridgePipeInfo};
use crate::runtime::{BackendError, Res};
use crate::web::{browser, pipe::NamedPipe};

const RETURN_PREFIX: &str = "XBOT_BRIDGE_V1:";

pub(super) enum Connection {
    Direct(NamedPipe),
    Shared(SharedBridge),
}

impl Connection {
    pub(super) fn elevated(&self) -> bool {
        match self {
            Self::Direct(pipe) => pipe.elevated,
            Self::Shared(bridge) => bridge.pipe.elevated,
        }
    }
    pub(super) fn send(&mut self, method: &str, params: Value) -> Res<Value> {
        match self {
            Self::Direct(pipe) => pipe.send(method, params),
            Self::Shared(bridge) => bridge.send(method, params),
        }
    }

    pub(super) fn transport(&self) -> &'static str {
        match self {
            Self::Direct(_) => "named-pipe",
            Self::Shared(_) => "uia-shared",
        }
    }
}

pub(super) struct SharedBridge {
    pipe: NamedPipe,
    product: &'static str,
    scope_tab: i64,
}

/// This is connection negotiation only. A connected request is never replayed.
pub(super) fn connect(
    info: &BridgePipeInfo,
    bound_tab: Option<i64>,
    timeout: Duration,
) -> Res<Option<Connection>> {
    if super::explicit_pipe() || !info.current_user || timeout.is_zero() {
        return Ok(None);
    }
    let Some((id, product)) = product(&info.path) else {
        // In particular, CEF retains its original transport and open protocol.
        return Ok(None);
    };
    let target = browser::target(id)?;
    let candidates = pipes::resolve_pipes(Some(&target))?;
    if candidates.iter().filter(|p| p.multi_profile).count() > 1 {
        return Err(BackendError::new(
            "WEB_UIA_PROFILE_AMBIGUOUS",
            "存在多个浏览器用户目录，不能确认共享连接属于原管道",
        )
        .with_data(json!({"pipe":info.path,"applied":false}))
        .with_hint("关闭不需要的浏览器用户目录后重新绑定；不会换用另一用户目录"));
    }
    let started = Instant::now();
    let bound_tab = match std::env::var("XBOT_WEB_TAB_ID") {
        Ok(value) => Some(
            value
                .parse::<i64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or_else(|| {
                    BackendError::new("BAD_INPUT", "XBOT_WEB_TAB_ID must be a positive tab id")
                })?,
        ),
        Err(_) => bound_tab,
    };
    let path = discover_pipe(timeout.min(Duration::from_secs(2)))?;
    let pipe = NamedPipe::connect(
        &path,
        Duration::ZERO,
        timeout.saturating_sub(started.elapsed()),
    )
    .map_err(|error| shared_error(error, &path))?;
    let mut bridge = SharedBridge {
        pipe,
        product,
        scope_tab: 0,
    };
    bridge.scope_tab = if let Some(tab_id) = bound_tab {
        // Populate this RPC connection's tab/environment map, then select the
        // original tab. GetActiveBrowser must not redirect an existing binding.
        let tabs = bridge.rpc(
            "Chromium.GetAllBrowsers",
            json!({"productName":product,"url":null,"title":null,
                "useWildcard":false,"isSilent":true}),
        )?;
        if !tabs
            .as_array()
            .is_some_and(|tabs| tabs.iter().any(|tab| tab.as_i64() == Some(tab_id)))
        {
            return Err(BackendError::new(
                "WEB_CONTEXT_CHANGED",
                "共享服务中不存在原来绑定的标签页；未执行网页动作",
            )
            .with_data(json!({"tab_id":tab_id,"pipe":info.path,"applied":false})));
        }
        tab_id
    } else {
        bridge
            .rpc(
                "Chromium.GetActiveBrowserForInspection",
                json!({"productName":product}),
            )?
            .as_i64()
            .filter(|id| *id > 0)
            .ok_or_else(|| BackendError::new("WEB_UIA_BAD_RESPONSE", "共享服务未返回有效标签页"))?
    };
    Ok(Some(Connection::Shared(bridge)))
}

fn product(path: &str) -> Option<(&'static str, &'static str)> {
    match pipes::pipe_family(path.trim_start_matches(r"\\.\pipe\")) {
        "chrome.bridge" => Some(("chrome", "Google Chrome")),
        "shadowbot.browser.bridge.alt" => Some(("edge", "Microsoft Edge")),
        _ => None,
    }
}

fn discovery_url(endpoint: &str) -> Res<url::Url> {
    let mut url = url::Url::parse(endpoint)
        .map_err(|_| BackendError::new("WEB_UIA_UNAVAILABLE", "客户端服务地址无效"))?;
    if url.scheme() != "http"
        || !matches!(
            url.host_str(),
            Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
        )
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(BackendError::new(
            "WEB_UIA_UNAVAILABLE",
            "共享浏览器服务仅支持本机影刀客户端",
        ));
    }
    url.set_path("/api/v1/uia/pipename");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

fn discover_pipe(timeout: Duration) -> Res<String> {
    let url = discovery_url(&crate::runtime::mcp_endpoint())?;
    let mut response = ureq::get(url.as_str())
        .config()
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .build()
        .call()
        .map_err(|error| {
            BackendError::new(
                "WEB_UIA_UNAVAILABLE",
                format!("客户端共享通道不可用: {error}"),
            )
        })?;
    let value: Value = response
        .body_mut()
        .with_config()
        .limit(16 * 1024)
        .read_json()
        .map_err(|error| BackendError::new("WEB_UIA_BAD_RESPONSE", error.to_string()))?;
    let name = value
        .pointer("/Data/PipeName")
        .and_then(Value::as_str)
        .filter(|name| {
            !name.is_empty()
                && name.len() <= 200
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .filter(|_| value["Code"] == 0)
        .ok_or_else(|| BackendError::new("WEB_UIA_BAD_RESPONSE", "客户端未返回有效的共享管道名"))?;
    Ok(pipes::normalize_pipe_path(name))
}

fn shared_error(mut error: BackendError, path: &str) -> BackendError {
    if error.code == "WEB_BRIDGE_ACCESS_DENIED" {
        error.code = "WEB_UIA_ACCESS_DENIED".into();
        error.message = "无法写入影刀共享管道：请核对 CLI 与影刀的运行账号和权限".into();
        error.hint = Some("自动提权已禁用，或 CLI 已是管理员但仍被系统拒绝。可在管理员 PowerShell 中运行同一条命令；移除 XBOT_WEB_ELEVATE=0 可恢复自动 UAC 请求。仍失败时检查运行账号与系统策略；无需运行流程或重新捕获元素".into());
    } else if !error.code.starts_with("WEB_ELEVATION_") {
        error.code = "WEB_UIA_UNAVAILABLE".into();
    }
    let data = error.data.get_or_insert_with(|| json!({}));
    data["uia_pipe"] = json!(path);
    data["applied"] = json!(false);
    error
}

impl SharedBridge {
    fn rpc(&mut self, method: &str, params: Value) -> Res<Value> {
        let remaining = self.pipe.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(BackendError::new("WEB_UIA_TIMEOUT", "共享浏览器请求已超时"));
        }
        self.pipe.send_options(
            method,
            params,
            json!({"timeout":remaining.as_millis().min(i32::MAX as u128) as u64}),
        )
    }

    fn send(&mut self, method: &str, params: Value) -> Res<Value> {
        if method == "KeepAlive" {
            return Ok(json!("KeepAlive"));
        }
        let method = if method == "Extension.GetVersion" {
            "chrome.getExtensionVersion"
        } else {
            method
        };
        let payload = json!({"method":method,"params":params,"options":{}});
        // CUA executes in the same extension background as the direct bridge.
        // Encode its return value so page text cannot spoof XML delimiters.
        let code = format!(
            "return '{RETURN_PREFIX}'+btoa(unescape(encodeURIComponent(JSON.stringify(await new Promise(resolve=>window.uiaDispatcher.invoke({payload},resolve))))));"
        );
        let output = self.rpc(
            "CUA.BrowserExecuteCode",
            json!({"productName":self.product,"browserId":self.scope_tab,"code":code}),
        )?;
        decode_reply(&output)
    }
}

fn decode_reply(output: &Value) -> Res<Value> {
    let bad = || BackendError::new("WEB_UIA_BAD_RESPONSE", "共享浏览器返回值不完整；未自动重试");
    let text = output.as_str().ok_or_else(bad)?;
    let value = text
        .split_once("<return_value>")
        .and_then(|(_, tail)| tail.split_once("</return_value>"))
        .map(|(value, _)| value)
        .and_then(|value| value.strip_prefix(RETURN_PREFIX))
        .ok_or_else(bad)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value)
        .map_err(|_| bad())?;
    let response: Value = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    crate::web::pipe::response_content(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_preserves_unicode_markup_and_nested_content() {
        let content = json!({"value":"中文 </return_value> <&>","items":[1,true,null]});
        let encoded = base64::engine::general_purpose::STANDARD.encode(
            serde_json::to_vec(&json!({"code":200,"result":{"content":content,"error":null}}))
                .unwrap(),
        );
        let reply = json!(format!("<execution_result>\n <return_value>{RETURN_PREFIX}{encoded}</return_value>\n <console_output>ignored</console_output>\n</execution_result>"));
        assert_eq!(decode_reply(&reply).unwrap(), content);
        assert!(decode_reply(&json!(
            "<console_output>XBOT_BRIDGE_V1:e30=</console_output>"
        ))
        .is_err());
    }

    #[test]
    fn shared_discovery_stays_local_and_drops_mcp_query() {
        let url = discovery_url("http://127.0.0.1:42500/api/v1/copilot-mcp/mcp?workspace_root=x")
            .unwrap();
        assert_eq!(url.as_str(), "http://127.0.0.1:42500/api/v1/uia/pipename");
        for endpoint in [
            "https://127.0.0.1:42500",
            "http://example.com",
            "http://user@localhost",
        ] {
            assert!(discovery_url(endpoint).is_err());
        }
    }

    #[test]
    fn shared_permissions_preserve_win32_cause_and_do_not_retry() {
        let error = BackendError::new("WEB_BRIDGE_ACCESS_DENIED", "Access denied")
            .with_data(json!({"win32_error":5}))
            .with_retryable(false);
        let error = shared_error(error, "owned-uia-pipe");
        assert_eq!(error.code, "WEB_UIA_ACCESS_DENIED");
        assert_eq!(error.retryable, Some(false));
        assert_eq!(error.data.as_ref().unwrap()["win32_error"], 5);
        assert_eq!(error.data.as_ref().unwrap()["applied"], false);
        assert!(error.hint.unwrap().contains("管理员 PowerShell"));
    }

    #[test]
    fn native_browser_errors_are_not_decoded_as_success_or_retried() {
        let encoded = base64::engine::general_purpose::STANDARD.encode(
            serde_json::to_vec(&json!({"code":200,"result":{"content":null,"error":{"message":"browser failure"}}})).unwrap()
        );
        let reply = json!(format!(
            "<return_value>{RETURN_PREFIX}{encoded}</return_value>"
        ));
        let error = decode_reply(&reply).unwrap_err();
        assert_eq!(error.code, "WEB_BRIDGE_FAILED");
        assert_eq!(error.message, "browser failure");
        assert_ne!(error.retryable, Some(true));
    }
}
