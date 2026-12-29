//! Exercise the embedded Skill through the CLI in isolated workspace/home roots.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_SCRATCH: AtomicUsize = AtomicUsize::new(0);
const NAMES: [&str; 3] = ["xbot-cli", "xbot-activity-dev", "xbot-activity-fix"];

struct Scratch {
    root: PathBuf,
    workspace: PathBuf,
    home: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "xbot-skill-install-{}-{}",
            std::process::id(),
            NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let workspace = root.join("workspace");
        let home = root.join("home");
        fs::create_dir(&workspace).unwrap();
        fs::create_dir(&home).unwrap();
        Self {
            root,
            workspace,
            home,
        }
    }

    fn invoke(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xbot-cli"))
            .args(args)
            .current_dir(&self.workspace)
            .env("USERPROFILE", &self.home)
            .env("HOME", &self.home)
            .env("XBOT_SHELL_CLI", self.root.join("missing-backend.exe"))
            .env("XBOT_MCP_ENDPOINT", "http://127.0.0.1:1/mcp")
            .output()
            .unwrap()
    }

    fn skill_root(&self, global: bool) -> PathBuf {
        let base = if global { &self.home } else { &self.workspace };
        base.join(".agents").join("skills").join("xbot-cli")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let root = self.root.canonicalize().unwrap();
        let temporary = std::env::temp_dir().canonicalize().unwrap();
        assert_eq!(root.parent(), Some(temporary.as_path()));
        assert!(root
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("xbot-skill-install-"));
        fs::remove_dir_all(root).unwrap();
    }
}

fn resources(root: &Path) -> Vec<PathBuf> {
    fn visit(directory: &Path, root: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, root, files);
            } else {
                files.push(path.strip_prefix(root).unwrap().to_owned());
            }
        }
    }
    let mut files = Vec::new();
    visit(root, root, &mut files);
    files.sort();
    files
}

fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    resources(root)
        .into_iter()
        .map(|file| {
            let bytes = fs::read(root.join(&file)).unwrap();
            (file, bytes)
        })
        .collect()
}

fn success(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let mut result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["ok"], true);
    result["data"].take()
}

fn failure(output: Output) -> Value {
    assert!(
        !output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(output.stdout.is_empty());
    let mut result: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(result["ok"], false);
    result["error"].take()
}

fn assert_statuses(data: &Value, expected: [&str; 3]) {
    let skills = data["skills"].as_array().unwrap();
    assert_eq!(skills.len(), NAMES.len());
    for (name, status) in NAMES.into_iter().zip(expected) {
        let entry = skills.iter().find(|skill| skill["name"] == name).unwrap();
        assert_eq!(entry["status"], status, "{name}");
    }
}

fn assert_complete(output: Output, installed: &Path) -> Value {
    let data = success(output);
    assert_eq!(data["installed"], true);
    assert_eq!(data["path"], installed.to_string_lossy().as_ref());
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/xbot-cli");
    assert_resources(&data, &source, installed);
    let skills = data["skills"].as_array().unwrap();
    assert_eq!(skills.len(), NAMES.len());
    for (entry, name) in skills.iter().zip(NAMES) {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("skills")
            .join(name);
        let installed = installed.parent().unwrap().join(name);
        assert_eq!(entry["name"], name);
        assert_eq!(entry["path"], installed.to_string_lossy().as_ref());
        assert_resources(entry, &source, &installed);
    }
    data
}

fn assert_resources(entry: &Value, source: &Path, installed: &Path) {
    let expected = resources(source);
    assert_eq!(resources(installed), expected);
    let mut reported: Vec<PathBuf> = entry["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| {
            Path::new(path.as_str().unwrap())
                .strip_prefix(installed)
                .unwrap()
                .to_owned()
        })
        .collect();
    reported.sort();
    assert_eq!(reported, expected);
    for file in expected {
        assert!(
            matches!(
                file.extension().and_then(|s| s.to_str()),
                Some("md" | "yaml")
            ),
            "Skills must contain only guidance and metadata: {file:?}"
        );
        assert_eq!(
            fs::read(installed.join(&file)).unwrap(),
            fs::read(source.join(&file)).unwrap()
        );
    }
}

#[test]
fn workspace_install_contains_all_resources_and_is_repeatable() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    assert_complete(
        scratch.invoke(&["install", "--skills", "--json"]),
        &installed,
    );
    assert_complete(
        scratch.invoke(&["install", "--skills", "--json"]),
        &installed,
    );
    assert!(!scratch.skill_root(true).exists());
}

#[test]
fn global_install_uses_the_isolated_home() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(true);
    assert_complete(
        scratch.invoke(&["install", "--skills", "--global", "--json"]),
        &installed,
    );
    assert!(!scratch.skill_root(false).exists());
}

#[test]
fn modified_skills_need_force_and_are_fully_backed_up_before_replacement() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    let root = installed.parent().unwrap();
    let agents = root.parent().unwrap();
    assert_complete(scratch.invoke(&["skills", "install", "--json"]), &installed);
    fs::write(installed.join("SKILL.md"), "local override\n").unwrap();
    fs::create_dir(root.join("xbot-activity-dev/scripts")).unwrap();
    fs::write(
        root.join("xbot-activity-dev/scripts/local.bin"),
        [0, 255, 42],
    )
    .unwrap();
    fs::remove_file(root.join("xbot-activity-fix/references/web-repair.md")).unwrap();
    let original = snapshot(agents);
    let originals = NAMES.map(|name| (name, snapshot(&root.join(name))));

    // Each kind of change by itself counts: editing, adding, or removing a file.
    let check = success(scratch.invoke(&["skills", "check", "--json"]));
    assert_statuses(&check, ["modified"; 3]);
    assert_eq!(check["blocked"], true);
    assert_eq!(check["conflicts"], json!(NAMES));
    let preview = success(scratch.invoke(&["skills", "update", "--dry-run", "--json"]));
    assert_eq!(preview["plan"]["blocked"], true);
    assert_eq!(preview["plan"]["conflicts"], check["conflicts"]);
    let forced = success(scratch.invoke(&["skills", "update", "--dry-run", "--force", "--json"]));
    assert_eq!(forced["plan"]["blocked"], false);
    for args in [
        &["skills", "update", "--json"][..],
        &["skills", "install", "--yes", "--json"],
        &["install", "--skills", "--yes", "--json"],
    ] {
        let error = failure(scratch.invoke(args));
        assert_eq!(error["code"], "SKILL_CONFLICT");
        assert_eq!(snapshot(agents), original);
        assert!(!agents.join("skill-backups").exists());
    }

    let result = assert_complete(
        scratch.invoke(&["skills", "update", "--force", "--json"]),
        &installed,
    );
    let backups = result["backups"].as_array().unwrap();
    assert_eq!(backups.len(), originals.len());
    for (name, contents) in originals {
        let backup = backups.iter().find(|entry| entry["name"] == name).unwrap();
        assert_eq!(backup["original"], json!(root.join(name)));
        let archived = Path::new(backup["path"].as_str().unwrap());
        assert!(archived.starts_with(agents.join("skill-backups")));
        assert_eq!(snapshot(archived), contents);
    }
    assert_statuses(
        &success(scratch.invoke(&["skills", "check", "--json"])),
        ["current"; 3],
    );
}

#[test]
fn unmanaged_last_skill_blocks_missing_installs_and_legacy_migration_together() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    let root = installed.parent().unwrap();
    let agents = root.parent().unwrap();
    for name in ["xbot-cli-doc", "xbot-activity-fix"] {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(root.join(name).join("SKILL.md"), name).unwrap();
    }
    let original = snapshot(agents);
    let check = success(scratch.invoke(&["skills", "check", "--json"]));
    assert_statuses(&check, ["missing", "missing", "unmanaged"]);
    assert_eq!(check["blocked"], true);
    assert_eq!(check["conflicts"], json!(["xbot-activity-fix"]));
    let error = failure(scratch.invoke(&["install", "--skills", "--json"]));
    assert_eq!(error["code"], "SKILL_CONFLICT");
    assert_eq!(snapshot(agents), original);
    assert!(!installed.exists());
    assert!(!root.join("xbot-activity-dev").exists());
    assert!(!agents.join("skill-backups").exists());

    let data = assert_complete(
        scratch.invoke(&["install", "--skills", "--force", "--json"]),
        &installed,
    );
    assert!(!root.join("xbot-cli-doc").exists());
    let backups = data["backups"].as_array().unwrap();
    assert_eq!(backups.len(), 2);
    for name in ["xbot-cli-doc", "xbot-activity-fix"] {
        let backup = backups.iter().find(|entry| entry["name"] == name).unwrap();
        let archived = Path::new(backup["path"].as_str().unwrap());
        assert!(archived.starts_with(agents.join("skill-backups")));
        assert_eq!(fs::read_to_string(archived.join("SKILL.md")).unwrap(), name);
    }
}

#[test]
fn check_is_read_only_and_distinguishes_workspace_home_and_missing_state() {
    let scratch = Scratch::new();
    let check = success(scratch.invoke(&["skills", "check", "--json"]));
    assert_statuses(&check, ["missing"; 3]);
    assert_eq!(check["blocked"], false);
    assert!(!scratch.workspace.join(".agents").exists());
    let global = scratch.skill_root(true);
    assert_complete(
        scratch.invoke(&["skills", "install", "--global", "--json"]),
        &global,
    );
    let check_global = || success(scratch.invoke(&["skills", "check", "--global", "--json"]));
    assert_statuses(&check_global(), ["current"; 3]);
    assert_statuses(
        &success(scratch.invoke(&["skills", "check", "--json"])),
        ["missing"; 3],
    );

    // Exact official copies are identifiable even without the state file.
    let state = scratch.home.join(".agents/xbot-cli-skills.json");
    fs::remove_file(&state).unwrap();
    assert_statuses(&check_global(), ["current"; 3]);
    fs::write(global.join("SKILL.md"), "user-owned").unwrap();
    assert_statuses(&check_global(), ["unmanaged", "current", "current"]);
    assert!(!state.exists());
    assert!(!scratch.workspace.join(".agents").exists());
}

#[test]
fn corrupt_state_never_authorizes_overwriting_local_changes() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    assert_complete(scratch.invoke(&["skills", "install", "--json"]), &installed);
    fs::write(installed.join("SKILL.md"), "keep me").unwrap();
    let agents = scratch.workspace.join(".agents");
    fs::write(agents.join("xbot-cli-skills.json"), b"{broken").unwrap();
    let original = snapshot(&agents);
    for flag in ["--yes", "--force"] {
        let error = failure(scratch.invoke(&["skills", "update", flag, "--json"]));
        assert_eq!(error["code"], "SKILL_STATE");
        assert_eq!(snapshot(&agents), original);
        assert!(!agents.join("skill-backups").exists());
    }
}

#[test]
fn read_is_restricted_to_embedded_files_of_the_named_skill() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    fs::create_dir_all(&installed).unwrap();
    fs::write(installed.join("SKILL.md"), "local override").unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/xbot-cli");
    let read = success(scratch.invoke(&["skills", "read", "xbot-cli", "--json"]));
    assert_eq!(
        read["content"],
        fs::read_to_string(source.join("SKILL.md")).unwrap()
    );
    let file = "references/operations.md";
    let read = success(scratch.invoke(&["skills", "read", "xbot-cli", file, "--json"]));
    assert_eq!(
        read["content"],
        fs::read_to_string(source.join(file)).unwrap()
    );
    let absolute = installed.join("SKILL.md");
    for (name, path) in [
        ("xbot-cli", "../xbot-activity-dev/SKILL.md"),
        ("xbot-cli", r"..\xbot-activity-fix\SKILL.md"),
        ("xbot-cli", absolute.to_str().unwrap()),
        ("../xbot-cli", "SKILL.md"),
        ("xbot-cli", "missing.md"),
    ] {
        let error = failure(scratch.invoke(&["skills", "read", name, path, "--json"]));
        assert_eq!(error["code"], "SKILL_NOT_FOUND");
    }
}

#[test]
fn skill_install_preview_does_not_create_any_skill() {
    let scratch = Scratch::new();
    let data = success(scratch.invoke(&["install", "--skills", "--dry-run", "--json"]));
    assert_eq!(data["dry_run"], true);
    assert_eq!(data["action"], "install.skills");
    assert_statuses(&data["plan"], ["missing"; 3]);
    assert!(!scratch.workspace.join(".agents").exists());
    assert!(!scratch.home.join(".agents").exists());
}

#[test]
fn migration_preserves_legacy_customizations_outside_discovery_and_is_repeatable() {
    for global in [false, true] {
        let scratch = Scratch::new();
        let installed = scratch.skill_root(global);
        let skills_root = installed.parent().unwrap();
        for name in ["xbot-app-dev", "xbot-development-standards", "xbot-cli-doc"] {
            let original = skills_root.join(name);
            fs::create_dir_all(original.join("custom")).unwrap();
            fs::write(original.join("SKILL.md"), name).unwrap();
            fs::write(original.join("custom/local.bin"), [0, 255, 42]).unwrap();
        }
        let mut args = vec!["install", "--skills", "--json"];
        if global {
            args.push("--global");
        }
        let mut preview = args.clone();
        preview.push("--dry-run");
        assert!(scratch.invoke(&preview).status.success());
        assert!(skills_root.join("xbot-app-dev").exists());
        assert!(skills_root.join("xbot-cli-doc").exists());
        assert!(!skills_root.parent().unwrap().join("skill-backups").exists());

        let data = assert_complete(scratch.invoke(&args), &installed);
        let backups = data["backups"].as_array().unwrap();
        assert_eq!(backups.len(), 3);
        for backup in backups {
            let original = Path::new(backup["original"].as_str().unwrap());
            let archived = Path::new(backup["path"].as_str().unwrap());
            assert!(!original.exists());
            assert!(archived.starts_with(skills_root.parent().unwrap().join("skill-backups")));
            assert_eq!(
                fs::read_to_string(archived.join("SKILL.md")).unwrap(),
                backup["name"].as_str().unwrap()
            );
            assert_eq!(
                fs::read(archived.join("custom/local.bin")).unwrap(),
                [0, 255, 42]
            );
        }
        let repeated = assert_complete(scratch.invoke(&args), &installed);
        assert_eq!(repeated["backups"], json!([]));
    }
}

#[test]
fn non_directory_legacy_path_is_preserved_without_installing_new_skills() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    fs::create_dir_all(installed.parent().unwrap()).unwrap();
    let old = installed.parent().unwrap().join("xbot-app-dev");
    fs::write(&old, "user file").unwrap();
    let output = scratch.invoke(&["install", "--skills", "--yes", "--json"]);
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&old).unwrap(), "user file");
    assert!(!installed.exists());
}
