//! Playwright-style web commands executed through ShadowBot Chrome Bridge.
//! Browser actions are never retried; only explicit snapshot commands capture trees.

pub(crate) mod bridge;
pub(crate) mod browser;
pub(crate) mod elevation;
pub(crate) mod pipe;
pub(crate) mod python_gen;
pub(crate) mod session;
pub(crate) mod snapshot;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::cli::grammar::{BrowserSub, SnapshotDisplay, WebElement, WebOptions};
use crate::runtime::CmdOut;
use crate::runtime::{self, BackendError, Res};

#[derive(Debug)]
pub struct PreparedWeb {
    command: &'static str,
    tool: &'static str,
    arguments: Value,
    timeout: u64,
    python_after: bool,
    output: Option<PathBuf>,
    display: Value,
}

impl PreparedWeb {
    pub fn preview(&self) -> Value {
        let mut effects = vec![if matches!(
            self.command,
            "web.snapshot" | "web.xpath" | "web.screenshot" | "web.selector"
        ) {
            "read"
        } else {
            "browser-action"
        }];
        // 影刀的 captureVisibleArea 会激活目标标签页后才抓取可视区域。
        if self.command == "web.screenshot" {
            effects.push("activate-tab");
        }
        if self.command == "web.selector" {
            effects.extend(["temporary-overlay", "scroll-and-restore"]);
        }
        if self.output.is_some() {
            effects.push("write-file");
        }
        json!({
            "action": self.command,
            "target": "current_browser",
            "tool": self.tool,
            "arguments": self.arguments,
            "effects": effects,
            "snapshot_after": false,
            "python_after": self.python_after,
            "output": self.output,
        })
    }

    pub fn execute(self) -> Res<CmdOut> {
        let mut arguments = self.arguments.clone();
        if !self.python_after {
            arguments["no_python"] = json!(true);
        }
        let response = runtime::mcp_browser(self.tool, arguments, self.timeout).map_err(|error| {
            if self.command == "web.fill"
                && matches!(error.code.as_str(), "MCP_TOOL_FAILED" | "WEB_BRIDGE_FAILED")
                && error.hint.is_none()
            {
                error.with_hint("先运行 xbot-cli web snapshot 查看当前页面，确认使用最新快照中可编辑元素（例如 textbox）的编号；选择器已保存不代表填写成功，不要盲目重试")
            } else {
                error
            }
        })?;
        let mut data = response_object(response);
        data["command"] = json!(self.command);
        if self.python_after {
            data["python"] = crate::web::python_gen::generate(self.command, &self.arguments, &data);
        }
        data.as_object_mut().unwrap().remove("python_locator");
        if self.command == "web.snapshot" {
            snapshot::validate_selection(&data, &self.display)?;
            data["snapshot_display"] = self.display;
            if let Some(path) = self.output {
                save_snapshot(&path, &data)?;
                data["snapshot_file"] = json!(path);
            }
        } else if self.command == "web.screenshot" {
            let bytes = decode_screenshot(&data)?;
            data["bytes"] = json!(bytes.len());
            if let Some(path) = self.output {
                save_screenshot(&path, &bytes, &data)?;
                data["screenshot_file"] = json!(path);
            }
        } else if self.command == "web.selector" {
            let path = self.output.expect("selector output validated");
            let bytes = decode_screenshot(&data["screenshot"])?;
            let image = path.with_extension("png");
            save_screenshot(&image, &bytes, &data["screenshot"])?;
            data["schema"] = json!("xbot-web-selector/1");
            data["screenshot"]["file"] = json!(image);
            let content = serde_json::to_vec_pretty(&data).expect("selector JSON");
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|e| {
                    BackendError::new(
                        "FILE_WRITE",
                        format!("{}: {e}; 截图已保存到 {}", path.display(), image.display()),
                    )
                })?;
            file.write_all(&content)
                .map_err(|e| BackendError::new("FILE_WRITE", e.to_string()))?;
            return Ok((
                json!({"command":self.command,"file":path,"screenshot_file":image,
                "name":data["name"],"locator_mode":data["locator_mode"],"count":data["count"],"sample_count":data["sample_count"],
                "screenshot_scope":data["screenshot_scope"],"borders_removed":data["borders_removed"],
                "persisted":false}),
                vec![],
            ));
        } else if self.command != "web.xpath" {
            data["applied"] = json!(true);
        }
        Ok((data, vec![]))
    }
}

fn response_object(response: Value) -> Value {
    if response.is_object() {
        response
    } else {
        json!({"result": response})
    }
}

fn nonempty(value: &str, field: &str) -> Res<()> {
    if value.trim().is_empty() {
        Err(BackendError::new("BAD_INPUT", format!("{field} 不能为空")))
    } else {
        Ok(())
    }
}

/// Parsing is local only: Request::request_url does not send an HTTP request.
fn normalize_url(input: &str) -> Res<String> {
    let invalid = || {
        BackendError::new("BAD_INPUT", "URL 无效").with_hint(
            "使用 http://、https://、about:blank 或裸域名，例如 baidu.com、localhost:8080",
        )
    };
    if input.is_empty() || input.chars().any(char::is_whitespace) || input.contains('\\') {
        return Err(invalid());
    }
    if input == "about:blank" {
        return Ok(input.into());
    }
    let explicit = input.to_ascii_lowercase().starts_with("http://")
        || input.to_ascii_lowercase().starts_with("https://");
    let candidate = if explicit {
        input.to_owned()
    } else {
        if input.contains("://") || input.starts_with(['/', '?', '#']) {
            return Err(invalid());
        }
        let authority = input.split(['/', '?', '#']).next().unwrap_or_default();
        // A colon in bare input must be a numeric port, or part of bracketed IPv6.
        // This rejects javascript:, file:, data:, mailto:, and other URI schemes.
        if !authority.starts_with('[') {
            if let Some((_, port)) = authority.split_once(':') {
                if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
                    return Err(invalid());
                }
            }
        }
        format!("https://{input}")
    };
    let parsed = url::Url::parse(&candidate).map_err(|_| invalid())?;
    let host = parsed.host_str().ok_or_else(invalid)?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || (!explicit && !host.contains('.') && host != "localhost" && !host.starts_with('['))
    {
        return Err(invalid());
    }
    Ok(parsed.to_string())
}

fn temporary_name(refid: &str) -> String {
    static NEXT_NAME: AtomicU64 = AtomicU64::new(0);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    // Names are only passed to the browser backend; no project file is created.
    format!(
        "临时元素_{}_{}_{}_{}",
        std::process::id(),
        timestamp,
        NEXT_NAME.fetch_add(1, Ordering::Relaxed),
        refid
    )
}

fn element_arguments(refid: &str, name: Option<&str>, method: &str, args: Value) -> Res<Value> {
    nonempty(refid, "元素编号")?;
    if let Some(name) = name {
        nonempty(name, "选择器名称")?;
    }
    Ok(json!({
        "target": "locator", "method": method, "refid": refid,
        "selector_name": name.map(str::to_owned).unwrap_or_else(|| temporary_name(refid)),
        "args": args,
    }))
}

fn action(command: &'static str, arguments: Value, options: &WebOptions) -> PreparedWeb {
    PreparedWeb {
        command,
        tool: "web_action",
        arguments,
        timeout: 60,
        python_after: !options.no_python,
        output: None,
        display: Value::Null,
    }
}

fn display_options(display: &SnapshotDisplay) -> Value {
    json!({"view":display.snapshot_view,"show_tag":display.show_tag,"limit":display.limit,"offset":display.offset,
        "filter":display.filter,"role":display.role,"frame":display.frame,"root":display.root,
        "snapshot":display.snapshot,"full":display.full,"max_chars":display.max_chars})
}

fn element_action(
    command: &'static str,
    element: &WebElement,
    method: &str,
    args: Value,
    options: &WebOptions,
) -> Res<PreparedWeb> {
    Ok(action(
        command,
        element_arguments(&element.refid, element.name.as_deref(), method, args)?,
        options,
    ))
}

fn output_path(output: &Option<String>) -> Res<Option<PathBuf>> {
    let Some(output) = output else {
        return Ok(None);
    };
    nonempty(output, "快照文件路径")?;
    let path = PathBuf::from(output);
    if path.exists() {
        return Err(
            BackendError::new("BAD_INPUT", format!("输出文件已存在: {}", path.display()))
                .with_hint("选择一个新文件名；不覆盖已有文件"),
        );
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(BackendError::new(
            "BAD_INPUT",
            format!("输出目录不存在: {}", parent.display()),
        )
        .with_hint("先创建目录，或使用已有目录中的新文件名"));
    }
    Ok(Some(path))
}

/// The tree is a backend-produced string; refs and full/diff content are not rewritten.
pub(crate) fn snapshot_text(snapshot: &Value) -> Option<&str> {
    snapshot
        .get("result")
        .and_then(Value::as_str)
        .or_else(|| snapshot.get("text").and_then(Value::as_str))
}

fn save_snapshot(path: &Path, data: &Value) -> Res<()> {
    let text = snapshot_text(data).ok_or_else(|| {
        BackendError::new("MCP_BAD_RESPONSE", "快照响应没有可保存的文本")
            .with_data(data.clone())
            .with_hint("快照已获取；使用 --json 检查原始结果，无需重复网页操作")
    })?;
    let fail = |error: std::io::Error| {
        BackendError::new(
            "FILE_WRITE",
            format!("无法保存快照 {}: {error}", path.display()),
        )
        .with_data(data.clone())
        .with_hint("快照已获取；检查路径和权限，使用新文件名。不要重复之前的网页操作")
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(fail)?;
    file.write_all(text.as_bytes()).map_err(fail)
}

fn decode_screenshot(data: &Value) -> Res<Vec<u8>> {
    use base64::Engine;
    let base64 = data["image_base64"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            BackendError::new("MCP_BAD_RESPONSE", "截图响应没有图像数据")
                .with_data(data.clone())
                .with_hint("截图已获取；使用 --json 检查原始结果，无需重复网页操作")
        })?;
    base64::engine::general_purpose::STANDARD
        .decode(base64)
        .map_err(|error| {
            BackendError::new(
                "MCP_BAD_RESPONSE",
                format!("截图数据不是有效 base64: {error}"),
            )
            .with_data(data.clone())
            .with_hint("截图已获取；使用 --json 检查原始结果，无需重复网页操作")
        })
}

fn save_screenshot(path: &Path, bytes: &[u8], data: &Value) -> Res<()> {
    let fail = |error: std::io::Error| {
        BackendError::new(
            "FILE_WRITE",
            format!("无法保存截图 {}: {error}", path.display()),
        )
        .with_data(data.clone())
        .with_hint("截图已获取；检查路径和权限，使用新文件名。不要重复之前的网页操作")
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(fail)?;
    file.write_all(bytes).map_err(fail)
}

pub fn prepare(sub: &BrowserSub, browser: Option<&str>) -> Res<Option<PreparedWeb>> {
    let mut prepared = match sub {
        BrowserSub::Selector {
            refs,
            name,
            locator_mode,
            output,
        } => {
            nonempty(name, "元素名称")?;
            if refs.iter().any(|r| !snapshot::valid_ref(r))
                || refs.iter().collect::<std::collections::HashSet<_>>().len() != refs.len()
            {
                return Err(BackendError::new("BAD_INPUT", "需要当前快照中不重复的 ref"));
            }
            let path = output_path(&Some(output.clone()))?.expect("output required");
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "元素采集输出必须是 .json 新文件",
                ));
            }
            output_path(&Some(
                path.with_extension("png").to_string_lossy().into_owned(),
            ))?;
            PreparedWeb {
                command: "web.selector",
                tool: "web_selector",
                arguments: json!({
                "refs":refs,"name":name,"locator_mode":locator_mode}),
                timeout: 120,
                python_after: false,
                output: Some(path),
                display: Value::Null,
            }
        }
        BrowserSub::Open { url, mode, options } => {
            let mut arguments =
                json!({"url": normalize_url(url.as_deref().unwrap_or("about:blank"))?});
            if let Some(mode) = mode {
                nonempty(mode, "浏览器模式")?;
                arguments["mode"] = json!(mode);
            }
            PreparedWeb {
                command: "web.open",
                tool: "web_create",
                arguments,
                timeout: 120,
                python_after: !options.no_python,
                output: None,
                display: Value::Null,
            }
        }
        BrowserSub::Active { options } => PreparedWeb {
            command: "web.active",
            tool: "web_get_active",
            arguments: json!({}),
            timeout: 60,
            python_after: !options.no_python,
            output: None,
            display: Value::Null,
        },
        BrowserSub::Snapshot { output, display } => PreparedWeb {
            command: "web.snapshot",
            tool: "web_snapshot",
            arguments: {
                if let Some(frame) = &display.frame {
                    if !snapshot::valid_frame(frame) {
                        return Err(BackendError::new(
                            "BAD_INPUT",
                            "--frame 必须是快照中的 iframe 编号，例如 f2",
                        ));
                    }
                }
                if let Some(root) = &display.root {
                    if !snapshot::valid_ref(root) {
                        return Err(BackendError::new(
                            "BAD_INPUT",
                            "--root 必须是快照中的元素编号，例如 e8 或 f2e8",
                        ));
                    }
                }
                json!({"snapshot_options":display_options(display)})
            },
            timeout: 60,
            python_after: false,
            output: output_path(output)?,
            display: display_options(display),
        },
        BrowserSub::Screenshot {
            output,
            image_format,
            quality,
        } => PreparedWeb {
            command: "web.screenshot",
            tool: "web_screenshot",
            arguments: json!({"format":image_format,"quality":quality}),
            timeout: 60,
            python_after: false,
            output: output_path(output)?,
            display: Value::Null,
        },
        BrowserSub::Xpath { refs } => PreparedWeb {
            command: "web.xpath",
            tool: "web_xpath",
            arguments: json!({"refs":refs}),
            timeout: 60,
            python_after: false,
            output: None,
            display: Value::Null,
        },
        BrowserSub::Click {
            element,
            button,
            options,
        } => {
            let mut prepared = element_action("web.click", element, "click", json!([]), options)?;
            prepared.arguments["kwargs"] = json!({"button": button});
            prepared
        }
        BrowserSub::Dblclick { element, options } => {
            element_action("web.dblclick", element, "dblclick", json!([]), options)?
        }
        BrowserSub::Fill {
            element,
            text,
            options,
        } => element_action("web.fill", element, "fill", json!([text]), options)?,
        BrowserSub::Type { text, options } => action(
            "web.type",
            json!({"target": "keyboard", "method": "type", "args": [text]}),
            options,
        ),
        BrowserSub::Press {
            key,
            refid,
            name,
            options,
        } => {
            nonempty(key, "按键")?;
            let arguments = match refid {
                Some(refid) => element_arguments(refid, name.as_deref(), "press", json!([key]))?,
                None => json!({"target": "keyboard", "method": "press", "args": [key]}),
            };
            action("web.press", arguments, options)
        }
        BrowserSub::Hover { element, options } => {
            element_action("web.hover", element, "hover", json!([]), options)?
        }
        BrowserSub::Check { element, options } => {
            element_action("web.check", element, "check", json!([]), options)?
        }
        BrowserSub::Uncheck { element, options } => {
            element_action("web.uncheck", element, "uncheck", json!([]), options)?
        }
        BrowserSub::Select {
            element,
            values,
            options,
        } => element_action(
            "web.select",
            element,
            "selectOption",
            json!([values]),
            options,
        )?,
        BrowserSub::Goto { url, options } => action(
            "web.goto",
            json!({"target": "page", "method": "goto", "args": [normalize_url(url)?]}),
            options,
        ),
        BrowserSub::Reload { options } => action(
            "web.reload",
            json!({"target": "page", "method": "reload", "args": []}),
            options,
        ),
        BrowserSub::GoBack { options } => action(
            "web.go-back",
            json!({"target": "page", "method": "goBack", "args": []}),
            options,
        ),
        BrowserSub::GoForward { options } => action(
            "web.go-forward",
            json!({"target": "page", "method": "goForward", "args": []}),
            options,
        ),
        BrowserSub::Close => action(
            "web.close",
            json!({"target": "page", "method": "close", "args": []}),
            &WebOptions {
                no_snapshot: true,
                no_python: false,
            },
        ),
        BrowserSub::Browser(..)
        | BrowserSub::Act { .. }
        | BrowserSub::Eval { .. }
        | BrowserSub::Tools { .. }
        | BrowserSub::Schema { .. }
        | BrowserSub::Call { .. } => return Ok(None),
    };
    crate::web::browser::select_argument(&mut prepared.arguments, browser)?;
    Ok(Some(prepared))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::grammar::{Cli, Group};
    use clap::Parser;

    #[test]
    fn selector_capture_has_explicit_modes_and_validates_before_browser_access() {
        let output =
            std::env::temp_dir().join(format!("selector-capture-test-{}.json", std::process::id()));
        let out = output.to_str().unwrap();
        let command = parse(&["selector", "e2", "--name", "创建预约", "--output", out]);
        assert_eq!(command.arguments["locator_mode"], "regular");
        assert!(!command.python_after);
        assert_eq!(command.preview()["snapshot_after"], false);
        assert!(!command.preview()["effects"]
            .as_array()
            .unwrap()
            .contains(&json!("activate-tab")));
        let command = parse(&[
            "selector",
            "e2",
            "e3",
            "--name",
            "预约组",
            "--locator-mode",
            "xpath",
            "--output",
            out,
        ]);
        assert_eq!(command.arguments["locator_mode"], "xpath");
        for refs in [vec!["e2", "e2"], vec!["//button"], vec!["fXe2"]] {
            let mut argv = vec!["xbot-cli", "web", "selector"];
            argv.extend(refs);
            argv.extend(["--name", "测试", "--output", out]);
            let cli = Cli::try_parse_from(argv).unwrap();
            let Some(Group::Browser { command, .. }) = cli.group else {
                panic!()
            };
            assert!(prepare(&command, None).is_err());
        }
    }

    fn parse(args: &[&str]) -> PreparedWeb {
        let cli = Cli::try_parse_from(["xbot-cli", "web"].into_iter().chain(args.iter().copied()))
            .unwrap();
        let Some(Group::Browser { command, browser }) = cli.group else {
            panic!("web command expected");
        };
        prepare(&command, browser.as_deref()).unwrap().unwrap()
    }

    #[test]
    fn browser_selection_applies_to_every_web_operation_and_previews_offline() {
        for args in [
            vec!["open", "--browser", "edge"],
            vec!["active", "--browser", "edge"],
            vec!["snapshot", "--browser", "edge"],
            vec!["xpath", "e4", "--browser", "edge"],
            vec!["click", "e4", "--browser", "edge"],
            vec!["fill", "e4", "hello", "--browser", "edge"],
            vec!["press", "Enter", "--browser", "edge"],
            vec!["goto", "example.com", "--browser", "edge"],
            vec!["reload", "--browser", "edge"],
            vec!["close", "--browser", "edge"],
            vec!["--browser", "edge", "snapshot"],
        ] {
            let command = parse(&args);
            assert_eq!(command.arguments["browser"], "edge");
            assert_eq!(command.preview()["arguments"]["browser"], "edge");
        }
        let cli = Cli::try_parse_from([
            "xbot-cli",
            "web",
            "open",
            "--mode",
            "chrome",
            "--browser",
            "edge",
        ])
        .unwrap();
        let Some(Group::Browser { command, browser }) = cli.group else {
            panic!()
        };
        assert!(prepare(&command, browser.as_deref()).is_err());
    }

    #[test]
    fn url_normalization_is_offline_and_rejects_unsupported_or_invalid_urls() {
        for (input, expected) in [
            ("baidu.com", "https://baidu.com/"),
            ("localhost:8080/path", "https://localhost:8080/path"),
            ("about:blank", "about:blank"),
            ("http://127.0.0.1:1234", "http://127.0.0.1:1234/"),
            (
                "https://example.com/a?q=你好",
                "https://example.com/a?q=%E4%BD%A0%E5%A5%BD",
            ),
        ] {
            assert_eq!(normalize_url(input).unwrap(), expected);
        }
        for input in [
            "",
            " ",
            "https://",
            "javascript:alert(1)",
            "data:text/html,hello",
            "file:///tmp/x",
            "mailto:a@example.com",
            "https://a b.com",
            "localhost:65536",
            "not-a-domain",
            "//example.com",
            "example.com\\path",
        ] {
            assert!(normalize_url(input).is_err(), "accepted {input}");
        }
        assert_eq!(parse(&["open"]).arguments, json!({"url":"about:blank"}));
        assert_eq!(
            parse(&["open", "baidu.com"]).arguments,
            json!({"url":"https://baidu.com/"})
        );
        assert_eq!(
            parse(&["open", "--mode", "cef"]).arguments,
            json!({"url":"about:blank","mode":"cef"})
        );
    }

    #[test]
    fn locator_arguments_preserve_literals_and_generate_unique_names() {
        let first = parse(&[
            "fill",
            "observed-ref",
            "@file\n'你好'",
            "--name",
            "搜索输入",
        ]);
        assert_eq!(
            first.arguments,
            json!({"target":"locator","method":"fill","refid":"observed-ref","selector_name":"搜索输入","args":["@file\n'你好'"]})
        );
        let a = parse(&["click", "e4"]);
        let b = parse(&["click", "e4"]);
        assert_ne!(a.arguments["selector_name"], b.arguments["selector_name"]);
        assert!(a.arguments["selector_name"]
            .as_str()
            .unwrap()
            .starts_with("临时元素_"));
        assert_eq!(a.arguments["args"], json!([]));
        assert_eq!(a.arguments["kwargs"], json!({"button":"left"}));
        assert!(element_arguments(" ", None, "click", json!([])).is_err());
        assert!(element_arguments("e4", Some(" "), "click", json!([])).is_err());
        assert_eq!(
            parse(&["select", "e7", "red", "blue"]).arguments["args"],
            json!([["red", "blue"]])
        );
        assert_eq!(parse(&["fill", "e4", ""]).arguments["args"], json!([""]));
    }

    #[test]
    fn keyboard_and_page_methods_are_native_backend_operations() {
        assert_eq!(
            parse(&["press", "Control+A"]).arguments,
            json!({"target":"keyboard","method":"press","args":["Control+A"]})
        );
        let press = parse(&["press", "Enter", "--ref", "e3", "--name", "搜索"]);
        assert_eq!(
            press.arguments,
            json!({"target":"locator","method":"press","args":["Enter"],"refid":"e3","selector_name":"搜索"})
        );
        assert_eq!(
            parse(&["type", "--", "-quoted value"]).arguments["args"],
            json!(["-quoted value"])
        );
        for (command, method) in [
            ("go-back", "goBack"),
            ("go-forward", "goForward"),
            ("reload", "reload"),
            ("close", "close"),
        ] {
            assert_eq!(
                parse(&[command]).arguments,
                json!({"target":"page","method":method,"args":[]})
            );
        }
        assert_eq!(
            parse(&["goto", "baidu.com"]).arguments["args"],
            json!(["https://baidu.com/"])
        );
    }

    #[test]
    fn preview_describes_the_exact_execution_and_snapshot_policy() {
        let command = parse(&["click", "e4", "--name", "提交", "--no-snapshot"]);
        assert_eq!(command.preview()["arguments"], command.arguments);
        assert_eq!(command.preview()["snapshot_after"], false);
        for args in [
            vec!["open", "example.com"],
            vec!["active"],
            vec!["click", "e4"],
            vec!["fill", "e4", "value"],
            vec!["reload"],
            vec!["close"],
        ] {
            assert_eq!(parse(&args).preview()["snapshot_after"], false);
        }
        assert!(!parse(&["click", "e4", "--no-python"]).python_after);
        assert!(parse(&["click", "e4", "--no-snapshot"]).python_after);
        let path = std::env::temp_dir()
            .join(temporary_name("snapshot"))
            .with_extension("txt");
        let command = parse(&["snapshot", "--output", path.to_str().unwrap()]);
        assert_eq!(command.preview()["effects"], json!(["read", "write-file"]));
        assert!(!path.exists(), "preview wrote a file");
    }

    #[test]
    fn screenshot_image_format_never_conflicts_with_global_output_format() {
        let cli = Cli::try_parse_from([
            "xbot-cli",
            "--format",
            "text",
            "web",
            "screenshot",
            "--image-format",
            "jpeg",
        ])
        .unwrap();
        assert_eq!(cli.format, "text");
    }

    #[test]
    fn screenshot_arguments_preview_and_base64_decode() {
        let command = parse(&["screenshot"]);
        assert_eq!(command.arguments, json!({"format":"png","quality":null}));
        assert_eq!(command.command, "web.screenshot");
        assert_eq!(command.tool, "web_screenshot");
        let effects = command.preview()["effects"].clone();
        assert!(effects.as_array().unwrap().contains(&json!("read")));
        assert!(effects.as_array().unwrap().contains(&json!("activate-tab")));
        let command = parse(&["screenshot", "--image-format", "jpeg", "--quality", "80"]);
        assert_eq!(command.arguments, json!({"format":"jpeg","quality":80}));
    }

    #[test]
    fn screenshot_file_decodes_base64_and_never_overwrites() {
        let path = std::env::temp_dir()
            .join(temporary_name("screenshot"))
            .with_extension("png");
        let data = json!({"image_base64":"iVBORw=="});
        let bytes = decode_screenshot(&data).unwrap();
        save_screenshot(&path, &bytes, &data).unwrap();
        assert!(save_screenshot(&path, &bytes, &data).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), [0x89, 0x50, 0x4E, 0x47]);
        std::fs::remove_file(&path).unwrap();
        assert!(decode_screenshot(&json!({"image_base64":""})).is_err());
        assert!(decode_screenshot(&json!({"image_base64":"%%%"})).is_err());
        assert!(decode_screenshot(&json!({})).is_err());
    }

    #[test]
    fn snapshot_file_preserves_refs_and_never_overwrites_existing_content() {
        let path = std::env::temp_dir()
            .join(temporary_name("snapshot"))
            .with_extension("txt");
        let snapshot = json!({"result":"### AccTree\n- textbox Name [e4]\n","acc_tree_meta":{"kind":"diff","diff_index":3}});
        save_snapshot(&path, &snapshot).unwrap();
        assert!(save_snapshot(&path, &json!({"result":"replacement"})).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            snapshot["result"].as_str().unwrap()
        );
        assert!(output_path(&Some(path.to_string_lossy().into())).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
