//! Exercise the embedded Skill through the CLI in isolated workspace/home roots.
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_SCRATCH: AtomicUsize = AtomicUsize::new(0);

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

fn assert_complete(output: Output, installed: &Path) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["ok"], true);
    assert_eq!(result["data"]["installed"], true);
    assert_eq!(result["data"]["path"], installed.to_string_lossy().as_ref());
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/xbot-cli");
    assert_resources(&result["data"], &source, installed);
    let skills = result["data"]["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 3);
    for (entry, name) in skills
        .iter()
        .zip(["xbot-cli", "xbot-activity-dev", "xbot-activity-fix"])
    {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("skills")
            .join(name);
        let installed = installed.parent().unwrap().join(name);
        assert_eq!(entry["name"], name);
        assert_eq!(entry["path"], installed.to_string_lossy().as_ref());
        assert_resources(entry, &source, &installed);
    }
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
fn reinstall_force_overwrites_customizations_and_removes_stale_files_without_yes() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    assert_complete(
        scratch.invoke(&["install", "--skills", "--json"]),
        &installed,
    );
    let skills_root = installed.parent().unwrap();
    fs::write(installed.join("SKILL.md"), "local override\n").unwrap();
    fs::create_dir_all(installed.join("agents")).unwrap();
    fs::write(installed.join("agents/openai.yaml"), "stale\n").unwrap();

    let dev_customized = skills_root.join("xbot-activity-dev/scripts/check_metadata.py");
    fs::create_dir_all(dev_customized.parent().unwrap()).unwrap();
    fs::write(&dev_customized, b"# local checker customization\n").unwrap();
    fs::create_dir_all(skills_root.join("xbot-activity-dev/agents")).unwrap();
    fs::write(
        skills_root.join("xbot-activity-dev/agents/openai.yaml"),
        "stale\n",
    )
    .unwrap();

    let fix_customized = skills_root.join("xbot-activity-fix/references/web-repair.md");
    fs::write(&fix_customized, b"local template customization\n").unwrap();
    fs::write(skills_root.join("xbot-activity-fix/stale.txt"), "stale\n").unwrap();
    fs::create_dir_all(skills_root.join("xbot-activity-fix/assets")).unwrap();
    fs::write(
        skills_root.join("xbot-activity-fix/assets/locator-registry.json"),
        "stale\n",
    )
    .unwrap();

    assert_complete(
        scratch.invoke(&["install", "--skills", "--json"]),
        &installed,
    );
    assert!(!installed.join("agents").exists());
    assert!(!skills_root.join("xbot-activity-dev/agents").exists());
    assert!(!skills_root.join("xbot-activity-dev/scripts").exists());
    assert!(!skills_root.join("xbot-activity-fix/stale.txt").exists());
    assert!(!skills_root.join("xbot-activity-fix/assets").exists());
}

#[test]
fn reinstall_force_overwrites_even_with_legacy_directories_present() {
    let scratch = Scratch::new();
    let installed = scratch.skill_root(false);
    let old = installed.parent().unwrap().join("xbot-cli-doc");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("SKILL.md"), "legacy xbot-cli-doc").unwrap();
    fs::create_dir_all(&installed).unwrap();
    fs::write(installed.join("SKILL.md"), "old xbot-cli customization").unwrap();

    let output = scratch.invoke(&["install", "--skills", "--json"]);
    assert_complete(output, &installed);
    assert!(!old.exists());
    assert!(installed
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("skill-backups")
        .exists());
}

#[test]
fn skill_install_preview_does_not_create_any_skill() {
    let scratch = Scratch::new();
    let output = scratch.invoke(&["install", "--skills", "--dry-run", "--json"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["data"]["dry_run"], true);
    assert_eq!(result["data"]["action"], "install.skills");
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

        let output = scratch.invoke(&args);
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        let backups = result["data"]["backups"].as_array().unwrap();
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
        assert_complete(output, &installed);
        let repeated = scratch.invoke(&args);
        let result: Value = serde_json::from_slice(&repeated.stdout).unwrap();
        assert_eq!(result["data"]["backups"], serde_json::json!([]));
        assert_complete(repeated, &installed);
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
