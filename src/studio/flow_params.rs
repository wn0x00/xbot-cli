//! Native Copilot parameters with a pure-Rust local metadata save/reload/readback engine.
//! Managed resource definitions are read directly from the PE/CLI assembly without
//! loading client assemblies or spawning a .NET runtime.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::runtime::CmdOut;
use crate::runtime::{self, BackendError, Res};
use crate::studio::flow_params_engine as engine;

const RUNTIME_DEV_DLL: &str = "ShadowBot.Runtime.Development.dll";

fn find_runtime_dll_in(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join(RUNTIME_DEV_DLL);
    if direct.is_file() {
        return Some(direct);
    }
    for sub in crate::runtime::installation::version_subdirs(dir) {
        let nested = sub.join(RUNTIME_DEV_DLL);
        if nested.is_file() {
            return Some(nested);
        }
    }
    None
}

fn resolve_runtime_dll_from(backend: &crate::runtime::installation::Resolution) -> Res<PathBuf> {
    let missing = || {
        BackendError::new("PARAMETER_RUNTIME_MISSING", "缺少影刀类型资源 DLL")
            .with_data(json!({"installation": backend.evidence()}))
            .with_hint(
                "检查影刀安装；可用 XBOT_SHELL_CLI 指向实际版本目录中的 shadowbot.shell-cli.exe",
            )
    };
    if backend.explicit && !backend.exists {
        return Err(missing());
    }
    if let Some(dir) = Path::new(&backend.path).parent() {
        if let Some(found) = find_runtime_dll_in(dir) {
            return Ok(found);
        }
    }
    if !backend.explicit {
        for candidate in &backend.candidates {
            if !candidate.exists {
                continue;
            }
            if let Some(dir) = Path::new(&candidate.path).parent() {
                if let Some(found) = find_runtime_dll_in(dir) {
                    return Ok(found);
                }
            }
        }
    }
    Err(missing())
}

fn locate_runtime_dll() -> Res<PathBuf> {
    resolve_runtime_dll_from(&crate::runtime::installation::shell())
}

// Deny sharing while this process holds the handle; no stale lock survives a crash.
fn lock(app_id: &str) -> Res<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(std::env::temp_dir().join(format!("xbot-cli-flow-parameters-{app_id}.lock")))
        .map_err(|error| {
            BackendError::new(
                "PARAMETER_CONFLICT",
                format!("无法取得应用参数写入锁: {error}"),
            )
            .with_hint("等待当前参数修改结束；不要并发修改同一应用")
        })
}

pub fn types() -> Res<CmdOut> {
    let dll = locate_runtime_dll()?;
    let catalog = engine::catalog(&dll)?;
    Ok((
        json!({
            "command":"flow.params.types", "backend":"local-client-resources",
            "types":catalog["types"], "count":catalog["count"],
            "artifact":catalog["artifact"], "sha256":catalog["sha256"],
            "note":"类型来自已安装客户端。未声明 scope 不等于所有场景均可选；扩展或动态类型可能不在静态目录中。"
        }),
        vec![],
    ))
}

fn session(app_id: &str) -> Res<Value> {
    let info = runtime::mcp("app.get_info", json!({}), 30)?;
    if info.pointer("/app/app_id").and_then(Value::as_str) != Some(app_id) {
        return Err(
            BackendError::new("APP_MISMATCH", "当前应用已切换，停止参数修改").with_data(info),
        );
    }
    if info
        .pointer("/app/has_unsaved_changes")
        .and_then(Value::as_bool)
        .is_none()
    {
        return Err(
            BackendError::new("MCP_BAD_RESPONSE", "客户端没有返回未保存修改状态").with_data(info),
        );
    }
    Ok(info)
}

fn dirty(info: &Value) -> bool {
    info.pointer("/app/has_unsaved_changes") == Some(&Value::Bool(true))
}

fn idle() -> Res<()> {
    let state = runtime::shell_cli(&["system", "state"], 15)?;
    if state["hasStudioOpened"] != true
        || state["hasRunningTask"] != false
        || !matches!(state["studioEngineStatus"].as_str(), Some("none" | "idle"))
    {
        return Err(BackendError::new(
            "STUDIO_BUSY",
            "编辑器未打开、正在运行或状态无法确认，不能 reload",
        )
        .with_data(state));
    }
    Ok(())
}

fn clean_session(app_id: &str) -> Res<()> {
    if dirty(&session(app_id)?) {
        return Err(BackendError::new(
            "PARAMETER_CONFLICT",
            "出现新的未保存编辑，停止以免 reload 丢失修改",
        ));
    }
    idle()
}

fn canonical(items: &Value) -> Res<Value> {
    let items = items
        .as_array()
        .ok_or_else(|| BackendError::new("MCP_BAD_RESPONSE", "参数回读缺少 items 数组"))?;
    let mut result = Vec::new();
    for item in items {
        let mut next = json!({});
        for field in ["name", "direction", "type", "kind", "value", "description"] {
            let fallback = match field {
                "kind" => "Expression",
                "value" | "description" => "",
                _ => {
                    if item[field].as_str().is_none() {
                        return Err(
                            BackendError::new("MCP_BAD_RESPONSE", "参数回读缺少身份字段")
                                .with_data(item.clone()),
                        );
                    }
                    ""
                }
            };
            next[field] = json!(item[field].as_str().unwrap_or(fallback));
        }
        result.push(next);
    }
    Ok(json!(result))
}

fn readback(flow_id: &str) -> Res<Value> {
    let response = runtime::mcp("flow.list_parameters", json!({"flow_id":flow_id}), 30)?;
    canonical(&response["items"])
}

fn stage_error(mut error: BackendError, stage: &str, progress: &Value) -> BackendError {
    error.data = Some(json!({
        "stage":stage, "progress":progress, "cause":error.data,
        "applied":progress["written"], "runtime_verified":false
    }));
    error.retryable = Some(false);
    if progress["written"] != false {
        error.hint = Some("磁盘参数可能已写入；先检查当前应用、参数文件和客户端回读，不要整批重试或保存旧内存覆盖文件。CLI 不会自动回滚、同步或关闭编辑器。".into());
    }
    error
}

pub fn set(flow_id: Option<&str>, payload: Value) -> Res<CmdOut> {
    let payload = crate::cli::input::normalize_parameters(payload)?;
    if crate::runtime::studio_mcp::is_copilot()? {
        return set_copilot(flow_id, &payload);
    }
    let app_id = runtime::require_current_edit_mode()?;
    let flow_id = runtime::resolve_flow_id(flow_id, None)?;
    let _lock = lock(&app_id)?;
    let info = session(&app_id)?;
    idle()?;
    let dll = locate_runtime_dll()?;
    let users_root =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
            BackendError::new("PARAMETER_RUNTIME_MISSING", "LOCALAPPDATA 未设置")
        })?)
        .join(r"ShadowBot\users");
    let context = engine::resolve_context(&users_root, &app_id, &flow_id)?;
    let package_dir = PathBuf::from(
        context["package_dir"]
            .as_str()
            .expect("resolved package_dir"),
    );
    let catalog = engine::catalog(&dll)?;
    // Validate the entire batch before saving existing edits or replacing any metadata.
    let mut plan = engine::plan(
        &package_dir,
        &app_id,
        &flow_id,
        &payload["operations"],
        &catalog["types"],
    )?;
    let mut progress = json!({
        "app_id":app_id,"flow_id":flow_id,"saved_existing_changes":false,
        "written":false,"reloaded":false,"readback_verified":false
    });
    if dirty(&info) {
        session(&app_id).map_err(|error| stage_error(error, "before_save", &progress))?;
        idle().map_err(|error| stage_error(error, "before_save", &progress))?;
        runtime::mcp("app.save", json!({}), 130)
            .map_err(|error| stage_error(error, "save_existing", &progress))?;
        progress["saved_existing_changes"] = json!(true);
        clean_session(&app_id).map_err(|error| stage_error(error, "after_save", &progress))?;
        plan = engine::plan(
            &package_dir,
            &app_id,
            &flow_id,
            &payload["operations"],
            &catalog["types"],
        )
        .map_err(|error| stage_error(error, "replan_after_save", &progress))?;
    }
    let before =
        readback(&flow_id).map_err(|error| stage_error(error, "read_before_write", &progress))?;
    if before != plan["before_parameters"] {
        return Err(stage_error(
            BackendError::new("PARAMETER_CONFLICT", "磁盘参数与客户端内存不一致，未写入")
                .with_hint("先核对并处理尚未 reload 的外部修改，再执行参数操作"),
            "read_before_write",
            &progress,
        ));
    }
    clean_session(&app_id).map_err(|error| stage_error(error, "before_write", &progress))?;
    if plan["changed"] == true {
        progress["written"] = Value::Null;
        match engine::apply(&plan) {
            Ok(_) => progress["written"] = json!(true),
            Err(error) => {
                if let Some(written) = error.data.as_ref().and_then(|data| data.get("written")) {
                    progress["written"] = written.clone();
                }
                return Err(stage_error(error, "write", &progress));
            }
        }
        clean_session(&app_id).map_err(|error| stage_error(error, "before_reload", &progress))?;
        progress["reloaded"] = Value::Null;
        runtime::mcp("app.reload", json!({}), 130)
            .map_err(|error| stage_error(error, "reload", &progress))?;
        progress["reloaded"] = json!(true);
        session(&app_id).map_err(|error| stage_error(error, "after_reload", &progress))?;
    }
    let actual = readback(&flow_id).map_err(|error| stage_error(error, "readback", &progress))?;
    if actual != plan["parameters"] {
        return Err(stage_error(
            BackendError::new(
                "PARAMETER_READBACK_MISMATCH",
                "reload 后参数回读与写入计划不一致",
            ),
            "readback",
            &progress,
        ));
    }
    progress["readback_verified"] = json!(true);
    progress["command"] = json!("flow.params.set");
    progress["backend"] = json!("local-metadata+studio-reload");
    progress["success"] = json!(true);
    progress["flow_kind"] = plan["flow_kind"].clone();
    progress["parameter_count"] = json!(actual.as_array().map_or(0, Vec::len));
    progress["changes"] = plan["changes"].clone();
    progress["warnings"] = plan["warnings"].clone();
    progress["runtime_verified"] = json!(false);
    progress["note"] =
        json!("参数已回读确认；CLI 不修改运行时 Python 或签名文件，运行结果需另行验证。");
    Ok((
        progress,
        vec![format!(
            "xbot-cli flow params list {flow_id} --expect-app {app_id}"
        )],
    ))
}

fn set_copilot(flow: Option<&str>, payload: &Value) -> Res<CmdOut> {
    let app_id = runtime::require_current_edit_mode()?;
    let flow_id = runtime::resolve_flow_id(flow, None)?;
    let _lock = lock(&app_id)?;
    let operations = payload["operations"]
        .as_array()
        .expect("validated operations");
    let mut completed = 0;
    let mut results = Vec::new();
    while completed < operations.len() {
        runtime::require_expected_app(&app_id)
            .map_err(|e| native_parameter_error(e, completed, &results))?;
        let start = completed;
        let (tool, args, count) = if operations[start]["op"] == "remove" {
            (
                "flow.parameter.remove",
                json!({"flow_id":flow_id,"name":operations[start]["name"]}),
                1,
            )
        } else {
            let current =
                readback(&flow_id).map_err(|e| native_parameter_error(e, completed, &results))?;
            let mut names = std::collections::HashSet::new();
            let mut parameters = Vec::new();
            for operation in &operations[start..] {
                if operation["op"] != "upsert" || !names.insert(operation["name"].clone()) {
                    break;
                }
                parameters.push(native_parameter(operation, &current));
            }
            let count = parameters.len();
            (
                "flow.parameter.set",
                json!({"flow_id":flow_id,"parameters":parameters}),
                count,
            )
        };
        let result = runtime::mcp(tool, args, 130)
            .map_err(|e| native_parameter_error(e, completed, &results))?;
        results.push(result);
        completed += count;
    }
    Ok((
        json!({"command":"flow.params.set","backend":"copilot-mcp","success":true,
        "app_id":app_id,"flow_id":flow_id,"completed_count":completed,"results":results,
        "runtime_verified":false}),
        vec![],
    ))
}

// Native set fully updates a parameter. Preserve the public CLI's omitted-field semantics.
fn native_parameter(operation: &Value, current: &Value) -> Value {
    let mut parameter = operation.clone();
    let object = parameter.as_object_mut().expect("validated parameter");
    object.remove("op");
    if let Some(old) = current
        .as_array()
        .and_then(|items| items.iter().find(|p| p["name"] == operation["name"]))
    {
        if old["type"] == operation["type"] && old["direction"] == operation["direction"] {
            for field in ["kind", "value"] {
                if !object.contains_key(field) {
                    object.insert(field.into(), old[field].clone());
                }
            }
        }
        if !object.contains_key("description") {
            object.insert("description".into(), old["description"].clone());
        }
    }
    if let Some(kind) = object.remove("kind") {
        object.insert("value_kind".into(), kind);
    }
    parameter
}

fn native_parameter_error(
    error: BackendError,
    completed: usize,
    results: &[Value],
) -> BackendError {
    let outcome = if error
        .data
        .as_ref()
        .is_some_and(|d| d["status"] == "not_started")
    {
        "not_started"
    } else {
        "unknown"
    };
    BackendError::new("PARAMETER_UPDATE_FAILED", "参数操作未全部完成，已停止后续操作")
        .with_data(json!({"completed_count":completed,"results":results,"cause_code":error.code,
            "cause_message":error.message,"cause":error.data,"current_operation_outcome":outcome}))
        .with_retryable(false)
        .with_hint("按 results 和参数列表核对已保存的修改；不要整批重试。6.4 的混合设置/删除按顺序执行，不提供跨命令事务")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::installation::{Candidate, Resolution};

    #[test]
    fn out_readback_normalizes_absent_initializer_without_evaluating_values() {
        assert_eq!(
            canonical(&json!([{"name":"result","type":"list","direction":"Out","kind":"Expression","value":null}])).unwrap(),
            json!([{"name":"result","type":"list","direction":"Out","kind":"Expression","value":"","description":""}])
        );
        assert!(canonical(&json!([{"type":"str"}])).is_err());
    }

    #[test]
    fn failure_retains_unknown_write_outcome_and_disables_retry() {
        let error = stage_error(
            BackendError::new("TIMEOUT", "timeout"),
            "write",
            &json!({"written":null,"reloaded":false}),
        );
        assert_eq!(error.retryable, Some(false));
        assert!(error.data.unwrap()["applied"].is_null());
        assert!(error.hint.unwrap().contains("不要整批重试"));
    }

    #[test]
    fn resolves_runtime_dll_from_version_subdir_and_fails_closed_on_explicit_missing() {
        let root = std::env::temp_dir().join(format!("xbot-dll-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("shadowbot-6.3.39")).unwrap();
        std::fs::create_dir_all(root.join("shadowbot-6.4.900")).unwrap();
        std::fs::write(root.join("shadowbot.shell-cli.exe"), b"shim").unwrap();
        std::fs::write(root.join("shadowbot-6.3.39").join(RUNTIME_DEV_DLL), b"old").unwrap();
        std::fs::write(root.join("shadowbot-6.4.900").join(RUNTIME_DEV_DLL), b"new").unwrap();

        let root_backend = Resolution {
            path: root
                .join("shadowbot.shell-cli.exe")
                .to_string_lossy()
                .into(),
            source: "known-directory:ProgramFiles".into(),
            exists: true,
            explicit: false,
            candidates: vec![Candidate {
                path: root
                    .join("shadowbot.shell-cli.exe")
                    .to_string_lossy()
                    .into(),
                source: "known-directory:ProgramFiles".into(),
                exists: true,
            }],
        };
        assert_eq!(
            resolve_runtime_dll_from(&root_backend).unwrap(),
            root.join("shadowbot-6.4.900").join(RUNTIME_DEV_DLL)
        );

        let missing_explicit = Resolution {
            path: root.join("missing.exe").to_string_lossy().into(),
            source: "environment".into(),
            exists: false,
            explicit: true,
            candidates: vec![],
        };
        assert_eq!(
            resolve_runtime_dll_from(&missing_explicit)
                .unwrap_err()
                .code,
            "PARAMETER_RUNTIME_MISSING"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
