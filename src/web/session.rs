//! Caller session binding. A ref action never silently changes browser tabs.
use crate::runtime::{BackendError, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

#[derive(Serialize, Deserialize)]
pub struct Binding {
    pub pipe: String,
    pub tab_id: i64,
    pub document_id: Option<String>,
    pub updated: u64,
}

fn explicit() -> bool {
    ["XBOT_WEB_PIPE", "XBOT_WEB_TAB_ID"]
        .iter()
        .any(|key| std::env::var(key).is_ok_and(|v| !v.trim().is_empty()))
}

fn binding_parent(current: u32, parents: &HashMap<u32, u32>, launcher: Option<u32>) -> Option<u32> {
    let parent = *parents.get(&current)?;
    if launcher == Some(parent) {
        parents.get(&parent).copied()
    } else {
        Some(parent)
    }
}

fn shell_identity() -> Option<String> {
    // The npm launcher is short-lived; bind to its caller, not its Node PID.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut parents = HashMap::new();
        let mut found = Process32FirstW(snapshot, &mut entry).is_ok();
        while found {
            parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            found = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        let launcher = std::env::var("XBOT_CLI_LAUNCHER_PID")
            .ok()
            .and_then(|v| v.parse::<u32>().ok());
        let pid = binding_parent(std::process::id(), &parents, launcher)?;
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let result = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
        let _ = CloseHandle(process);
        result.ok()?;
        Some(format!(
            "p{pid}-{}-{}",
            created.dwHighDateTime, created.dwLowDateTime
        ))
    }
}

fn scoped_key(key: String, browser: Option<&str>) -> String {
    use base64::Engine;
    match browser {
        Some(browser) => format!(
            "{key}-browser-{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(browser.to_lowercase())
        ),
        None => key,
    }
}

fn agent_identity() -> Option<String> {
    use base64::Engine;
    // Agent tools may launch a new shell for every command; its PID is not a session.
    for (variable, prefix) in [
        ("CODEX_THREAD_ID", "codex-thread"),
        ("CODEX_SESSION_ID", "codex-session"),
    ] {
        if let Ok(name) = std::env::var(variable) {
            let name = name.trim();
            if !name.is_empty() {
                return Some(format!(
                    "{prefix}-{}",
                    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(name)
                ));
            }
        }
    }
    None
}

fn path(browser: Option<&str>) -> Option<PathBuf> {
    if explicit() {
        return None;
    }
    let key = if let Ok(key) = std::env::var("XBOT_CLI_WEB_BINDING") {
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return None;
        }
        key
    } else if let Ok(name) = std::env::var("XBOT_WEB_SESSION") {
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(name)
    } else {
        agent_identity().or_else(shell_identity)?
    };
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("xbot-cli")
            .join("web-sessions")
            .join(format!("{}.json", scoped_key(key, browser))),
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Internal workers spawn this same CLI; preserve the caller's tab and document binding.
pub(crate) fn inherit_for_worker(command: &mut std::process::Command) {
    if let Some(path) = path(None) {
        if let Some(key) = path.file_stem() {
            command.env("XBOT_CLI_WEB_BINDING", key);
        }
    }
}

pub fn load(browser: Option<&str>) -> Res<Option<Binding>> {
    let Some(path) = path(browser) else {
        return Ok(None);
    };
    let text = match fs::read(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(BackendError::new("WEB_SESSION_READ", error.to_string())),
    };
    let value: Binding = serde_json::from_slice(&text).map_err(|_| {
        BackendError::new(
            "WEB_SESSION_INVALID",
            "浏览器会话记录不完整；请先运行 web active 或 web open 重新绑定",
        )
    })?;
    if now().saturating_sub(value.updated) > 24 * 3600 {
        return Err(BackendError::new(
            "WEB_SESSION_EXPIRED",
            "浏览器会话已超过 24 小时；请运行 web active 或 web open 重新绑定，不会自动切换标签页",
        ));
    }
    Ok(Some(value))
}

pub fn save(
    pipe: &str,
    tab: i64,
    document: Option<&str>,
    browser: Option<&str>,
) -> std::io::Result<()> {
    let Some(path) = path(browser) else {
        return Ok(());
    };
    fs::create_dir_all(path.parent().unwrap())?;
    let value = Binding {
        pipe: pipe.into(),
        tab_id: tab,
        document_id: document.map(str::to_owned),
        updated: now(),
    };
    fs::write(path, serde_json::to_vec(&value)?)
}

pub fn clear(browser: Option<&str>) {
    if let Some(path) = path(browser) {
        let _ = fs::remove_file(path);
    }
}

// Keep one captured view per bound tab. Paging never traverses or renumbers DOM.
fn snapshot_path(pipe: &str, tab: i64, browser: Option<&str>) -> Option<PathBuf> {
    if let Some(binding) = path(browser) {
        return Some(binding.with_extension(format!("tab-{tab}.snapshot.json")));
    }
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    (pipe, tab, browser).hash(&mut hash);
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("xbot-cli")
            .join("web-sessions")
            .join(format!("explicit-{:016x}.snapshot.json", hash.finish())),
    )
}

pub fn save_snapshot(
    pipe: &str,
    tab: i64,
    browser: Option<&str>,
    data: &Value,
) -> std::io::Result<()> {
    let path = snapshot_path(pipe, tab, browser)
        .ok_or_else(|| std::io::Error::other("LOCALAPPDATA 不可用"))?;
    fs::create_dir_all(path.parent().unwrap())?;
    let temporary = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let result = (|| {
        fs::write(
            &temporary,
            serde_json::to_vec(&json!({"pipe":pipe,"tab_id":tab,"updated":now(),"data":data}))?,
        )?;
        fs::rename(&temporary, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&path);
    }
    result
}

pub fn load_snapshot(pipe: &str, tab: i64, browser: Option<&str>) -> Res<Value> {
    let missing = || {
        BackendError::new("WEB_SNAPSHOT_MISSING", "当前标签页没有可展开的快照").with_hint(
            "先运行 xbot-cli web snapshot；展开、分页和切换已有快照样式可携带 --snapshot <编号>",
        )
    };
    let path = snapshot_path(pipe, tab, browser).ok_or_else(missing)?;
    let bytes = fs::read(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            missing()
        } else {
            BackendError::new("WEB_SNAPSHOT_READ", error.to_string())
        }
    })?;
    let cache: Value = serde_json::from_slice(&bytes).map_err(|_| missing())?;
    if cache["pipe"] != pipe
        || cache["tab_id"] != tab
        || now().saturating_sub(cache["updated"].as_u64().unwrap_or(0)) > 24 * 3600
        || !cache["data"]["snapshot_id"].is_string()
    {
        return Err(missing());
    }
    Ok(cache["data"].clone())
}

pub fn clear_snapshot(pipe: &str, tab: i64, browser: Option<&str>) {
    if let Some(path) = snapshot_path(pipe, tab, browser) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Helper launched by session binding tests"]
    fn session_binding_child() {
        println!("binding_path={}", path(None).unwrap().display());
        if let Ok(mode) = std::env::var("XBOT_TEST_SESSION_MODE") {
            if mode == "save" {
                save("test-pipe", 42, Some("test-document"), Some("chrome")).unwrap();
                save_snapshot(
                    "test-pipe",
                    42,
                    Some("chrome"),
                    &json!({"snapshot_id":"test-snapshot"}),
                )
                .unwrap();
            }
            println!(
                "binding_document={:?}",
                load(Some("chrome")).unwrap().and_then(|b| b.document_id)
            );
            println!(
                "snapshot_id={:?}",
                load_snapshot("test-pipe", 42, Some("chrome"))
                    .ok()
                    .and_then(|v| v["snapshot_id"].as_str().map(str::to_owned))
            );
        }
    }

    #[test]
    fn agent_binding_and_snapshot_survive_separate_shell_processes() {
        let root = std::env::temp_dir().join(format!(
            "xbot-agent-session-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let shell = || {
            let mut command = std::process::Command::new("powershell.exe");
            command
                .args([
                    "-NoProfile", "-NonInteractive", "-Command",
                    "& $env:XBOT_TEST_SESSION_EXE --ignored --exact web::session::tests::session_binding_child --nocapture; exit $LASTEXITCODE",
                ])
                .env("XBOT_TEST_SESSION_EXE", std::env::current_exe().unwrap())
                .env("LOCALAPPDATA", &root)
                .env_remove("XBOT_WEB_PIPE")
                .env_remove("XBOT_WEB_TAB_ID")
                .env_remove("XBOT_CLI_WEB_BINDING")
                .env_remove("XBOT_WEB_SESSION")
                .env_remove("XBOT_CLI_LAUNCHER_PID")
                .env("CODEX_THREAD_ID", "test-thread")
                .env("CODEX_SESSION_ID", "test-session")
                .env("XBOT_TEST_SESSION_MODE", "load");
            command
        };
        let output = |command: &mut std::process::Command| {
            let output = command.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap()
        };
        let saved = output(shell().env("XBOT_TEST_SESSION_MODE", "save"));
        let loaded = output(&mut shell());
        let binding_path = |text: &str| {
            text.lines()
                .find(|line| line.starts_with("binding_path="))
                .unwrap()
                .to_owned()
        };
        assert_eq!(binding_path(&saved), binding_path(&loaded));
        assert!(loaded.contains("binding_document=Some(\"test-document\")"));
        assert!(loaded.contains("snapshot_id=Some(\"test-snapshot\")"));

        let other_thread = output(shell().env("CODEX_THREAD_ID", "other-thread"));
        assert_ne!(binding_path(&loaded), binding_path(&other_thread));
        assert!(other_thread.contains("binding_document=None"));
        assert!(other_thread.contains("snapshot_id=None"));

        let explicit = output(shell().env("XBOT_WEB_SESSION", "explicit-session"));
        let explicit_other_thread = output(
            shell()
                .env("XBOT_WEB_SESSION", "explicit-session")
                .env("CODEX_THREAD_ID", "other-thread"),
        );
        assert_eq!(
            binding_path(&explicit),
            binding_path(&explicit_other_thread)
        );
        assert_ne!(binding_path(&loaded), binding_path(&explicit));

        let session = output(shell().env_remove("CODEX_THREAD_ID"));
        let same_session = output(shell().env("CODEX_THREAD_ID", " "));
        assert_eq!(binding_path(&session), binding_path(&same_session));
        assert_ne!(binding_path(&loaded), binding_path(&session));

        let terminal = output(
            shell()
                .env_remove("CODEX_THREAD_ID")
                .env_remove("CODEX_SESSION_ID"),
        );
        let other_terminal = output(
            shell()
                .env_remove("CODEX_THREAD_ID")
                .env_remove("CODEX_SESSION_ID"),
        );
        assert_ne!(binding_path(&terminal), binding_path(&other_terminal));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn internal_worker_inherits_the_callers_binding() {
        let Some(expected) = path(None) else {
            return;
        };
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args([
            "--ignored",
            "--exact",
            "web::session::tests::session_binding_child",
            "--nocapture",
        ]);
        command
            .env_remove("XBOT_CLI_WEB_BINDING")
            .env_remove("XBOT_WEB_SESSION")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("CODEX_SESSION_ID");
        inherit_for_worker(&mut command);
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout)
            .contains(&format!("binding_path={}", expected.display())));
    }

    #[test]
    fn browser_scope_is_case_insensitive_and_does_not_share_default_binding() {
        let base = "shell".to_owned();
        assert_eq!(scoped_key(base.clone(), None), base);
        assert_ne!(
            scoped_key(base.clone(), Some("edge")),
            scoped_key(base.clone(), Some("chrome"))
        );
        assert_ne!(
            scoped_key(base.clone(), Some("edge")),
            scoped_key(base.clone(), None)
        );
        assert_eq!(
            scoped_key(base.clone(), Some("EDGE")),
            scoped_key(base, Some("edge"))
        );
        assert!(!scoped_key("shell".into(), Some("../browser")).contains('/'));
    }

    #[test]
    fn direct_calls_keep_their_actual_parent() {
        let parents = HashMap::from([(10, 20), (20, 30)]);
        assert_eq!(binding_parent(10, &parents, None), Some(20));
        assert_eq!(binding_parent(10, &parents, Some(999)), Some(20));
        assert_eq!(binding_parent(99, &parents, None), None);
    }

    #[test]
    fn separate_npm_invocations_share_the_calling_shell_not_the_launcher() {
        let parents = HashMap::from([(10, 20), (20, 30), (11, 21), (21, 30)]);
        assert_eq!(binding_parent(10, &parents, Some(20)), Some(30));
        assert_eq!(binding_parent(11, &parents, Some(21)), Some(30));
        assert_eq!(binding_parent(10, &parents, None), Some(20));
        assert_eq!(binding_parent(11, &parents, None), Some(21));
        assert_eq!(
            binding_parent(10, &HashMap::from([(10, 20)]), Some(20)),
            None
        );
    }
}
