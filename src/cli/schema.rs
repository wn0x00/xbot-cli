//! Machine-readable command contract, derived from clap plus shared semantic metadata.

use std::any::TypeId;

use clap::{Arg, Command};
use serde_json::{json, Value};

use crate::cli::grammar::{FLOW_READ_MAX_LIMIT, FLOW_READ_MAX_OFFSET};
use crate::runtime::CmdOut;
use crate::runtime::{BackendError, Res};

/// Shared with dispatch: discovery and execution use the same context/effect policy.
#[derive(Clone, Copy, Debug)]
pub struct CommandMetadata {
    pub effects: &'static [&'static str],
    pub context: &'static str,
    pub requires_studio: bool,
    pub supports_dry_run: bool,
    pub confirmation: &'static str,
}

/// Normalize compatibility entry points before looking up command semantics.
pub fn canonical_path(path: &[&str]) -> Vec<String> {
    let words: Vec<&str> = match path {
        ["code", rest @ ..] => [vec!["flow", "code"], rest.to_vec()].concat(),
        ["visual", rest @ ..] => [vec!["flow", "visual"], rest.to_vec()].concat(),
        ["app", "run", rest @ ..] => [vec!["task", "run"], rest.to_vec()].concat(),
        ["app", "stop", rest @ ..] => [vec!["task", "stop"], rest.to_vec()].concat(),
        ["app", "task-status", rest @ ..] => [vec!["task", "status"], rest.to_vec()].concat(),
        ["app", "task-logs", rest @ ..] => [vec!["task", "logs"], rest.to_vec()].concat(),
        ["app", "new", rest @ ..] => [vec!["app", "create"], rest.to_vec()].concat(),
        ["flow", "new", rest @ ..] => [vec!["flow", "create"], rest.to_vec()].concat(),
        ["flow", "read", rest @ ..] => [vec!["flow", "get"], rest.to_vec()].concat(),
        ["mcp"] => vec!["tool", "studio"],
        ["mcp", "tools", rest @ ..] => [vec!["tool", "studio", "list"], rest.to_vec()].concat(),
        ["mcp", action @ ("schema" | "call"), rest @ ..] => {
            [vec!["tool", "studio", action], rest.to_vec()].concat()
        }
        ["web" | "browser", "tools", rest @ ..] => {
            [vec!["tool", "browser", "list"], rest.to_vec()].concat()
        }
        ["web" | "browser", action @ ("schema" | "call"), rest @ ..] => {
            [vec!["tool", "browser", action], rest.to_vec()].concat()
        }
        ["web" | "browser", "attach", rest @ ..] => [vec!["web", "active"], rest.to_vec()].concat(),
        ["web" | "browser", "back", rest @ ..] => [vec!["web", "go-back"], rest.to_vec()].concat(),
        ["web" | "browser", "forward", rest @ ..] => {
            [vec!["web", "go-forward"], rest.to_vec()].concat()
        }
        ["browser", rest @ ..] => [vec!["web"], rest.to_vec()].concat(),
        ["platform", rest @ ..] => [vec!["oapi"], rest.to_vec()].concat(),
        _ => path.to_vec(),
    };
    words.into_iter().map(str::to_owned).collect()
}

pub fn command_metadata(path: &[&str]) -> CommandMetadata {
    let normalized = canonical_path(path);
    let words: Vec<&str> = normalized.iter().map(String::as_str).collect();
    let (effects, context, supports_dry_run, confirmation): (
        &'static [&'static str],
        &'static str,
        bool,
        &'static str,
    ) = match words.as_slice() {
        ["selector", "search"] => (&["read"], "studio", true, "none"),
        ["selector", "create" | "update" | "delete"] => (
            &[
                "read",
                "capture_when_refs",
                "save_existing_edits",
                "write_selector_store",
                "write_new_files",
                "reload_studio",
                "save_and_verify",
            ],
            "studio",
            true,
            "none",
        ),
        ["selector", ..] => (&["read"], "studio", false, "none"),
        ["activity", "list"] => (&["read"], "platform", true, "none"),
        ["activity", "open"] => (&["change_studio_context"], "console", true, "when_force"),
        ["activity", "view"] => (&["open_view"], "console", true, "none"),
        ["activity", "current"] => (&["read"], "studio", false, "none"),
        ["activity", "save"] => (&["write"], "studio", true, "none"),
        ["activity", "exit"] => (&["write", "close_studio"], "studio", true, "none"),
        ["activity", "publish" | "recycle"] => (&["write"], "console", true, "always"),
        ["activity", ..] => (&["read"], "console", false, "none"),
        ["app", "current"] => (&["read"], "studio", false, "none"),
        ["app", "save"] => (&["write"], "studio", true, "none"),
        ["app", "exit"] => (&["write", "close_studio"], "studio", true, "none"),
        ["app", "open"] => (&["change_studio_context"], "console", true, "when_force"),
        ["app", "create"] => (&["write", "change_studio_context"], "console", true, "none"),
        ["app", "view"] => (&["open_view"], "console", true, "none"),
        ["app", "publish" | "recycle"] => (&["write"], "console", true, "always"),
        ["app", ..] | ["state"] => (&["read"], "console", false, "none"),
        ["info"] => (&["read"], "local_and_service", false, "none"),
        ["python", "package", "install" | "uninstall"] => (
            &["modify_python_environment", "write_app_dependencies"],
            "studio",
            true,
            "none",
        ),
        ["python", ..] => (&["read"], "studio", false, "none"),
        ["task", "run"] => (&["execute"], "console", true, "none"),
        ["task", "stop"] => (&["stop_execution"], "console", true, "none"),
        ["task", ..] => (&["read"], "console", false, "none"),
        ["oapi", "api", "call"] => (&["endpoint_defined"], "platform", true, "when_mutating"),
        ["oapi", "auth", "login"] => (&["authenticate", "write_files"], "platform", false, "none"),
        ["oapi", "auth", "logout"] => (&["write_files"], "local", false, "none"),
        ["oapi", "api", ..] | ["oapi", "docs"] | ["oapi", "auth", "status"] => {
            (&["read"], "local", false, "none")
        }
        ["oapi", "auth", "check"] => (&["authenticate"], "platform", false, "none"),
        ["oapi", "job" | "task", "start" | "stop" | "retry"] => {
            (&["execute"], "platform", true, "always")
        }
        ["oapi", "user", "create" | "modify" | "delete" | "reset-password"]
        | ["oapi", "app", "transfer"]
        | ["oapi", "queue", "enqueue" | "dequeue" | "modify" | "reenqueue" | "batch-status"] => {
            (&["write"], "platform", true, "always")
        }
        ["oapi", ..] => (&["read"], "platform", true, "none"),
        ["flow", "run" | "verify"] => (&["execute"], "studio", true, "none"),
        ["flow", "stop"] => (&["stop_execution"], "studio", true, "none"),
        ["flow", "params", "types"] => (&["read"], "local", false, "none"),
        ["flow", "params", "set"] => (&["write"], "studio", true, "none"),
        ["flow", "create"]
        | ["flow", "source", "write" | "edit"]
        | ["flow", "code", "write" | "edit"]
        | ["flow", "visual", "edit" | "fill" | "toggle" | "enable" | "disable"] => {
            (&["write"], "studio", true, "none")
        }
        ["flow", ..] | ["diag"] => (&["read"], "studio", false, "none"),
        ["web", "browser", ..] => (&["read"], "local", false, "none"),
        ["web", "open" | "active" | "goto" | "go-back" | "go-forward" | "reload" | "close"] => {
            (&["change_browser_context"], "browser", true, "none")
        }
        ["web", "act" | "click" | "dblclick" | "fill" | "type" | "press" | "hover" | "select" | "check"
        | "uncheck"] => (&["interact"], "browser", true, "none"),
        ["web", "snapshot"] => (&["read", "write_file_when_output"], "browser", true, "none"),
        ["web", "selector"] => (
            &[
                "read",
                "temporary_overlay",
                "scroll_and_restore",
                "write_new_files",
            ],
            "browser",
            true,
            "none",
        ),
        ["web", "screenshot"] => (
            &["read", "activate_tab", "write_file_when_output"],
            "browser",
            true,
            "none",
        ),
        ["web", ..] => (&["read"], "browser", false, "none"),
        ["win32", "activate"] => (&["modify_target_process"], "windows_uia", true, "none"),
        ["win32", "snapshot"] => (&["read", "write_snapshot"], "windows_uia", false, "none"),
        ["win32", "screenshot"] => (&["read", "write_file_when_output"], "windows", true, "none"),
        ["win32", "inspect"] => (&["read"], "windows_uia", false, "none"),
        ["win32", "click" | "dblclick" | "fill" | "type" | "press" | "check" | "uncheck" | "select"
        | "expand" | "collapse" | "scroll" | "focus" | "hover"] => {
            (&["interact"], "windows_uia", true, "none")
        }
        ["win32", ..] => (&["read"], "windows_uia", false, "none"),
        ["tool", "studio", "call"] => (&["tool_defined"], "studio", true, "tool_defined"),
        ["tool", "browser", "call"] => (&["tool_defined"], "browser", true, "tool_defined"),
        ["tool", ..] => (&["read"], "service", false, "none"),
        ["install"] | ["skills", "install" | "update"] => (&["write_files"], "local", true, "none"),
        ["skills", "list" | "read" | "check"] => (&["read"], "local", false, "none"),
        ["update"] => (&["self_update"], "local", false, "none"),
        ["schema" | "help" | "version"] => (&["read"], "local", false, "none"),
        _ => (&["review_required"], "unknown", false, "review_required"),
    };
    CommandMetadata {
        effects,
        context,
        requires_studio: context == "studio",
        supports_dry_run,
        confirmation,
    }
}

pub fn cmd_schema(root: &Command, path: &[String]) -> Res<CmdOut> {
    // Build first: clap resolves inferred positions, value arity and inherited globals here.
    let mut built = root.clone();
    built.build();
    let requested: Vec<&str> = path.iter().map(String::as_str).collect();
    let normalized = canonical_path(&requested);
    let mut command = &built;
    let mut actual = Vec::new();
    for segment in &normalized {
        command = command
            .get_subcommands()
            .find(|c| c.get_name() == segment || c.get_all_aliases().any(|a| a == segment))
            .ok_or_else(|| {
                BackendError::new("BAD_ARGS", format!("未知命令路径: {}", path.join(" ")))
                    .with_hint("先用 xbot-cli schema 或 xbot-cli schema <group> 查看可用命令")
            })?;
        actual.push(command.get_name());
    }
    let metadata = command_metadata(&actual);
    let mut data = json!({
        "schema_version": 1,
        "name": if actual.is_empty() { built.get_name().to_string() } else { actual.join(" ") },
        "requested_path": path.join(" "),
        "about": command.get_about().map(ToString::to_string),
        "aliases": command.get_all_aliases().collect::<Vec<_>>(),
        "args": command_args(&built, command),
        "commands": command_summaries(command),
        "examples": examples(command, &actual),
        "effects": metadata.effects,
        "context": metadata.context,
        "requires_studio": metadata.requires_studio,
        "supports_expect_app": metadata.requires_studio,
        "supports_dry_run": metadata.supports_dry_run,
        "confirmation": metadata.confirmation,
        "input_shapes": input_shapes(&actual),
        "dynamic_schema_hint": dynamic_schema_hint(&actual),
    });
    if matches!(
        actual.as_slice(),
        ["install"] | ["skills", "install" | "update"]
    ) {
        data["result_notes"] = json!([
            "installs missing skills and refreshes unmodified copies from the CLI bundle in .agents/skills or ~/.agents/skills with --global",
            "local edits or unmanaged directories block the batch; --force backs up conflicts before replacement; --yes alone never overrides conflicts",
            "--dry-run reports the local plan, including conflicts and blocked, without writing files"
        ]);
    }
    if matches!(actual.as_slice(), ["app" | "activity", "publish"]) {
        data["preconditions"] = json!([
            "hasStudioOpened=false",
            "isStudioBusy=false",
            "loggedIn=true"
        ]);
        data["result_notes"] = json!([
            "explicit resource ID; --expect-app is rejected; save and exit the target editor first, then inspect info and versions before publishing",
            "one official console publish request, never automatically replayed; concurrent local app/activity publish calls are rejected while a CLI publish is running",
            "--timeout defaults to 600 seconds of confirmation after the request returns; request transport has its own 180-second timeout; timeout does not cancel a queued client operation",
            "confirmed requires a new version or a baseline version transitioning online, versionStatus=Publish, isOnlineVersion=true and exact nonempty requested --log; historical online versions cannot confirm this request",
            "same-ID Development-to-Publish promotion is supported; Development alone is uploaded_only, not published; missing online fields, differing log or uncertain account never confirm success",
            "returns stage, baseline_versions, observed_versions, candidates and verification_error on unconfirmed results; inspect these and versions before deciding on a separate recovery action",
            "account changes, multiple candidates or observed versions modified by a different account stop confirmation; this detects evidence of conflicts, not an atomic server-side lock or version pin"
        ]);
    }
    if let Some(args) = data["args"].as_array_mut() {
        for arg in args {
            match (actual.as_slice(), arg["name"].as_str()) {
                (["flow", "get"] | ["flow", "source", "read"], Some("offset")) => {
                    arg["minimum"] = json!(1);
                    arg["maximum"] = json!(FLOW_READ_MAX_OFFSET);
                }
                (["flow", "get"] | ["flow", "source", "read"], Some("limit")) => {
                    arg["maximum"] = json!(FLOW_READ_MAX_LIMIT);
                }
                (["win32", ..], Some("timeout")) => arg["maximum"] = json!(60),
                _ => {}
            }
        }
    }
    if actual == ["win32", "screenshot"] {
        data["result_notes"] = json!([
            "captures only the specified HWND/PID window including its border using PrintWindow in a bounded Windows PowerShell worker; no UIA, Python or ShadowBot dependency",
            "does not activate or restore windows; hidden, minimized, changed or mismatched targets fail explicitly",
            "PNG by default; --image-format jpeg accepts --quality 0-100; --output writes a new file and omits duplicate base64, otherwise --json includes image_base64",
            "some hardware-accelerated or protected windows may return blank pixels; inspect the image; never falls back to a desktop crop or creates an element snapshot"
        ]);
    }
    if actual == ["flow", "params", "set"] {
        data["backend_effects"] = json!({
            "legacy":["write_files","save_existing_edits","reload_studio_app"],
            "copilot":["write","save_studio_app"]
        });
    }
    if actual == ["web", "open"] {
        data["result_notes"] = json!([
            "starts the selected browser when needed; without --browser reuses a live connection, otherwise prefers a supported system default then Chrome/Edge",
            "a background browser with no normal window gets a new window; a connected normal window gets a new tab",
            "retains the 0.12.10 page-information observation before returning, without capturing a snapshot; use web snapshot to capture elements",
            "explicit XBOT_WEB_PIPE and cef retain their own connection protocol; no fallback to a different browser after choosing a target"
        ]);
    }
    if actual.first() == Some(&"selector") {
        data["result_notes"] = json!([
            "defaults to the currently open application; --expect-app only asserts its identity; app paths, capture output and receipt paths are resolved automatically",
            "create takes current web snapshot refs or --file; update/delete target an exact element ID or name; ambiguous names fail explicitly",
            "--group accepts an existing Web group name or ID; create inserts there, update moves there, delete/search scope their lookup; omitted update group preserves the current group",
            "without --group create reuses the first Web group named after the captured page title, or creates that group atomically with the element; empty titles require explicit --group",
            "update preserves ID and unknown XML; name/group change only with explicit --name/--group; refs refresh the locator and red-border screenshot in the background without activating the tab/window; omitted locator mode preserves the existing mode",
            "mutations save, reload the open editor, read back and save again; errors retain the phase receipt and applied state; never blindly repeat a partially applied create",
            "search reads the last saved Web selector store without saving; warns if the editor has unsaved changes; --details includes locator XML; no operation returns an element snapshot"
        ]);
    }
    if actual == ["web", "selector"] {
        data["result_notes"] = json!([
            "captures the bound tab in the background without activating its tab/window or restoring a minimized window; capture errors never fall back to foreground capture",
            "single elements retain 32 CSS pixels of context padding; similar elements use a full-page screenshot; temporary red borders, scroll and styles are restored after success or failure"
        ]);
    }
    if matches!(
        actual.as_slice(),
        ["web", "snapshot"] | ["win32", "snapshot"]
    ) {
        data["result_notes"] = json!([
            "snapshot defaults to AccTree text even in pipes: --snapshot-view acctree/tree/compact/table/jsonl selects AccTree, connected tree, compact hierarchy, table or parseable JSON Lines; web also supports raw backend text",
            "--json/--format json or pretty explicitly requests the complete structured capture; snapshot display options affect presentation only",
            "only explicit snapshot commands capture and return element trees; actions return their own result without a followup snapshot"
        ]);
    }
    if actual == ["web", "snapshot"] {
        data["snapshot_notes"] = json!([
            "default overview collapses iframe documents and deep regions, limits names/properties to 240 characters and output to 10000 characters",
            "--frame fN, --root ref, --snapshot ID and nonzero --offset reuse the captured snapshot without traversing or renumbering DOM",
            "frame and root must come from the same page capture; stale versions or navigated documents fail instead of silently refreshing; browser actions invalidate the cached view",
            "--full expands the selected scope and removes default text/character limits; --max-chars sets an explicit budget; --json and --output retain the full original capture",
            "--filter/--role search the complete selected subtree including iframe contents before applying the display budget; reuse the same --snapshot ID, scope, filters and style when paging",
            "capture still reads all accessible frames; the overview reduces Agent output, not frame collection work"
        ]);
    }
    if actual == ["info"] {
        data["result_notes"] = json!([
            "cli.version is xbot-cli itself; client.version is the observed running ShadowBot client",
            "running process executable product version is preferred; installation directory fallback is labeled",
            "multiple running installations or inaccessible process paths leave aggregate client identity unknown",
            "shell_cli.backend is the selected backend, possibly overridden; it does not identify the running client",
            "account is read from shell-cli auth current: ok/logged_in, user_id (string), user_name, display_name, account_type and is_enterprise; logged-out identity fields are null, query failure has ok=false/error",
            "partial=true preserves available information when detection or a channel fails; inspect each channel ok/error",
            "MCP provider is discovered independently of the client version; no application is opened or modified"
        ]);
    }
    if actual.starts_with(&["python", "package"]) {
        data["backend_notes"] = json!({
            "legacy":"python_pip with operation and package_name/version objects",
            "copilot":"xbot-bash python package list/install/uninstall",
            "scope":"current Studio app workspace, not the system Python or a single flow",
            "packages":"distribution name or NAME==VERSION for install; bare name for uninstall; max 50 distinct normalized names",
            "timeout":"MCP wait only; does not cancel pip; do not replay mutations on timeout or disconnect",
            "dry_run":"offline syntax and action preview; package existence, version compatibility and current app are not checked"
        });
    }
    if path.is_empty() {
        data["contract"] = json!({
            "success": "stdout; auto uses terminal text or non-terminal JSON; exit 0",
            "error": "stderr in selected result format; semantic non-zero exit",
            "help": "bare command and groups show concise text help, exit 0; --help or help <path> show details; --json requests compact structured help; missing leaf arguments fail",
            "formats": ["auto", "text", "json", "pretty"],
            "discovery": "help is text even in pipes unless a JSON format is explicit; schema defaults to JSON",
            "exit_codes": {"0":"success","1":"operation","2":"validation","3":"authentication","4":"network","5":"conflict","6":"internal_or_protocol","10":"confirmation"},
            "dry_run": "local input validation and action preview only; runtime context, permissions and backend acceptance are not verified",
            "expect_app": "assert the current application before Studio commands; dry-run does not verify this runtime condition",
            "routing": {
                "default_application_backend": "shell-cli",
                "default_flow_backend": "studio-mcp",
                "mcp_backends": ["legacy", "copilot"],
                "flow_parameter_write_backend": "auto",
                "flow_parameter_write_backends": {"legacy":"local-metadata+studio-reload","copilot":"native-mcp"},
                "mcp_mode_environment": "XBOT_MCP_MODE=auto|legacy|copilot",
                "mutation_protocol_fallback": false,
                "platform_requires_explicit_command": true,
                "automatic_platform_fallback": false,
            },
        });
    }
    Ok((data, vec![]))
}

fn command_summaries(command: &Command) -> Vec<Value> {
    command
        .get_subcommands()
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .map(|c| {
            json!({
                "name": c.get_name(),
                "about": c.get_about().map(ToString::to_string),
                "aliases": c.get_all_aliases().collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn command_args(root: &Command, command: &Command) -> Vec<Value> {
    let mut args: Vec<Value> = root
        .get_arguments()
        .filter(|a| a.is_global_set() && !a.is_hide_set())
        .map(arg_json)
        .collect();
    let mut names: Vec<String> = args
        .iter()
        .filter_map(|a| a["name"].as_str().map(str::to_owned))
        .collect();
    for arg in command.get_arguments().filter(|a| !a.is_hide_set()) {
        let name = arg.get_id().as_str().to_string();
        if !names.contains(&name) {
            names.push(name);
            args.push(arg_json(arg));
        }
    }
    args
}

fn value_type(arg: &Arg) -> &'static str {
    let id = arg.get_value_parser().type_id();
    if id == TypeId::of::<bool>() {
        "boolean"
    } else if [
        TypeId::of::<u64>(),
        TypeId::of::<u32>(),
        TypeId::of::<u16>(),
        TypeId::of::<u8>(),
        TypeId::of::<usize>(),
        TypeId::of::<i64>(),
        TypeId::of::<i32>(),
        TypeId::of::<i16>(),
        TypeId::of::<i8>(),
        TypeId::of::<isize>(),
    ]
    .iter()
    .any(|expected| id == *expected)
    {
        "integer"
    } else if [TypeId::of::<f32>(), TypeId::of::<f64>()]
        .iter()
        .any(|expected| id == *expected)
    {
        "number"
    } else if id == TypeId::of::<std::path::PathBuf>() {
        "path"
    } else {
        "string"
    }
}

fn arg_json(arg: &Arg) -> Value {
    let value_names: Vec<String> = arg
        .get_value_names()
        .map(|names| names.iter().map(ToString::to_string).collect())
        .unwrap_or_default();
    let defaults: Vec<String> = arg
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    let choices: Vec<String> = arg
        .get_possible_values()
        .iter()
        .map(|v| v.get_name().to_string())
        .collect();
    let arity = arg.get_num_args().map(|n| {
        json!({
            "min": n.min_values(),
            "max": if n.max_values() == usize::MAX { None } else { Some(n.max_values()) },
        })
    });
    json!({
        "name": arg.get_id().as_str(),
        "long": arg.get_long(),
        "short": arg.get_short().map(|c| c.to_string()),
        "aliases": arg.get_all_aliases().unwrap_or_default(),
        "positional": arg.is_positional(),
        "position": arg.get_index(),
        "action": format!("{:?}", arg.get_action()),
        "value_type": value_type(arg),
        "minimum": match arg.get_id().as_str() { "timeout" | "limit" | "page" | "page_size" => Some(1), "offset" => Some(0), _ => None },
        "maximum": if arg.get_id().as_str() == "timeout" { Some(crate::cli::grammar::MAX_TIMEOUT_SECS) } else { None },
        "arity": arity,
        "required": arg.is_required_set(),
        "global": arg.is_global_set(),
        "value_names": value_names,
        "defaults": defaults,
        "choices": choices,
        "help": arg.get_help().map(ToString::to_string),
    })
}

fn json_input(schema: Value) -> Value {
    json!({"encoding": ["literal_json", "@file", "stdin:-"], "schema": schema})
}

fn nonempty_text() -> Value {
    json!({"type":"string", "minLength":1, "pattern":"\\S"})
}

fn array_shape(items: Value, min_items: usize) -> Value {
    json!({"type":"array", "minItems":min_items, "items":items})
}

fn parameter_operations_shape() -> Value {
    array_shape(
        json!({
            "type":"object", "additionalProperties":false, "required":["op","name"],
            "properties":{
                "op":{"enum":["upsert","remove"]}, "name":nonempty_text(),
                "direction":{}, "type":{}, "kind":{"enum":["Text","Expression"]},
                "value":{"type":"string"}, "description":{"type":"string"}
            },
            "if":{"properties":{"op":{"const":"upsert"}}},
            "then":{"required":["direction","type"], "properties":{
                "direction":{"enum":["In","Out"]},
                "type":{"type":"string","minLength":1,"not":{"const":"password"}}
            }},
            "else":{"additionalProperties":false,"properties":{"op":{"const":"remove"},"name":nonempty_text()}}
        }),
        1,
    )
}

fn visual_blocks_shape() -> Value {
    array_shape(
        json!({
            "type":"object", "additionalProperties":false,
            "required":["prototype_name","comment"],
            "properties":{"prototype_name":nonempty_text(),"comment":nonempty_text()}
        }),
        1,
    )
}

fn visual_fills_shape() -> Value {
    array_shape(
        json!({
            "type":"object", "additionalProperties":false, "required":["block_id"],
            "properties":{
                "block_id":nonempty_text(), "inputs":{"type":"object"},
                "outputs":{"type":"object", "additionalProperties":nonempty_text()}
            }
        }),
        0,
    )
}

fn visual_groups_shape() -> Value {
    array_shape(
        json!({
            "type":"object", "additionalProperties":false,
            "required":["block_id","input","columns"],
            "properties":{
                "block_id":nonempty_text(), "input":nonempty_text(), "fixed":{"type":"object"},
                "columns":{"type":"object","minProperties":1,"additionalProperties":array_shape(json!({}),1)}
            }
        }),
        0,
    )
}

fn input_shapes(path: &[&str]) -> Value {
    match path {
        ["oapi", "api", "call"] => json!({
            "body":json_input(json!({"type":"object"})),
            "query":json_input(json!({"type":"object","additionalProperties":{"type":["string","number","boolean","null"]}})),
            "path":json_input(json!({"type":"object","additionalProperties":{"type":"string","minLength":1}})),
            "file":{"encoding":["file_path"],"endpoint":"file.upload"},
            "constraints":["at most one parameter can read stdin", "GET parameters use query", "required top-level fields and documented path parameters are validated offline"]
        }),
        ["flow", "params", "set"] => json!({"operations": {
            "encoding":["literal_json","@file","stdin:-"],
            "schema":{"oneOf":[parameter_operations_shape(), {
                "type":"object", "additionalProperties":false, "required":["operations"],
                "properties":{"operations":parameter_operations_shape()}
            }]},
            "constraints":[
                "type is an exact installed-client type ID; discover with flow params types",
                "client types are checked at execution, not in offline dry-run; 6.4 Main Flow In allows only int/float/str/bool/file",
                "legacy: validates whole batch, saves existing edits if needed, writes parameters only, reloads once and verifies readback; no-op does not write/reload",
                "copilot: native parameter set/remove; omitted existing fields are preserved; new expression defaults follow native client (None)",
                "copilot: consecutive distinct-name upserts are batched; mixed set/remove is sequential without a cross-command transaction; failures retain completed_count/results",
                "does not sync or close the editor; saves/readback are not runtime verification; failures can have a partial or unknown outcome",
                "remove accepts only op and name; computed Out omits value"
            ],
            "examples":[
                [{"op":"upsert","name":"text","direction":"In","type":"str","value":"hello"}],
                [{"op":"upsert","name":"items","direction":"In","type":"list","value":"[]","kind":"Expression"}],
                [{"op":"upsert","name":"page","direction":"In","type":"xbot._web.browser.WebBrowser"}],
                [{"op":"remove","name":"old_parameter"}]
            ]
        }}),
        ["flow", "visual", "fill"] => {
            let mut fills = visual_fills_shape();
            fills["minItems"] = json!(1);
            json!({"fills":{
                "encoding":["literal_json","@file","stdin:-"],
                "schema":{"oneOf":[fills, {
                    "type":"object", "additionalProperties":false,
                    "properties":{"fills":visual_fills_shape(),"group_fills":visual_groups_shape()},
                    "anyOf":[{"required":["fills"],"properties":{"fills":{"minItems":1}}},{"required":["group_fills"],"properties":{"group_fills":{"minItems":1}}}]
                }]},
                "constraints":["fills.block_id values must be unique", "group_fills block_id/input pairs must be unique", "all columns in a group must have the same nonzero length"],
                "examples":[[{"block_id":"<actual-block-id>","inputs":{"snippet":"print('hi')"}}]]
            }})
        }
        ["flow", "visual", "edit"] => {
            json!({"file": {"encoding":["file_path", "stdin:-"], "schema":{"oneOf":[
                visual_blocks_shape(),
                {"type":"object", "additionalProperties":false,"required":["op","block_index","blocks"], "properties":{"op":{"const":"insert"},"blocks":visual_blocks_shape(),"block_index":{"type":"integer","minimum":-1}}},
                {"type":"object", "additionalProperties":false,"required":["op","block_ids"], "properties":{"op":{"const":"remove"},"block_ids":array_shape(nonempty_text(),1)}}
            ]},"examples":[{"op":"insert","block_index":-1,"blocks":[{"prototype_name":"programing.snippet","comment":"print greeting"}]}, {"op":"remove","block_ids":["<actual-block-id>"]}]}})
        }
        ["flow", "code" | "source", "write"] => {
            json!({"file":{"encoding":["file_path", "stdin:-"],"content_type":"text/x-python"}})
        }
        ["flow", "code" | "source", "edit"] => {
            json!({"old":{"encoding":["literal_text", "@file", "stdin:-"]},"new":{"encoding":["literal_text", "@file", "stdin:-"]}})
        }
        ["task", "run"] => {
            json!({"inputs_json":json_input(json!({"type":"object"})),"inputs":{"encoding":"repeated --input KEY=VALUE", "value":"JSON value if valid JSON, otherwise string", "precedence":"inputs_json overrides repeated input keys"}})
        }
        ["web", "act"] => json!({"args_json":json_input(json!({"type":"object"}))}),
        ["tool", _, "call"] => {
            json!({"args_json":json_input(json!({"type":"object"})), "backend_fields":"Fetch the selected tool schema; fields depend on tool and installed client version"})
        }
        _ => json!({}),
    }
}

fn dynamic_schema_hint(path: &[&str]) -> Option<&'static str> {
    match path {
        ["oapi", "api", "call"] => Some("xbot-cli oapi api schema <endpoint>"),
        ["tool", "studio", ..] => Some("xbot-cli tool studio schema <tool>"),
        ["tool", "browser", ..] => Some("xbot-cli tool browser schema <tool>"),
        ["web", "act" | "click" | "dblclick" | "fill" | "type" | "press" | "hover" | "select" | "check"
        | "uncheck" | "goto" | "reload" | "go-back" | "go-forward" | "close"] => {
            Some("xbot-cli tool browser schema web_action")
        }
        ["web", "screenshot"] => Some("xbot-cli tool browser schema web_screenshot"),
        ["flow", "params", "set"] => Some("xbot-cli flow params types --json"),
        ["flow", "visual", "edit"] => Some("xbot-cli tool studio schema flow.edit_blocks"),
        ["flow", "visual", "fill"] => Some("xbot-cli tool studio schema flow.fill_blocks"),
        _ => None,
    }
}

fn examples(command: &Command, path: &[&str]) -> Vec<String> {
    if let Some(help) = command.get_after_help() {
        return vec![help.to_string()];
    }
    let examples: &[&str] = match path {
        ["skills", ..] | ["install"] => super::help::examples(path),
        ["selector", "create"] => &["xbot-cli selector create e15 --name 创建预约 --group 业务按钮 --browser edge"],
        ["selector", "update"] => &["xbot-cli selector update 创建预约 e15 --locator-mode xpath --browser edge", "xbot-cli selector update <元素ID> --name 新名称 --group 业务按钮"],
        ["selector", "delete"] => &["xbot-cli selector delete 测试元素 --group 测试分组"],
        ["selector", "search"] => &["xbot-cli selector search 预约 --group 业务按钮", "xbot-cli selector search --id <元素ID> --details --json"],
        ["python", "package", "list"] => &["xbot-cli python package list --json"],
        ["python", "package", "install"] => &[
            "xbot-cli python package install openpyxl requests --expect-app <app-id> --dry-run --json",
            "xbot-cli python package install openpyxl --expect-app <app-id> --json",
        ],
        ["python", "package", "uninstall"] => &["xbot-cli python package uninstall openpyxl --expect-app <app-id> --json"],
        ["info"] => &["xbot-cli info", "xbot-cli info --json"],
        ["app", "exit"] => &[
            "xbot-cli app exit --expect-app <app-id> --dry-run --json",
            "xbot-cli app exit --expect-app <app-id> --json",
        ],
        ["activity", "list"] => &[
            "xbot-cli activity list --page 2 --page-size 20 --json",
            "xbot-cli activity list --all --json",
        ],
        ["activity", "open"] => &["xbot-cli activity open <activity-id> --json"],
        ["activity", "exit"] => &[
            "xbot-cli activity exit --expect-app <activity-id> --dry-run --json",
            "xbot-cli activity exit --expect-app <activity-id> --json",
        ],
        ["win32", "screenshot"] => &[
            "xbot-cli win32 screenshot --hwnd <HWND> --pid <PID> --output window.png",
            "xbot-cli win32 screenshot --hwnd <HWND> --pid <PID> --image-format jpeg --quality 85 --output window.jpg",
        ],
        ["web", "browser", "list"] => &[
            "xbot-cli web browser list --json",
            "xbot-cli web browser list --all --json",
        ],
        ["web", "open"] => &[
            "xbot-cli web open example.com",
            "xbot-cli web open https://example.com --browser edge",
        ],
        ["web", "active"] => &["xbot-cli web active", "xbot-cli web active --browser edge"],
        ["web", "snapshot"] => &[
            "xbot-cli web snapshot",
            "xbot-cli web snapshot --output page.txt",
            "xbot-cli web snapshot --browser ziniaobrowser",
        ],
        ["web", "screenshot"] => &[
            "xbot-cli web screenshot --output page.png",
            "xbot-cli web screenshot --output page.jpg --image-format jpeg --quality 80",
        ],
        ["web", "selector"] => &[
            "xbot-cli web selector e5 --name 查询按钮 --output query.json",
            "xbot-cli web selector e8 e12 --name 预约按钮组 --locator-mode xpath --output reserve.json",
        ],
        ["web", "click"] => &[
            "xbot-cli web click e5",
            "xbot-cli web click e5 --button right",
        ],
        ["web", "fill"] => &["xbot-cli web fill e4 \"hello\""],
        ["web", "press"] => &[
            "xbot-cli web press Enter",
            "xbot-cli web press Control+A --ref e4",
        ],
        ["web", "select"] => &["xbot-cli web select e9 blue"],
        ["web", "goto"] => &["xbot-cli web goto https://example.com/page"],
        ["flow", "check"] => &["xbot-cli flow check main --expect-app <app-id>"],
        ["flow", "wait"] => &["xbot-cli flow wait <run-id> --timeout 600"],
        ["flow", "get"] => &[
            "xbot-cli flow get main --offset 1 --limit 200",
            "xbot-cli flow get main --block-nos '10:20,25'",
        ],
        ["flow", "code", "write"] => {
            &["xbot-cli flow code write main --file main.py --expect-app <app-id>"]
        }
        ["flow", "code", "edit"] => {
            &["xbot-cli flow code edit main --old @before.txt --new @after.txt"]
        }
        ["flow", "params", "set"] => &["xbot-cli flow params set main --operations @params.json"],
        ["flow", "params", "types"] => &["xbot-cli flow params types --json"],
        ["flow", "visual", "edit"] => &["xbot-cli flow visual edit main --file ops.json"],
        ["flow", "visual", "fill"] => &["xbot-cli flow visual fill main --fills @fills.json"],
        ["flow", "visual", "enable"] => &["xbot-cli flow visual enable <block-id> --flow main"],
        ["flow", "visual", "disable"] => &["xbot-cli flow visual disable <block-id> --flow main"],
        ["task", "run"] => &["xbot-cli task run <app-id> --inputs-json @inputs.json"],
        ["task", "status"] => &["xbot-cli task status <task-id>"],
        ["task", "logs"] => &["xbot-cli task logs <task-id>"],
        ["tool", "studio", "call"] => &["xbot-cli tool studio call app.get_info '{}'"],
        ["tool", "browser", "call"] => &["xbot-cli tool browser call web_get_active '{}'"],
        _ => &[],
    };
    examples.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{value_parser, ArgAction};

    fn fixture() -> Command {
        Command::new("xbot-cli")
            .arg(
                Arg::new("dry_run")
                    .long("dry-run")
                    .global(true)
                    .action(ArgAction::SetTrue),
            )
            .subcommand(
                Command::new("flow")
                    .subcommand(
                        Command::new("code").subcommand(
                            Command::new("edit")
                                .alias("replace")
                                .arg(Arg::new("flow_id").index(1))
                                .arg(Arg::new("old").long("old").required(true)),
                        ),
                    )
                    .subcommand(
                        Command::new("wait")
                            .arg(Arg::new("run_id").required(true))
                            .arg(
                                Arg::new("timeout")
                                    .long("timeout")
                                    .value_parser(value_parser!(u64))
                                    .default_value("600"),
                            ),
                    )
                    .subcommand(Command::new("visual").subcommand(
                        Command::new("toggle").arg(Arg::new("args").required(true).num_args(2..)),
                    )),
            )
            .subcommand(
                Command::new("tool")
                    .subcommand(Command::new("studio").subcommand(Command::new("call"))),
            )
            .subcommand(Command::new("code").hide(true))
    }

    fn inspect(path: &[&str]) -> Value {
        cmd_schema(
            &fixture(),
            &path.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
        .unwrap()
        .0
    }

    #[test]
    fn schema_resolves_canonical_and_compatibility_paths() {
        assert_eq!(inspect(&["code", "edit"])["name"], "flow code edit");
        assert_eq!(
            inspect(&["flow", "code", "replace"])["name"],
            "flow code edit"
        );
        assert_eq!(inspect(&["mcp", "call"])["name"], "tool studio call");
        assert!(inspect(&[])["commands"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["name"] != "code"));
    }

    #[test]
    fn schema_reports_built_arity_positions_types_and_globals_once() {
        let wait = inspect(&["flow", "wait"]);
        let args = wait["args"].as_array().unwrap();
        assert_eq!(args.iter().filter(|a| a["name"] == "dry_run").count(), 1);
        let timeout = args.iter().find(|a| a["name"] == "timeout").unwrap();
        assert_eq!(timeout["value_type"], "integer");
        assert_eq!(timeout["arity"], json!({"min":1,"max":1}));
        let run_id = args.iter().find(|a| a["name"] == "run_id").unwrap();
        assert_eq!(run_id["position"], 1);
        let toggle = inspect(&["flow", "visual", "toggle"]);
        let positional = toggle["args"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["name"] == "args")
            .unwrap();
        assert_eq!(positional["arity"], json!({"min":2,"max":null}));
    }

    #[test]
    fn semantics_distinguish_read_execution_and_confirmation() {
        let check = command_metadata(&["flow", "check"]);
        assert_eq!(check.effects, &["read"]);
        assert!(check.requires_studio);
        assert!(!check.supports_dry_run);
        assert_eq!(command_metadata(&["flow", "verify"]).effects, &["execute"]);
        assert_eq!(command_metadata(&["app", "publish"]).confirmation, "always");
        assert_eq!(
            command_metadata(&["app", "open"]).confirmation,
            "when_force"
        );
        assert!(!command_metadata(&["task", "run"]).requires_studio);
        assert!(command_metadata(&["code", "edit"]).requires_studio);
    }

    #[test]
    fn structured_payloads_expose_shape_and_dynamic_schema() {
        assert_eq!(
            input_shapes(&["task", "run"])["inputs_json"]["schema"]["type"],
            "object"
        );
        assert_eq!(
            input_shapes(&["flow", "params", "set"])["operations"]["schema"]["oneOf"][0]["items"]
                ["type"],
            "object"
        );
        let raw = inspect(&["tool", "studio", "call"]);
        assert_eq!(
            raw["dynamic_schema_hint"],
            "xbot-cli tool studio schema <tool>"
        );
        assert_eq!(raw["effects"], json!(["tool_defined"]));
    }

    #[test]
    fn every_leaf_command_has_reviewed_semantics() {
        use clap::CommandFactory;

        fn leaves(command: &Command, prefix: &mut Vec<String>, output: &mut Vec<Vec<String>>) {
            for child in command.get_subcommands().filter(|c| c.get_name() != "help") {
                prefix.push(child.get_name().to_owned());
                if child.has_subcommands() {
                    leaves(child, prefix, output);
                } else {
                    output.push(prefix.clone());
                }
                prefix.pop();
            }
        }

        let mut paths = Vec::new();
        leaves(
            &crate::cli::grammar::Cli::command(),
            &mut Vec::new(),
            &mut paths,
        );
        for path in &paths {
            let refs = path.iter().map(String::as_str).collect::<Vec<_>>();
            let metadata = command_metadata(&refs);
            assert_ne!(metadata.context, "unknown", "未审查的命令: {path:?}");
            assert!(!metadata.effects.is_empty(), "缺少 effects: {path:?}");
        }
        assert_eq!(
            command_metadata(&["future", "write"]).confirmation,
            "review_required"
        );
        assert_eq!(paths.len(), 181, "新增或删除叶子命令时，必须逐项复核 schema 的 effects/context/confirmation；当前路径: {paths:?}");
    }

    #[test]
    fn documented_payload_examples_pass_the_actual_input_validators() {
        let params = input_shapes(&["flow", "params", "set"]);
        for example in params["operations"]["examples"].as_array().unwrap() {
            crate::cli::input::normalize_parameters(example.clone()).unwrap();
        }
        let edits = input_shapes(&["flow", "visual", "edit"]);
        for example in edits["file"]["examples"].as_array().unwrap() {
            crate::cli::input::normalize_visual_edit(example.clone()).unwrap();
        }
        let fills = input_shapes(&["flow", "visual", "fill"]);
        for example in fills["fills"]["examples"].as_array().unwrap() {
            crate::cli::input::normalize_visual_fill(example.clone()).unwrap();
        }
    }
}
