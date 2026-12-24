//! Legacy alphanumeric app-ID support for ShadowBot desktop operations.
//!
//! Queries use ShadowBot's local REST API directly; only opening an existing
//! legacy app in Edit mode and publishing an already-synced draft use the
//! minimal in-process client extension.

use std::cell::RefCell;
use std::time::Duration;

use serde_json::{json, Value};

use crate::runtime::{self, client_extension, BackendError, Res};

const DEFAULT_LOCAL_API: &str = "http://127.0.0.1:42500";
const VERSIONS_PAGE_SIZE: usize = 50;
const VERSIONS_MAX_PAGES: usize = 20;

fn local_api_base() -> String {
    std::env::var("XBOT_LOCAL_API_ENDPOINT")
        .unwrap_or_else(|_| DEFAULT_LOCAL_API.to_owned())
        .trim_end_matches('/')
        .to_owned()
}

fn lower_initial(value: Value) -> Value {
    match value {
        Value::Object(obj) => Value::Object(
            obj.into_iter()
                .map(|(mut k, v)| {
                    if let Some(first) = k.get_mut(..1) {
                        first.make_ascii_lowercase();
                    }
                    (k, lower_initial(v))
                })
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.into_iter().map(lower_initial).collect()),
        v => v,
    }
}

fn decode(response: Value, id: &str) -> Res<Value> {
    if response["Code"] != 0 {
        return Err(BackendError::new(
            "LOCAL_APP_ERROR",
            response["Message"]
                .as_str()
                .unwrap_or("客户端未返回成功状态"),
        )
        .with_data(json!({"code": response["Code"], "app_id": id})));
    }
    let data = &response["Data"];
    if data["AppId"].is_string() && data["AppId"] != id {
        return Err(BackendError::new(
            "APP_MISMATCH",
            "本地服务回执的工程 ID 与目标不符",
        ));
    }
    Ok(lower_initial(data.clone()))
}

fn fetch_json(url: &str, timeout: u64) -> Res<Value> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(timeout.max(1))))
        .build()
        .into();
    agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().read_json::<Value>())
        .map_err(|e| BackendError::new("LOCAL_APP_HTTP", e.to_string()))
}

pub fn read(id: &str, op: &str, timeout: u64) -> Res<Value> {
    if !runtime::is_app_id(id) {
        return Err(BackendError::new("BAD_APP_ID", "工程 ID 格式无效"));
    }
    let base = local_api_base();
    match op {
        "detail" => {
            let url = format!("{base}/api/v1/apps/{id}/detail?appType=developed");
            let data = decode(fetch_json(&url, timeout)?, id)?;
            if data["appId"] != id {
                return Err(BackendError::new(
                    "APP_MISMATCH",
                    "本地服务回执的工程 ID 与目标不符",
                ));
            }
            Ok(data)
        }
        "versions" => {
            let mut merged: Option<Value> = None;
            let mut all_items = Vec::new();
            for page in 1..=VERSIONS_MAX_PAGES {
                let url = format!(
                    "{base}/api/v1/apps/{id}/versions?appType=developed&page={page}&pageSize={VERSIONS_PAGE_SIZE}"
                );
                let data = decode(fetch_json(&url, timeout)?, id)?;
                if data["appId"] != id {
                    return Err(BackendError::new(
                        "APP_MISMATCH",
                        "本地服务回执的工程 ID 与目标不符",
                    ));
                }
                let items = data["items"].as_array().cloned().unwrap_or_default();
                let count = items.len();
                all_items.extend(items);
                let total = data
                    .get("total")
                    .or_else(|| data.get("totalCount"))
                    .and_then(Value::as_u64);
                let pages = data.get("pages").and_then(Value::as_u64);
                if merged.is_none() {
                    merged = Some(data);
                }
                let done_by_pages = pages.is_some_and(|p| (page as u64) >= p);
                let done_by_total = total.is_some_and(|t| (all_items.len() as u64) >= t);
                if count < VERSIONS_PAGE_SIZE || done_by_pages || done_by_total {
                    break;
                }
            }
            let mut out = merged.unwrap_or_else(|| json!({"appId": id}));
            out["items"] = Value::Array(all_items);
            Ok(out)
        }
        _ => Err(BackendError::new("BAD_INPUT", "未知查询")),
    }
}

pub fn check_identity(info: &Value, id: &str, name: &Value) -> Res<()> {
    let app = &info["app"];
    if app["app_id"] != id {
        return Err(
            BackendError::new("OPEN_MISMATCH", "打开后工程 ID 与目标不符，已停止操作")
                .with_data(json!({"expected_app_id": id, "actual": app}))
                .with_retryable(false),
        );
    }
    if name.is_string() && app["name"].is_string() && app["name"] != *name {
        return Err(
            BackendError::new("OPEN_MISMATCH", "打开后工程名称与目标不符，已停止操作")
                .with_data(json!({"expected_name": name, "actual": app}))
                .with_retryable(false),
        );
    }
    Ok(())
}

/// Validate target existence before switching Studio (especially when --force is set).
pub fn preflight_open(id: &str) -> Res<Value> {
    let detail = read(id, "detail", 15)?;
    detail["appName"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| BackendError::new("APP_NAME_REQUIRED", "客户端未返回工程名称"))?;
    Ok(detail)
}

fn current_account_user_id() -> Res<String> {
    let raw = runtime::shell_cli(&["auth", "current"], 15)?;
    let info = crate::studio::client::account_info(raw)?;
    if info["logged_in"] != true {
        return Err(
            BackendError::new("AUTH_REQUIRED", "影刀客户端未登录，已停止操作")
                .with_data(json!({"applied": false, "stage": "preflight"}))
                .with_retryable(false),
        );
    }
    info["user_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            BackendError::new("ACCOUNT_INFO_INVALID", "客户端未返回有效 userId")
                .with_data(json!({"applied": false, "stage": "preflight"}))
                .with_retryable(false)
        })
}

pub fn open(id: &str, timeout: u64, detail: &Value) -> Res<Value> {
    let name = detail["appName"].as_str().unwrap_or("");
    let state = runtime::shell_cli(&["system", "state"], 15)?;
    if state["hasStudioOpened"] == true {
        check_identity(
            &runtime::mcp("app.get_info", json!({}), 30)?,
            id,
            &detail["appName"],
        )?;
        return Ok(json!({"already_open": true, "name": name}));
    }
    if state["hasStudioOpened"] != false || state["isStudioBusy"] != false {
        return Err(BackendError::new("STUDIO_BUSY", "控制台未处于空闲状态")
            .with_data(json!({"state": state}))
            .with_retryable(false));
    }
    let expected_user_id = current_account_user_id()?;
    let response = client_extension::open_existing_activity(id, &expected_user_id, timeout)?;
    let data = &response["data"];
    if data.get("alreadyOpen").and_then(Value::as_bool) == Some(true) {
        return Ok(json!({"already_open": true, "name": name, "backend": "client-extension"}));
    }
    Ok(json!({
        "already_open": false,
        "name": name,
        "backend": "client-extension",
        "extension": response,
    }))
}

/// Ensure the client extension supports PublishExistingDraft before starting publish_with.
pub fn preflight_publish_bridge() -> Res<Value> {
    client_extension::ensure_bridge(Some(client_extension::CAP_PUBLISH)).map_err(|mut err| {
        err.data = Some(json!({"applied": false, "stage": "preflight", "cause": err.data}));
        err.retryable = Some(false);
        err
    })
}

pub type VersionSnapshot = Vec<(String, String, bool)>;

fn version_snapshot(versions: &Value) -> VersionSnapshot {
    versions["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let id = v
                .get("versionId")
                .or_else(|| v.get("version"))
                .map(|x| x.to_string())
                .unwrap_or_default();
            let status = v["versionStatus"].as_str().unwrap_or("").to_owned();
            let online = v["isOnlineVersion"].as_bool().unwrap_or(false);
            (id, status, online)
        })
        .collect()
}

pub fn make_publish_call<'a>(
    baseline_cache: &'a RefCell<Option<VersionSnapshot>>,
) -> impl FnMut(&[&str], u64) -> Res<Value> + 'a {
    move |args, timeout| match args {
        ["console", "app", "versions", "--app-id", id] if !runtime::is_uuid(id) => {
            let data = read(id, "versions", timeout)?;
            if baseline_cache.borrow().is_none() {
                *baseline_cache.borrow_mut() = Some(version_snapshot(&data));
            }
            Ok(data)
        }
        ["console", "app", "publish", "--app-id", id, "--update-log", log]
            if !runtime::is_uuid(id) =>
        {
            if let Some(expected) = baseline_cache.borrow().as_ref() {
                let latest = read(id, "versions", 30)?;
                let current = version_snapshot(&latest);
                if &current != expected {
                    return Err(BackendError::new(
                        "PUBLISH_BASELINE_CHANGED",
                        "提交前检测到云端版本发生变化，已停止发布以避免误发",
                    )
                    .with_data(json!({"applied": false, "stage": "preflight", "app_id": id}))
                    .with_retryable(false));
                }
            }
            let expected_user_id = current_account_user_id()?;
            let res =
                client_extension::publish_existing_draft(id, log, &expected_user_id, timeout)?;
            Ok(json!({
                "success": true,
                "backend": "client-extension",
                "extension": res,
            }))
        }
        _ => runtime::shell_cli(args, timeout),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_versions_require_matching_identity_and_api_success() {
        let id = "v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9";
        let mut body = json!({
            "Code": 0,
            "Data": {
                "AppId": id,
                "Items": [{"Version": "26.12.3", "IsOnlineVersion": true, "VersionStatus": "Publish"}]
            }
        });
        assert_eq!(
            decode(body.clone(), id).unwrap()["items"][0]["isOnlineVersion"],
            true
        );
        assert_eq!(
            decode(body.clone(), "other").unwrap_err().code,
            "APP_MISMATCH"
        );
        body["Code"] = json!(4091);
        assert_eq!(decode(body, id).unwrap_err().code, "LOCAL_APP_ERROR");
    }

    #[test]
    fn version_snapshot_detects_draft_changes() {
        let a = json!({"items":[{"versionId":"v1","versionStatus":"Development","isOnlineVersion":false}]});
        let b = json!({"items":[{"versionId":"v2","versionStatus":"Development","isOnlineVersion":false}]});
        assert_ne!(version_snapshot(&a), version_snapshot(&b));
    }
}
