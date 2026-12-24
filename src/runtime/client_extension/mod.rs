//! Minimal client extension bridge for legacy alphanumeric ShadowBot app IDs.
//!
//! Only used for the two operations rejected by ShadowBot's shell-cli/REST UUID
//! validator: `OpenExistingActivity` and `PublishExistingDraft`. Standard UUID
//! projects never load or invoke this bridge.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::runtime::{self, BackendError, Res};

mod auth;
mod embed;
mod inject;

pub const BASE_PORT: u16 = 5057;
pub const CONTROL_PROTOCOL: u64 = 3;
pub const CAP_OPEN: &str = "OpenExistingActivity";
pub const CAP_PUBLISH: &str = "PublishExistingDraft";

fn endpoint() -> String {
    std::env::var("XBOT_INPROC_ENDPOINT")
        .unwrap_or_else(|_| format!("http://127.0.0.1:{BASE_PORT}"))
}

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .into()
}

pub fn get(path: &str, timeout_secs: u64) -> Res<Value> {
    request("GET", path, None, timeout_secs)
}

pub fn post(path: &str, body: &Value, timeout_secs: u64) -> Res<Value> {
    request("POST", path, Some(body), timeout_secs)
}

fn request(method: &str, path: &str, body: Option<&Value>, timeout_secs: u64) -> Res<Value> {
    let url = format!("{}{}", endpoint(), path);
    let token = auth::ensure_token()?;
    let client = agent(timeout_secs);
    let response = match (method, body) {
        ("GET", _) => client.get(&url).header(auth::TOKEN_HEADER, &token).call(),
        (_, Some(payload)) => client
            .post(&url)
            .header(auth::TOKEN_HEADER, &token)
            .header("Content-Type", "application/json")
            .send_json(payload),
        (_, None) => client
            .post(&url)
            .header(auth::TOKEN_HEADER, &token)
            .send_empty(),
    };
    match response {
        Ok(mut res) => {
            let status = res.status().as_u16();
            let text = res.body_mut().read_to_string().map_err(|e| {
                BackendError::new("INPROC_READ", format!("读取客户端扩展响应失败: {e}"))
            })?;
            if status >= 400 {
                let value: Value =
                    serde_json::from_str(&text).unwrap_or_else(|_| json!({"detail": text}));
                let detail = value
                    .get("detail")
                    .or_else(|| value.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("客户端扩展操作失败");
                let code = if status == 401 {
                    "INPROC_UNAUTHORIZED"
                } else {
                    "INPROC_FAILED"
                };
                let mut err = BackendError::new(code, format!("HTTP {status}: {detail}"))
                    .with_data(json!({"url": url, "status": status, "response": value}));
                if status < 500 {
                    err = err.with_retryable(false);
                }
                return Err(err);
            }
            decode(&text, &url)
        }
        Err(error) => {
            if method == "POST" {
                return Err(BackendError::new(
                    "INPROC_WRITE_UNKNOWN",
                    format!("写入请求发出后响应丢失: {error}"),
                )
                .with_data(json!({"url": url}))
                .with_retryable(false)
                .with_hint("实际操作可能已生效；先回读状态或版本列表确认，不要自动重发"));
            }
            Err(BackendError::new(
                "INPROC_OFFLINE",
                format!("客户端扩展不可达: {error}"),
            ))
        }
    }
}

fn decode(body: &str, url: &str) -> Res<Value> {
    let value: Value = serde_json::from_str(body).map_err(|e| {
        BackendError::new(
            "INPROC_BAD_RESPONSE",
            format!("客户端扩展响应不是 JSON: {e}"),
        )
        .with_data(json!({"url": url, "body": runtime::truncate(body, 512)}))
    })?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        let detail = value
            .get("detail")
            .or_else(|| value.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("客户端扩展操作被拒绝");
        return Err(BackendError::new("INPROC_FAILED", detail).with_data(value));
    }
    Ok(value)
}

fn health() -> Res<Value> {
    get("/health", 5)
}

fn has_capability(info: &Value, capability: Option<&str>) -> bool {
    let Some(cap) = capability else {
        return true;
    };
    info.get("capabilities")
        .and_then(Value::as_array)
        .is_some_and(|list| list.iter().any(|v| v.as_str() == Some(cap)))
}

fn matches_current_build(info: &Value) -> bool {
    info.get("ok").and_then(Value::as_bool) == Some(true)
        && info.get("hasApplication").and_then(Value::as_bool) == Some(true)
        && info.get("controlProtocol").and_then(Value::as_u64) == Some(CONTROL_PROTOCOL)
        && info.get("authRequired").and_then(Value::as_bool) == Some(true)
        && info.get("buildId").and_then(Value::as_str) == Some(embed::build_id())
}

fn verify_capability(info: Value, capability: Option<&str>) -> Res<Value> {
    if !has_capability(&info, capability) {
        return Err(BackendError::new(
            "INPROC_CAPABILITY_MISSING",
            format!(
                "当前影刀客户端不支持所需扩展能力: {}",
                capability.unwrap_or("")
            ),
        )
        .with_data(info)
        .with_retryable(false));
    }
    Ok(info)
}

pub fn ensure_bridge(required_capability: Option<&str>) -> Res<Value> {
    auth::ensure_token()?;
    match health() {
        Ok(info) => {
            if matches_current_build(&info) {
                return verify_capability(info, required_capability);
            }
            // When an explicit endpoint is configured (tests/external host), never inject.
            if std::env::var_os("XBOT_INPROC_ENDPOINT").is_some() {
                return Err(BackendError::new(
                    "INPROC_BUILD_MISMATCH",
                    format!("客户端扩展 buildId 或协议不匹配: {}", endpoint()),
                )
                .with_data(info)
                .with_retryable(false));
            }
            if info.get("controlProtocol").and_then(Value::as_u64) == Some(CONTROL_PROTOCOL)
                && info.get("authRequired").and_then(Value::as_bool) == Some(true)
            {
                post("/control/stop", &json!({}), 5)?;
                wait_listener_down(Duration::from_secs(5))?;
            } else {
                return Err(port_conflict());
            }
        }
        Err(err) => {
            if std::env::var_os("XBOT_INPROC_ENDPOINT").is_some() {
                return Err(if err.code == "INPROC_OFFLINE" {
                    BackendError::new(
                        "INPROC_OFFLINE",
                        format!("客户端扩展不可达: {}", endpoint()),
                    )
                    .with_retryable(false)
                } else {
                    err
                });
            }
            if err.code == "INPROC_UNAUTHORIZED" {
                return Err(port_conflict_unauthorized());
            }
            if err.code != "INPROC_OFFLINE" {
                return Err(port_conflict());
            }
        }
    }

    let shim = embed::ensure_extracted()?;
    if inject::find_shell_pid().is_none() {
        return Err(BackendError::new(
            "INPROC_NO_SHELL",
            "ShadowBot.Shell.exe 未运行，无法加载历史工程 ID 兼容扩展",
        )
        .with_hint("先启动并登录影刀客户端，再重试"));
    }
    let pid = inject::inject_into_shell(&shim)?;
    let info = wait_ready(pid)?;
    verify_capability(info, required_capability)
}

pub fn open_existing_activity(
    app_id: &str,
    expected_user_id: &str,
    timeout_secs: u64,
) -> Res<Value> {
    ensure_bridge(Some(CAP_OPEN))?;
    let timeout = timeout_secs.clamp(15, 600);
    post(
        "/activity/open",
        &json!({
            "appId": app_id,
            "expectedAppId": app_id,
            "expectedUserId": expected_user_id,
            "mode": "edit",
            "timeoutSeconds": timeout,
        }),
        timeout + 15,
    )
}

pub fn publish_existing_draft(
    app_id: &str,
    update_log: &str,
    expected_user_id: &str,
    timeout_secs: u64,
) -> Res<Value> {
    ensure_bridge(Some(CAP_PUBLISH))?;
    let timeout = timeout_secs.clamp(15, 600);
    post(
        "/activity/publish",
        &json!({
            "appId": app_id,
            "expectedAppId": app_id,
            "expectedUserId": expected_user_id,
            "updateLog": update_log,
            "timeoutSeconds": timeout,
        }),
        timeout + 15,
    )
}

fn port_conflict() -> BackendError {
    BackendError::new(
        "INPROC_PORT_CONFLICT",
        format!("{} 被未知服务占用", endpoint()),
    )
    .with_hint("不终止未知进程；释放该端口或设置 XBOT_INPROC_ENDPOINT 指向其他端口")
    .with_retryable(false)
}

fn port_conflict_unauthorized() -> BackendError {
    BackendError::new(
        "INPROC_PORT_CONFLICT",
        format!("{} 拒绝当前访问凭证", endpoint()),
    )
    .with_hint("若刚升级过 CLI 且影刀仍在运行旧版无鉴权扩展，请重启影刀客户端；否则释放该端口或设置 XBOT_INPROC_ENDPOINT")
    .with_retryable(false)
}

fn wait_ready(pid: u32) -> Res<Value> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Ok(info) = health() {
            if matches_current_build(&info) {
                return Ok(info);
            }
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    Err(BackendError::new(
        "INPROC_TIMEOUT",
        format!("注入 Shell pid={pid} 后扩展未就绪 (20s)；可查看 %TEMP%\\xbot_shim.log"),
    )
    .with_retryable(false))
}

fn wait_listener_down(timeout: Duration) -> Res<()> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if health().is_err() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(BackendError::new("INPROC_TIMEOUT", "旧客户端扩展监听器未退出").with_retryable(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_rejects_ok_false_and_checks_capability() {
        assert_eq!(
            decode(r#"{"ok":false,"detail":"studio busy"}"#, "u")
                .unwrap_err()
                .message,
            "studio busy"
        );
        let ok = decode(
            r#"{"ok":true,"capabilities":["OpenExistingActivity"]}"#,
            "u",
        )
        .unwrap();
        assert!(has_capability(&ok, Some(CAP_OPEN)));
        assert!(!has_capability(&ok, Some(CAP_PUBLISH)));
        assert!(decode("not json", "u").is_err());
    }

    #[test]
    fn request_sends_token_and_fails_closed_on_401_and_409() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(Vec::<String>::new()));
        let captured_srv = Arc::clone(&captured);

        let srv = std::thread::spawn(move || {
            for (status, body) in [
                (
                    "200 OK",
                    format!(
                        r#"{{"ok":true,"controlProtocol":{CONTROL_PROTOCOL},"authRequired":true,"hasApplication":true,"buildId":"{}","capabilities":["OpenExistingActivity","PublishExistingDraft"]}}"#,
                        embed::build_id()
                    ),
                ),
                (
                    "401 Unauthorized",
                    r#"{"ok":false,"detail":"UNAUTHORIZED: missing or invalid bridge token"}"#.into(),
                ),
                (
                    "409 Conflict",
                    r#"{"ok":false,"detail":"INPROC_BUSY: another write operation is already running"}"#.into(),
                ),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let header_end = pos + 4;
                        let headers = String::from_utf8_lossy(&raw[..header_end]);
                        let content_len = headers
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.trim()
                                    .eq_ignore_ascii_case("content-length")
                                    .then(|| v.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                            .unwrap_or(0);
                        if raw.len() >= header_end + content_len {
                            break;
                        }
                    }
                }
                captured_srv
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&raw).into_owned());
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).unwrap();
                stream.flush().unwrap();
            }
        });

        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        std::env::set_var("XBOT_INPROC_ENDPOINT", format!("http://{addr}"));
        std::env::set_var("XBOT_INPROC_TOKEN", token);

        let ok = ensure_bridge(Some(CAP_OPEN)).expect("health passes");
        assert_eq!(ok["controlProtocol"], CONTROL_PROTOCOL);

        let err401 = get("/health", 5).unwrap_err();
        assert_eq!(err401.code, "INPROC_UNAUTHORIZED");
        assert_eq!(err401.retryable, Some(false));

        let err409 = post(
            "/activity/publish",
            &json!({"appId": "v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9", "expectedAppId": "v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9", "expectedUserId": "u-1"}),
            5,
        )
        .unwrap_err();
        assert_eq!(err409.code, "INPROC_FAILED");
        assert_eq!(err409.retryable, Some(false));
        assert!(err409.message.contains("409"));

        std::env::remove_var("XBOT_INPROC_ENDPOINT");
        std::env::remove_var("XBOT_INPROC_TOKEN");
        srv.join().unwrap();

        let reqs = captured.lock().unwrap();
        assert_eq!(reqs.len(), 3);
        assert!(
            reqs[0]
                .to_ascii_lowercase()
                .contains(&format!("x-xbot-token: {token}")),
            "req 0 missing token: {}",
            reqs[0]
        );
        let body2 = reqs[2].split("\r\n\r\n").nth(1).unwrap_or("");
        let parsed2: Value = serde_json::from_str(body2)
            .unwrap_or_else(|e| panic!("invalid JSON body ({e}): {:?}", reqs[2]));
        assert_eq!(parsed2["expectedUserId"], "u-1");
        assert_eq!(
            parsed2["expectedAppId"],
            "v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9"
        );
    }

    #[test]
    #[ignore]
    fn live_shadowbot_capabilities_probe() {
        let info = ensure_bridge(Some(CAP_OPEN)).expect("bridge open capability");
        assert!(
            has_capability(&info, Some(CAP_PUBLISH)),
            "missing publish capability: {info}"
        );
        println!("{}", serde_json::to_string_pretty(&info).unwrap());
    }
}
