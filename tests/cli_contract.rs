//! Black-box CLI checks against an isolated, local fake MCP server.
//! No installed client, application, browser, or account is used.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn invoke(args: &[&str], stdin: Option<&str>, endpoint: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xbot-cli"));
    command
        .args(args)
        .env("XBOT_SHELL_CLI", "__xbot_test_missing_shell__.exe")
        // Enterprise credentials must not select the transport for ordinary commands.
        .env("XBOT_PLATFORM_BASE_URL", "http://127.0.0.1:1")
        .env("XBOT_PLATFORM_ACCESS_TOKEN", "unused-enterprise-token")
        .env(
            "XBOT_MCP_ENDPOINT",
            endpoint.unwrap_or("http://127.0.0.1:1/unavailable"),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(endpoint) = endpoint.filter(|endpoint| endpoint.starts_with(r"\\.\pipe\")) {
        command.env("XBOT_WEB_PIPE", endpoint);
    }
    let mut child = command.spawn().unwrap();
    if let Some(input) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    drop(child.stdin.take());
    child.wait_with_output().unwrap()
}

fn envelope(output: &Output, expected: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let (data, empty) = if expected == 0 {
        (&output.stdout, &output.stderr)
    } else {
        (&output.stderr, &output.stdout)
    };
    assert!(empty.is_empty(), "Unexpected output on the other stream");
    let value: Value = serde_json::from_slice(data).unwrap();
    assert_eq!(value["ok"], expected == 0);
    value
}

#[test]
fn publish_timeout_and_preconditions_are_discoverable_and_preview_is_offline() {
    let id = "11111111-1111-1111-1111-111111111111";
    for group in ["app", "activity"] {
        let schema = envelope(
            &invoke(&["schema", group, "publish", "--json"], None, None),
            0,
        );
        assert_eq!(schema["data"]["requires_studio"], false);
        assert_eq!(schema["data"]["supports_expect_app"], false);
        let timeout = schema["data"]["args"]
            .as_array()
            .unwrap()
            .iter()
            .find(|arg| arg["name"] == "timeout")
            .unwrap();
        assert_eq!(timeout["defaults"], json!(["600"]));
        for seconds in ["1", "600", "1200", "86400"] {
            let result = envelope(
                &invoke(
                    &[
                        group,
                        "publish",
                        id,
                        "--log",
                        "中文日志",
                        "--timeout",
                        seconds,
                        "--dry-run",
                        "--json",
                    ],
                    None,
                    None,
                ),
                0,
            );
            assert_eq!(result["data"]["confirmation_required"], true);
            assert_eq!(
                result["data"]["arguments"]["timeout"],
                seconds.parse::<u64>().unwrap()
            );
            assert_eq!(result["data"]["arguments"]["requires_closed_editor"], true);
            assert_eq!(result["data"]["validation"]["runtime"], "not_checked");
        }
        for seconds in ["0", "86401", "18446744073709551615"] {
            assert_eq!(
                envelope(
                    &invoke(
                        &[
                            group,
                            "publish",
                            id,
                            "--timeout",
                            seconds,
                            "--dry-run",
                            "--json"
                        ],
                        None,
                        None
                    ),
                    2
                )["error"]["code"],
                "BAD_ARGS"
            );
        }
        let rejected = envelope(
            &invoke(
                &[
                    group,
                    "publish",
                    id,
                    "--expect-app",
                    id,
                    "--dry-run",
                    "--json",
                ],
                None,
                None,
            ),
            2,
        );
        assert_eq!(rejected["error"]["code"], "BAD_ARGS");
        assert_eq!(rejected["data"]["applied"], false);
        assert_eq!(
            envelope(&invoke(&[group, "publish", id, "--json"], None, None), 10)["error"]["code"],
            "CONFIRMATION_REQUIRED"
        );
    }
}

#[test]
fn missing_leaf_arguments_are_errors_but_command_groups_are_discoverable() {
    for args in [
        vec!["app", "open"],
        vec!["flow", "code", "write"],
        vec!["--expect-app", "invalid", "--dry-run"],
        vec!["--yes"],
    ] {
        let value = envelope(&invoke(&args, None, None), 2);
        assert_eq!(value["error"]["code"], "BAD_ARGS");
    }
    let server = MockMcp::new(|_| json!({}));
    for args in [
        vec![],
        vec!["app"],
        vec!["activity"],
        vec!["task"],
        vec!["flow", "code"],
        vec!["tool", "studio"],
        vec!["--help"],
    ] {
        let help = invoke(&args, None, Some(&server.endpoint));
        assert!(help.status.success());
        assert!(help.stderr.is_empty());
        assert!(String::from_utf8_lossy(&help.stdout).contains("Usage:"));
        assert!(serde_json::from_slice::<Value>(&help.stdout).is_err());
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn selector_commands_have_offline_previews_and_current_app_context() {
    for (args, action) in [
        (
            vec![
                "selector",
                "create",
                "e15",
                "--name",
                "测试元素",
                "--group",
                "业务按钮",
                "--browser",
                "edge",
            ],
            "selector.create",
        ),
        (
            vec![
                "selector",
                "update",
                "测试元素",
                "e28",
                "e33",
                "--locator-mode",
                "xpath",
            ],
            "selector.update",
        ),
        (
            vec![
                "selector",
                "update",
                "element-id",
                "--name",
                "新名称",
                "--group",
                "目标分组",
            ],
            "selector.update",
        ),
        (
            vec!["selector", "delete", "测试元素", "--group", "业务按钮"],
            "selector.delete",
        ),
        (
            vec!["selector", "search", "预约", "--group", "业务按钮"],
            "selector.search",
        ),
        (
            vec!["selector", "search", "--id", "element-id", "--details"],
            "selector.search",
        ),
    ] {
        let mut preview = args.clone();
        preview.extend(["--dry-run", "--json"]);
        let value = envelope(&invoke(&preview, None, None), 0);
        assert_eq!(value["data"]["action"], action);
        assert_eq!(value["data"]["target"]["app"], "current_at_execution");
        assert_eq!(value["data"]["snapshot_after"], false);
        let path = &args[..2];
        let schema = envelope(
            &invoke(&["schema", path[0], path[1], "--json"], None, None),
            0,
        );
        assert_eq!(schema["data"]["requires_studio"], true);
        assert_eq!(schema["data"]["confirmation"], "none");
    }
}

#[test]
fn selector_invalid_inputs_fail_before_connecting_to_studio() {
    for alias in ["delte", "del"] {
        let value = envelope(
            &invoke(&["selector", alias, "测试元素", "--json"], None, None),
            2,
        );
        assert_eq!(value["error"]["code"], "BAD_ARGS");
    }
    for args in [
        vec![
            "selector",
            "create",
            "--name",
            "测试元素",
            "--dry-run",
            "--json",
        ],
        vec!["selector", "update", "测试元素", "--dry-run", "--json"],
        vec![
            "selector",
            "update",
            "测试元素",
            "--locator-mode",
            "xpath",
            "--dry-run",
            "--json",
        ],
    ] {
        let value = envelope(&invoke(&args, None, None), 2);
        assert_eq!(value["error"]["code"], "BAD_INPUT");
    }
}

#[test]
fn schemas_support_canonical_and_legacy_nested_paths() {
    for args in [
        vec!["schema", "tool", "studio", "call"],
        vec!["schema", "activity", "list"],
        vec!["schema", "activity", "open"],
        vec!["schema", "info"],
        vec!["schema", "mcp", "call"],
        vec!["schema", "flow", "visual", "disable"],
        vec!["schema", "code", "write"],
        vec!["schema", "web", "click"],
        vec!["schema", "browser", "fill"],
    ] {
        envelope(&invoke(&args, None, None), 0);
    }
}

#[test]
fn web_aliases_share_help_schema_and_offline_previews() {
    for group in ["web", "browser"] {
        let schema = envelope(&invoke(&["schema", group, "click"], None, None), 0);
        assert_eq!(schema["data"]["name"], "web click");
        assert_eq!(schema["data"]["supports_dry_run"], true);
        assert_eq!(schema["data"]["effects"], json!(["interact"]));
        let preview = envelope(
            &invoke(
                &[
                    group,
                    "fill",
                    "e4",
                    "literal & | %PATH% $()",
                    "--dry-run",
                    "--json",
                ],
                None,
                None,
            ),
            0,
        );
        assert_eq!(preview["data"]["dry_run"], true);
        assert!(preview["data"]
            .to_string()
            .contains("literal & | %PATH% $()"));
    }
    for (alias, expected) in [
        ("attach", "active"),
        ("back", "go-back"),
        ("forward", "go-forward"),
    ] {
        let schema = envelope(&invoke(&["schema", "web", alias], None, None), 0);
        assert_eq!(schema["data"]["name"], format!("web {expected}"));
    }
}

#[test]
fn browser_discovery_and_selection_are_offline_until_execution() {
    let schema = envelope(
        &invoke(&["schema", "web", "browser", "list"], None, None),
        0,
    );
    assert_eq!(schema["data"]["name"], "web browser list");
    assert_eq!(schema["data"]["context"], "local");
    assert_eq!(schema["data"]["requires_studio"], false);
    let preview = envelope(
        &invoke(
            &[
                "web",
                "snapshot",
                "--browser",
                "edge",
                "--dry-run",
                "--json",
            ],
            None,
            None,
        ),
        0,
    );
    assert_eq!(preview["data"]["arguments"]["browser"], "edge");
    let raw = envelope(
        &invoke(
            &[
                "web",
                "call",
                "web_get_active",
                "{}",
                "--browser",
                "edge",
                "--dry-run",
                "--json",
            ],
            None,
            None,
        ),
        0,
    );
    assert_eq!(raw["data"]["arguments"]["browser"], "edge");
    let conflict = envelope(
        &invoke(
            &[
                "web",
                "open",
                "--browser",
                "edge",
                "--mode",
                "chrome",
                "--dry-run",
                "--json",
            ],
            None,
            None,
        ),
        2,
    );
    assert_eq!(conflict["error"]["code"], "BAD_INPUT");
    let listed = envelope(
        &invoke(&["web", "browser", "list", "--json"], None, None),
        0,
    );
    assert_eq!(listed["data"]["backend"], "native-registry+config");
    assert!(listed["data"]["browsers"].is_array());
    let missing_types = envelope(
        &invoke(&["flow", "params", "types", "--json"], None, None),
        3,
    );
    assert_eq!(missing_types["error"]["code"], "PARAMETER_RUNTIME_MISSING");
}

#[test]
fn selected_browser_preserves_pipe_for_action_snapshot_and_eval() {
    let server = MockBridge::with_prefix("b99c93f4-6881-4d74-af43-2f3463fe1cc5", |_, _| None);
    let opened = envelope(
        &invoke(
            &["web", "open", "example.com", "--browser", "cef", "--json"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(opened["data"]["browser_context"]["browser_id"], "cef");
    assert!(opened["data"].get("snapshot").is_none());
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|method| *method == "chrome.create")
            .count(),
        1
    );
    assert!(server
        .calls()
        .iter()
        .any(|method| method == "browser.getInfo"));
    assert!(!server
        .calls()
        .iter()
        .any(|method| method == "chrome.executeJavaScriptInBackground"));
    let snapshot = envelope(
        &invoke(
            &["web", "snapshot", "--browser", "cef", "--json"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(snapshot["data"]["browser_context"]["browser_id"], "cef");
    assert_eq!(snapshot["data"]["browser_context"]["pipe"], server.endpoint);
    let evaluated = envelope(
        &invoke(
            &[
                "web",
                "eval",
                "return await activePage.title();",
                "--browser",
                "cef",
                "--json",
            ],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(evaluated["data"]["browser_context"]["browser_id"], "cef");
    assert_eq!(evaluated["data"]["result"], "Example Domain");

    let wrong = MockBridge::new(|_, _| None);
    let rejected = envelope(
        &invoke(
            &["web", "click", "e4", "--browser", "cef", "--json"],
            None,
            Some(&wrong.endpoint),
        ),
        5,
    );
    assert_eq!(rejected["error"]["code"], "WEB_BROWSER_CONFLICT");
    assert!(wrong.calls().is_empty());
}

#[test]
fn cef_with_an_explicit_pipe_keeps_the_original_no_window_error_without_replay() {
    let server = MockBridge::with_prefix("b99c93f4-6881-4d74-af43-2f3463fe1cc5", |method, _| {
        (method == "chrome.create").then(|| json!({"__error":"No current window"}))
    });
    let value = envelope(
        &invoke(
            &["web", "open", "example.com", "--browser", "cef"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(value["error"]["code"], "WEB_BRIDGE_FAILED");
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|method| *method == "chrome.create")
            .count(),
        1
    );
    assert!(!server
        .calls()
        .iter()
        .any(|method| method == "chrome.executeJavaScriptInBackground"));
    assert!(!server
        .calls()
        .iter()
        .any(|method| method == "browser.getInfo"));
}

#[test]
fn web_short_commands_send_literal_bridge_arguments_once() {
    for (cli, target, method, args) in [
        (
            vec![
                "fill",
                "e4",
                "中文 & $()",
                "--name",
                "姓名",
                "--no-snapshot",
            ],
            "locator",
            "fill",
            json!(["中文 & $()"]),
        ),
        (
            vec!["select", "e9", "red", "blue", "--no-snapshot"],
            "locator",
            "selectOption",
            json!([["red", "blue"]]),
        ),
        (
            vec!["press", "Control+A", "--ref", "e4", "--no-snapshot"],
            "locator",
            "press",
            json!(["Control+A"]),
        ),
        (
            vec!["press", "Enter", "--no-snapshot"],
            "keyboard",
            "press",
            json!(["Enter"]),
        ),
        (
            vec!["type", "hello", "--no-snapshot"],
            "keyboard",
            "type",
            json!(["hello"]),
        ),
        (
            vec!["goto", "example.com/path", "--no-snapshot"],
            "page",
            "goto",
            json!(["https://example.com/path"]),
        ),
        (
            vec!["go-back", "--no-snapshot"],
            "page",
            "goBack",
            json!([]),
        ),
        (
            vec!["go-forward", "--no-snapshot"],
            "page",
            "goForward",
            json!([]),
        ),
        (vec!["reload", "--no-snapshot"], "page", "reload", json!([])),
        (vec!["close"], "page", "close", json!([])),
    ] {
        let server = MockBridge::new(|_, _| None);
        let mut command = vec!["web"];
        command.extend(cli);
        envelope(&invoke(&command, None, Some(&server.endpoint)), 0);
        let requests = server.requests.lock().unwrap();
        let evaluations = requests
            .iter()
            .filter(|request| {
                request["method"] == "debugger.sendCommand"
                    && request["params"]["method"] == "Runtime.evaluate"
            })
            .map(|request| {
                request["params"]["commandParam"]["expression"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect::<Vec<_>>();
        match (target, method) {
            ("page", "goto") => {
                assert!(requests.iter().any(|request| {
                    request["method"] == "debugger.sendCommand"
                        && request["params"]["method"] == "Page.navigate"
                        && request["params"]["commandParam"]["url"] == args[0]
                }));
            }
            ("page", "goBack") => {
                assert!(evaluations.iter().any(|code| code.contains("history.back")))
            }
            ("page", "goForward") => assert!(evaluations
                .iter()
                .any(|code| code.contains("history.forward"))),
            ("page", "reload" | "close") => {
                let expected = if method == "reload" {
                    "Page.reload"
                } else {
                    "Page.close"
                };
                assert!(requests.iter().any(|request| {
                    request["method"] == "debugger.sendCommand"
                        && request["params"]["method"] == expected
                }));
            }
            _ => {
                let literal = args[0].to_string();
                let literal = literal.trim_matches(['"', '[', ']']);
                assert!(evaluations.iter().any(|code| code.contains(literal)));
            }
        }
    }
}

#[test]
fn web_open_returns_context_without_capturing_a_snapshot() {
    let server = MockBridge::new(|_, _| None);
    let value = envelope(
        &invoke(
            &["web", "open", "example.com"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    let calls = server.calls();
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(
                |request| request["method"] == "chrome.executeJavaScriptInBackground"
                    && request["params"]["code"]
                        .as_str()
                        .unwrap_or("")
                        .contains("chrome.tabs.create")
            )
            .count(),
        1
    );
    assert_eq!(
        calls
            .iter()
            .filter(|method| *method == "chrome.query")
            .count(),
        0
    );
    assert_eq!(value["data"]["success"], true);
    assert_eq!(value["data"]["backend"], "chrome-bridge");
    assert_eq!(value["data"]["url"], "https://example.com/");
    assert!(value["data"].get("snapshot").is_none());
    assert!(value["data"].get("snapshot_display").is_none());
    assert!(calls.iter().any(|method| method == "browser.getInfo"));
    assert!(!calls.iter().any(|method| method == "debugger.sendCommand"));
    assert!(value["data"].get("load_state").is_none());
    assert_eq!(value["data"]["browser_context"]["sdk_mode"], "edge");
}

#[test]
fn web_open_retains_upstream_page_observation_before_returning() {
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = Arc::clone(&reads);
    let server = MockBridge::new(move |method, _| {
        if method == "browser.getInfo" && observed.fetch_add(1, Ordering::SeqCst) < 2 {
            Some(json!({"url":"about:blank","title":""}))
        } else {
            None
        }
    });
    let value = envelope(
        &invoke(
            &["web", "open", "example.com"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(value["data"]["url"], "https://example.com/");
    assert_eq!(value["data"]["title"], "Example Domain");
    assert_eq!(reads.load(Ordering::SeqCst), 3);
    assert!(value["data"].get("load_state").is_none());
    assert!(value["data"].get("warning").is_none());
    assert!(value["data"].get("snapshot").is_none());
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|request| {
                request["method"] == "chrome.executeJavaScriptInBackground"
                    && request["params"]["code"]
                        .as_str()
                        .unwrap_or("")
                        .contains("chrome.tabs.create")
            })
            .count(),
        1
    );
    assert!(!requests
        .iter()
        .any(|request| request["method"] == "debugger.sendCommand"));
}

#[test]
fn web_open_observation_failure_preserves_the_created_tab_without_replay() {
    let server = MockBridge::new(|method, _| {
        (method == "browser.getInfo").then(|| json!({"__error":"document unavailable"}))
    });
    let value = envelope(
        &invoke(
            &["web", "open", "example.com"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(value["data"]["applied"], true);
    assert_eq!(value["data"]["browser_context"]["tab_id"], 1);
    assert_eq!(
        value["data"]["warning"]["code"],
        "WEB_BRIDGE_OBSERVATION_FAILED"
    );
    assert!(value["data"].get("snapshot").is_none());
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|request| {
                request["method"] == "chrome.executeJavaScriptInBackground"
                    && request["params"]["code"]
                        .as_str()
                        .unwrap_or("")
                        .contains("chrome.tabs.create")
            })
            .count(),
        1
    );
}

#[test]
fn web_open_never_replays_a_create_error() {
    let server = MockBridge::new(|method, params| {
        (method == "chrome.executeJavaScriptInBackground"
            && params["code"]
                .as_str()
                .unwrap_or("")
                .contains("chrome.tabs.create"))
        .then(|| json!({"__error":"create result unknown"}))
    });
    let value = envelope(
        &invoke(
            &["web", "open", "example.com"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(value["error"]["code"], "WEB_BRIDGE_FAILED");
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| {
                request["method"] == "chrome.executeJavaScriptInBackground"
                    && request["params"]["code"]
                        .as_str()
                        .unwrap_or("")
                        .contains("chrome.tabs.create")
            })
            .count(),
        1
    );
}

#[test]
fn explicit_web_snapshot_captures_the_tree_and_defaults_to_acctree() {
    let server = MockBridge::new(|_, _| None);
    let value = envelope(
        &invoke(&["web", "snapshot", "--json"], None, Some(&server.endpoint)),
        0,
    );
    assert_eq!(value["data"]["acc_tree_meta"]["kind"], "full");
    assert_eq!(value["data"]["snapshot_display"]["view"], "acctree");
    assert_eq!(value["data"]["snapshot_display"]["show_tag"], true);
    assert!(value["data"]["result"]
        .as_str()
        .unwrap()
        .contains("[ref=e4]"));
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| {
                request["params"]["commandParam"]["expression"]
                    .as_str()
                    .unwrap_or("")
                    .contains("ariaSnapshot(document.body")
            })
            .count(),
        1
    );
}

#[test]
fn scoped_snapshot_reuses_the_capture_and_rejects_replaced_versions_and_navigation() {
    let navigated = Arc::new(AtomicBool::new(false));
    let document = Arc::clone(&navigated);
    let server = MockBridge::new(move |method, params| {
        if method != "debugger.sendCommand" || params["method"] != "Runtime.evaluate" {
            return None;
        }
        let expression = params["commandParam"]["expression"].as_str().unwrap_or("");
        let value = if expression.contains("ariaSnapshot(document.body") {
            json!({"text":"- textbox Name [ref=e4]","document_id":"doc-original","url":"https://example.com/",
                "tree":{"role":"fragment","children":[{"role":"textbox","name":"Name","ref":"e4"}]},
                "elements":[{"role":"textbox","name":"Name","ref":"e4"}]})
        } else if expression == "window.__xbotPreviewDocumentId||null" {
            json!(if document.load(Ordering::SeqCst) {
                "doc-changed"
            } else {
                "doc-original"
            })
        } else {
            return None;
        };
        Some(json!({"result":{"value":value}}))
    });
    let captured = envelope(
        &invoke(&["web", "snapshot", "--json"], None, Some(&server.endpoint)),
        0,
    );
    let id = captured["data"]["snapshot_id"].as_str().unwrap();
    let result = invoke(
        &[
            "web",
            "snapshot",
            "--root",
            "e4",
            "--snapshot",
            id,
            "--snapshot-view",
            "jsonl",
        ],
        None,
        Some(&server.endpoint),
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let rows: Vec<Value> = String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows[0]["snapshot_id"], id);
    assert_eq!(rows[0]["cached"], true);
    assert_eq!(rows[1]["ref"], "e4");
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| request["params"]["commandParam"]["expression"]
                .as_str()
                .unwrap_or("")
                .contains("ariaSnapshot(document.body"))
            .count(),
        1
    );
    let second = envelope(
        &invoke(&["web", "snapshot", "--json"], None, Some(&server.endpoint)),
        0,
    );
    assert_ne!(second["data"]["snapshot_id"], id);
    let old = envelope(
        &invoke(
            &["web", "snapshot", "--snapshot", id, "--json"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(old["error"]["code"], "WEB_SNAPSHOT_STALE");
    navigated.store(true, Ordering::SeqCst);
    let stale = envelope(
        &invoke(
            &["web", "snapshot", "--root", "e4", "--json"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(stale["error"]["code"], "WEB_SNAPSHOT_STALE");
    navigated.store(false, Ordering::SeqCst);
    envelope(
        &invoke(
            &["web", "fill", "e4", "sample", "--json"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    let invalidated = envelope(
        &invoke(
            &["web", "snapshot", "--root", "e4", "--json"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(invalidated["error"]["code"], "WEB_SNAPSHOT_MISSING");
}

#[test]
fn snapshot_defaults_to_bounded_acctree_in_pipes_and_accepts_all_styles() {
    let server = MockBridge::new(|_, _| None);
    let plain = invoke(&["web", "snapshot"], None, Some(&server.endpoint));
    assert!(plain.status.success());
    assert!(String::from_utf8_lossy(&plain.stdout).starts_with("页面快照"));
    assert!(String::from_utf8_lossy(&plain.stdout).contains("### AccTree\n- textbox Name [ref=e4]"));
    let jsonl = invoke(
        &["web", "snapshot", "--snapshot-view", "jsonl"],
        None,
        Some(&server.endpoint),
    );
    assert!(jsonl.status.success());
    for line in String::from_utf8_lossy(&jsonl.stdout).lines() {
        serde_json::from_str::<Value>(line).unwrap();
    }
    for style in ["acctree", "compact", "table", "jsonl", "tree", "raw"] {
        let value = envelope(
            &invoke(
                &["web", "snapshot", "--snapshot-view", style, "--json"],
                None,
                Some(&server.endpoint),
            ),
            0,
        );
        assert_eq!(value["data"]["snapshot_display"]["view"], style);
        assert!(value["data"]["result"]
            .as_str()
            .unwrap()
            .contains("[ref=e4]"));
    }
    for options in [
        vec!["--frame", "../../wrong"],
        vec!["--root", "#selector"],
        vec!["--max-chars", "1"],
        vec!["--snapshot-view", "invalid"],
        vec!["--show-tag", "invalid"],
    ] {
        let mut args = vec!["web", "snapshot", "--json"];
        args.extend(options);
        envelope(&invoke(&args, None, None), 2);
    }
}

#[test]
fn snapshot_dom_tag_switch_reuses_the_capture_and_keeps_raw_json_tags() {
    let server = MockBridge::new(|method, params| {
        if method != "debugger.sendCommand" || params["method"] != "Runtime.evaluate" {
            return None;
        }
        let expression = params["commandParam"]["expression"].as_str().unwrap_or("");
        let value = if expression.contains("ariaSnapshot(document.body") {
            json!({"text":"- textbox Name [ref=e4]","document_id":"tag-document","url":"https://example.com/",
                "tree":{"role":"fragment","tag":"body","children":[{"role":"textbox","tag":"textarea","name":"Name","ref":"e4"}]},
                "elements":[{"role":"textbox","tag":"textarea","name":"Name","ref":"e4"}]})
        } else if expression == "window.__xbotPreviewDocumentId||null" {
            json!("tag-document")
        } else {
            return None;
        };
        Some(json!({"result":{"value":value}}))
    });
    let captured = envelope(
        &invoke(&["web", "snapshot", "--json"], None, Some(&server.endpoint)),
        0,
    );
    let id = captured["data"]["snapshot_id"].as_str().unwrap();
    for (flag, expected) in [
        ("true", "textbox <textarea> \"Name\""),
        ("false", "textbox \"Name\""),
    ] {
        let result = invoke(
            &["web", "snapshot", "--snapshot", id, "--show-tag", flag],
            None,
            Some(&server.endpoint),
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(text.contains(expected), "{text}");
        assert!(text.contains("[ref=e4]"));
        assert_eq!(text.contains("<textarea>"), flag == "true");
    }
    let hidden = envelope(
        &invoke(
            &[
                "web",
                "snapshot",
                "--snapshot",
                id,
                "--show-tag=false",
                "--json",
            ],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(hidden["data"]["snapshot_display"]["show_tag"], false);
    assert_eq!(hidden["data"]["tree"]["children"][0]["tag"], "textarea");
    assert_eq!(hidden["data"]["elements"][0]["tag"], "textarea");
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| {
                request["params"]["commandParam"]["expression"]
                    .as_str()
                    .unwrap_or("")
                    .contains("ariaSnapshot(document.body")
            })
            .count(),
        1
    );
}

#[test]
fn web_command_surfaces_bridge_errors_without_retrying() {
    let server = MockBridge::new(|method, _| {
        (method == "debugger.sendCommand").then(|| json!({"__error":"stale ref"}))
    });
    let value = envelope(
        &invoke(
            &["web", "click", "e5", "--json"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(value["error"]["code"], "WEB_BRIDGE_FAILED");
    assert_eq!(value["error"]["message"], "stale ref");
    assert_eq!(value["error"]["retryable"], false);
    assert!(!server
        .calls()
        .iter()
        .any(|method| method == "Input.dispatchMouseEvent"));
}

#[test]
fn web_open_reports_missing_bridge() {
    let value = envelope(
        &invoke(
            &["web", "open", "example.com", "--json"],
            None,
            Some(r"\\.\pipe\xbot-cli-definitely-missing"),
        ),
        1,
    );
    assert_eq!(value["error"]["code"], "WEB_BRIDGE_UNAVAILABLE");
}

#[test]
fn web_click_never_requests_a_followup_snapshot_or_replays_the_action() {
    let server = MockBridge::new(|method, params| {
        if method == "debugger.sendCommand"
            && params["method"] == "Runtime.evaluate"
            && params["commandParam"]["expression"]
                .as_str()
                .unwrap_or("")
                .contains("ariaSnapshot(document.body")
        {
            Some(json!({"__error":"snapshot unavailable"}))
        } else {
            None
        }
    });
    let value = envelope(
        &invoke(
            &["web", "click", "e5", "--button", "right"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|request| {
                request["method"] == "debugger.sendCommand"
                    && request["params"]["method"] == "Input.dispatchMouseEvent"
                    && request["params"]["commandParam"]["type"] == "mousePressed"
            })
            .count(),
        1
    );
    assert_eq!(value["data"]["applied"], true);
    assert!(value["data"].get("snapshot").is_none());
    assert!(value["data"].get("warning").is_none());
    assert!(!requests.iter().any(|request| {
        request["params"]["commandParam"]["expression"]
            .as_str()
            .unwrap_or("")
            .contains("ariaSnapshot(document.body")
    }));
}

#[test]
fn python_capture_failure_never_replays_an_action_or_changes_its_success() {
    let server = MockBridge::new(|method, params| {
        (method == "debugger.sendCommand"
            && params["method"] == "Runtime.evaluate"
            && params["commandParam"]["expression"]
                .as_str()
                .unwrap_or("")
                .contains("return window.__xbotPythonLocator"))
        .then(|| json!({"__error":"locator capture unavailable"}))
    });
    let value = envelope(
        &invoke(
            &["web", "click", "e4", "--no-snapshot"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(value["data"]["applied"], true);
    assert_eq!(value["data"]["python"]["status"], "unavailable");
    let requests = server.requests.lock().unwrap();
    let capture = requests
        .iter()
        .position(|r| {
            r["params"]["commandParam"]["expression"]
                .as_str()
                .unwrap_or("")
                .contains("return window.__xbotPythonLocator")
        })
        .unwrap();
    let clicks: Vec<_> = requests
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r["params"]["method"] == "Input.dispatchMouseEvent"
                && r["params"]["commandParam"]["type"] == "mousePressed"
        })
        .collect();
    assert_eq!(clicks.len(), 1);
    assert!(capture < clicks[0].0);
}

#[test]
fn no_python_skips_locator_capture_without_disabling_the_action() {
    let server = MockBridge::new(|_, _| None);
    let value = envelope(
        &invoke(
            &["web", "click", "e4", "--no-snapshot", "--no-python"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert!(value["data"].get("python").is_none());
    let requests = server.requests.lock().unwrap();
    assert!(!requests
        .iter()
        .any(|r| r["params"]["commandParam"]["expression"]
            .as_str()
            .unwrap_or("")
            .contains("return window.__xbotPythonLocator")));
    assert_eq!(
        requests
            .iter()
            .filter(|r| r["params"]["method"] == "Input.dispatchMouseEvent"
                && r["params"]["commandParam"]["type"] == "mousePressed")
            .count(),
        1
    );
}

#[test]
fn web_failed_action_and_legacy_raw_action_are_never_repeated() {
    let server = MockBridge::new(|method, _| {
        (method == "debugger.sendCommand").then(|| json!({"__error":"stale ref"}))
    });
    let value = envelope(
        &invoke(
            &["web", "fill", "e4", "hello"],
            None,
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(value["error"]["retryable"], false);
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|method| *method == "Runtime.evaluate")
            .count(),
        0
    );
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|method| *method == "debugger.sendCommand")
            .count(),
        1
    );

    let server = MockBridge::new(|method, _| {
        (method == "debugger.sendCommand").then(|| json!({"result":{"value":"legacy"}}))
    });
    let value = envelope(
        &invoke(
            &[
                "browser",
                "act",
                "{\"target\":\"keyboard\",\"method\":\"press\",\"args\":[\"Tab\"]}",
            ],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|method| *method == "debugger.sendCommand")
            .count(),
        1
    );
    assert_eq!(value["data"]["result"], "legacy");
}

#[test]
fn web_fill_reports_the_actual_bridge_error() {
    let reason = "Error: locator.fill: Element is not an <input> or <textarea>";
    let detail =
        format!("{reason}\nCall log:\n  - waiting for locator('button')\n    at internal.js:1");
    for format in ["json", "text"] {
        let detail = detail.clone();
        let server = MockBridge::new(move |method, _| {
            (method == "debugger.sendCommand").then(|| json!({"__error":detail}))
        });
        let result = invoke(
            &["web", "fill", "e74", "111", "--format", format],
            None,
            Some(&server.endpoint),
        );
        assert_eq!(
            server
                .calls()
                .iter()
                .filter(|method| *method == "debugger.sendCommand")
                .count(),
            1
        );
        if format == "json" {
            let value = envelope(&result, 1);
            assert_eq!(value["error"]["code"], "WEB_BRIDGE_FAILED");
            assert!(value["error"]["message"]
                .as_str()
                .unwrap()
                .starts_with(reason));
            assert!(value["error"]["message"]
                .as_str()
                .unwrap()
                .contains("internal.js"));
            assert_eq!(value["error"]["retryable"], false);
            assert!(value["error"]["hint"]
                .as_str()
                .unwrap()
                .contains("snapshot"));
        } else {
            assert_eq!(result.status.code(), Some(1));
            assert!(result.stdout.is_empty());
            let text = String::from_utf8_lossy(&result.stderr);
            assert!(text.contains(reason));
            assert!(text.contains("snapshot"));
            assert!(!text.contains("selectors have been stored"));
            assert!(!text.contains("Call log:"));
            assert!(!text.contains("internal.js"));
        }
    }
}

#[test]
fn preview_rejects_bad_inputs_without_backend_and_can_read_stdin() {
    for args in [
        vec![
            "task",
            "run",
            "11111111-1111-1111-1111-111111111111",
            "--input",
            "broken",
            "--dry-run",
        ],
        vec![
            "flow",
            "params",
            "set",
            "main",
            "--operations",
            "null",
            "--dry-run",
        ],
        vec!["tool", "studio", "call", "x", "[]", "--dry-run"],
        vec!["flow", "run", "main", "--timeout", "0", "--dry-run"],
        vec![
            "flow",
            "wait",
            "existing-run",
            "--timeout",
            "18446744073709551615",
        ],
        vec![
            "flow",
            "run",
            "main",
            "--timeout",
            "18446744073709551615",
            "--dry-run",
        ],
    ] {
        envelope(&invoke(&args, None, None), 2);
    }
    let value = envelope(
        &invoke(
            &["flow", "code", "write", "main", "--file", "-", "--dry-run"],
            Some("print('一次读取')\n"),
            None,
        ),
        0,
    );
    assert_eq!(value["data"]["arguments"]["content"], "print('一次读取')\n");
    assert_eq!(value["data"]["validation"]["runtime"], "not_checked");
}

struct MockMcp {
    endpoint: String,
    requests: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl MockMcp {
    fn new(handler: impl Fn(&Value) -> Value + Send + 'static) -> Self {
        Self::serve(move |request| {
            let result = if request["method"] == "tools/list" {
                json!({"tools":[]})
            } else {
                handler(request)
            };
            (
                200,
                json!({"jsonrpc":"2.0", "id":request["id"], "result":result}),
            )
        })
    }

    fn serve(handler: impl Fn(&Value) -> (u16, Value) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/mcp", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&requests);
        let stop = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !signal.load(Ordering::SeqCst) {
                let (mut stream, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(e) => panic!("mock accept: {e}"),
                };
                // Winsock accepted sockets inherit the listener's nonblocking mode.
                // Keep accept polling cancellable, but wait for each request's bytes.
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut buf = Vec::new();
                let mut chunk = [0; 4096];
                let request = loop {
                    let count = stream.read(&mut chunk).unwrap();
                    assert!(count > 0, "incomplete HTTP request");
                    buf.extend_from_slice(&chunk[..count]);
                    if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&buf[..at]);
                        let length: usize = headers
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse().unwrap())
                            })
                            .unwrap();
                        if buf.len() >= at + 4 + length {
                            break serde_json::from_slice::<Value>(&buf[at + 4..at + 4 + length])
                                .unwrap();
                        }
                    }
                };
                log.lock().unwrap().push(request.clone());
                let (status, body) = handler(&request);
                let body = body.to_string();
                write!(stream, "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            }
        });
        Self {
            endpoint,
            requests,
            stop,
            worker: Some(worker),
        }
    }
    fn calls(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter_map(|r| r["params"]["name"].as_str().map(str::to_owned))
            .collect()
    }
}

impl Drop for MockMcp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            if let Err(failure) = worker.join() {
                // A response assertion may already be unwinding after a worker error.
                // Preserve that failure instead of aborting the entire test process.
                if !thread::panicking() {
                    std::panic::resume_unwind(failure);
                }
            }
        }
    }
}

struct MockBridge {
    endpoint: String,
    requests: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl MockBridge {
    fn new(handler: impl Fn(&str, &Value) -> Option<Value> + Send + 'static) -> Self {
        Self::with_prefix("xbot-cli-test", handler)
    }

    fn with_prefix(
        prefix: &str,
        handler: impl Fn(&str, &Value) -> Option<Value> + Send + 'static,
    ) -> Self {
        let endpoint = format!(
            r"\\.\pipe\{prefix}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&requests);
        let stop = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&stop);
        let server_endpoint = endpoint.clone();
        let worker = thread::spawn(move || {
            use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
            use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
            use windows::Win32::System::Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
                PIPE_TYPE_BYTE, PIPE_WAIT,
            };
            while !signal.load(Ordering::SeqCst) {
                let wide = server_endpoint
                    .encode_utf16()
                    .chain(Some(0))
                    .collect::<Vec<_>>();
                let handle = unsafe {
                    CreateNamedPipeW(
                        windows::core::PCWSTR(wide.as_ptr()),
                        PIPE_ACCESS_DUPLEX,
                        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                        1,
                        1024 * 1024,
                        1024 * 1024,
                        0,
                        None,
                    )
                };
                assert_ne!(handle, INVALID_HANDLE_VALUE);
                let connected = unsafe { ConnectNamedPipe(handle, None) };
                if signal.load(Ordering::SeqCst) {
                    let _ = unsafe { CloseHandle(handle) };
                    break;
                }
                let _ = connected;
                let mut file = unsafe {
                    <std::fs::File as std::os::windows::io::FromRawHandle>::from_raw_handle(
                        handle.0,
                    )
                };
                while let Ok(request) = read_bridge_frame(&mut file) {
                    let method = request["method"].as_str().unwrap().to_owned();
                    let params = request["params"].clone();
                    log.lock()
                        .unwrap()
                        .push(json!({"method":method,"params":params}));
                    let response = handler(&method, &params)
                        .unwrap_or_else(|| default_bridge_response(&method, &params));
                    let response = if let Some(error) = response.get("__error") {
                        json!({"code":200,"status":"ok","result":{"content":null,"error":{"code":-1,"message":error}}})
                    } else {
                        json!({"code":200,"status":"ok","result":{"content":response,"error":null}})
                    };
                    if write_bridge_frame(&mut file, &response).is_err() {
                        break;
                    }
                }
                drop(file);
                let _ = unsafe { DisconnectNamedPipe(handle) };
            }
        });
        Self {
            endpoint,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| request["method"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl Drop for MockBridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.endpoint);
        if let Some(worker) = self.worker.take() {
            if let Err(failure) = worker.join() {
                if !thread::panicking() {
                    std::panic::resume_unwind(failure);
                }
            }
        }
    }
}

fn read_bridge_frame(file: &mut std::fs::File) -> std::io::Result<Value> {
    let mut length = [0_u8; 4];
    file.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    let mut payload = vec![0_u8; length];
    file.read_exact(&mut payload)?;
    Ok(serde_json::from_slice(&payload).unwrap())
}

fn write_bridge_frame(file: &mut std::fs::File, value: &Value) -> std::io::Result<()> {
    let payload = serde_json::to_vec(value).unwrap();
    file.write_all(&(payload.len() as u32).to_le_bytes())?;
    file.write_all(&payload)?;
    file.flush()
}

fn default_bridge_response(method: &str, params: &Value) -> Value {
    match method {
        "KeepAlive" => json!("KeepAlive"),
        "Extension.GetVersion" => json!("test-extension"),
        "chrome.query" => json!([1]),
        "chrome.create" => json!(1),
        "chrome.executeJavaScriptInBackground"
            if params["code"]
                .as_str()
                .unwrap_or("")
                .contains("chrome.tabs.create") =>
        {
            json!({"id":1,"url":"https://example.com/","title":"Example Domain","status":"loading"})
        }
        "chrome.executeJavaScriptInBackground"
            if params["code"]
                .as_str()
                .unwrap_or("")
                .contains("JSON.stringify({ua:") =>
        {
            json!("{\"ua\":\"Edg/130.0\",\"brands\":[]}")
        }
        "browser.getInfo" | "chrome.getTab" => {
            json!({"url":"https://example.com/","title":"Example Domain","active":true})
        }
        "debugger.sendCommand" if params["method"] == "Runtime.evaluate" => {
            let expression = params["commandParam"]["expression"].as_str().unwrap_or("");
            let value = if expression.contains("JSON.stringify({ua:") {
                json!("{\"ua\":\"Edg/130.0\",\"brands\":[]}")
            } else if expression.contains("$$.rect(el)") {
                json!({"x":100,"y":100,"w":20,"h":20})
            } else if expression.contains("return window.__xbotPythonLocator") {
                json!({"steps":[{"kind":"element","xpath":"//*[@id='test']","css":"#test"}],"origin":"https://example.com"})
            } else if expression.contains("__xbotPreviewFrames") {
                json!([])
            } else if expression == "location.origin" {
                json!("https://example.com")
            } else if expression.contains("ariaSnapshot(document.body") {
                json!("### AccTree\n- textbox Name [ref=e4]\n")
            } else if expression.contains("document.readyState") {
                json!("complete")
            } else if expression.contains("document.title") {
                json!("Example Domain")
            } else if expression.contains("location.href") {
                json!("https://example.com/")
            } else if expression.contains("window.__pwIS") {
                json!("cached")
            } else {
                json!(true)
            };
            json!({"result":{"value":value}})
        }
        _ => json!({}),
    }
}

#[test]
fn mock_mcp_accepts_delayed_request_headers_and_body() {
    let server = MockMcp::new(
        |request| json!({"structuredContent":{"received":request["params"]["arguments"]}}),
    );
    let address = server
        .endpoint
        .strip_prefix("http://")
        .unwrap()
        .strip_suffix("/mcp")
        .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let body = json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"delayed.request","arguments":{"value":"once"}}
    })
    .to_string();

    // A TCP connection can arrive before either the HTTP headers or body.
    // Nonblocking accepted sockets on Windows must not treat this as failure.
    thread::sleep(Duration::from_millis(100));
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    thread::sleep(Duration::from_millis(100));
    stream.write_all(body.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let payload = response.split_once("\r\n\r\n").unwrap().1;
    let result: Value = serde_json::from_str(payload).unwrap();
    assert_eq!(
        result["result"]["structuredContent"]["received"]["value"],
        "once"
    );
    assert_eq!(server.calls(), ["delayed.request"]);
}

#[test]
fn mock_cleanup_preserves_primary_panic_and_propagates_worker_failure() {
    let panicking_mock = || MockMcp {
        endpoint: String::new(),
        requests: Arc::new(Mutex::new(Vec::new())),
        stop: Arc::new(AtomicBool::new(false)),
        worker: Some(thread::spawn(|| panic!("mock worker failure"))),
    };
    let failure = std::panic::catch_unwind(|| drop(panicking_mock())).unwrap_err();
    assert_eq!(failure.downcast_ref::<&str>(), Some(&"mock worker failure"));

    let failure = std::panic::catch_unwind(|| {
        let _mock = panicking_mock();
        panic!("primary test failure");
    })
    .unwrap_err();
    assert_eq!(
        failure.downcast_ref::<&str>(),
        Some(&"primary test failure")
    );
}

fn studio_fixture(request: &Value) -> Value {
    let content = match request["params"]["name"].as_str().unwrap_or("") {
        "app.get_info" => {
            json!({"app":{"app_id":"11111111-1111-1111-1111-111111111111"},"flows":{"active_flow_id":"main"}})
        }
        "app.list_flows" => {
            json!({"flows":[{"flow_id":"main","flow_name":"主流程","flow_kind":"code"}]})
        }
        "diagnostics.snapshot" => json!({"static_errors":[]}),
        _ => json!({}),
    };
    json!({"structuredContent":content})
}

#[test]
fn raw_stdin_is_executed_once_and_mcp_errors_cannot_report_success() {
    let server = MockMcp::new(
        |request| json!({"structuredContent":{"received":request["params"]["arguments"]}}),
    );
    let value = envelope(
        &invoke(
            &["tool", "studio", "call", "example", "-"],
            Some("{\"value\":42}"),
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(value["data"]["received"]["value"], 42);
    assert_eq!(server.calls(), ["example"]);
    let server = MockMcp::new(
        |_| json!({"isError":true,"content":[{"type":"text","text":"backend failure"}]}),
    );
    let result = invoke(
        &["tool", "studio", "call", "example"],
        None,
        Some(&server.endpoint),
    );
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let value: Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(value["ok"], false);
}

#[test]
fn application_assertion_blocks_writes_to_another_application() {
    let server = MockMcp::new(studio_fixture);
    let value = envelope(
        &invoke(
            &[
                "flow",
                "code",
                "write",
                "main",
                "--file",
                "-",
                "--expect-app",
                "22222222-2222-2222-2222-222222222222",
            ],
            Some("print('safe')"),
            Some(&server.endpoint),
        ),
        5,
    );
    assert_eq!(value["ok"], false);
    assert_eq!(server.calls(), ["app.get_info"]);
}

#[test]
fn app_exit_previews_native_close_without_backend_calls() {
    let server = MockMcp::new(studio_fixture);
    let help = invoke(&["help", "app", "exit"], None, Some(&server.endpoint));
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(text.contains("退出编辑器返回主页面"));
    assert!(!text.contains("上传"));
    assert!(!text.contains("保存/同步"));
    let schema = envelope(
        &invoke(&["schema", "app", "exit"], None, Some(&server.endpoint)),
        0,
    );
    assert_eq!(schema["data"]["effects"], json!(["write", "close_studio"]));
    assert_eq!(schema["data"]["requires_studio"], true);
    assert_eq!(schema["data"]["supports_dry_run"], true);
    let preview = envelope(
        &invoke(
            &[
                "app",
                "exit",
                "--expect-app",
                "11111111-1111-1111-1111-111111111111",
                "--dry-run",
                "--json",
            ],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(preview["data"]["action"], "app.exit");
    assert_eq!(
        preview["data"]["arguments"]["shell_args"],
        json!(["studio", "current", "sync"])
    );
    assert_eq!(preview["data"]["validation"]["runtime"], "not_checked");
    assert!(server.calls().is_empty());
}

#[test]
fn app_exit_rejects_a_different_app_before_invoking_native_sync() {
    let server = MockMcp::new(studio_fixture);
    let value = envelope(
        &invoke(
            &[
                "app",
                "exit",
                "--expect-app",
                "22222222-2222-2222-2222-222222222222",
                "--json",
            ],
            None,
            Some(&server.endpoint),
        ),
        5,
    );
    assert_eq!(value["error"]["code"], "APP_MISMATCH");
    assert_eq!(server.calls(), ["app.get_info"]);
}

#[test]
fn activity_exit_is_discoverable_offline_and_old_sync_names_are_rejected() {
    let server = MockMcp::new(studio_fixture);
    for group in ["app", "activity"] {
        let help = invoke(&["help", group, "exit"], None, Some(&server.endpoint));
        assert!(help.status.success());
        assert!(String::from_utf8_lossy(&help.stdout).contains("退出编辑器返回主页面"));
        let preview = envelope(
            &invoke(
                &[group, "exit", "--dry-run", "--json"],
                None,
                Some(&server.endpoint),
            ),
            0,
        );
        assert_eq!(preview["data"]["action"], format!("{group}.exit"));
        assert_eq!(
            preview["data"]["arguments"]["shell_args"],
            json!(["studio", "current", "sync"])
        );
        envelope(
            &invoke(&[group, "sync", "--json"], None, Some(&server.endpoint)),
            2,
        );
    }
    assert!(server.calls().is_empty());
}

#[test]
fn window_screenshot_is_discoverable_and_preview_validates_inputs_without_capture() {
    let schema = envelope(&invoke(&["schema", "win32", "screenshot"], None, None), 0);
    assert_eq!(schema["data"]["requires_studio"], false);
    assert_eq!(schema["data"]["supports_dry_run"], true);
    let preview = envelope(
        &invoke(
            &[
                "win32",
                "screenshot",
                "--hwnd",
                "0x7b",
                "--pid",
                "42",
                "--dry-run",
                "--json",
            ],
            None,
            None,
        ),
        0,
    );
    assert_eq!(preview["data"]["target"]["hwnd"], 123);
    assert_eq!(preview["data"]["backend"], "PrintWindow");
    assert_eq!(preview["data"]["activate"], false);
    assert_eq!(preview["data"]["restore"], false);
    assert_eq!(preview["data"]["snapshot_after"], false);
    for options in [
        vec!["--hwnd", "wrong"],
        vec!["--quality", "75"],
        vec!["--output", ""],
        vec!["--timeout", "0"],
        vec!["--image-format", "gif"],
    ] {
        let mut args = vec![
            "win32",
            "screenshot",
            "--hwnd",
            "123",
            "--pid",
            "42",
            "--dry-run",
            "--json",
        ];
        // Avoid duplicate hwnd: the invalid-value case supplies its own target flag.
        if options[0] == "--hwnd" {
            args = vec!["win32", "screenshot", "--pid", "42", "--dry-run", "--json"];
        }
        args.extend(options);
        envelope(&invoke(&args, None, None), 2);
    }
}

#[test]
fn web_screenshot_uses_new_upstream_protocol_without_requesting_an_element_snapshot() {
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jg2kAAAAASUVORK5CYII=";
    let server = MockBridge::new(move |method, _| {
        (method == "browser.captureVisibleArea").then(|| json!(png))
    });
    let value = envelope(
        &invoke(
            &["web", "screenshot", "--json"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(value["data"]["image_base64"], png);
    assert!(value["data"].get("snapshot").is_none());
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r["method"] == "browser.captureVisibleArea")
            .count(),
        1
    );
    assert!(!requests
        .iter()
        .any(|r| r["params"]["commandParam"]["expression"]
            .as_str()
            .unwrap_or("")
            .contains("ariaSnapshot(document.body")));
}

#[test]
fn verify_does_not_succeed_without_a_run_handle() {
    let server = MockMcp::new(studio_fixture);
    let result = invoke(
        &["flow", "verify", "main", "--timeout", "1"],
        None,
        Some(&server.endpoint),
    );
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let value: Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(value["ok"], false);
    assert_ne!(value["data"]["verified"], true);
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|name| name.as_str() == "app.run")
            .count(),
        1
    );
}

#[test]
fn wait_uses_existing_run_without_starting_a_second_run() {
    let server = MockMcp::new(|request| {
        assert_eq!(request["params"]["name"], "app.wait_run_finish");
        assert_eq!(request["params"]["arguments"]["run_id"], "existing-run");
        json!({"structuredContent":{"run_id":"existing-run", "terminal_status":"completed","run_succeeded":true,"result":{"outputs":{"answer":42}}}})
    });
    let value = envelope(
        &invoke(
            &["flow", "wait", "existing-run", "--timeout", "5"],
            None,
            Some(&server.endpoint),
        ),
        0,
    );
    assert_eq!(value["data"]["run_id"], "existing-run");
    assert_eq!(server.calls(), ["app.wait_run_finish"]);
}

#[test]
fn write_keeps_applied_evidence_when_followup_diagnostics_fail() {
    let server = MockMcp::new(|request| match request["params"]["name"].as_str() {
        Some("codeflow.write") => {
            assert_eq!(request["params"]["arguments"]["content"], "print('once')\n");
            json!({"structuredContent":{"success":true,"revision":"written-once"}})
        }
        Some("diagnostics.snapshot") => {
            json!({"isError":true,"content":[{"type":"text","text":"diagnostics unavailable"}]})
        }
        _ => studio_fixture(request),
    });
    let value = envelope(
        &invoke(
            &["flow", "code", "write", "main", "--file", "-"],
            Some("print('once')\n"),
            Some(&server.endpoint),
        ),
        1,
    );
    assert_eq!(value["error"]["code"], "MUTATION_DIAGNOSTICS_FAILED");
    assert_eq!(value["error"]["retryable"], false);
    assert_eq!(value["data"]["applied"], true);
    assert_eq!(value["data"]["result"]["revision"], "written-once");
    assert_eq!(
        server
            .calls()
            .iter()
            .filter(|name| name.as_str() == "codeflow.write")
            .count(),
        1
    );
}

#[test]
fn static_check_never_runs_and_verify_stops_on_static_errors() {
    let server = MockMcp::new(|request| {
        if request["params"]["name"] == "diagnostics.snapshot" {
            json!({"structuredContent":{"static_errors":[{"message":"invalid code"}]}})
        } else {
            studio_fixture(request)
        }
    });
    for command in ["check", "verify"] {
        let value = envelope(
            &invoke(&["flow", command, "main"], None, Some(&server.endpoint)),
            1,
        );
        assert_eq!(value["data"]["executed"], false);
    }
    assert!(!server.calls().iter().any(|name| name == "app.run"));
}

#[test]
fn completion_without_success_evidence_is_not_success() {
    let server = MockMcp::new(
        |_| json!({"structuredContent":{"run_id":"existing-run","terminal_status":"completed","run_succeeded":null}}),
    );
    let value = envelope(
        &invoke(
            &["flow", "wait", "existing-run"],
            None,
            Some(&server.endpoint),
        ),
        6,
    );
    assert_eq!(value["error"]["code"], "FLOW_RUN_UNKNOWN");
    assert_eq!(value["error"]["retryable"], false);
}
