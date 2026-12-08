//! Exercise the embedded engines from a directory with no installed Skills.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "xbot-maintenance-test-{}-{} 空间",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn invoke(&self, args: &[&str]) -> (Output, Value) {
        let output = Command::new(env!("CARGO_BIN_EXE_xbot-cli"))
            .args(args)
            .arg("--json")
            .current_dir(&self.0)
            .env("XBOT_SHELL_CLI", self.0.join("missing-backend.exe"))
            .env("XBOT_MCP_ENDPOINT", "http://127.0.0.1:1/mcp")
            .output()
            .unwrap();
        let bytes = if output.status.success() {
            &output.stdout
        } else {
            &output.stderr
        };
        let value =
            serde_json::from_slice(bytes).unwrap_or_else(|e| panic!("{args:?}: {e}: {output:?}"));
        (output, value)
    }
    fn write(&self, name: &str, value: Value) {
        fs::write(
            self.0.join(name),
            serde_json::to_vec_pretty(&value).unwrap(),
        )
        .unwrap();
    }
    fn read(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.0.join(name)).unwrap()).unwrap()
    }
    fn node(&self, source: &str) {
        let output = Command::new(std::env::var_os("XBOT_NODE").unwrap_or_else(|| "node".into()))
            .args(["-e", source])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/maintenance/assets"))
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
        assert!(self
            .0
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("xbot-maintenance-test-"));
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn all_resources_export_without_skills_and_never_overwrite() {
    let scratch = Scratch::new();
    let (output, list) = scratch.invoke(&["maintain", "resources"]);
    assert!(output.status.success());
    let resources = list["data"]["resources"].as_array().unwrap();
    assert_eq!(resources.len(), 13);
    for resource in resources {
        let name = resource["name"].as_str().unwrap();
        let file = format!("{name}.export");
        let (output, value) = scratch.invoke(&["maintain", "export", name, "--out", &file]);
        assert!(output.status.success(), "{value}");
        assert_eq!(value["data"]["executed"], false);
        if resource["kind"] == "json_template" {
            assert!(scratch.read(&file).is_object() || scratch.read(&file).is_array());
        } else {
            assert!(fs::read_to_string(scratch.0.join(&file))
                .unwrap()
                .contains("def "));
        }
        let original = fs::read(scratch.0.join(&file)).unwrap();
        let (output, value) = scratch.invoke(&["maintain", "export", name, "--out", &file]);
        assert!(!output.status.success());
        assert_eq!(value["error"]["code"], "OUTPUT_EXISTS");
        assert_eq!(fs::read(scratch.0.join(&file)).unwrap(), original);
    }
    assert!(!scratch.0.join(".agents").exists());
}

fn metadata_fixture(scratch: &Scratch) {
    fs::create_dir(scratch.0.join("app")).unwrap();
    fs::create_dir(scratch.0.join("app/.dev")).unwrap();
    let function = "xbot_extensions.activity_test.internal";
    let block = "xbot_extensions.activity_test.内部模块";
    scratch.write("app/package.json", json!({"uuid":"offline-test-app", "activity_code":"activity_test", "flow_groups":[], "flows":[{"name":"内部模块", "filename":"internal", "opened":false, "groupName":null}]}));
    scratch.write("app/prototype.block.json", json!({"blocks":[{"name":block, "function":function, "hidden":true, "comment":"内部模块", "inputs":[], "outputs":[]}]}));
    scratch.write(
        "app/.dev/internal.flow.json",
        json!({"parameters":[], "blocks":[]}),
    );
    fs::write(scratch.0.join("app/__init__.py"), "from . import package\n").unwrap();
    fs::write(
        scratch.0.join("app/internal.py"),
        "raise RuntimeError('业务源码禁止执行')\n",
    )
    .unwrap();
    fs::write(
        scratch.0.join("app/prototype.activity.xml"),
        "<root><item kind='module' name='xbot_extensions.activity_test'/></root>",
    )
    .unwrap();
    scratch.write("policy.json", json!({"schema_version":1,"app_id":"offline-test-app","namespace":"xbot_extensions.activity_test","flows":[{"filename":"internal","state":"internal","function":function,"block":block,"group":null}],"allowed_file_changes":[],"allowed_json_changes":{}}));
}

#[test]
fn metadata_snapshot_roundtrips_and_reports_review_and_protected_changes() {
    let scratch = Scratch::new();
    metadata_fixture(&scratch);
    let (output, value) = scratch.invoke(&[
        "maintain",
        "metadata",
        "snapshot",
        "--app-dir",
        "app",
        "--app-id",
        "offline-test-app",
        "--out",
        "baseline.json",
    ]);
    assert!(output.status.success(), "{value}");
    assert_eq!(scratch.read("baseline.json")["consistent_read"], true);
    assert!(scratch.read("baseline.json").get("ok").is_none());
    let (output, value) = scratch.invoke(&[
        "maintain",
        "metadata",
        "check",
        "--app-dir",
        "app",
        "--policy",
        "policy.json",
        "--baseline",
        "baseline.json",
        "--out",
        "check.json",
    ]);
    assert!(output.status.success(), "{value}");
    assert_eq!(
        scratch.read("check.json")["status"],
        "no_findings_in_checked_rules"
    );
    assert_eq!(scratch.read("check.json")["acceptance_complete"], false);

    let (output, value) = scratch.invoke(&[
        "maintain",
        "metadata",
        "check",
        "--app-dir",
        "app",
        "--policy",
        "policy.json",
        "--out",
        "review.json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["error"]["code"], "MAINTENANCE_REVIEW_REQUIRED");
    assert_eq!(scratch.read("review.json")["status"], "needs_review");

    let mut package = scratch.read("app/package.json");
    package["flows"][0]["name"] = json!("未经允许的改名");
    scratch.write("app/package.json", package);
    let (output, value) = scratch.invoke(&[
        "maintain",
        "metadata",
        "check",
        "--app-dir",
        "app",
        "--policy",
        "policy.json",
        "--baseline",
        "baseline.json",
        "--out",
        "issues.json",
    ]);
    assert!(!output.status.success());
    assert_eq!(value["error"]["code"], "METADATA_ISSUES_FOUND");
    assert_eq!(value["error"]["retryable"], false);
    assert_eq!(scratch.read("issues.json")["status"], "issues_found");
    assert_eq!(scratch.read("baseline.json")["consistent_read"], true);
}

#[test]
fn usage_validation_preserves_bound_receipts_and_rejects_tampered_evidence() {
    let scratch = Scratch::new();
    scratch.node(r#"
const fs=require('node:fs'),path=require('node:path'),u=require(path.join(process.argv[1],'locator-usage.cjs'));
const locator="//button[@name='approve']";
const asset={app_id:'test-app',version:1,generated:{primary:{xpath:[locator]},alternatives:[]}};
const source={kind:'codeflow',text:'target = browser.find_by_xpath('+JSON.stringify(locator)+')\n'};
const input=u.makeInput({appId:'test-app',flowId:'test-flow',locator,asset,assetHash:u.hash(asset),source,python:process.env.XBOT_TEST_PYTHON||'python'});
const lines=input.source.text.split('\n');
const analysis={analysis_id:input.analysis_id,classification:'single',consumer:'one',callsite_ids:input.observations.calls.map(c=>c.id),evidence:input.observations.calls.map(c=>({callsite_id:c.id,line_start:c.line_start,line_end:c.line_end,quote:lines.slice(c.line_start-1,c.line_end).join('\n')})),reasoning:'The source uses the single-target query API.',uncertainties:[]};
fs.writeFileSync('input.json',JSON.stringify(input));fs.writeFileSync('analysis.json',JSON.stringify(analysis));
"#);
    let (output, value) = scratch.invoke(&[
        "maintain",
        "web",
        "usage",
        "validate",
        "--input",
        "input.json",
        "--analysis",
        "analysis.json",
        "--out",
        "receipt.json",
    ]);
    assert!(output.status.success(), "{value}");
    assert_eq!(
        scratch.read("receipt.json")["decision"]["single_repair_allowed"],
        true
    );
    assert_eq!(
        scratch.read("receipt.json")["decision"]["application_modified"],
        false
    );
    let mut analysis = scratch.read("analysis.json");
    analysis["evidence"][0]["quote"] = json!("伪造原文");
    scratch.write("analysis.json", analysis);
    let (output, value) = scratch.invoke(&[
        "maintain",
        "web",
        "usage",
        "validate",
        "--input",
        "input.json",
        "--analysis",
        "analysis.json",
        "--out",
        "rejected.json",
    ]);
    assert!(!output.status.success());
    assert_eq!(value["error"]["code"], "USAGE_EVIDENCE_MISMATCH");
    assert!(!scratch.0.join("rejected.json").exists());
}

#[test]
fn offline_windows_engine_resolves_identity_and_refuses_ambiguous_targets() {
    let scratch = Scratch::new();
    scratch.node(r#"
const fs=require('node:fs'),path=require('node:path'),l=require(path.join(process.argv[1],'win32/locator.cjs'));
const snapshot={schema_version:1,backend:'sky.window2',snapshot_id:'s1',window:{app:'Business.exe',id:42,title:'业务窗口'},nodes:[{index:0,parent:null,role:'window',name:'业务窗口',automation_id:'root',disabled:false},{index:1,parent:0,role:'button',name:'查询',automation_id:'query',disabled:false}]};
fs.writeFileSync('snapshot.json',JSON.stringify(snapshot));fs.writeFileSync('asset.json',JSON.stringify(l.capture(snapshot,1,'query-records')));
"#);
    let args = [
        "maintain",
        "windows",
        "query",
        "--snapshot",
        "snapshot.json",
        "--asset",
        "asset.json",
        "--out",
        "query.json",
    ];
    let (output, value) = scratch.invoke(&args);
    assert!(output.status.success(), "{value}");
    assert_eq!(scratch.read("query.json")["actions"], 0);
    assert_eq!(scratch.read("query.json")["index"], 1);
    let mut snapshot = scratch.read("snapshot.json");
    let mut duplicate = snapshot["nodes"][1].clone();
    duplicate["index"] = json!(2);
    snapshot["nodes"].as_array_mut().unwrap().push(duplicate);
    scratch.write("snapshot.json", snapshot);
    let (output, value) = scratch.invoke(&[
        "maintain",
        "windows",
        "repair",
        "--snapshot",
        "snapshot.json",
        "--asset",
        "asset.json",
        "--out",
        "ambiguous.json",
    ]);
    assert!(!output.status.success());
    assert_eq!(value["error"]["code"], "ELEMENT_AMBIGUOUS");
    assert_eq!(scratch.read("ambiguous.json")["actions"], 0);
}

#[test]
fn windows_normalize_capture_and_redact_outputs_are_directly_reusable() {
    let scratch = Scratch::new();
    scratch.write("observation.json", json!({"window":{"app":"Business.exe","id":42,"title":"业务窗口"},"accessibility":{"tree":"0 window 业务窗口 ID: root\n\t1 button 查询 ID: query Value: private\n"}}));
    for args in [
        vec![
            "maintain",
            "windows",
            "normalize",
            "--input",
            "observation.json",
            "--observation-id",
            "s1",
            "--out",
            "snapshot.json",
        ],
        vec![
            "maintain",
            "windows",
            "capture",
            "--snapshot",
            "snapshot.json",
            "--index",
            "1",
            "--purpose",
            "read-records",
            "--out",
            "asset.json",
        ],
        vec![
            "maintain",
            "windows",
            "query",
            "--snapshot",
            "snapshot.json",
            "--asset",
            "asset.json",
            "--out",
            "query.json",
        ],
        vec![
            "maintain",
            "windows",
            "redact",
            "--snapshot",
            "snapshot.json",
            "--allow-name",
            "查询",
            "--out",
            "redacted.json",
        ],
    ] {
        let (output, value) = scratch.invoke(&args);
        assert!(output.status.success(), "{args:?}: {value}");
    }
    assert_eq!(scratch.read("snapshot.json")["tree_complete"], "unverified");
    assert_eq!(
        scratch.read("asset.json")["baseline"]["identity_verified"],
        true
    );
    assert_eq!(scratch.read("query.json")["actions"], 0);
    assert_eq!(
        scratch.read("redacted.json")["nodes"][0]["name"],
        "<redacted>"
    );
    assert_eq!(scratch.read("redacted.json")["nodes"][1]["name"], "查询");
    assert_eq!(
        scratch.read("redacted.json")["nodes"][1]["value"],
        "<redacted>"
    );
    assert_eq!(
        scratch.read("snapshot.json")["nodes"][1]["value"],
        "private"
    );
}

#[test]
fn native_schema_exposes_online_context_and_request_defined_confirmation() {
    let scratch = Scratch::new();
    for (path, context, confirmation) in [
        (vec!["maintain", "metadata", "check"], "local", "none"),
        (
            vec!["maintain", "web", "usage", "validate"],
            "local",
            "none",
        ),
        (vec!["maintain", "web", "propose"], "studio", "none"),
        (
            vec!["maintain", "windows", "uia"],
            "windows_uia",
            "when_interacting_or_repairing",
        ),
    ] {
        let mut args = vec!["schema"];
        args.extend(path.iter().copied());
        let (output, value) = scratch.invoke(&args);
        assert!(output.status.success(), "{value}");
        assert_eq!(value["data"]["name"], path.join(" "));
        assert_eq!(value["data"]["context"], context);
        assert_eq!(value["data"]["requires_studio"], context == "studio");
        assert_eq!(value["data"]["confirmation"], confirmation);
        assert_eq!(value["data"]["supports_dry_run"], true);
    }
}

#[test]
fn preview_and_confirmation_do_not_start_a_worker_or_change_inputs() {
    let scratch = Scratch::new();
    scratch.write(
        "request.json",
        json!({"mode":"query","asset":{},"activate_window":true}),
    );
    let original = fs::read(scratch.0.join("request.json")).unwrap();
    let args = [
        "maintain",
        "windows",
        "uia",
        "--request",
        "request.json",
        "--out",
        "result.json",
        "--python",
        "missing-python.exe",
    ];
    let mut preview_args = args.to_vec();
    preview_args.push("--dry-run");
    let (output, value) = scratch.invoke(&preview_args);
    assert!(output.status.success(), "{value}");
    assert_eq!(value["data"]["action"], "maintain.windows.uia");
    assert_eq!(value["data"]["confirmation_required"], true);
    assert_eq!(value["data"]["validation"]["runtime"], "not_checked");
    let (output, value) = scratch.invoke(&args);
    assert_eq!(output.status.code(), Some(10));
    assert_eq!(value["error"]["code"], "CONFIRMATION_REQUIRED");
    let mut confirmed = args.to_vec();
    confirmed.push("--yes");
    let (output, value) = scratch.invoke(&confirmed);
    assert!(!output.status.success());
    assert_eq!(value["error"]["code"], "MAINTENANCE_RUNTIME_MISSING");
    assert!(!scratch.0.join("result.json").exists());
    assert_eq!(fs::read(scratch.0.join("request.json")).unwrap(), original);
}

#[test]
fn metadata_rejects_evidence_inside_application_and_malformed_json_offline() {
    let scratch = Scratch::new();
    metadata_fixture(&scratch);
    let (output, value) = scratch.invoke(&[
        "maintain",
        "metadata",
        "snapshot",
        "--app-dir",
        "app",
        "--app-id",
        "offline-test-app",
        "--out",
        "app/result.json",
        "--dry-run",
    ]);
    assert!(!output.status.success());
    assert_eq!(value["error"]["code"], "BAD_INPUT");
    fs::write(scratch.0.join("policy.json"), "invalid-json").unwrap();
    let (output, value) = scratch.invoke(&[
        "maintain",
        "metadata",
        "check",
        "--app-dir",
        "app",
        "--policy",
        "policy.json",
        "--out",
        "result.json",
        "--dry-run",
    ]);
    assert!(!output.status.success());
    assert_eq!(value["error"]["code"], "BAD_JSON");
    assert!(!scratch.0.join("result.json").exists());
}
