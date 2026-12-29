//! Prepare inputs once, then either describe or execute that same operation.
//! Preview is deliberately offline: application state is checked only on execution.
use serde_json::{json, Value};

use crate::cli::grammar::*;
use crate::cli::{dispatch, input};
use crate::runtime::CmdOut;
use crate::runtime::{self, BackendError, Res};
use crate::studio::{app, extras, flow};
use crate::web;

enum Operation {
    Selector(crate::selector::PreparedSelector),
    PythonPackage(crate::studio::python::PreparedPackage),
    Command(Group),
    Platform(crate::oapi::PreparedPlatform),
    TaskRun {
        app_id: String,
        inputs: Value,
        no_wait: bool,
        timeout: u64,
    },
    Parameters {
        flow_id: Option<String>,
        payload: Value,
    },
    CodeWrite {
        flow_id: Option<String>,
        content: String,
    },
    CodeEdit {
        flow_id: Option<String>,
        old: String,
        new: String,
        replace_all: bool,
    },
    SourceWrite {
        flow_id: Option<String>,
        content: String,
    },
    SourceEdit {
        flow_id: Option<String>,
        old: String,
        new: String,
        replace_all: bool,
    },
    VisualEdit {
        flow_id: Option<String>,
        payload: Value,
    },
    VisualFill {
        flow_id: Option<String>,
        payload: Value,
    },
    BrowserAct(Value),
    Web(web::PreparedWeb),
    Win32(crate::win32::actions::PreparedAction),
    Win32Screenshot(crate::win32::screenshot::PreparedScreenshot),
    ToolCall {
        browser: bool,
        tool: String,
        args: Value,
        timeout: u64,
    },
}

pub struct PreparedCommand {
    operation: Operation,
    preview: Option<Value>,
    pub confirmation_required: bool,
}

impl PreparedCommand {
    pub fn preview(&self, expected_app: Option<&str>) -> Res<CmdOut> {
        let mut data = self.preview.clone().ok_or_else(|| {
            BackendError::new("BAD_ARGS", "此命令不产生可预览的操作，无需 --dry-run")
        })?;
        // Execution inspects the destination itself. Only compute a separate plan for dry runs.
        if let Operation::Command(
            Group::Install { options, .. }
            | Group::Skills(SkillsSub::Install(options) | SkillsSub::Update(options)),
        ) = &self.operation
        {
            data["plan"] = crate::studio::guide::preview_skills(options.global, options.force)?;
        }
        data["dry_run"] = json!(true);
        data["validation"] = json!({"input": "validated", "runtime": "not_checked"});
        data["confirmation_required"] = json!(self.confirmation_required);
        if let Some(id) = expected_app {
            data["expected_app_id"] = json!(id);
        }
        Ok((data, vec![]))
    }

    pub fn confirmation_error(&self) -> BackendError {
        let preview = self.preview.as_ref();
        BackendError::new("CONFIRMATION_REQUIRED", "此操作需要明确确认")
            .with_data(json!({
                "action": preview.and_then(|p| p.get("action")),
                "target": preview.and_then(|p| p.get("target")),
            }))
            .with_hint("先使用 --dry-run 检查目标和影响；取得明确同意后追加 --yes")
    }

    pub fn execute(self) -> Res<CmdOut> {
        match self.operation {
            Operation::Selector(command) => command.execute(),
            Operation::Win32Screenshot(command) => command.execute(),
            Operation::PythonPackage(command) => command.execute(),
            Operation::Platform(command) => command.execute(),
            Operation::Command(group) => dispatch::execute(group),
            Operation::TaskRun {
                app_id,
                inputs,
                no_wait,
                timeout,
            } => app::app_run_prepared(&app_id, inputs, no_wait, timeout),
            Operation::Parameters { flow_id, payload } => {
                flow::flow_params_set_prepared(flow_id.as_deref(), payload)
            }
            Operation::CodeWrite { flow_id, content } => {
                extras::code_write_prepared(flow_id.as_deref(), &content)
            }
            Operation::CodeEdit {
                flow_id,
                old,
                new,
                replace_all,
            } => extras::code_edit_prepared(flow_id.as_deref(), &old, &new, replace_all),
            Operation::SourceWrite { flow_id, content } => {
                crate::studio::flow_source::write(flow_id.as_deref(), &content)
            }
            Operation::SourceEdit {
                flow_id,
                old,
                new,
                replace_all,
            } => crate::studio::flow_source::edit(flow_id.as_deref(), &old, &new, replace_all),
            Operation::VisualEdit { flow_id, payload } => {
                flow::flow_blocks_set_prepared(flow_id.as_deref(), payload)
            }
            Operation::VisualFill { flow_id, payload } => {
                flow::flow_fill_prepared(flow_id.as_deref(), payload)
            }
            Operation::BrowserAct(args) => extras::browser_act_prepared(args),
            Operation::Web(command) => command.execute(),
            Operation::Win32(command) => command.execute(),
            Operation::ToolCall {
                browser,
                tool,
                args,
                timeout,
            } => {
                if browser {
                    extras::browser_call_prepared(&tool, args, timeout)
                } else {
                    Ok((runtime::mcp(&tool, args, timeout)?, vec![]))
                }
            }
        }
    }
}

fn planned(
    action: &'static str,
    target: Value,
    arguments: Value,
    operation: Operation,
) -> PreparedCommand {
    PreparedCommand {
        operation,
        preview: Some(json!({"action": action, "target": target, "arguments": arguments})),
        confirmation_required: false,
    }
}

fn flow_target(flow_id: &Option<String>) -> Res<Value> {
    if flow_id.as_ref().is_some_and(|id| id.trim().is_empty()) {
        return Err(BackendError::new("BAD_INPUT", "flow_id 不能为空"));
    }
    Ok(
        json!({"flow_id": flow_id, "resolution": if flow_id.is_some() {"explicit_at_execution"} else {"current_at_execution"}}),
    )
}

fn nonempty(value: &str, name: &str) -> Res<()> {
    if value.trim().is_empty() {
        return Err(BackendError::new("BAD_INPUT", format!("{name} 不能为空")));
    }
    Ok(())
}

fn project_target(id: &str) -> Res<Value> {
    if !runtime::is_app_id(id) {
        return Err(BackendError::new(
            "BAD_APP_ID",
            "工程 ID 应为 8-4-4-4-12 格式的 ASCII 字母和数字",
        ));
    }
    Ok(json!({"app_id": id}))
}

fn app_target(id: &str) -> Res<Value> {
    if !runtime::is_uuid(id) {
        return Err(BackendError::new("BAD_APP_ID", "app_id 必须是 UUID"));
    }
    Ok(json!({"app_id": id}))
}

fn tool_call(
    browser: bool,
    tool: String,
    raw: Option<String>,
    timeout: u64,
) -> Res<PreparedCommand> {
    nonempty(&tool, "tool")?;
    let args = input::browser_args(raw.as_deref())?;
    Ok(planned(
        if browser {
            "tool.browser.call"
        } else {
            "tool.studio.call"
        },
        json!({"tool": tool}),
        args.clone(),
        Operation::ToolCall {
            browser,
            tool,
            args,
            timeout,
        },
    ))
}

pub fn prepare(group: Group) -> Res<PreparedCommand> {
    // Compatibility routes immediately join the same preparation path.
    let group = match group {
        Group::Flow(FlowSub::Code(sub)) => Group::Code(sub),
        Group::Flow(FlowSub::Visual(sub)) => Group::Visual(sub),
        Group::Task(sub) => dispatch::task_as_app(sub),
        other => other,
    };
    match group {
        Group::Selector(sub) => {
            let command = crate::selector::prepare(sub)?;
            Ok(PreparedCommand {
                preview: Some(command.preview()),
                confirmation_required: false,
                operation: Operation::Selector(command),
            })
        }
        Group::Python(PythonSub::Package(sub)) => {
            let command = crate::studio::python::prepare(sub)?;
            let preview = command.preview();
            Ok(PreparedCommand {
                operation: Operation::PythonPackage(command),
                preview,
                confirmation_required: false,
            })
        }
        Group::Flow(FlowSub::Source(FlowSourceSub::Write { flow_id, file })) => {
            let content = runtime::read_file_or_stdin(&file)?;
            Ok(planned(
                "flow.source.write",
                flow_target(&flow_id)?,
                json!({"content":content}),
                Operation::SourceWrite { flow_id, content },
            ))
        }
        Group::Flow(FlowSub::Source(FlowSourceSub::Edit {
            flow_id,
            old,
            new,
            replace_all,
        })) => {
            if old == "-" && new == "-" {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "--old 和 --new 不能同时读取 stdin",
                ));
            }
            let old = runtime::text_arg(&old)?;
            let new = runtime::text_arg(&new)?;
            if old.is_empty() || old == new {
                return Err(BackendError::new("BAD_INPUT", "old 必须非空且与 new 不同"));
            }
            Ok(planned(
                "flow.source.edit",
                flow_target(&flow_id)?,
                json!({"old_string":old,"new_string":new,"replace_all":replace_all}),
                Operation::SourceEdit {
                    flow_id,
                    old,
                    new,
                    replace_all,
                },
            ))
        }
        Group::Oapi(sub) => {
            let command = crate::oapi::prepare(sub)?;
            let preview = command.preview();
            let confirmation_required = command.confirmation_required();
            Ok(PreparedCommand {
                operation: Operation::Platform(command),
                preview,
                confirmation_required,
            })
        }
        Group::Win32(Win32Sub::Activate {
            ref hwnd,
            pid,
            ref provider,
            timeout,
        }) => {
            let hwnd = crate::win32::parse_hwnd(hwnd)?;
            Ok(planned(
                "win32.activate",
                json!({"pid":pid,"hwnd":format!("0x{hwnd:x}")}),
                json!({"timeout":timeout,"provider":provider,"discovery":"auto: x86 WXWork.exe + WeWorkWindow -> built-in WeWork adapter; shadowbot: HKLM64\\SOFTWARE\\ShadowBot x64:InstallPath -> max numeric shadowbot-* -> Native\\<target x86|x64>\\RpaBuilder.dll or Native\\x86\\misc.exe","worker":"target x86 -> SysWOW64 PowerShell; target x64 -> System32 PowerShell; built-in WeWork -> native CLI","restore":false}),
                Operation::Command(group),
            ))
        }
        Group::Win32(Win32Sub::List { ref title, .. }) => {
            crate::win32::windows::validate_title(title.as_deref())?;
            Ok(PreparedCommand {
                operation: Operation::Command(group),
                preview: None,
                confirmation_required: false,
            })
        }
        Group::Win32(Win32Sub::Snapshot { ref hwnd, .. }) => {
            crate::win32::parse_hwnd(hwnd)?;
            Ok(PreparedCommand {
                operation: Operation::Command(group),
                preview: None,
                confirmation_required: false,
            })
        }
        Group::Win32(sub @ Win32Sub::Screenshot { .. }) => {
            let command = crate::win32::screenshot::prepare(sub)?;
            let preview = Some(command.preview());
            Ok(PreparedCommand {
                operation: Operation::Win32Screenshot(command),
                preview,
                confirmation_required: false,
            })
        }
        Group::Win32(sub) => {
            let command = crate::win32::actions::prepare(sub)?;
            let preview = command.preview();
            Ok(PreparedCommand {
                operation: Operation::Win32(command),
                preview,
                confirmation_required: false,
            })
        }
        Group::App(AppSub::Run {
            app_id,
            inputs,
            inputs_json,
            no_wait,
            timeout,
        }) => {
            let inputs = input::app_inputs(&inputs, inputs_json.as_deref())?;
            Ok(planned(
                "task.run",
                app_target(&app_id)?,
                json!({"inputs": inputs, "no_wait": no_wait, "timeout": timeout}),
                Operation::TaskRun {
                    app_id,
                    inputs,
                    no_wait,
                    timeout,
                },
            ))
        }
        Group::Flow(FlowSub::Params(FlowParamsSub::Set {
            flow_id,
            operations,
        })) => {
            let payload = input::flow_parameters(&operations)?;
            Ok(planned(
                "flow.params.set",
                flow_target(&flow_id)?,
                payload.clone(),
                Operation::Parameters { flow_id, payload },
            ))
        }
        Group::Code(CodeSub::Write { flow_id, file }) => {
            let content = runtime::read_file_or_stdin(&file)?;
            Ok(planned(
                "flow.code.write",
                flow_target(&flow_id)?,
                json!({"content": content}),
                Operation::CodeWrite { flow_id, content },
            ))
        }
        Group::Code(CodeSub::Edit {
            flow_id,
            old,
            new,
            replace_all,
        }) => {
            if old == "-" && new == "-" {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "--old 和 --new 不能同时读取 stdin",
                ));
            }
            let old = runtime::text_arg(&old)?;
            let new = runtime::text_arg(&new)?;
            if old.is_empty() {
                return Err(BackendError::new("BAD_INPUT", "待替换的原文不能为空"));
            }
            Ok(planned(
                "flow.code.edit",
                flow_target(&flow_id)?,
                json!({"old_string": old, "new_string": new, "replace_all": replace_all}),
                Operation::CodeEdit {
                    flow_id,
                    old,
                    new,
                    replace_all,
                },
            ))
        }
        Group::Visual(VisualSub::Edit { flow_id, file }) => {
            let payload = input::visual_edit(&file)?;
            Ok(planned(
                "flow.visual.edit",
                flow_target(&flow_id)?,
                payload.clone(),
                Operation::VisualEdit { flow_id, payload },
            ))
        }
        Group::Visual(VisualSub::Fill { flow_id, fills }) => {
            let payload = input::visual_fill(&fills)?;
            Ok(planned(
                "flow.visual.fill",
                flow_target(&flow_id)?,
                payload.clone(),
                Operation::VisualFill { flow_id, payload },
            ))
        }
        Group::Tool(ToolChannel::Studio(ToolSub::Call {
            tool,
            args_json,
            timeout,
        })) => tool_call(false, tool, args_json, timeout),
        Group::Tool(ToolChannel::Browser(ToolSub::Call {
            tool,
            args_json,
            timeout,
        })) => tool_call(true, tool, args_json, timeout),
        Group::Browser {
            command: sub,
            browser,
        } => {
            if let Some(id) = browser.as_deref() {
                crate::web::browser::normalize_id(id)?;
            }
            if let BrowserSub::Act { args_json } = sub {
                let mut args = input::browser_args(Some(&args_json))?;
                crate::web::browser::select_argument(&mut args, browser.as_deref())?;
                return Ok(planned(
                    "web.act",
                    json!("active_page"),
                    args.clone(),
                    Operation::BrowserAct(args),
                ));
            }
            if let BrowserSub::Call {
                tool,
                args_json,
                timeout,
            } = sub
            {
                nonempty(&tool, "tool")?;
                let mut args = input::browser_args(args_json.as_deref())?;
                crate::web::browser::select_argument(&mut args, browser.as_deref())?;
                return Ok(planned(
                    "tool.browser.call",
                    json!({"tool":tool}),
                    args.clone(),
                    Operation::ToolCall {
                        browser: true,
                        tool,
                        args,
                        timeout,
                    },
                ));
            }
            if browser.is_some()
                && matches!(
                    sub,
                    BrowserSub::Browser(..) | BrowserSub::Tools { .. } | BrowserSub::Schema { .. }
                )
            {
                return Err(BackendError::new(
                    "BAD_ARGS",
                    "此发现命令不接受 --browser；请在网页操作命令中指定",
                ));
            }
            if let Some(command) = web::prepare(&sub, browser.as_deref())? {
                let preview = Some(command.preview());
                Ok(PreparedCommand {
                    operation: Operation::Web(command),
                    preview,
                    confirmation_required: false,
                })
            } else {
                Ok(PreparedCommand {
                    operation: Operation::Command(Group::Browser {
                        command: sub,
                        browser,
                    }),
                    preview: None,
                    confirmation_required: false,
                })
            }
        }
        Group::Mcp {
            action,
            args,
            timeout,
            full,
        } => {
            let required = match action.as_str() {
                "tools" => (0, 0),
                "schema" => (1, 1),
                "call" => (1, 2),
                _ => (0, 1),
            };
            if !(required.0..=required.1).contains(&args.len()) {
                return Err(BackendError::new("BAD_ARGS", "mcp 参数数量不正确")
                    .with_hint("使用 tool studio list|schema|call 查看推荐入口"));
            }
            match action.as_str() {
                "tools" => prepare(Group::Tool(ToolChannel::Studio(ToolSub::List {
                    full,
                    timeout,
                }))),
                "schema" => prepare(Group::Tool(ToolChannel::Studio(ToolSub::Schema {
                    tool: args[0].clone(),
                    timeout,
                }))),
                "call" => tool_call(false, args[0].clone(), args.get(1).cloned(), timeout),
                _ => tool_call(false, action, args.first().cloned(), timeout),
            }
        }
        group => {
            let description = describe(&group)?;
            let confirmation_required = matches!(
                &group,
                Group::App(
                    AppSub::Publish { .. }
                        | AppSub::Recycle { .. }
                        | AppSub::Open { force: true, .. }
                ) | Group::Activity(
                    ActivitySub::Open { force: true, .. }
                        | ActivitySub::Publish { .. }
                        | ActivitySub::Recycle { .. }
                )
            );
            Ok(PreparedCommand {
                operation: Operation::Command(group),
                preview: description,
                confirmation_required,
            })
        }
    }
}

fn describe(group: &Group) -> Res<Option<Value>> {
    let (action, target, args) = match group {
        Group::App(AppSub::Create { name, desc }) => {
            nonempty(name, "name")?;
            (
                "app.create",
                json!({"name": name}),
                json!({"description": desc}),
            )
        }
        Group::Activity(ActivitySub::Open {
            activity_id,
            force,
            timeout,
        }) => (
            "activity.open",
            project_target(activity_id)?,
            json!({"force": force, "timeout": timeout}),
        ),
        Group::Activity(ActivitySub::View {
            activity_id,
            timeout,
        }) => (
            "activity.view",
            app_target(activity_id)?,
            json!({"timeout": timeout}),
        ),
        Group::Activity(ActivitySub::Save) => ("activity.save", json!("current"), json!({})),
        Group::Activity(ActivitySub::Exit) => (
            "activity.exit",
            json!("current"),
            json!({"shell_args":app::STUDIO_SYNC_ARGS}),
        ),
        Group::Activity(ActivitySub::Publish {
            activity_id,
            log,
            timeout,
        }) => (
            "activity.publish",
            project_target(activity_id)?,
            json!({"log": log, "timeout": timeout, "requires_closed_editor": true, "requires_idle_studio": true}),
        ),
        Group::Activity(ActivitySub::Recycle { activity_id }) => {
            ("activity.recycle", app_target(activity_id)?, json!({}))
        }
        Group::App(AppSub::Open {
            app_id,
            force,
            timeout,
        }) => (
            "app.open",
            project_target(app_id)?,
            json!({"force": force, "timeout": timeout}),
        ),
        Group::App(AppSub::View { app_id, timeout }) => {
            ("app.view", app_target(app_id)?, json!({"timeout": timeout}))
        }
        Group::App(AppSub::Save) => ("app.save", json!("current"), json!({})),
        Group::App(AppSub::Exit) => (
            "app.exit",
            json!("current"),
            json!({"shell_args":app::STUDIO_SYNC_ARGS}),
        ),
        Group::App(AppSub::Publish {
            app_id,
            log,
            timeout,
        }) => (
            "app.publish",
            project_target(app_id)?,
            json!({"log": log, "timeout": timeout, "requires_closed_editor": true, "requires_idle_studio": true}),
        ),
        Group::App(AppSub::Recycle { app_id }) => ("app.recycle", app_target(app_id)?, json!({})),
        Group::App(AppSub::Stop { task_id, reason }) => {
            nonempty(task_id, "task_id")?;
            (
                "task.stop",
                json!({"task_id": task_id}),
                json!({"reason": reason}),
            )
        }
        Group::Flow(FlowSub::Create { name, kind }) => {
            nonempty(name, "name")?;
            (
                "flow.create",
                json!({"name": name}),
                json!({"kind": kind,
                "initialization": if kind == "code" {"activity_entry_and_parameters_if_activity"} else {"client_default"}}),
            )
        }
        Group::Flow(FlowSub::Run { flow_id, timeout }) => (
            "flow.run",
            flow_target(flow_id)?,
            json!({"timeout": timeout}),
        ),
        Group::Flow(FlowSub::Verify { flow_id, timeout }) => (
            "flow.verify",
            flow_target(flow_id)?,
            json!({"timeout": timeout}),
        ),
        Group::Flow(FlowSub::Stop) => ("flow.stop", json!("current"), json!({})),
        Group::Visual(VisualSub::Enable { flow_id, block_ids })
        | Group::Visual(VisualSub::Disable { flow_id, block_ids }) => {
            for id in block_ids {
                nonempty(id, "block_id")?;
            }
            let op = if matches!(group, Group::Visual(VisualSub::Enable { .. })) {
                "uncomment"
            } else {
                "comment"
            };
            (
                "flow.visual.toggle",
                flow_target(flow_id)?,
                json!({"op": op, "block_ids": block_ids}),
            )
        }
        Group::Visual(VisualSub::Toggle { args }) => {
            let (flow_id, op, block_ids) = dispatch::parse_visual_toggle(args)?;
            for id in &block_ids {
                nonempty(id, "block_id")?;
            }
            (
                "flow.visual.toggle",
                flow_target(&flow_id)?,
                json!({"op": op, "block_ids": block_ids}),
            )
        }
        Group::Install { skills: false, .. } => {
            return Err(BackendError::new("BAD_ARGS", "请显式指定 --skills"));
        }
        Group::Install { options, .. }
        | Group::Skills(SkillsSub::Install(options) | SkillsSub::Update(options)) => {
            let action = match group {
                Group::Skills(SkillsSub::Install(_)) => "skills.install",
                Group::Skills(SkillsSub::Update(_)) => "skills.update",
                _ => "install.skills",
            };
            (
                action,
                json!({"global": options.global}),
                json!({"skills": true, "force": options.force}),
            )
        }
        _ => return Ok(None),
    };
    Ok(Some(
        json!({"action": action, "target": target, "arguments": args}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn parsed(args: &[&str]) -> Group {
        Cli::try_parse_from(std::iter::once("xbot-cli").chain(args.iter().copied()))
            .unwrap()
            .group
            .unwrap()
    }

    #[test]
    fn legacy_and_canonical_inputs_have_identical_plans() {
        let canonical = prepare(parsed(&[
            "flow",
            "visual",
            "fill",
            "main",
            "--fills",
            r#"[{"block_id":"b","inputs":{"x":1}}]"#,
        ]))
        .unwrap()
        .preview(None)
        .unwrap()
        .0;
        let legacy = prepare(parsed(&[
            "visual",
            "fill",
            "main",
            "--fills",
            r#"[{"block_id":"b","inputs":{"x":1}}]"#,
        ]))
        .unwrap()
        .preview(None)
        .unwrap()
        .0;
        assert_eq!(canonical, legacy);
        assert_eq!(canonical["validation"]["runtime"], "not_checked");
    }

    #[test]
    fn invalid_inputs_fail_before_execution_and_preview() {
        for args in [
            vec![
                "task",
                "run",
                "11111111-1111-1111-1111-111111111111",
                "--input",
                "broken",
            ],
            vec!["flow", "params", "set", "main", "--operations", "null"],
            vec!["tool", "studio", "call", "anything", "[]"],
            vec!["mcp", "tools", "extra"],
        ] {
            assert!(prepare(parsed(&args)).is_err(), "{args:?}");
        }
    }

    #[test]
    fn confirmation_uses_target_without_echoing_command_line() {
        let plan = prepare(parsed(&[
            "app",
            "publish",
            "11111111-1111-1111-1111-111111111111",
            "--log",
            "private release note",
        ]))
        .unwrap();
        assert!(plan.confirmation_required);
        let err = plan.confirmation_error();
        assert!(!err.message.contains("private release note"));
        assert!(!err
            .data
            .unwrap()
            .to_string()
            .contains("private release note"));
    }
}
