//! Offline access to the three Skills embedded at build time.
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::runtime::pe_resources::sha256_hex;
use crate::runtime::{BackendError, CmdOut, Res};

mod transaction;

type Bundle = (String, Vec<(String, String)>);
const VERSION: &str = env!("CARGO_PKG_VERSION");
const STATE: &str = "xbot-cli-skills.json";
const LEGACY: [&str; 3] = ["xbot-app-dev", "xbot-development-standards", "xbot-cli-doc"];

fn load_skills() -> Res<Vec<Bundle>> {
    serde_json::from_slice(include_bytes!(concat!(env!("OUT_DIR"), "/skills.json")))
        .map_err(|e| BackendError::new("INTERNAL", e.to_string()))
}

pub fn list_skills() -> Res<CmdOut> {
    let skills: Vec<_> = load_skills()?
        .into_iter()
        .map(|(name, files)| {
            let paths: Vec<_> = files.into_iter().map(|(path, _)| path).collect();
            json!({"name":name, "files":paths})
        })
        .collect();
    Ok((json!({"version":VERSION, "skills":skills}), vec![]))
}

pub fn read_skill(name: &str, path: Option<&str>) -> Res<CmdOut> {
    // Match an embedded key exactly. Never join user input to a filesystem path.
    let path = path.unwrap_or("SKILL.md").replace('\\', "/");
    let content = load_skills()?
        .into_iter()
        .find(|(key, _)| key == name)
        .and_then(|(_, files)| files.into_iter().find(|(key, _)| key == &path))
        .map(|(_, content)| content)
        .ok_or_else(|| {
            BackendError::new(
                "SKILL_NOT_FOUND",
                format!("未找到内置 Skill 文件 {name}/{path}"),
            )
            .with_hint("使用 xbot-cli skills list 查看可读取的文件")
        })?;
    Ok((
        json!({"version":VERSION,"name":name,"path":path,"content":content}),
        vec![],
    ))
}

fn agents_dir(global: bool) -> Res<PathBuf> {
    let base = if global {
        ["USERPROFILE", "HOME"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .find(|p| p.is_absolute())
            .ok_or_else(|| BackendError::new("INTERNAL", "无法确定用户主目录"))?
    } else {
        std::env::current_dir().map_err(|e| BackendError::new("INTERNAL", e.to_string()))?
    };
    Ok(base.join(".agents"))
}

fn file_error(path: &Path, e: io::Error) -> BackendError {
    BackendError::new("FILE_READ", format!("{}: {e}", path.display()))
}

fn metadata(path: &Path) -> Res<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(file_error(path, e)),
    }
}

fn is_link(meta: &fs::Metadata) -> bool {
    // Rust detects both Windows junctions and symbolic links, while allowing
    // ordinary OneDrive placeholders with non-name-surrogate reparse tags.
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        meta.file_type().is_symlink_dir() || meta.file_type().is_symlink_file()
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn directory_exists(path: &Path) -> Res<bool> {
    match metadata(path)? {
        None => Ok(false),
        Some(meta) if meta.is_dir() && !is_link(&meta) => Ok(true),
        _ => Err(BackendError::new(
            "FILE_WRITE",
            format!("请先检查非普通目录 {}", path.display()),
        )),
    }
}

#[derive(Serialize, Deserialize, PartialEq)]
struct State {
    version: String,
    skills: BTreeMap<String, String>,
}

fn read_state(path: &Path) -> Res<Option<State>> {
    let Some(meta) = metadata(path)? else {
        return Ok(None);
    };
    if !meta.is_file() || is_link(&meta) || meta.len() > 1024 * 1024 {
        return Err(BackendError::new(
            "SKILL_STATE",
            format!("请先检查安装记录 {}", path.display()),
        ));
    }
    let bytes = fs::read(path).map_err(|e| file_error(path, e))?;
    serde_json::from_slice(&bytes).map(Some).map_err(|e| {
        BackendError::new(
            "SKILL_STATE",
            format!("无法解析安装记录 {}: {e}", path.display()),
        )
        .with_hint("请先检查并移走损坏的安装记录，再执行 skills check")
    })
}

// Hash a canonical map of relative names and file hashes, independent of directory order.
fn fingerprint(files: &BTreeMap<String, String>) -> String {
    sha256_hex(&serde_json::to_vec(files).expect("string map serializes"))
}

fn disk_fingerprint(root: &Path) -> Res<Option<String>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![root.to_owned()];
    // A local directory may contain arbitrary data. Treat unusual or oversized
    // trees as customized without following links or reading unbounded files.
    let mut remaining = 16 * 1024 * 1024u64;
    let mut entries = 0;
    while let Some(dir) = dirs.pop() {
        let mut empty = true;
        for item in fs::read_dir(&dir).map_err(|e| file_error(&dir, e))? {
            empty = false;
            entries += 1;
            let path = item.map_err(|e| file_error(&dir, e))?.path();
            let meta = fs::symlink_metadata(&path).map_err(|e| file_error(&path, e))?;
            if entries > 1024 || is_link(&meta) {
                return Ok(None);
            }
            if meta.is_dir() {
                dirs.push(path);
                continue;
            }
            if !meta.is_file() || meta.len() > remaining {
                return Ok(None);
            }
            let Some(rel) = path.strip_prefix(root).unwrap().to_str() else {
                return Ok(None);
            };
            remaining -= meta.len();
            let bytes = fs::read(&path).map_err(|e| file_error(&path, e))?;
            files.insert(rel.replace('\\', "/"), sha256_hex(&bytes));
        }
        if empty {
            return Ok(None);
        }
    }
    Ok(Some(fingerprint(&files)))
}

// v0.14.0 did not write state. Only adopt exact, unmodified release trees.
// Generated with fingerprint() over the three skills/<name> trees at that tag.
fn legacy_hash(name: &str) -> Option<&'static str> {
    match name {
        "xbot-cli" => Some("decaebc9dafc4b0579d413a40cd3463d9c6035724703d96472b2a33160f2f743"),
        "xbot-activity-dev" => {
            Some("936785da659e9f43e4e11a992bcc7b274ec2531a89b00438ed696651934d9f7c")
        }
        "xbot-activity-fix" => {
            Some("abd9b5bb5128ec6d4f88545c94a8f52efd7b1d02aecc5e7f8b89572c2463fc68")
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Status {
    Missing,
    Current,
    Outdated,
    Modified,
    Unmanaged,
}

impl Status {
    fn conflict(self) -> bool {
        matches!(self, Self::Modified | Self::Unmanaged)
    }
}

struct Item<'a> {
    bundle: &'a Bundle,
    path: PathBuf,
    status: Status,
    baseline: Option<String>,
}

struct Plan<'a> {
    agents: &'a Path,
    items: Vec<Item<'a>>,
    legacy: Vec<&'static str>,
    state: State,
    save_state: bool,
}

impl<'a> Plan<'a> {
    fn inspect(agents: &'a Path, bundles: &'a [Bundle]) -> Res<Self> {
        let root = agents.join("skills");
        directory_exists(agents)?;
        directory_exists(&root)?;
        let previous = read_state(&agents.join(STATE))?;
        let mut state = State {
            version: VERSION.to_owned(),
            skills: BTreeMap::new(),
        };
        let mut items = Vec::new();
        for bundle @ (name, files) in bundles {
            let path = root.join(name);
            let desired = fingerprint(
                &files
                    .iter()
                    .map(|(key, text)| (key.clone(), sha256_hex(text.as_bytes())))
                    .collect(),
            );
            let saved = previous.as_ref().and_then(|s| s.skills.get(name));
            let mut baseline = saved.cloned();
            let status = if !directory_exists(&path)? {
                Status::Missing
            } else {
                let actual = disk_fingerprint(&path)?;
                if actual.as_ref() == Some(&desired) {
                    Status::Current
                } else if let Some(old) = saved {
                    if actual.as_ref() == Some(old) {
                        Status::Outdated
                    } else {
                        Status::Modified
                    }
                } else if actual.is_some() && actual.as_deref() == legacy_hash(name) {
                    baseline = actual;
                    Status::Outdated
                } else {
                    Status::Unmanaged
                }
            };
            state.skills.insert(name.clone(), desired);
            items.push(Item {
                bundle,
                path,
                status,
                baseline,
            });
        }
        let mut legacy = Vec::new();
        for name in LEGACY {
            if directory_exists(&root.join(name))? {
                legacy.push(name);
            }
        }
        let save_state = previous.as_ref() != Some(&state);
        Ok(Self {
            agents,
            items,
            legacy,
            state,
            save_state,
        })
    }

    fn conflicts(&self) -> Vec<&str> {
        self.items
            .iter()
            .filter(|i| i.status.conflict())
            .map(|i| i.bundle.0.as_str())
            .collect()
    }

    fn preview(&self, force: bool) -> Value {
        let conflicts = self.conflicts();
        let skills: Vec<_> = self
            .items
            .iter()
            .map(|i| {
                let action = match i.status {
                    Status::Missing => "install",
                    Status::Current => "skip",
                    Status::Outdated => "update",
                    _ if force => "backup_replace",
                    _ => "conflict",
                };
                json!({"name":i.bundle.0,"path":i.path,"status":i.status,"action":action})
            })
            .collect();
        let blocked = !force && !conflicts.is_empty();
        json!({
            "version": VERSION, "path": self.agents.join("skills"), "skills": skills,
            "state_path": self.agents.join(STATE), "write_state": !blocked && self.save_state,
            "backup_root": self.agents.join("skill-backups"), "legacy": self.legacy,
            "force": force, "blocked": blocked, "conflicts": conflicts
        })
    }
}

pub fn preview_skills(global: bool, force: bool) -> Res<Value> {
    Ok(Plan::inspect(&agents_dir(global)?, &load_skills()?)?.preview(force))
}

pub fn check_skills(global: bool) -> Res<CmdOut> {
    Ok((preview_skills(global, false)?, vec![]))
}

pub fn install_skills(global: bool, force: bool) -> Res<CmdOut> {
    let agents = agents_dir(global)?;
    let bundles = load_skills()?;
    let _lock = transaction::lock(&agents)?;
    let plan = Plan::inspect(&agents, &bundles)?;
    let backups = plan.commit(force, None)?;
    let skills: Vec<_> = plan
        .items
        .iter()
        .map(|item| {
            let paths: Vec<_> = item
                .bundle
                .1
                .iter()
                .map(|(rel, _)| item.path.join(rel))
                .collect();
            json!({
                "name": item.bundle.0, "path": item.path, "files": paths,
                "status": Status::Current, "previous_status": item.status
            })
        })
        .collect();
    // Keep legacy top-level path/files for callers of install --skills.
    Ok((
        json!({
            "installed": true, "version": VERSION, "path": skills[0]["path"],
            "files": skills[0]["files"], "skills": skills, "backups": backups
        }),
        vec![],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_requires_unchanged_baseline_even_after_inspection() {
        let agents = std::env::temp_dir().join(format!(
            "xbot-skill-upgrade-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&agents).unwrap();
        let old = [(
            "example".into(),
            vec![
                ("SKILL.md".into(), "old".into()),
                ("references/old.md".into(), "obsolete".into()),
            ],
        )];
        let new = [("example".into(), vec![("SKILL.md".into(), "new".into())])];
        Plan::inspect(&agents, &old)
            .unwrap()
            .commit(false, None)
            .unwrap();
        let original = fs::read(agents.join(STATE)).unwrap();
        let file = agents.join("skills/example/SKILL.md");
        let plan = Plan::inspect(&agents, &new).unwrap();
        assert_eq!(plan.items[0].status, Status::Outdated);
        fs::write(&file, "local edit").unwrap();
        assert_eq!(plan.commit(false, None).unwrap_err().code, "SKILL_CONFLICT");
        assert_eq!(fs::read_to_string(&file).unwrap(), "local edit");
        assert_eq!(fs::read(agents.join(STATE)).unwrap(), original);
        fs::write(&file, "old").unwrap();
        assert!(Plan::inspect(&agents, &new)
            .unwrap()
            .commit(false, None)
            .unwrap()
            .is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert!(!agents.join("skills/example/references").exists());
        assert_eq!(
            Plan::inspect(&agents, &new).unwrap().items[0].status,
            Status::Current
        );
        fs::remove_dir_all(agents).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn failed_bundle_backup_does_not_delete_the_original() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = std::env::temp_dir().join(format!(
            "xbot-skill-locked-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let target_dir = root.join("skills/xbot-cli");
        fs::create_dir_all(&target_dir).unwrap();
        let target = target_dir.join("SKILL.md");
        fs::write(&target, "original").unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&target)
            .unwrap();
        let bundles = [(
            "xbot-cli".into(),
            vec![("SKILL.md".into(), "replacement".into())],
        )];
        Plan::inspect(&root, &bundles)
            .and_then(|p| p.commit(true, None))
            .unwrap_err();
        drop(locked);
        assert_eq!(fs::read_to_string(&target).unwrap(), "original");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_install_restores_archived_legacy_skills() {
        let root = std::env::temp_dir().join(format!(
            "xbot-skill-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let skills = root.join(".agents/skills");
        for name in ["xbot-app-dev", "xbot-development-standards", "xbot-cli-doc"] {
            fs::create_dir_all(skills.join(name)).unwrap();
            fs::write(skills.join(name).join("SKILL.md"), name).unwrap();
        }
        let bundles = [("xbot-cli".into(), vec![("SKILL.md".into(), "new".into())])];
        Plan::inspect(&root.join(".agents"), &bundles)
            .unwrap()
            .commit(false, Some(0))
            .unwrap_err();
        for name in ["xbot-app-dev", "xbot-development-standards", "xbot-cli-doc"] {
            assert_eq!(
                fs::read_to_string(skills.join(name).join("SKILL.md")).unwrap(),
                name
            );
        }
        assert!(!skills.join("xbot-cli").exists());
        assert_eq!(
            fs::read_dir(root.join(".agents/skill-backups"))
                .unwrap()
                .count(),
            0
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn skill_bundle_commit_rolls_back_and_cleans_stale_files_on_overwrite() {
        let root = std::env::temp_dir().join(format!(
            "xbot-skill-atomic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let agents = root;
        let root = agents.join("skills");
        fs::create_dir_all(&root).unwrap();
        for (bundle, content) in [("a", "old-a"), ("b", "old-b"), ("c", "old-c")] {
            fs::create_dir_all(root.join(bundle).join("agents")).unwrap();
            fs::write(root.join(bundle).join("SKILL.md"), content).unwrap();
            fs::write(root.join(bundle).join("agents/openai.yaml"), "stale").unwrap();
        }
        let bundles = [
            ("a".into(), vec![("SKILL.md".into(), "new-a".into())]),
            ("b".into(), vec![("SKILL.md".into(), "new-b".into())]),
            ("c".into(), vec![("SKILL.md".into(), "new-c".into())]),
        ];
        Plan::inspect(&agents, &bundles)
            .unwrap()
            .commit(true, Some(1))
            .unwrap_err();
        assert!(!agents.join(STATE).exists());
        for (bundle, expected) in [("a", "old-a"), ("b", "old-b"), ("c", "old-c")] {
            assert_eq!(
                fs::read_to_string(root.join(bundle).join("SKILL.md")).unwrap(),
                expected
            );
            assert!(root.join(bundle).join("agents/openai.yaml").exists());
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);

        Plan::inspect(&agents, &bundles)
            .unwrap()
            .commit(true, None)
            .unwrap();
        for (bundle, expected) in [("a", "new-a"), ("b", "new-b"), ("c", "new-c")] {
            assert_eq!(
                fs::read_to_string(root.join(bundle).join("SKILL.md")).unwrap(),
                expected
            );
            assert!(!root.join(bundle).join("agents").exists());
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
        fs::remove_dir_all(agents).unwrap();
    }
}
