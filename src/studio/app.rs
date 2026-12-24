//! app 命令组:应用生命周期(新建/打开/保存/同步/发布/运行/任务/回收)。

use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use std::collections::HashSet;

use crate::cli::input;
use crate::runtime::{self, BackendError, CmdOut, Res};
use crate::studio::flow;

pub(crate) const STUDIO_SYNC_ARGS: &[&str] = &["studio", "current", "sync"];

pub fn app_new(name: &str, desc: Option<&str>) -> Res<CmdOut> {
    let mut args = vec!["studio", "open", "--builder", "custom", "--name", name];
    if let Some(d) = desc {
        args.extend(["--description", d]);
    }
    if let Err(e) = runtime::shell_cli(&args, 180) {
        if e.code == "studio_already_open"
            || e.message.contains("已被打开")
            || e.message.to_lowercase().contains("busy")
        {
            return Err(BackendError::new("STUDIO_BUSY", e.message).with_hint(
                "Studio 已打开别的应用:先 xbot-cli app exit(退出编辑器返回主页面),再重试",
            ));
        }
        return Err(e);
    }
    // studio open 会保持 Studio 打开;等它就绪后从 studio-mcp 拿 app_id
    // (创建返回里未必带 UUID,以 get_info 为准)
    runtime::wait_studio_open(90)?;
    let info = runtime::mcp("app.get_info", json!({}), 130)?;
    let app_id = info
        .pointer("/app/app_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            BackendError::new("PARSE_FAILED", "Studio 已打开但 app.get_info 无 app_id")
                .with_hint(runtime::truncate(&info.to_string(), 300))
        })?;
    Ok((
        json!({"app_id": app_id, "name": name, "mode": "edit",
               "flows": info.get("flows")}),
        vec![
            "xbot-cli flow list                       # 先确认默认 main 的类型".into(),
            "xbot-cli flow create hello --kind code    # CodeFlow:新建代码流程后再 code write"
                .into(),
            "xbot-cli flow get main        # 读取默认流程".into(),
        ],
    ))
}

pub(crate) fn concise_app_rows(apps: &[Value]) -> Vec<Value> {
    apps.iter()
        .map(|app| {
            json!({
                "appId": app.get("appId"),
                "appName": app.get("appName"),
                "appType": app.get("appType"),
                "updateTime": app.get("updateTime"),
            })
        })
        .collect()
}

pub fn app_list(search: Option<&str>, page: u32, page_size: u32) -> Res<CmdOut> {
    let mut args = vec![
        "console".into(),
        "app".into(),
        "--page".into(),
        page.to_string(),
        "--page-size".into(),
        page_size.to_string(),
    ];
    if let Some(s) = search {
        args.extend(["--search".into(), s.into()]);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let d = runtime::shell_cli(&refs, 30)?;
    let apps = d
        .get("apps")
        .or_else(|| d.get("list"))
        .or_else(|| d.get("items"))
        .cloned()
        .unwrap_or(d);
    let (apps, count) = match apps {
        Value::Array(items) => {
            let concise = concise_app_rows(&items);
            let count = concise.len();
            (Value::Array(concise), json!(count))
        }
        other => (other, Value::Null),
    };
    Ok((json!({"apps": apps, "count": count}), vec![]))
}

pub fn app_open(app_id: &str, timeout: u64, force: bool) -> Res<CmdOut> {
    if !runtime::is_uuid(app_id) {
        let detail = crate::studio::activity_id::preflight_open(app_id)?;
        if force {
            close_studio_for_switch()?;
        }
        let d = crate::studio::activity_id::open(app_id, timeout, &detail)?;
        if d.get("already_open").and_then(Value::as_bool) == Some(true) {
            runtime::require_expected_app(app_id)?;
            runtime::require_edit_mode(Some(app_id))?;
            runtime::wait_studio_open(15)?;
            let info = runtime::mcp("app.get_info", json!({}), 130)?;
            crate::studio::activity_id::check_identity(&info, app_id, &detail["appName"])?;
            return Ok((
                json!({
                    "app_id": app_id,
                    "already_open": true,
                    "mode": "edit",
                    "backend": d.get("backend"),
                    "app": info.get("app"),
                    "flows": info.get("flows"),
                }),
                vec![],
            ));
        }
        let state = runtime::wait_studio_open(timeout)?;
        let info = runtime::mcp("app.get_info", json!({}), 130)?;
        crate::studio::activity_id::check_identity(&info, app_id, &detail["appName"])?;
        runtime::require_edit_mode(Some(app_id))?;
        return Ok((
            json!({
                "app_id": app_id,
                "mode": "edit",
                "backend": d.get("backend").cloned().unwrap_or_else(|| json!("client-extension")),
                "studio": state.get("studioEngineStatus"),
                "app": info.get("app"),
                "flows": info.get("flows"),
            }),
            vec![
                "xbot-cli flow list                # 查看流程".into(),
                "xbot-cli app save                 # 改完后保存".into(),
            ],
        ));
    }
    // 编辑模式打开(studio open --app-id)。只有编辑模式的改动才能 save/sync/publish。
    if force {
        close_studio_for_switch()?;
    }
    let d = runtime::edit_open_app(app_id, timeout)?;
    if d.get("already_open").and_then(Value::as_bool) == Some(true) {
        // 已开着:确认是同一个应用,且必须是编辑模式(View 会话要重开)
        runtime::require_expected_app(app_id)?;
        runtime::require_edit_mode(Some(app_id))?; // 同应用但 View 会话 → 报错提示重开
        runtime::wait_studio_open(15)?;
        let info = runtime::mcp("app.get_info", json!({}), 130)?;
        return Ok((
            json!({"app_id": app_id, "already_open": true, "mode": "edit",
                          "app": info.get("app"), "flows": info.get("flows")}),
            vec![],
        ));
    }
    let state = runtime::wait_studio_open(timeout)?;
    let info = runtime::mcp("app.get_info", json!({}), 130)?;
    let cur = info
        .pointer("/app/app_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    if cur != app_id {
        return Err(BackendError::new(
            "OPEN_MISMATCH",
            format!("Studio 打开的是 {cur},不是 {app_id}"),
        ));
    }
    Ok((
        json!({"app_id": app_id, "mode": "edit",
               "studio": state.get("studioEngineStatus"),
               "app": info.get("app"), "flows": info.get("flows")}),
        vec![
            "xbot-cli flow list                # 查看流程".into(),
            "xbot-cli app save                 # 改完后保存".into(),
        ],
    ))
}

pub fn app_view(app_id: &str, timeout: u64) -> Res<CmdOut> {
    // URL 协议 View 模式:只读查看。改动不会持久化也不会上传,仅用于看一眼。
    runtime::url_open_app(app_id)?;
    let state = runtime::wait_studio_open(timeout)?;
    runtime::require_expected_app(app_id)?;
    Ok((
        json!({"app_id": app_id, "mode": "view(只读,改动不落盘不同步)",
               "studio": state.get("studioEngineStatus")}),
        vec!["xbot-cli app open <app-id>   # 要开发请用编辑模式重开".into()],
    ))
}

fn close_studio_for_switch() -> Res<()> {
    let state = runtime::shell_cli(&["system", "state"], 15)?;
    if state.get("hasStudioOpened").and_then(Value::as_bool) == Some(false) {
        return Ok(());
    }
    // A failed close cannot authorize continuing the switch to another app.
    let result =
        runtime::shell_cli(STUDIO_SYNC_ARGS, 60).map_err(|error| error.with_retryable(false))?;
    sleep(Duration::from_secs(2));
    let state = runtime::shell_cli(&["system", "state"], 15)?;
    if state.get("hasStudioOpened").and_then(Value::as_bool) != Some(false) {
        return Err(
            BackendError::new("STUDIO_BUSY", "未确认旧 Studio 已关闭，未继续切换应用")
                .with_data(json!({"close":result,"state":state}))
                .with_retryable(false),
        );
    }
    Ok(())
}

pub fn app_current() -> Res<CmdOut> {
    Ok((runtime::mcp("app.get_info", json!({}), 130)?, vec![]))
}

pub fn app_save() -> Res<CmdOut> {
    runtime::require_current_edit_mode()?;
    let r = runtime::mcp("app.save", json!({}), 130)?;
    let errs = flow::diagnose_after_mutation("save", &r)?;
    let empty = errs.as_array().map(|a| a.is_empty()).unwrap_or(true);
    let nxt = if empty {
        vec!["xbot-cli app exit   # 退出编辑器返回主页面".into()]
    } else {
        vec!["# 有静态错误,先修复再退出编辑器".into()]
    };
    Ok((json!({"save": r, "static_errors": errs}), nxt))
}

pub fn app_exit() -> Res<CmdOut> {
    let app_id = runtime::require_current_edit_mode()?;
    let t0 = chrono::Local::now();
    let call = runtime::shell_cli(STUDIO_SYNC_ARGS, 300);
    sleep(Duration::from_secs(1));
    let closed = runtime::shell_cli(&["system", "state"], 15)
        .map(|st| st.get("hasStudioOpened").and_then(Value::as_bool) == Some(false))
        .unwrap_or(false);
    let uploaded = runtime::log_has_upload(&app_id, t0);
    let mut data = sync_outcome(&app_id, call, closed, uploaded)?;
    data["command"] = json!("app.exit");
    data["exited"] = json!(closed);
    if !closed {
        return Err(BackendError::new(
            "EXIT_NOT_CONFIRMED",
            "尚未确认编辑器退出；请读取 info 核对当前页面和原生结果",
        )
        .with_data(data)
        .with_retryable(false));
    }
    Ok((data, vec![]))
}

fn sync_outcome(app_id: &str, call: Res<Value>, closed: bool, uploaded: bool) -> Res<Value> {
    let evidence = json!({"app_id":app_id,"studio_closed":closed,"uploaded":uploaded});
    let response = call.map_err(|error| {
        let mut data = evidence.clone();
        data["synced"] = Value::Null;
        data["call_error"] = flow::error_evidence(&error);
        BackendError::new("SYNC_FAILED", "同步调用失败；Studio 关闭不能证明同步成功")
            .with_data(data)
            .with_retryable(false)
            .with_hint("检查应用与上传记录后再决定下一步；不要因 Studio 关闭就发布或重复同步")
    })?;
    if response.get("success").and_then(Value::as_bool) == Some(false) {
        let mut data = evidence;
        data["synced"] = json!(false);
        data["response"] = response;
        return Err(BackendError::new("SYNC_FAILED", "后端报告同步失败")
            .with_data(data)
            .with_retryable(false));
    }
    Ok(
        json!({"app_id":app_id,"synced":true,"studio_closed":closed,"uploaded":uploaded,"response":response}),
    )
}

pub fn app_publish(app_id: &str, log: Option<&str>, timeout: u64) -> Res<CmdOut> {
    let _lock = PublishLock::acquire(r"Local\xbot-cli-publish")?;
    if !runtime::is_uuid(app_id) {
        crate::studio::activity_id::preflight_publish_bridge()?;
        let baseline = std::cell::RefCell::new(None);
        let call = crate::studio::activity_id::make_publish_call(&baseline);
        return publish_with(app_id, log, timeout, call, sleep);
    }
    publish_with(app_id, log, timeout, runtime::shell_cli, sleep)
}

// The desktop client has one shared publishing queue across app and activity.
// A kernel mutex disappears on process exit and leaves no stale lock files.
struct PublishLock(windows::Win32::Foundation::HANDLE);

impl PublishLock {
    fn acquire(name: &str) -> Res<Self> {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let busy = || {
            BackendError::new(
                "PUBLISH_BUSY",
                "已有 CLI 发布正在执行或无法取得发布锁，未执行本次发布",
            )
            .with_data(json!({"applied":false}))
            .with_retryable(false)
            .with_hint("等待原发布命令结束并检查其结果，不并发提交 app/activity publish")
        };
        unsafe {
            let handle = CreateMutexW(None, false, &HSTRING::from(name)).map_err(|_| busy())?;
            match WaitForSingleObject(handle, 0) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
                _ => {
                    let _ = CloseHandle(handle);
                    Err(busy())
                }
            }
        }
    }
}

impl Drop for PublishLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

// One mutation only. Injectable I/O allows exercising delayed and ambiguous results
// without publishing a user's application or sleeping for the production timeout.
fn publish_with(
    app_id: &str,
    log: Option<&str>,
    timeout: u64,
    mut call: impl FnMut(&[&str], u64) -> Res<Value>,
    mut pause: impl FnMut(Duration),
) -> Res<CmdOut> {
    let account = publish_preflight(&mut call).map_err(publish_not_applied)?;
    let baseline = call(&["console", "app", "versions", "--app-id", app_id], 30)
        .and_then(parse_versions)
        .map_err(publish_not_applied)?;
    let known: HashSet<String> = baseline.iter().filter_map(version_key).collect();
    if known.len() != baseline.len() {
        return Err(BackendError::new(
            "VERSIONS_BAD_OUTPUT",
            "版本列表缺少唯一稳定标识，未执行发布",
        )
        .with_data(json!({"versions":baseline,"applied":false,"stage":"preflight"})));
    }
    // Reading versions can take time: check Studio and account again immediately
    // before dispatch instead of letting a queued editor upload count as publish.
    let dispatch_account = publish_preflight(&mut call).map_err(publish_not_applied)?;
    if dispatch_account["user_id"] != account["user_id"] {
        return Err(BackendError::new(
            "PUBLISH_ACCOUNT_CHANGED",
            "发布前登录账号发生变化，未执行发布",
        )
        .with_data(json!({"account":account,"current_account":dispatch_account,"applied":false}))
        .with_retryable(false));
    }
    let mut data = json!({"app_id":app_id,"account":account,"confirmed":false,"stage":"unconfirmed",
        "published":null,"applied":null,"timeout":timeout,
        "baseline_version_ids":known,"baseline_versions":version_evidence(&baseline),
        "observed_versions":[],"candidates":[],"verification_error":null});
    let publish = call(
        &[
            "console",
            "app",
            "publish",
            "--app-id",
            app_id,
            "--update-log",
            log.unwrap_or(""),
        ],
        180,
    )
    .map_err(|error| {
        data["stage"] = json!("request_failed");
        data["call_error"] = flow::error_evidence(&error);
        error.with_data(data.clone()).with_retryable(false).with_hint(format!(
            "请求结果不足以证明发布未发生；先 xbot-cli app versions {app_id} 核对版本、状态及日志，不自动重复发布"))
    })?;
    data["publish"] = publish.clone();
    if publish.get("success").and_then(Value::as_bool) == Some(false) {
        data["stage"] = json!("request_failed");
        return Err(BackendError::new("PUBLISH_FAILED", "后端报告发布失败")
            .with_data(data)
            .with_retryable(false));
    }
    let started = Instant::now();
    let deadline = started + Duration::from_secs(timeout);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let read_timeout = remaining.as_secs().clamp(1, 30);
        match call(
            &["console", "app", "versions", "--app-id", app_id],
            read_timeout,
        )
        .and_then(parse_versions)
        {
            Ok(versions) => {
                let candidates = release_candidates(&versions, &baseline);
                let stage = publish_stage(&candidates, log, account["user_name"].as_str());
                data["stage"] = json!(stage);
                data["observed_versions"] = version_evidence(&versions);
                data["candidates"] = json!(candidates);
                data["published"] = if candidates.len() == 1 {
                    json!(online_release(candidates[0]))
                } else {
                    Value::Null
                };
                data["verification_error"] = Value::Null;
                data["elapsed_seconds"] = json!(started.elapsed().as_secs());
                if stage == "conflict" {
                    return Err(BackendError::new(
                        "PUBLISH_CONFLICT",
                        "观察到多个候选版本或其他账号的版本，未确认本次发布",
                    )
                    .with_data(data)
                    .with_retryable(false)
                    .with_hint(
                        "核对 versions 中版本 ID、修改账号及在线版本；不要重复发布覆盖他人版本",
                    ));
                }
                if stage == "published" {
                    let current =
                        call(&["auth", "current"], 15).and_then(super::client::account_info);
                    match current {
                        Ok(current)
                            if current["user_id"] == account["user_id"]
                                && current["logged_in"] == true => {}
                        result => {
                            data["verification_error"] = match result {
                                Ok(current) => {
                                    json!({"code":"PUBLISH_ACCOUNT_CHANGED","account":current})
                                }
                                Err(error) => flow::error_evidence(&error),
                            };
                            data["stage"] = json!("account_unconfirmed");
                            break;
                        }
                    }
                    let v = candidates[0];
                    data["confirmed"] = json!(true);
                    data["published"] = json!(true);
                    data["applied"] = json!(true);
                    data["version"] = v["version"].clone();
                    data["version_id"] = v["versionId"].clone();
                    data["version_status"] = v["versionStatus"].clone();
                    data["is_online_version"] = v["isOnlineVersion"].clone();
                    data["log"] = v["versionLog"].clone();
                    return Ok((data, vec![]));
                }
            }
            Err(error) => data["verification_error"] = flow::error_evidence(&error),
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        pause(remaining.min(Duration::from_secs(3)));
        if Instant::now() >= deadline {
            break;
        }
    }
    data["elapsed_seconds"] = json!(started.elapsed().as_secs());
    let observation = match data["stage"].as_str() {
        Some("uploaded_only") => "已观察到开发版（Development），尚未确认正式上线",
        Some("awaiting_online") => "已观察到 Publish 状态，尚未确认在线版本",
        Some("log_mismatch") => "已观察到正式在线版本，但更新日志与请求不一致",
        Some("account_unconfirmed") => "已观察到正式在线版本，但无法确认登录账号保持一致",
        _ => "尚未观察到可归属于本次请求的正式在线版本",
    };
    Err(BackendError::new("PUBLISH_NOT_CONFIRMED", format!("{observation}；确认等待上限 {timeout}s，后端任务可能仍在执行"))
        .with_data(data)
        .with_retryable(false)
        .with_hint(format!("先 xbot-cli app versions {app_id} 核对版本 ID、versionStatus、isOnlineVersion 和 versionLog；不要自动重复发布。仅 Development 时，须确认前次请求已结束、版本正确且无并发，再决定是否补上线")))
}

fn publish_not_applied(mut error: BackendError) -> BackendError {
    let mut data = error.data.take().unwrap_or_else(|| json!({}));
    if !data.is_object() {
        data = json!({"cause":data});
    }
    data["applied"] = json!(false);
    data["stage"] = json!("preflight");
    error.with_data(data).with_retryable(false)
}

fn publish_preflight(call: &mut impl FnMut(&[&str], u64) -> Res<Value>) -> Res<Value> {
    let state = call(&["system", "state"], 15)?;
    if state["hasStudioOpened"] != false || state["isStudioBusy"] != false {
        return Err(BackendError::new("PUBLISH_STUDIO_NOT_READY", "编辑器尚未退出或忙碌状态未确认空闲，未执行发布")
            .with_data(json!({"state":state,"applied":false}))
            .with_retryable(false)
            .with_hint("先核对并保存目标工程，使用 app exit/activity exit 退出编辑器返回主页面；再用 info 确认 hasStudioOpened=false、isStudioBusy=false。不要叠加 save/reload/publish"));
    }
    let account = super::client::account_info(call(&["auth", "current"], 15)?)?;
    if account["logged_in"] != true {
        return Err(
            BackendError::new("AUTH_REQUIRED", "客户端未登录，未执行发布")
                .with_data(json!({"account":account,"applied":false})),
        );
    }
    Ok(account)
}

fn version_key(version: &Value) -> Option<String> {
    for key in ["versionId", "version"] {
        if let Some(value) = version
            .get(key)
            .filter(|v| v.is_number() || v.as_str().is_some_and(|s| !s.is_empty()))
        {
            return Some(format!("{key}:{value}"));
        }
    }
    None
}

fn online_release(version: &Value) -> bool {
    version["versionStatus"] == "Publish" && version["isOnlineVersion"] == true
}

fn release_candidates<'a>(versions: &'a [Value], baseline: &[Value]) -> Vec<&'a Value> {
    versions
        .iter()
        .filter(|v| {
            let Some(key) = version_key(v) else {
                return false;
            };
            let old = baseline
                .iter()
                .find(|old| version_key(old).as_ref() == Some(&key));
            old.is_none_or(|old| {
                !online_release(old)
                    && ["versionStatus", "isOnlineVersion", "versionLog"]
                        .iter()
                        .any(|field| old[*field] != v[*field])
            })
        })
        .collect()
}

fn publish_stage(
    candidates: &[&Value],
    log: Option<&str>,
    user_name: Option<&str>,
) -> &'static str {
    if candidates.len() > 1
        || candidates.iter().any(|v| {
            v["modifierUserName"]
                .as_str()
                .filter(|name| !name.is_empty())
                .zip(user_name)
                .is_some_and(|(actual, expected)| !actual.eq_ignore_ascii_case(expected))
        })
    {
        return "conflict";
    }
    let Some(v) = candidates.first() else {
        return "unconfirmed";
    };
    if v["versionStatus"] == "Development" {
        return "uploaded_only";
    }
    if v["versionStatus"] != "Publish" {
        return "unconfirmed";
    }
    if v["isOnlineVersion"] != true {
        return "awaiting_online";
    }
    if log
        .filter(|s| !s.is_empty())
        .is_some_and(|expected| v["versionLog"].as_str() != Some(expected))
    {
        return "log_mismatch";
    }
    "published"
}

fn version_evidence(versions: &[Value]) -> Value {
    json!(versions
        .iter()
        .map(|v| {
            let mut fields = serde_json::Map::new();
            for key in [
                "versionId",
                "version",
                "versionStatus",
                "isOnlineVersion",
                "versionLog",
                "modifierUserName",
                "createTime",
                "updateTime",
            ] {
                if let Some(value) = v.get(key) {
                    fields.insert(key.into(), value.clone());
                }
            }
            Value::Object(fields)
        })
        .collect::<Vec<_>>())
}

fn versions_of(app_id: &str) -> Res<Vec<Value>> {
    let d = runtime::shell_cli(&["console", "app", "versions", "--app-id", app_id], 30)?;
    parse_versions(d)
}

fn parse_versions(d: Value) -> Res<Vec<Value>> {
    if let Some(a) = d.as_array() {
        return Ok(a.clone());
    }
    for k in ["versions", "list", "items", "records"] {
        if let Some(a) = d.get(k).and_then(Value::as_array) {
            return Ok(a.clone());
        }
    }
    d.get("data")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| {
            BackendError::new("VERSIONS_BAD_OUTPUT", "版本响应缺少版本数组").with_data(d)
        })
}

pub fn app_versions(app_id: &str) -> Res<CmdOut> {
    if !runtime::is_uuid(app_id) {
        let data = crate::studio::activity_id::read(app_id, "versions", 30)?;
        return Ok((json!({"versions": parse_versions(data)?}), vec![]));
    }
    Ok((json!({"versions": versions_of(app_id)?}), vec![]))
}

pub fn app_detail(app_id: &str) -> Res<CmdOut> {
    if !runtime::is_uuid(app_id) {
        return Ok((
            crate::studio::activity_id::read(app_id, "detail", 30)?,
            vec![],
        ));
    }
    Ok((
        runtime::shell_cli(&["console", "app", "detail", "--app-id", app_id], 30)?,
        vec![],
    ))
}

pub fn app_run(
    app_id: &str,
    inputs: Vec<String>,
    inputs_json: Option<&str>,
    no_wait: bool,
    timeout: u64,
) -> Res<CmdOut> {
    app_run_prepared(
        app_id,
        input::app_inputs(&inputs, inputs_json)?,
        no_wait,
        timeout,
    )
}

pub fn app_run_prepared(app_id: &str, inputs: Value, no_wait: bool, timeout: u64) -> Res<CmdOut> {
    let inputs = input::object(inputs, "应用输入")?;
    let mut args = vec![
        "console".into(),
        "task".into(),
        "run".into(),
        "--app-id".into(),
        app_id.into(),
    ];
    if !inputs.as_object().unwrap().is_empty() {
        args.extend(["--inputs".into(), inputs.to_string()]);
    }
    if no_wait {
        args.push("--async".into()); // 若官方不支持会在输出里体现
    }
    // task run 默认同步+流式日志,耗时取决于应用本身
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let d = runtime::shell_cli_raw(&refs, timeout).map_err(|error| error.with_retryable(false))?;
    let data = d.get("data").cloned().unwrap_or(json!({}));
    let ok = d.get("ok").and_then(Value::as_bool).unwrap_or(false)
        && data.get("success").and_then(Value::as_bool).unwrap_or(true);
    let task_id = data
        .get("taskId")
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .map(str::to_string)
        .or_else(|| {
            data.get("task_id")
                .and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty())
                .map(str::to_string)
        });
    let mut nxt = vec![];
    if let Some(t) = &task_id {
        nxt.push(format!("xbot-cli task logs {t}   # 拉取运行日志"));
    }
    if !ok {
        let code = data
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or("RUN_FAILED");
        let msg = data
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("运行失败");
        return Err(BackendError::new(code, msg)
            .with_data(json!({"task_id":task_id,"task":data,"response":d}))
            .with_retryable(false)
            .with_hint("xbot-cli task logs <task-id> 查日志，不要自动重复启动任务"));
    }
    if (!no_wait && data.get("success").and_then(Value::as_bool) != Some(true))
        || (no_wait && task_id.is_none())
    {
        return Err(BackendError::new(
            "RUN_NOT_CONFIRMED",
            "后端受理了任务，但响应不足以确认执行结果或后续查询标识",
        )
        .with_data(json!({"task_id":task_id,"task":data,"response":d}))
        .with_retryable(false)
        .with_hint("先检查任务状态与日志，不要自动重复启动任务"));
    }
    Ok((
        json!({"task": data, "task_id": task_id,"completed":!no_wait}),
        nxt,
    ))
}

pub fn app_stop(task_id: &str, reason: Option<&str>) -> Res<CmdOut> {
    let mut args = vec![
        "console".into(),
        "task".into(),
        "stop".into(),
        "--task-id".into(),
        task_id.into(),
    ];
    if let Some(r) = reason {
        args.extend(["--reason".into(), r.into()]);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok((runtime::shell_cli(&refs, 30)?, vec![]))
}

pub fn app_task_status(task_id: &str) -> Res<CmdOut> {
    Ok((
        runtime::shell_cli(&["console", "task", "status", "--task-id", task_id], 30)?,
        vec![],
    ))
}

pub fn app_task_logs(task_id: &str, cursor: Option<i64>) -> Res<CmdOut> {
    let mut args = vec![
        "console".into(),
        "task".into(),
        "logs".into(),
        "--task-id".into(),
        task_id.into(),
    ];
    if let Some(c) = cursor {
        args.extend(["--cursor".into(), c.to_string()]);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok((runtime::shell_cli(&refs, 30)?, vec![]))
}

pub fn app_recycle(app_id: &str) -> Res<CmdOut> {
    let d = runtime::shell_cli(
        &[
            "console",
            "app",
            "recycle",
            "--app-id",
            app_id,
            "--app-type",
            "developed",
        ],
        30,
    )?;
    Ok((json!({"recycled": true, "detail": d}), vec![]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishing_lock_blocks_a_concurrent_thread_and_releases_after_drop() {
        let name = format!(r"Local\xbot-cli-publish-test-{}", std::process::id());
        let lock = PublishLock::acquire(&name).unwrap();
        let competitor = name.clone();
        std::thread::spawn(move || {
            let error = PublishLock::acquire(&competitor)
                .err()
                .expect("lock must be held");
            assert_eq!(error.code, "PUBLISH_BUSY");
            assert_eq!(error.data.unwrap()["applied"], false);
        })
        .join()
        .unwrap();
        drop(lock);
        assert!(PublishLock::acquire(&name).is_ok());
    }

    #[test]
    fn closing_studio_does_not_turn_a_failed_sync_into_success() {
        let error = sync_outcome(
            "app-1",
            Err(BackendError::new("TIMEOUT", "lost response")),
            true,
            false,
        )
        .unwrap_err();
        assert_eq!(error.code, "SYNC_FAILED");
        assert_eq!(error.retryable, Some(false));
        assert_eq!(error.data.unwrap()["studio_closed"], true);
        assert!(sync_outcome("app-1", Ok(json!({"success":false})), true, true).is_err());
    }

    #[test]
    fn unchanged_app_exit_can_succeed_without_an_upload_log() {
        let data = sync_outcome("app-1", Ok(json!({"success":true})), true, false).unwrap();
        assert_eq!(data["synced"], true);
        assert_eq!(data["uploaded"], false);
    }

    #[test]
    fn sync_and_editor_closure_are_reported_separately() {
        let response = json!({"success":true,"taskId":"sync-task"});
        let data = sync_outcome("app-1", Ok(response.clone()), false, true).unwrap();
        assert_eq!(data["app_id"], "app-1");
        assert_eq!(data["synced"], true);
        assert_eq!(data["studio_closed"], false);
        assert_eq!(data["uploaded"], true);
        assert_eq!(data["response"], response);
        assert!(data.get("published").is_none());
    }

    #[test]
    fn historical_online_version_cannot_confirm_a_new_publish() {
        let old = release("old", "Publish", true);
        assert!(
            release_candidates(std::slice::from_ref(&old), std::slice::from_ref(&old)).is_empty()
        );
    }

    fn release(id: &str, status: &str, online: bool) -> Value {
        json!({"versionId":id,"version":"26.12.3","versionStatus":status,
            "isOnlineVersion":online,"versionLog":"release log","modifierUserName":"owner@example"})
    }

    #[test]
    fn development_and_incomplete_release_never_confirm_even_without_a_log() {
        for (version, expected) in [
            (release("new", "Development", false), "uploaded_only"),
            (release("new", "Development", true), "uploaded_only"),
            (release("new", "Publish", false), "awaiting_online"),
            (
                json!({"versionId":"new","versionStatus":"Publish"}),
                "awaiting_online",
            ),
            (
                json!({"versionId":"new","isOnlineVersion":true}),
                "unconfirmed",
            ),
        ] {
            assert_eq!(publish_stage(&[&version], None, None), expected);
        }
    }

    #[test]
    fn existing_development_id_can_be_promoted_and_old_online_is_ignored() {
        let dev = release("same-id", "Development", false);
        let old = release("old", "Publish", true);
        let mut offline = old.clone();
        offline["isOnlineVersion"] = json!(false);
        let published = release("same-id", "Publish", true);
        let versions = vec![published.clone(), offline];
        let candidates = release_candidates(&versions, &[dev, old]);
        assert_eq!(candidates, vec![&published]);
        assert_eq!(
            publish_stage(&candidates, Some("release log"), Some("owner@example")),
            "published"
        );
    }

    #[test]
    fn online_flag_and_exact_requested_log_are_required() {
        let published = release("new", "Publish", true);
        assert_eq!(
            publish_stage(&[&published], Some("different"), None),
            "log_mismatch"
        );
        assert_eq!(publish_stage(&[&published], Some(""), None), "published");
        assert_eq!(publish_stage(&[&published], None, None), "published");
        assert_eq!(
            publish_stage(&[&published], None, Some("other@example")),
            "conflict"
        );
        assert_eq!(
            publish_stage(&[&published, &published], None, None),
            "conflict"
        );
    }

    // Route the complete workflow through fake official shell responses. Every
    // observation is consumed once so unexpected reads/mutations fail the test.
    struct PublishBackend {
        states: std::collections::VecDeque<Value>,
        accounts: std::collections::VecDeque<Value>,
        versions: std::collections::VecDeque<Res<Value>>,
        request: Option<Res<Value>>,
        mutations: usize,
    }

    impl PublishBackend {
        fn new(baseline: Value, observations: Vec<Res<Value>>) -> Self {
            Self {
                states: vec![json!({"hasStudioOpened":false,"isStudioBusy":false}); 2].into(),
                accounts: vec![
                    json!({"loggedIn":true,"userId":"owner-id","userName":"owner@example"});
                    3
                ]
                .into(),
                versions: std::iter::once(Ok(baseline)).chain(observations).collect(),
                request: Some(Ok(json!({"success":true}))),
                mutations: 0,
            }
        }

        fn run(&mut self, timeout: u64) -> Res<CmdOut> {
            publish_with(
                "target-id",
                Some("release log"),
                timeout,
                |args, _| match args {
                    ["system", "state"] => {
                        Ok(self.states.pop_front().expect("unexpected state read"))
                    }
                    ["auth", "current"] => {
                        Ok(self.accounts.pop_front().expect("unexpected account read"))
                    }
                    ["console", "app", "versions", "--app-id", "target-id"] => {
                        self.versions.pop_front().expect("unexpected versions read")
                    }
                    ["console", "app", "publish", "--app-id", "target-id", "--update-log", "release log"] =>
                    {
                        self.mutations += 1;
                        self.request.take().expect("publish must never be replayed")
                    }
                    _ => panic!("unexpected backend call: {args:?}"),
                },
                |_| {},
            )
        }
    }

    #[test]
    fn publish_waits_through_development_and_transient_read_failure_without_replaying() {
        let mut backend = PublishBackend::new(
            json!([]),
            vec![
                Err(BackendError::new("TIMEOUT", "transient read error")),
                Ok(json!([release("new", "Development", false)])),
                Ok(json!([release("new", "Publish", true)])),
            ],
        );
        let (data, next) = backend.run(600).unwrap();
        assert_eq!(backend.mutations, 1);
        assert_eq!(data["confirmed"], true);
        assert_eq!(data["version_id"], "new");
        assert_eq!(data["version_status"], "Publish");
        assert_eq!(data["is_online_version"], true);
        assert_eq!(data["verification_error"], Value::Null);
        assert!(next.is_empty()); // publishing does not authorize a business run
    }

    #[test]
    fn workflow_confirms_same_id_promotion() {
        let mut backend = PublishBackend::new(
            json!([release("same", "Development", false)]),
            vec![Ok(json!([release("same", "Publish", true)]))],
        );
        assert_eq!(backend.run(600).unwrap().0["confirmed"], true);
        assert_eq!(backend.mutations, 1);
    }

    #[test]
    fn failed_verification_preserves_baseline_and_unknown_outcome() {
        let baseline = release("old", "Publish", true);
        let mut backend = PublishBackend::new(
            json!([baseline.clone()]),
            vec![Err(BackendError::new("TIMEOUT", "versions unavailable"))],
        );
        let error = backend.run(0).unwrap_err();
        let data = error.data.unwrap();
        assert_eq!(data["baseline_versions"][0], baseline);
        assert_eq!(data["observed_versions"], json!([]));
        assert_eq!(data["verification_error"]["code"], "TIMEOUT");
        assert_eq!(data["published"], Value::Null);
        assert_eq!(data["applied"], Value::Null);
        assert_eq!(backend.mutations, 1);
    }

    #[test]
    fn preflight_and_request_rejections_preserve_their_actual_phase() {
        let mut backend = PublishBackend::new(json!({"unexpected":"response"}), vec![]);
        let error = backend.run(0).unwrap_err();
        assert_eq!(error.code, "VERSIONS_BAD_OUTPUT");
        assert_eq!(error.data.unwrap()["applied"], false);
        assert_eq!(backend.mutations, 0);
        let mut backend = PublishBackend::new(json!([]), vec![]);
        backend.accounts[0] = json!({"loggedIn":false});
        assert_eq!(backend.run(0).unwrap_err().code, "AUTH_REQUIRED");
        assert_eq!(backend.mutations, 0);
        let mut backend = PublishBackend::new(json!([]), vec![]);
        backend.request = Some(Ok(json!({"success":false,"message":"rejected"})));
        let error = backend.run(0).unwrap_err();
        assert_eq!(error.code, "PUBLISH_FAILED");
        assert_eq!(error.data.unwrap()["publish"]["message"], "rejected");
        assert_eq!(backend.mutations, 1);
    }

    #[test]
    fn timeout_retains_development_and_log_mismatch_evidence_without_replay() {
        for (mut version, expected) in [
            (release("new", "Development", false), "uploaded_only"),
            (release("new", "Publish", true), "log_mismatch"),
        ] {
            if expected == "log_mismatch" {
                version["versionLog"] = json!("unexpected log");
            }
            let mut backend = PublishBackend::new(json!([]), vec![Ok(json!([version.clone()]))]);
            let error = backend.run(0).unwrap_err();
            assert_eq!(backend.mutations, 1);
            assert_eq!(error.code, "PUBLISH_NOT_CONFIRMED");
            assert_eq!(error.retryable, Some(false));
            let data = error.data.unwrap();
            assert_eq!(data["stage"], expected);
            assert_eq!(data["observed_versions"][0], version);
            assert_eq!(data["applied"], Value::Null);
            assert!(!error.message.contains("服务端内容无变化"));
        }
    }

    #[test]
    fn open_busy_unknown_and_changed_studio_are_rejected_before_publish() {
        for state in [
            json!({"hasStudioOpened":true,"isStudioBusy":false}),
            json!({"hasStudioOpened":false,"isStudioBusy":true}),
            json!({"hasStudioOpened":false}),
            json!({}),
        ] {
            for index in 0..2 {
                let mut backend = PublishBackend::new(json!([]), vec![]);
                backend.states[index] = state.clone();
                let error = backend.run(600).unwrap_err();
                assert_eq!(error.code, "PUBLISH_STUDIO_NOT_READY");
                assert_eq!(error.data.unwrap()["applied"], false);
                assert_eq!(backend.mutations, 0);
            }
        }
    }

    #[test]
    fn ambiguous_request_failure_preserves_cause_and_never_reissues() {
        let mut backend = PublishBackend::new(json!([]), vec![]);
        backend.request =
            Some(Err(BackendError::new("TIMEOUT", "lost response")
                .with_data(json!({"native":"details"}))));
        let error = backend.run(600).unwrap_err();
        assert_eq!(error.code, "TIMEOUT");
        assert_eq!(error.retryable, Some(false));
        assert_eq!(
            error.data.as_ref().unwrap()["call_error"]["data"]["native"],
            "details"
        );
        assert_eq!(error.data.unwrap()["stage"], "request_failed");
        assert_eq!(backend.mutations, 1);
    }

    #[test]
    fn account_changes_cannot_be_reported_as_a_successful_publish() {
        for index in 1..=2 {
            let mut backend = PublishBackend::new(
                json!([]),
                vec![Ok(json!([release("new", "Publish", true)]))],
            );
            backend.accounts[index]["userId"] = json!("other-id");
            let error = backend.run(0).unwrap_err();
            assert_eq!(backend.mutations, if index == 1 { 0 } else { 1 });
            assert_eq!(
                error.code,
                if index == 1 {
                    "PUBLISH_ACCOUNT_CHANGED"
                } else {
                    "PUBLISH_NOT_CONFIRMED"
                }
            );
        }
    }

    #[test]
    fn invalid_baseline_or_competing_versions_never_report_success() {
        let mut backend = PublishBackend::new(json!([{"versionLog":"no identity"}]), vec![]);
        assert_eq!(backend.run(0).unwrap_err().code, "VERSIONS_BAD_OUTPUT");
        assert_eq!(backend.mutations, 0);
        for observations in [
            json!([
                release("first", "Publish", true),
                release("second", "Development", false)
            ]),
            json!([{"versionId":"foreign","versionStatus":"Publish","isOnlineVersion":true,"modifierUserName":"other@example"}]),
        ] {
            let mut backend = PublishBackend::new(json!([]), vec![Ok(observations)]);
            assert_eq!(backend.run(0).unwrap_err().code, "PUBLISH_CONFLICT");
            assert_eq!(backend.mutations, 1);
        }
    }
}
