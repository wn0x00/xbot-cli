//! CLI-owned maintain engines. Skills contain guidance, never executable assets.
pub(crate) mod cli;

use cli::*;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::runtime::{self, BackendError, CmdOut, Res};

const TEMPLATES: &str = include_str!("assets/templates.json");
const COLLECTION: &str = include_str!("assets/collection-compat.py");
const UIA: &str = include_str!("assets/win32/uia_runtime.py");
const EXAMPLE: &str = include_str!("assets/activity-example.py");
const FILES: &[(&str, &str)] = &[
    (
        "selector-store.py",
        include_str!("assets/selector-store.py"),
    ),
    (
        "check_metadata.py",
        include_str!("assets/check_metadata.py"),
    ),
    (
        "locator-usage.cjs",
        include_str!("assets/locator-usage.cjs"),
    ),
    (
        "locator-repair.cjs",
        include_str!("assets/locator-repair.cjs"),
    ),
    (
        "locator/usage-ast.py",
        include_str!("assets/locator/usage-ast.py"),
    ),
    (
        "locator/guarded-core.js",
        include_str!("assets/locator/guarded-core.js"),
    ),
    (
        "locator/hybrid-core.js",
        include_str!("assets/locator/hybrid-core.js"),
    ),
    (
        "locator/robula-adapter.js",
        include_str!("assets/locator/robula-adapter.js"),
    ),
    (
        "locator/weighted.js",
        include_str!("assets/locator/weighted.js"),
    ),
    (
        "win32/locator.cjs",
        include_str!("assets/win32/locator.cjs"),
    ),
    ("win32/run_uia.py", include_str!("assets/win32/run_uia.py")),
    ("win32/uia_runtime.py", UIA),
];

pub(crate) struct PreparedMaintenance {
    operation: Operation,
    python: OsString,
    node: OsString,
    timeout: u64,
    pub preview: Value,
    pub confirmation_required: bool,
}

enum Operation {
    Resources,
    Export { content: String, out: PathBuf },
    Worker(Worker),
}

struct Worker {
    script: &'static str,
    args: Vec<OsString>,
    out: PathBuf,
    metadata: bool,
    request: Option<Value>,
}

fn flag(args: &mut Vec<OsString>, name: &str, value: impl Into<OsString>) {
    args.push(format!("--{name}").into());
    args.push(value.into());
}

fn input_file(path: &Path, is_json: bool) -> Res<PathBuf> {
    let path = path
        .canonicalize()
        .map_err(|e| BackendError::new("FILE_READ", format!("{}: {e}", path.display())))?;
    if !path.is_file() {
        return Err(BackendError::new("BAD_INPUT", "输入必须是文件"));
    }
    if is_json {
        read_json(&path)?;
    }
    Ok(path)
}

fn read_json(path: &Path) -> Res<Value> {
    let text = fs::read_to_string(path)
        .map_err(|e| BackendError::new("FILE_READ", format!("{}: {e}", path.display())))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| BackendError::new("BAD_JSON", format!("{}: {e}", path.display())))
}

fn input_arg(args: &mut Vec<OsString>, name: &str, path: &Path, is_json: bool) -> Res<()> {
    flag(args, name, input_file(path, is_json)?);
    Ok(())
}

fn output_path(path: &Path) -> Res<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|e| BackendError::new("FILE_READ", e.to_string()))?
            .join(path)
    };
    if fs::symlink_metadata(&absolute).is_ok() {
        return Err(BackendError::new(
            "OUTPUT_EXISTS",
            "输出必须使用新文件，不能覆盖现有文件",
        ));
    }
    let parent = absolute
        .parent()
        .and_then(|p| p.canonicalize().ok())
        .filter(|p| p.is_dir())
        .ok_or_else(|| BackendError::new("BAD_INPUT", "输出目录必须已经存在"))?;
    let name = absolute
        .file_name()
        .ok_or_else(|| BackendError::new("BAD_INPUT", "输出必须有文件名"))?;
    Ok(parent.join(name))
}

fn app_directory(args: &mut Vec<OsString>, path: &Path, out: &Path) -> Res<()> {
    let path = path
        .canonicalize()
        .map_err(|e| BackendError::new("FILE_READ", e.to_string()))?;
    if !path.is_dir() || out.starts_with(&path) {
        return Err(BackendError::new(
            "BAD_INPUT",
            "app-dir 必须是工程目录，证据输出必须放在工程目录外",
        ));
    }
    flag(args, "app-dir", path);
    Ok(())
}

fn resource_content(resource: Resource) -> Res<String> {
    Ok(match resource {
        Resource::CollectionModule => COLLECTION.into(),
        Resource::UiaModule => UIA.into(),
        Resource::ActivityExample => EXAMPLE.into(),
        _ => {
            let templates: Value = serde_json::from_str(TEMPLATES).expect("embedded templates");
            let name = resource.name();
            let template = templates
                .get(&name)
                .ok_or_else(|| BackendError::new("INTERNAL", "缺少内置模板"))?;
            serde_json::to_string_pretty(template).expect("JSON value") + "\n"
        }
    })
}

pub(crate) fn prepare_selector(
    mut args: Vec<OsString>,
    python: Option<String>,
    timeout: u64,
    preview: Value,
) -> Res<PreparedMaintenance> {
    let out = output_path(&std::env::temp_dir().join(format!(
        "xbot-selector-{}-{}.json",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    )))?;
    flag(&mut args, "out", out.clone());
    flag(
        &mut args,
        "cli",
        std::env::current_exe().map_err(|e| BackendError::new("INTERNAL", e.to_string()))?,
    );
    Ok(PreparedMaintenance {
        operation: Operation::Worker(Worker {
            script: "selector-store.py",
            args,
            out,
            metadata: false,
            request: None,
        }),
        python: python
            .map(Into::into)
            .or_else(|| std::env::var_os("XBOT_UIA_PYTHON"))
            .unwrap_or_else(|| "python".into()),
        node: "node".into(),
        timeout,
        preview,
        confirmation_required: false,
    })
}

pub(crate) fn prepare(command: Maintenance) -> Res<PreparedMaintenance> {
    let python: OsString = command
        .python
        .clone()
        .map(Into::into)
        .or_else(|| std::env::var_os("XBOT_UIA_PYTHON"))
        .unwrap_or_else(|| "python".into());
    let node: OsString = command
        .node
        .map(Into::into)
        .or_else(|| std::env::var_os("XBOT_NODE"))
        .unwrap_or_else(|| "node".into());
    let mut prepared = PreparedMaintenance {
        operation: Operation::Resources,
        python,
        node,
        timeout: command.timeout,
        preview: json!({"action":"maintain.resources", "target":{}, "effects":["read"]}),
        confirmation_required: false,
    };
    let mut args = Vec::new();
    let mut metadata = false;
    let mut request = None;
    let (action, script, out) = match command.command {
        MaintenanceSub::Selector(SelectorSub::Import {
            file,
            app_dir,
            app_id,
            group,
            id,
            output,
        }) => {
            if !runtime::is_uuid(&app_id) {
                return Err(BackendError::new("BAD_APP_ID", "app-id 必须是 UUID"));
            }
            args.push("import".into());
            let out = output_path(&output.out)?;
            app_directory(&mut args, &app_dir, &out)?;
            input_arg(&mut args, "file", &file, true)?;
            flag(&mut args, "app-id", app_id);
            if let Some(value) = group {
                flag(&mut args, "group", value);
            }
            if let Some(value) = id {
                flag(&mut args, "id", value);
            }
            flag(
                &mut args,
                "cli",
                std::env::current_exe()
                    .map_err(|e| BackendError::new("INTERNAL", e.to_string()))?,
            );
            ("maintain.selector.import", "selector-store.py", out)
        }
        MaintenanceSub::Resources => return Ok(prepared),
        MaintenanceSub::Export { resource, out } => {
            let out = output_path(&out)?;
            prepared.preview = json!({"action":"maintain.export", "target":{"file":out}, "arguments":{"resource":resource.name()}, "effects":["write_new_file"]});
            prepared.operation = Operation::Export {
                content: resource_content(resource)?,
                out,
            };
            return Ok(prepared);
        }
        MaintenanceSub::Metadata(sub) => {
            metadata = true;
            match sub {
                MetadataSub::Snapshot {
                    app_dir,
                    app_id,
                    output,
                } => {
                    let out = output_path(&output.out)?;
                    if app_id.trim().is_empty() {
                        return Err(BackendError::new("BAD_APP_ID", "app-id 不能为空"));
                    }
                    args.push("snapshot".into());
                    app_directory(&mut args, &app_dir, &out)?;
                    flag(&mut args, "expect-app", app_id);
                    ("maintain.metadata.snapshot", "check_metadata.py", out)
                }
                MetadataSub::Check {
                    app_dir,
                    policy,
                    baseline,
                    stable_snapshot,
                    phase,
                    output,
                } => {
                    let out = output_path(&output.out)?;
                    args.push("check".into());
                    app_directory(&mut args, &app_dir, &out)?;
                    input_arg(&mut args, "policy", &policy, true)?;
                    if let Some(path) = baseline {
                        input_arg(&mut args, "baseline", &path, true)?;
                    }
                    if let Some(path) = stable_snapshot {
                        input_arg(&mut args, "stable-snapshot", &path, true)?;
                    }
                    flag(&mut args, "phase", phase);
                    ("maintain.metadata.check", "check_metadata.py", out)
                }
            }
        }
        MaintenanceSub::Web(sub) => {
            let (action, script, output, live) = match sub {
                WebSub::Usage(UsageSub::Capture {
                    flow,
                    locator,
                    asset,
                    callsite,
                    output,
                }) => {
                    if flow.trim().is_empty() || locator.trim().is_empty() {
                        return Err(BackendError::new("BAD_INPUT", "flow 和 locator 不能为空"));
                    }
                    args.push("capture".into());
                    flag(&mut args, "flow", flow);
                    flag(&mut args, "locator", locator);
                    if let Some(path) = asset {
                        input_arg(&mut args, "asset", &path, true)?;
                    }
                    if let Some(id) = callsite {
                        flag(&mut args, "callsite", id);
                    }
                    (
                        "maintain.web.usage.capture",
                        "locator-usage.cjs",
                        output,
                        true,
                    )
                }
                WebSub::Usage(UsageSub::Validate {
                    input,
                    analysis,
                    output,
                }) => {
                    args.push("validate".into());
                    input_arg(&mut args, "input", &input, true)?;
                    input_arg(&mut args, "analysis", &analysis, true)?;
                    (
                        "maintain.web.usage.validate",
                        "locator-usage.cjs",
                        output,
                        false,
                    )
                }
                WebSub::Capture {
                    profile,
                    r#ref,
                    engine,
                } => {
                    args.push("capture".into());
                    flag(&mut args, "profile", profile);
                    flag(&mut args, "ref", r#ref);
                    input_arg(&mut args, "robula-source", &engine.robula_source, false)?;
                    (
                        "maintain.web.capture",
                        "locator-repair.cjs",
                        engine.output,
                        true,
                    )
                }
                WebSub::Diagnose { asset, engine } => {
                    args.push("diagnose".into());
                    input_arg(&mut args, "asset", &asset, true)?;
                    input_arg(&mut args, "robula-source", &engine.robula_source, false)?;
                    (
                        "maintain.web.diagnose",
                        "locator-repair.cjs",
                        engine.output,
                        true,
                    )
                }
                WebSub::Propose {
                    asset,
                    usage_analysis,
                    engine,
                } => {
                    args.push("propose".into());
                    input_arg(&mut args, "asset", &asset, true)?;
                    input_arg(&mut args, "usage-analysis", &usage_analysis, true)?;
                    input_arg(&mut args, "robula-source", &engine.robula_source, false)?;
                    (
                        "maintain.web.propose",
                        "locator-repair.cjs",
                        engine.output,
                        true,
                    )
                }
                WebSub::Revalidate {
                    asset,
                    usage_analysis,
                    plan,
                    engine,
                } => {
                    args.push("revalidate".into());
                    input_arg(&mut args, "asset", &asset, true)?;
                    input_arg(&mut args, "usage-analysis", &usage_analysis, true)?;
                    input_arg(&mut args, "plan", &plan, true)?;
                    input_arg(&mut args, "robula-source", &engine.robula_source, false)?;
                    (
                        "maintain.web.revalidate",
                        "locator-repair.cjs",
                        engine.output,
                        true,
                    )
                }
            };
            if live {
                flag(
                    &mut args,
                    "cli",
                    std::env::current_exe()
                        .map_err(|e| BackendError::new("INTERNAL", e.to_string()))?,
                );
                if let Some(id) = command.expected_app {
                    flag(&mut args, "expect-app", id);
                }
            }
            flag(&mut args, "python", prepared.python.clone());
            (action, script, output_path(&output.out)?)
        }
        MaintenanceSub::Windows(sub) => match sub {
            WindowsSub::Normalize {
                input,
                observation_id,
                output,
            } => {
                if observation_id.trim().is_empty() {
                    return Err(BackendError::new("BAD_INPUT", "observation-id 不能为空"));
                }
                args.push("normalize".into());
                input_arg(&mut args, "input", &input, true)?;
                flag(&mut args, "observation-id", observation_id);
                (
                    "maintain.windows.normalize",
                    "win32/locator.cjs",
                    output_path(&output.out)?,
                )
            }
            WindowsSub::Capture {
                snapshot,
                index,
                purpose,
                conversation,
                output,
            } => {
                if purpose.trim().is_empty() {
                    return Err(BackendError::new("BAD_INPUT", "purpose 不能为空"));
                }
                args.push("capture".into());
                input_arg(&mut args, "snapshot", &snapshot, true)?;
                flag(&mut args, "index", index.to_string());
                flag(&mut args, "purpose", purpose);
                if let Some(name) = conversation {
                    flag(&mut args, "conversation", name);
                }
                (
                    "maintain.windows.capture",
                    "win32/locator.cjs",
                    output_path(&output.out)?,
                )
            }
            WindowsSub::Redact {
                snapshot,
                allow_name,
                output,
            } => {
                args.push("redact".into());
                input_arg(&mut args, "snapshot", &snapshot, true)?;
                flag(
                    &mut args,
                    "allow-names",
                    serde_json::to_string(&allow_name).expect("names"),
                );
                (
                    "maintain.windows.redact",
                    "win32/locator.cjs",
                    output_path(&output.out)?,
                )
            }
            WindowsSub::Query(ref input) | WindowsSub::Repair(ref input) => {
                let mode = if matches!(sub, WindowsSub::Query(_)) {
                    "query"
                } else {
                    "repair"
                };
                args.push(mode.into());
                input_arg(&mut args, "snapshot", &input.snapshot, true)?;
                input_arg(&mut args, "asset", &input.asset, true)?;
                (
                    if mode == "query" {
                        "maintain.windows.query"
                    } else {
                        "maintain.windows.repair"
                    },
                    "win32/locator.cjs",
                    output_path(&input.output.out)?,
                )
            }
            WindowsSub::Uia {
                request: path,
                output,
            } => {
                let value = read_json(&input_file(&path, true)?)?;
                validate_uia(&value)?;
                let mode = value["mode"].as_str().expect("validated UIA mode");
                prepared.confirmation_required = value["activate_window"] == true
                    || value["allow_repair"] == true
                    || !matches!(mode, "query" | "inspect_chat" | "reconcile");
                request = Some(value);
                (
                    "maintain.windows.uia",
                    "win32/run_uia.py",
                    output_path(&output.out)?,
                )
            }
        },
    };
    if !metadata {
        flag(&mut args, "out", out.clone());
    }
    prepared.preview = json!({"action":action, "target":{"file":out},
        "arguments": {"worker":script, "args":args.iter().map(|s| s.to_string_lossy()).collect::<Vec<_>>(), "request":request},
        "effects": if prepared.confirmation_required { json!(["read", "write_new_files", "request_defined_interaction"]) } else { json!(["read", "write_new_file"]) }});
    if action == "maintain.selector.import" {
        prepared.preview["effects"] = json!([
            "read",
            "save_existing_edits_when_open",
            "write_selector_store",
            "write_new_files",
            "reload_studio_when_open",
            "save_and_verify_when_open"
        ]);
    }
    prepared.operation = Operation::Worker(Worker {
        script,
        args,
        out,
        metadata,
        request,
    });
    Ok(prepared)
}

fn validate_uia(request: &Value) -> Res<()> {
    let mode = request["mode"].as_str().unwrap_or_default();
    if !request.is_object()
        || !request["asset"].is_object()
        || !matches!(
            mode,
            "query"
                | "prepare_search"
                | "open_group"
                | "inspect_chat"
                | "send"
                | "reconcile"
                | "clear_own_test_draft"
        )
    {
        return Err(BackendError::new(
            "BAD_INPUT",
            "需要合法 UIA mode 和可信 asset",
        ));
    }
    for field in ["activate_window", "allow_repair", "send_authorized"] {
        if request.get(field).is_some_and(|v| !v.is_boolean()) {
            return Err(BackendError::new(
                "BAD_INPUT",
                format!("{field} 必须为布尔值"),
            ));
        }
    }
    if request["allow_repair"] == true {
        output_path(Path::new(
            request["repaired_asset_path"].as_str().ok_or_else(|| {
                BackendError::new("BAD_INPUT", "修复需指定新的 repaired_asset_path")
            })?,
        ))?;
    }
    if mode == "send"
        && (request["send_authorized"] != true
            || ["ledger_path", "operation_id", "group", "message"]
                .iter()
                .any(|k| request[*k].as_str().is_none_or(|s| s.trim().is_empty())))
    {
        return Err(BackendError::new("BAD_INPUT", "发送需 send_authorized=true、稳定 ledger_path、operation_id、group 和 message；这些字段不代替用户授权"));
    }
    Ok(())
}

fn save_new(path: &Path, content: &[u8]) -> Res<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| BackendError::new("FILE_WRITE", format!("{}: {e}", path.display())))?;
    file.write_all(content)
        .map_err(|e| BackendError::new("FILE_WRITE", e.to_string()))
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Res<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..16 {
            let path = std::env::temp_dir().join(format!(
                "xbot-maintenance-{}-{}-{}",
                std::process::id(),
                chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(BackendError::new("FILE_WRITE", e.to_string())),
            }
        }
        Err(BackendError::new("FILE_WRITE", "无法创建维护运行目录"))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl PreparedMaintenance {
    pub fn execute(self) -> Res<CmdOut> {
        match self.operation {
            Operation::Resources => {
                let resources: Vec<Value> = Resource::value_variants().iter().map(|r| json!({"name":r.name(), "kind":if matches!(r, Resource::CollectionModule | Resource::UiaModule | Resource::ActivityExample) {"python_module"} else {"json_template"}})).collect();
                Ok((
                    json!({"resources":resources, "embedded":true, "version":env!("CARGO_PKG_VERSION"), "hint":"maintain export <resource> --out <新文件>；接口文档见 https://github.com/wn0x00/xbot-cli/blob/main/docs/maintain-runtime.md"}),
                    vec![],
                ))
            }
            Operation::Export { content, out } => {
                save_new(&out, content.as_bytes())?;
                Ok((
                    json!({"file":out, "exported":true, "executed":false}),
                    vec![],
                ))
            }
            Operation::Worker(worker) => {
                execute_worker(worker, &self.python, &self.node, self.timeout)
            }
        }
    }
}

use clap::ValueEnum;

fn execute_worker(
    mut worker: Worker,
    python: &OsString,
    node: &OsString,
    timeout: u64,
) -> Res<CmdOut> {
    // Extraction is private to this invocation; no dependency on an installed Skill.
    let scratch = Scratch::new()?;
    for (name, content) in FILES {
        let path = scratch.0.join(name);
        fs::create_dir_all(path.parent().expect("asset directory"))
            .map_err(|e| BackendError::new("FILE_WRITE", e.to_string()))?;
        save_new(&path, content.as_bytes())?;
    }
    if let Some(value) = worker.request {
        let path = scratch.0.join("request.json");
        save_new(
            &path,
            serde_json::to_string(&value)
                .expect("JSON request")
                .as_bytes(),
        )?;
        flag(&mut worker.args, "request", path);
    }
    let is_python = worker.script.ends_with(".py");
    let mut command = Command::new(if is_python { python } else { node });
    if matches!(worker.script, "locator-repair.cjs" | "selector-store.py") {
        crate::web::session::inherit_for_worker(&mut command);
    }
    if is_python {
        command.args(["-I", "-B", "-X", "utf8", "-c", "import os,runpy,sys; p=sys.argv.pop(1); sys.path.insert(0,os.path.dirname(p)); runpy.run_path(p,run_name='__main__')"]);
    } else {
        command
            .arg("--no-warnings")
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH");
    }
    command
        .arg(scratch.0.join(worker.script))
        .args(&worker.args);
    let output = runtime::run_capture(command, timeout).map_err(|e| {
        if e.code == "SHELL_CLI_MISSING" {
            BackendError::new(
                "MAINTENANCE_RUNTIME_MISSING",
                if is_python {
                    "维护命令需要可用 Python 解释器"
                } else {
                    "维护命令需要可用 Node 解释器"
                },
            )
            .with_hint("用 maintain --python / --node 指定实际解释器；Skill 安装不是运行依赖")
        } else {
            e.with_retryable(false)
        }
    })?;
    if output.stdout_truncated || output.stderr_truncated {
        return Err(BackendError::new(
            "MAINTENANCE_OUTPUT_INCOMPLETE",
            "维护输出过大，不能采用截断证据",
        )
        .with_retryable(false));
    }
    // A failing process cannot conceal its error behind earlier stdout success.
    let streams = if output.status.success() {
        [&output.stdout, &output.stderr]
    } else {
        [&output.stderr, &output.stdout]
    };
    let parsed = serde_json::from_str::<Value>(streams[0].trim())
        .or_else(|_| serde_json::from_str::<Value>(streams[1].trim()))
        .map_err(|_| BackendError::new("MAINTENANCE_RESPONSE_INVALID", "维护 worker 未返回完整 JSON")
            .with_data(json!({"exit_code":output.status.code(), "stdout":output.stdout, "stderr":output.stderr, "outcome":"unknown"})).with_retryable(false))?;
    if !parsed.is_object() || (!worker.metadata && !parsed["ok"].is_boolean()) {
        return Err(BackendError::new(
            "MAINTENANCE_RESPONSE_INVALID",
            "维护 worker 缺少结构化结果",
        )
        .with_data(json!({"result":parsed, "exit_code":output.status.code(), "outcome":"unknown"}))
        .with_retryable(false));
    }
    if worker.metadata {
        save_new(
            &worker.out,
            (serde_json::to_string_pretty(&parsed).expect("JSON report") + "\n").as_bytes(),
        )?;
    }
    let mut data =
        json!({"file":worker.out, "worker_exit_code":output.status.code(), "result":parsed});
    if !worker.metadata && worker.out.is_file() {
        data["report"] = read_json(&worker.out)?;
    }
    if output.status.success() && parsed["ok"] != false && !worker.out.is_file() {
        return Err(BackendError::new(
            "MAINTENANCE_OUTPUT_MISSING",
            "维护 worker 未生成要求的证据文件",
        )
        .with_data(data)
        .with_retryable(false));
    }
    if !output.status.success() || parsed["ok"] == false {
        let code = if output.status.code() == Some(2) {
            "MAINTENANCE_REVIEW_REQUIRED"
        } else if worker.metadata {
            "METADATA_ISSUES_FOUND"
        } else {
            parsed["error"]["code"]
                .as_str()
                .or_else(|| parsed["code"].as_str())
                .unwrap_or("MAINTENANCE_WORKER_FAILED")
        };
        let message = parsed["error"]["message"]
            .as_str()
            .or_else(|| parsed["message"].as_str())
            .unwrap_or("维护未通过；查看完整报告中的状态和证据，不能作为已修复交付");
        return Err(BackendError::new(code, message)
            .with_data(data)
            .with_retryable(false));
    }
    Ok((data, vec![]))
}
