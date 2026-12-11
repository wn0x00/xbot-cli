//! Run the selector worker in an invocation-owned directory; retain only recovery files.
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::runtime::{self, BackendError, CmdOut, Res};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Res<Self> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("xbot-selector-{}-{nonce}", std::process::id()));
        fs::create_dir(&path)
            .map_err(|error| BackendError::new("FILE_WRITE", error.to_string()))?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read_report(out: &Path) -> Option<Value> {
    fs::read(out)
        .ok()
        .and_then(|content| serde_json::from_slice(&content).ok())
        .filter(Value::is_object)
}

fn retain_failure(error: &mut BackendError, out: &Path, destination: &Path) -> Res<()> {
    let mut report =
        read_report(out).unwrap_or_else(|| json!({"ok":false,"applied":null,"phase":"unknown"}));
    report["ok"] = json!(false);
    report["error"] = json!({"code":error.code,"message":error.message});
    report["receipt"] = json!(destination);
    // Keep the outcome even if retaining a receipt fails.
    error.data = Some(report.clone());
    fs::create_dir_all(destination.parent().expect("receipt directory"))
        .map_err(|failure| BackendError::new("FILE_WRITE", failure.to_string()))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|failure| BackendError::new("FILE_WRITE", failure.to_string()))?;
    file.write_all(&serde_json::to_vec_pretty(&report).expect("selector receipt"))
        .map_err(|failure| BackendError::new("FILE_WRITE", failure.to_string()))
}

fn prune_failures(current: &Path) -> std::io::Result<()> {
    let mut files = Vec::new();
    for entry in fs::read_dir(current.parent().expect("receipt directory"))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(id) = name
            .strip_prefix("xbot-selector-")
            .and_then(|name| name.strip_suffix(".json"))
        else {
            continue;
        };
        if !id
            .split_once('-')
            .is_some_and(|(pid, nonce)| pid.parse::<u32>().is_ok() && nonce.parse::<u128>().is_ok())
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        files.push((entry.metadata()?.modified()?, entry.path()));
    }
    files.sort_by(|a, b| b.cmp(a));
    let mut remaining = 4;
    for (_, path) in files {
        if path == current {
            continue;
        }
        if remaining > 0 {
            remaining -= 1;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn run(args: Vec<OsString>, python: &OsString, timeout: u64, scratch: &Path) -> Res<CmdOut> {
    let script = scratch.join("store.py");
    fs::write(&script, include_str!("store.py"))
        .map_err(|error| BackendError::new("FILE_WRITE", error.to_string()))?;
    let mut command = Command::new(python);
    command.args(["-I", "-B", "-X", "utf8"]);
    command.arg(script).args(args);
    command.arg("--out").arg(scratch.join("receipt.json"));
    command.arg("--backup-root").arg(
        std::env::temp_dir()
            .join("xbot-cli")
            .join("selector-backups"),
    );
    command.arg("--cli").arg(
        std::env::current_exe()
            .map_err(|error| BackendError::new("INTERNAL", error.to_string()))?,
    );
    command
        .arg("--shell-cli")
        .arg(runtime::installation::shell().path);
    crate::web::session::inherit_for_worker(&mut command);
    let output = runtime::run_capture(command, timeout).map_err(|error| {
        if error.code == "SHELL_CLI_MISSING" {
            BackendError::new(
                "SELECTOR_RUNTIME_MISSING",
                "元素库操作需要可用 Python 解释器",
            )
            .with_hint("用 selector --python 或 XBOT_UIA_PYTHON 指定解释器")
        } else {
            error.with_retryable(false)
        }
    })?;
    if output.stdout_truncated || output.stderr_truncated {
        return Err(BackendError::new(
            "SELECTOR_RESPONSE_INVALID",
            "元素库操作输出不完整；先核对回执和实际结果，不要重复写入",
        ));
    }
    let streams = if output.status.success() {
        [&output.stdout, &output.stderr]
    } else {
        [&output.stderr, &output.stdout]
    };
    let parsed: Value = serde_json::from_str(streams[0].trim())
        .or_else(|_| serde_json::from_str(streams[1].trim()))
        .map_err(|_| {
            BackendError::new("SELECTOR_RESPONSE_INVALID", "元素库 worker 未返回完整 JSON")
        })?;
    if !output.status.success() || parsed["ok"] == false {
        return Err(BackendError::new(
            parsed["error"]["code"]
                .as_str()
                .unwrap_or("SELECTOR_OPERATION_FAILED"),
            parsed["error"]["message"]
                .as_str()
                .unwrap_or("元素库操作未完成；先核对回执"),
        ));
    }
    let report = read_report(&scratch.join("receipt.json"))
        .filter(|report| parsed["ok"] == true && report["ok"] == true)
        .ok_or_else(|| {
            BackendError::new("SELECTOR_RESPONSE_INVALID", "元素库 worker 缺少成功回执")
        })?;
    let warnings = report["backup_cleanup_error"]
        .as_str()
        .map(|error| vec![format!("旧备份未能全部清理: {error}")])
        .unwrap_or_default();
    Ok((report, warnings))
}

pub(super) fn execute(args: Vec<OsString>, python: &OsString, timeout: u64) -> Res<CmdOut> {
    let scratch = Scratch::new()?;
    let result = run(args, python, timeout, &scratch.0).map_err(|mut error| {
        let destination = std::env::temp_dir()
            .join("xbot-cli")
            .join("selector-errors")
            .join(scratch.0.file_name().expect("invocation name"))
            .with_extension("json");
        if let Err(failure) =
            retain_failure(&mut error, &scratch.0.join("receipt.json"), &destination)
        {
            if let Some(data) = error.data.as_mut() {
                data.as_object_mut()
                    .expect("receipt object")
                    .remove("receipt");
                data["receipt_error"] = json!(failure.message);
            }
        } else if let Err(failure) = prune_failures(&destination) {
            if let Some(data) = error.data.as_mut() {
                data["receipt_cleanup_error"] = json!(failure.to_string());
            }
        }
        error.with_retryable(false)
    });
    // The directory includes the extracted worker, capture JSON/PNG and transient receipt.
    // User-supplied --file inputs and screenshots in the application are outside it.
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_files_are_removed_without_touching_the_retained_backup() {
        let scratch = Scratch::new().unwrap();
        let directory = scratch.0.clone();
        for name in [
            "store.py",
            "receipt.json",
            "receipt.capture.json",
            "receipt.capture.png",
        ] {
            fs::write(directory.join(name), b"transient").unwrap();
        }
        let retained = directory.with_extension("selectorsV2.backup.xml");
        fs::write(&retained, b"backup").unwrap();
        drop(scratch);
        assert!(!directory.exists());
        assert_eq!(fs::read(&retained).unwrap(), b"backup");
        fs::remove_file(retained).unwrap();
    }

    #[test]
    fn failure_receipt_survives_and_preserves_applied_state() {
        let scratch = Scratch::new().unwrap();
        let report = scratch.0.join("receipt.json");
        fs::write(
            &report,
            br#"{"ok":false,"applied":true,"phase":"reload","backup":"backup.xml"}"#,
        )
        .unwrap();
        let destination = scratch.0.with_extension("json");
        let mut error = BackendError::new("SELECTOR_OPERATION_FAILED", "reload failed");
        retain_failure(&mut error, &report, &destination).unwrap();
        drop(scratch);
        let retained = read_report(&destination).unwrap();
        assert_eq!(retained["applied"], true);
        assert_eq!(retained["phase"], "reload");
        assert_eq!(retained["backup"], "backup.xml");
        assert_eq!(retained["error"]["message"], "reload failed");
        fs::remove_file(destination).unwrap();
    }

    #[test]
    fn failure_before_transaction_keeps_an_unknown_outcome_without_inventing_success() {
        let scratch = Scratch::new().unwrap();
        let destination = scratch.0.with_extension("json");
        let mut error = BackendError::new("TIMEOUT", "worker timed out");
        retain_failure(&mut error, &scratch.0.join("missing.json"), &destination).unwrap();
        let retained = read_report(&destination).unwrap();
        assert_eq!(retained["applied"], Value::Null);
        assert_eq!(retained["ok"], false);
        fs::remove_file(destination).unwrap();
    }

    #[test]
    fn failure_receipts_are_bounded_without_deleting_other_files() {
        let scratch = Scratch::new().unwrap();
        let unrelated = scratch.0.join("user.json");
        fs::write(&unrelated, b"keep").unwrap();
        let mut receipts = Vec::new();
        for index in 0..8 {
            let path = scratch.0.join(format!("xbot-selector-123-{index}.json"));
            fs::write(&path, b"{}").unwrap();
            receipts.push(path);
        }
        // Protect this invocation's receipt even when its timestamp is older.
        prune_failures(&receipts[0]).unwrap();
        assert!(receipts[0].exists());
        assert_eq!(receipts.iter().filter(|path| path.exists()).count(), 5);
        assert_eq!(fs::read(unrelated).unwrap(), b"keep");
    }
}
