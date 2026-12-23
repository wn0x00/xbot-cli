//! 安装规范与流程；实际操作及模块初始化由 CLI 内置。

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::runtime::CmdOut;
use crate::runtime::{BackendError, Res};

struct PendingBundle {
    target: PathBuf,
    stage: PathBuf,
    backup: Option<PathBuf>,
    touched: bool,
}

fn remove_path(path: &Path) {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
            let _ = fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = fs::remove_file(path);
        }
        Err(_) => {}
    }
}

fn rollback(bundles: &mut [PendingBundle]) {
    for bundle in bundles.iter_mut().rev() {
        remove_path(&bundle.stage);
        if !bundle.touched {
            continue;
        }
        remove_path(&bundle.target);
        if let Some(backup) = bundle.backup.take() {
            let _ = fs::rename(backup, &bundle.target);
        }
    }
}

fn install_bundles_atomically(
    root: &Path,
    bundles: &[(&str, Vec<(&str, &str)>)],
    fail_at: Option<usize>,
) -> Res<()> {
    fs::create_dir_all(root)
        .map_err(|error| BackendError::new("FILE_WRITE", format!("{}: {error}", root.display())))?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut pending = Vec::new();
    for (index, (name, files)) in bundles.iter().enumerate() {
        let target = root.join(name);
        let stage = root.join(format!(
            ".{name}.xbot-{}-{nonce}-{index}.stage",
            std::process::id()
        ));
        pending.push(PendingBundle {
            target,
            stage: stage.clone(),
            backup: None,
            touched: false,
        });
        let staged = (|| -> Res<()> {
            fs::create_dir_all(&stage).map_err(|error| {
                BackendError::new("FILE_WRITE", format!("{}: {error}", stage.display()))
            })?;
            for (rel, content) in files {
                let dest = stage.join(rel);
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        BackendError::new("FILE_WRITE", format!("{}: {error}", parent.display()))
                    })?;
                }
                fs::write(&dest, content).map_err(|error| {
                    BackendError::new("FILE_WRITE", format!("{}: {error}", dest.display()))
                })?;
            }
            Ok(())
        })();
        if let Err(error) = staged {
            rollback(&mut pending);
            return Err(error);
        }
    }
    for index in 0..pending.len() {
        if fail_at == Some(index) {
            rollback(&mut pending);
            return Err(BackendError::new("FILE_WRITE", "模拟提交失败"));
        }
        let name = bundles[index].0;
        let backup = root.join(format!(
            ".{name}.xbot-{}-{nonce}-{index}.bak",
            std::process::id()
        ));
        let result = (|| -> Res<()> {
            if fs::symlink_metadata(&pending[index].target).is_ok() {
                fs::rename(&pending[index].target, &backup).map_err(|error| {
                    BackendError::new("FILE_WRITE", format!("备份失败: {error}"))
                })?;
                pending[index].backup = Some(backup);
            }
            pending[index].touched = true;
            fs::rename(&pending[index].stage, &pending[index].target)
                .map_err(|error| BackendError::new("FILE_WRITE", format!("替换失败: {error}")))?;
            Ok(())
        })();
        if let Err(error) = result {
            rollback(&mut pending);
            return Err(error);
        }
    }
    for bundle in &pending {
        if let Some(backup) = &bundle.backup {
            remove_path(backup);
        }
    }
    Ok(())
}

pub fn install_skills(global: bool) -> Res<CmdOut> {
    let base = if global {
        home_dir()?
    } else {
        std::env::current_dir().map_err(|e| BackendError::new("INTERNAL", e.to_string()))?
    };
    let root = base.join(".agents").join("skills");
    let bundles: [(&str, Vec<(&str, &str)>); 3] = [
        ("xbot-cli", cli_doc_files()),
        ("xbot-activity-dev", activity_dev_files()),
        ("xbot-activity-fix", activity_fix_files()),
    ];
    let backups = install_with_legacy_backup(&root, &bundles, None)?;
    let skills: Vec<Value> = bundles
        .iter()
        .map(|(name, files)| {
            let bundle_root = root.join(name);
            let paths: Vec<Value> = files
                .iter()
                .map(|(rel, _)| json!(bundle_root.join(rel)))
                .collect();
            json!({"name": name, "path": bundle_root, "files": paths})
        })
        .collect();
    // Keep the single-skill response shape; it now identifies the first bundle.
    Ok((
        json!({
            "installed": true,
            "path": skills[0]["path"],
            "files": skills[0]["files"],
            "skills": skills,
            "backups": backups,
        }),
        vec![],
    ))
}

fn install_with_legacy_backup(
    root: &Path,
    bundles: &[(&str, Vec<(&str, &str)>)],
    fail_at: Option<usize>,
) -> Res<Vec<Value>> {
    let mut legacy = Vec::new();
    for name in ["xbot-app-dev", "xbot-development-standards", "xbot-cli-doc"] {
        let path = root.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
                legacy.push(path);
            }
            Ok(_) => {
                return Err(BackendError::new(
                    "FILE_WRITE",
                    format!("旧 Skill 不是普通目录，请先检查: {}", path.display()),
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(BackendError::new(
                    "FILE_WRITE",
                    format!("{}: {error}", path.display()),
                ));
            }
        }
    }
    if legacy.is_empty() {
        install_bundles_atomically(root, bundles, fail_at)?;
        return Ok(vec![]);
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let backup_root = root
        .parent()
        .ok_or_else(|| BackendError::new("FILE_WRITE", "Skill 目录缺少父目录"))?
        .join("skill-backups");
    fs::create_dir_all(&backup_root)
        .map_err(|error| BackendError::new("FILE_WRITE", error.to_string()))?;
    let batch = backup_root.join(format!("legacy-{}-{nonce}", std::process::id()));
    fs::create_dir(&batch).map_err(|error| BackendError::new("FILE_WRITE", error.to_string()))?;
    let mut moved = Vec::new();
    let result = (|| -> Res<()> {
        for source in legacy {
            let target = batch.join(source.file_name().unwrap());
            fs::rename(&source, &target).map_err(|error| {
                BackendError::new(
                    "FILE_WRITE",
                    format!("备份 {} 失败: {error}", source.display()),
                )
            })?;
            moved.push((source, target));
        }
        install_bundles_atomically(root, bundles, fail_at)
    })();
    if let Err(error) = result {
        let mut pending = Vec::new();
        for (source, target) in moved.iter().rev() {
            if let Err(restore_error) = fs::rename(target, source) {
                pending.push(
                    json!({"original": source, "path": target, "error": restore_error.to_string()}),
                );
            }
        }
        let _ = fs::remove_dir(&batch);
        return Err(error.with_data(json!({"pending_backups": pending})));
    }
    Ok(moved
        .iter()
        .map(|(source, target)| json!({"name": source.file_name().unwrap().to_string_lossy(), "original": source, "path": target}))
        .collect())
}

fn cli_doc_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "openai.yaml",
            include_str!("../../skills/xbot-cli/openai.yaml"),
        ),
        (
            "references/operations.md",
            include_str!("../../skills/xbot-cli/references/operations.md"),
        ),
        ("SKILL.md", include_str!("../../skills/xbot-cli/SKILL.md")),
    ]
}

fn activity_dev_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "openai.yaml",
            include_str!("../../skills/xbot-activity-dev/openai.yaml"),
        ),
        (
            "references/code-contract.md",
            include_str!("../../skills/xbot-activity-dev/references/code-contract.md"),
        ),
        (
            "references/metadata.md",
            include_str!("../../skills/xbot-activity-dev/references/metadata.md"),
        ),
        (
            "SKILL.md",
            include_str!("../../skills/xbot-activity-dev/SKILL.md"),
        ),
    ]
}

fn activity_fix_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "openai.yaml",
            include_str!("../../skills/xbot-activity-fix/openai.yaml"),
        ),
        (
            "references/web-repair.md",
            include_str!("../../skills/xbot-activity-fix/references/web-repair.md"),
        ),
        (
            "references/windows-repair.md",
            include_str!("../../skills/xbot-activity-fix/references/windows-repair.md"),
        ),
        (
            "SKILL.md",
            include_str!("../../skills/xbot-activity-fix/SKILL.md"),
        ),
    ]
}

fn home_dir() -> Res<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or_else(|| BackendError::new("INTERNAL", "无法确定用户主目录"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let target_dir = root.join("xbot-cli");
        fs::create_dir_all(&target_dir).unwrap();
        let target = target_dir.join("SKILL.md");
        fs::write(&target, "original").unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&target)
            .unwrap();
        let bundles = [("xbot-cli", vec![("SKILL.md", "replacement")])];
        install_bundles_atomically(&root, &bundles, None).unwrap_err();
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
        let bundles = [("xbot-cli", vec![("SKILL.md", "new")])];
        install_with_legacy_backup(&skills, &bundles, Some(0)).unwrap_err();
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
        fs::create_dir(&root).unwrap();
        for (bundle, content) in [("a", "old-a"), ("b", "old-b"), ("c", "old-c")] {
            fs::create_dir_all(root.join(bundle).join("agents")).unwrap();
            fs::write(root.join(bundle).join("SKILL.md"), content).unwrap();
            fs::write(root.join(bundle).join("agents/openai.yaml"), "stale").unwrap();
        }
        let bundles = [
            ("a", vec![("SKILL.md", "new-a")]),
            ("b", vec![("SKILL.md", "new-b")]),
            ("c", vec![("SKILL.md", "new-c")]),
        ];
        install_bundles_atomically(&root, &bundles, Some(1)).unwrap_err();
        for (bundle, expected) in [("a", "old-a"), ("b", "old-b"), ("c", "old-c")] {
            assert_eq!(
                fs::read_to_string(root.join(bundle).join("SKILL.md")).unwrap(),
                expected
            );
            assert!(root.join(bundle).join("agents/openai.yaml").exists());
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);

        install_bundles_atomically(&root, &bundles, None).unwrap();
        for (bundle, expected) in [("a", "new-a"), ("b", "new-b"), ("c", "new-c")] {
            assert_eq!(
                fs::read_to_string(root.join(bundle).join("SKILL.md")).unwrap(),
                expected
            );
            assert!(!root.join(bundle).join("agents").exists());
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
        fs::remove_dir_all(root).unwrap();
    }
}
