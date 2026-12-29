//! Stage outside Agent discovery. Every directory rename has an inverse until
//! the final state-file replacement succeeds.
use super::*;

fn write_error(path: &Path, e: io::Error) -> BackendError {
    BackendError::new("FILE_WRITE", format!("{}: {e}", path.display()))
}

pub(super) fn lock(agents: &Path) -> Res<fs::File> {
    if !directory_exists(agents)? {
        fs::create_dir(agents).map_err(|e| write_error(agents, e))?;
    }
    let path = agents.join(".xbot-cli-skills.lock");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;
        options
            .share_mode(0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0);
    }
    options.open(&path).map_err(|e| write_error(&path, e))
}

fn create_dir(path: &Path) -> Res<()> {
    fs::create_dir(path).map_err(|e| write_error(path, e))
}

#[derive(Default)]
struct Changes {
    moves: Vec<(PathBuf, PathBuf)>,
    backups: Vec<Value>,
}

impl Changes {
    fn move_dir(&mut self, from: &Path, to: &Path) -> Res<()> {
        if !directory_exists(from)? || directory_exists(to)? {
            return Err(BackendError::new(
                "SKILL_CONFLICT",
                format!("目录在安装过程中发生变化 {}", from.display()),
            ));
        }
        fs::rename(from, to).map_err(|e| write_error(from, e))?;
        self.moves.push((from.to_owned(), to.to_owned()));
        Ok(())
    }

    fn archive(&mut self, path: &Path, batch: &Path, name: &str) -> Res<()> {
        let target = batch.join(name);
        self.move_dir(path, &target)?;
        self.backups
            .push(json!({"name":name,"original":path,"path":target}));
        Ok(())
    }

    fn rollback(&self, stage: &Path, state: &State) -> Vec<Value> {
        let mut pending = Vec::new();
        for (from, to) in self.moves.iter().rev() {
            if let Err(e) = fs::rename(to, from) {
                pending.push(json!({"original":from,"path":to,"error":e.to_string()}));
            } else if from.parent() == Some(stage) {
                // A file in an already published directory could have been edited
                // before the next rename failed. Keep that copy for recovery.
                let name = from.file_name().unwrap().to_string_lossy();
                if let Some(expected) = state.skills.get(name.as_ref()) {
                    if disk_fingerprint(from).ok().flatten().as_ref() != Some(expected) {
                        pending.push(
                            json!({"original":to,"path":from,"error":"回滚期间检测到新改动"}),
                        );
                    }
                }
            }
        }
        pending
    }
}

impl Plan<'_> {
    pub(super) fn commit(&self, force: bool, fail_at: Option<usize>) -> Res<Vec<Value>> {
        let conflicts = self.conflicts();
        if !force && !conflicts.is_empty() {
            let message = format!(
                "以下 Skill 有本地修改或来源未知，已停止整批安装：{}",
                conflicts.join(", ")
            );
            return Err(BackendError::new("SKILL_CONFLICT", message)
                .with_data(self.preview(false))
                .with_retryable(false)
                .with_hint("用 skills check 检查相同范围的目录。确认替换后为原命令加 --force，原目录将先备份到 .agents/skill-backups/"));
        }
        let needs_backup = !self.legacy.is_empty() || !conflicts.is_empty();
        if !needs_backup
            && !self.save_state
            && self.items.iter().all(|i| i.status == Status::Current)
        {
            return Ok(vec![]);
        }
        let root = self.agents.join("skills");
        if !directory_exists(&root)? {
            create_dir(&root)?;
        }
        let backups = self.agents.join("skill-backups");
        if needs_backup && !directory_exists(&backups)? {
            create_dir(&backups)?;
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let id = format!("{}-{nonce}", std::process::id());
        let batch = backups.join(&id);
        let stage = self.agents.join(format!(".xbot-stage-{id}"));
        create_dir(&stage)?;
        let mut changes = Changes::default();
        let mut batch_created = false;
        let result = (|| -> Res<()> {
            for item in &self.items {
                if item.status == Status::Current {
                    continue;
                }
                let (name, files) = item.bundle;
                for (rel, text) in files {
                    let path = stage.join(name).join(rel);
                    fs::create_dir_all(path.parent().unwrap())
                        .and_then(|_| fs::write(&path, text))
                        .map_err(|e| write_error(&path, e))?;
                }
            }
            let new_state = stage.join(STATE);
            if self.save_state {
                let bytes = serde_json::to_vec_pretty(&self.state)
                    .map_err(|e| BackendError::new("INTERNAL", e.to_string()))?;
                fs::write(&new_state, bytes).map_err(|e| write_error(&new_state, e))?;
            }
            if needs_backup {
                create_dir(&batch)?;
                batch_created = true;
                for name in &self.legacy {
                    changes.archive(&root.join(name), &batch, name)?;
                }
                for item in self.items.iter().filter(|i| i.status.conflict()) {
                    changes.archive(&item.path, &batch, &item.bundle.0)?;
                }
            }
            for (index, item) in self.items.iter().enumerate() {
                if fail_at == Some(index) {
                    return Err(BackendError::new("FILE_WRITE", "模拟提交失败"));
                }
                if item.status == Status::Current {
                    continue;
                }
                let name = &item.bundle.0;
                if item.status == Status::Outdated {
                    let old = stage.join(format!("old-{name}"));
                    changes.move_dir(&item.path, &old)?;
                    // Check again after moving: don't discard an edit made since inspection.
                    if disk_fingerprint(&old)? != item.baseline {
                        return Err(BackendError::new(
                            "SKILL_CONFLICT",
                            format!("安装期间 {name} 内容发生变化，请重新检查"),
                        ));
                    }
                }
                changes.move_dir(&stage.join(name), &item.path)?;
            }
            if self.save_state {
                let state = self.agents.join(STATE);
                fs::rename(&new_state, &state).map_err(|e| write_error(&state, e))?;
            }
            Ok(())
        })();
        if let Err(err) = result {
            let pending = changes.rollback(&stage, &self.state);
            if batch_created {
                let _ = fs::remove_dir(&batch);
            }
            if !pending.is_empty() {
                return Err(err
                    .with_data(json!({"pending_backups":pending,"stage":stage}))
                    .with_retryable(false)
                    .with_hint(
                        "回滚未完成，请先检查 pending_backups 中保留的目录，恢复本地文件后再重试",
                    ));
            }
            let _ = fs::remove_dir_all(stage);
            return Err(err);
        }
        let _ = fs::remove_dir_all(stage);
        Ok(changes.backups)
    }
}
