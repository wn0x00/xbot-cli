//! Direct element-library operations; the embedded worker owns guarded persistence.
use clap::{Args, Subcommand};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::PathBuf;

use crate::runtime::{BackendError, CmdOut, Res};

#[derive(Args)]
pub(crate) struct Selector {
    /// Python 解释器；默认 XBOT_UIA_PYTHON 或 python
    #[arg(long, global = true)]
    pub python: Option<String>,
    /// 整个操作的等待秒数；超时后先核对结果，不自动重试
    #[arg(long, global = true, default_value_t = 180, value_parser = clap::value_parser!(u64).range(1..=crate::cli::grammar::MAX_TIMEOUT_SECS))]
    pub timeout: u64,
    #[arg(skip)]
    pub expected_app: Option<String>,
    #[command(subcommand)]
    pub command: SelectorSub,
}

#[derive(Args)]
pub(crate) struct Capture {
    /// 当前 web snapshot 的 ref；多个 ref 创建相似元素组
    #[arg(num_args = 0..=20, conflicts_with = "file")]
    refs: Vec<String>,
    /// 使用已有 web selector 采集文件，代替实时采集
    #[arg(long)]
    file: Option<PathBuf>,
    /// 采集用的浏览器 ID
    #[arg(long, conflicts_with = "file")]
    browser: Option<String>,
    /// 常规定位或 XPath 定位；省略时新建用 regular，更新沿用原模式
    #[arg(long, value_parser = ["regular", "xpath"], conflicts_with = "file")]
    locator_mode: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum SelectorSub {
    /// 从当前网页采集定位和红框截图，直接加入当前应用元素库
    Create {
        #[command(flatten)]
        capture: Capture,
        /// 元素名称；使用 --file 时可省略并沿用采集名称
        #[arg(long, required_unless_present = "file")]
        name: Option<String>,
        /// 已有 Web 分组名称或 ID；省略时按网页标题创建或复用 Web 分组
        #[arg(long)]
        group: Option<String>,
    },
    /// 按 ID 或完整名称更新定位、截图；可显式改名或移动分组
    Update {
        /// 已有元素 ID 或完整名称；同名时使用 ID
        target: String,
        #[command(flatten)]
        capture: Capture,
        /// 显式设置新名称；省略保留原名
        #[arg(long)]
        name: Option<String>,
        /// 移动到指定已有 Web 分组（名称或 ID）；省略保留原组
        #[arg(long)]
        group: Option<String>,
    },
    /// 按 ID 或完整名称删除一个元素，并保存当前应用
    Delete {
        target: String,
        /// 限定已有 Web 分组的名称或 ID
        #[arg(long)]
        group: Option<String>,
    },
    /// 搜索当前应用元素库；返回 ID、名称、分组和定位模式
    Search {
        /// 名称包含匹配；省略时列出元素
        query: Option<String>,
        /// 限定已有 Web 分组的名称或 ID
        #[arg(long)]
        group: Option<String>,
        /// 精确查询一个元素 ID
        #[arg(long, conflicts_with = "query")]
        id: Option<String>,
        /// 同时返回定位 XML 和截图路径
        #[arg(long)]
        details: bool,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=2000))]
        limit: u32,
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },
}

pub(crate) struct PreparedSelector {
    worker: crate::maintenance::PreparedMaintenance,
}

impl PreparedSelector {
    pub fn preview(&self) -> Value {
        self.worker.preview.clone()
    }

    pub fn execute(self) -> Res<CmdOut> {
        let (data, _) = self.worker.execute().map_err(|mut error| {
            if let Some(data) = error
                .data
                .as_ref()
                .filter(|data| data["report"].is_object())
            {
                let mut report = data["report"].clone();
                report["receipt"] = data["file"].clone();
                error.data = Some(report);
            }
            error
        })?;
        let mut report = data["report"].clone();
        report["receipt"] = data["file"].clone();
        Ok((report, vec![]))
    }
}

fn flag(args: &mut Vec<OsString>, name: &str, value: impl Into<OsString>) {
    args.push(format!("--{name}").into());
    args.push(value.into());
}

fn text(args: &mut Vec<OsString>, name: &str, value: Option<String>) -> Res<()> {
    if let Some(value) = value {
        if value.trim().is_empty() {
            return Err(BackendError::new("BAD_INPUT", format!("{name} 不能为空")));
        }
        flag(args, name, value);
    }
    Ok(())
}

fn capture_args(args: &mut Vec<OsString>, capture: Capture, required: bool) -> Res<()> {
    if required && capture.refs.is_empty() && capture.file.is_none() {
        return Err(BackendError::new(
            "BAD_INPUT",
            "需要当前快照 ref，或 --file 采集文件",
        ));
    }
    if capture.refs.is_empty() && (capture.browser.is_some() || capture.locator_mode.is_some()) {
        return Err(BackendError::new(
            "BAD_INPUT",
            "--browser/--locator-mode 需要同时指定 ref",
        ));
    }
    for r in capture.refs {
        text(args, "ref", Some(r))?;
    }
    if let Some(path) = capture.file {
        let path = path
            .canonicalize()
            .map_err(|e| BackendError::new("FILE_READ", e.to_string()))?;
        if !path.is_file() {
            return Err(BackendError::new("BAD_INPUT", "--file 必须是采集文件"));
        }
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| BackendError::new("FILE_READ", e.to_string()))?;
        serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}'))
            .map_err(|e| BackendError::new("BAD_JSON", e.to_string()))?;
        flag(args, "file", path);
    }
    text(args, "browser", capture.browser)?;
    text(args, "locator-mode", capture.locator_mode)
}

pub(crate) fn prepare(command: Selector) -> Res<PreparedSelector> {
    let mut args = Vec::new();
    let action = match command.command {
        SelectorSub::Create {
            capture,
            name,
            group,
        } => {
            args.push("create".into());
            capture_args(&mut args, capture, true)?;
            text(&mut args, "name", name)?;
            text(&mut args, "group", group)?;
            "selector.create"
        }
        SelectorSub::Update {
            target,
            capture,
            name,
            group,
        } => {
            let has_capture = !capture.refs.is_empty() || capture.file.is_some();
            if !has_capture && name.is_none() && group.is_none() {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "更新需要 ref、--file、--name 或 --group",
                ));
            }
            args.push("update".into());
            text(&mut args, "target", Some(target))?;
            capture_args(&mut args, capture, false)?;
            text(&mut args, "name", name)?;
            text(&mut args, "group", group)?;
            "selector.update"
        }
        SelectorSub::Delete { target, group } => {
            args.push("delete".into());
            text(&mut args, "target", Some(target))?;
            text(&mut args, "group", group)?;
            "selector.delete"
        }
        SelectorSub::Search {
            query,
            group,
            id,
            details,
            limit,
            offset,
        } => {
            args.push("search".into());
            text(&mut args, "query", query)?;
            text(&mut args, "group", group)?;
            text(&mut args, "id", id)?;
            if details {
                args.push("--details".into());
            }
            flag(&mut args, "limit", limit.to_string());
            flag(&mut args, "offset", offset.to_string());
            "selector.search"
        }
    };
    if let Some(id) = command.expected_app {
        flag(&mut args, "expect-app", id);
    }
    let preview = json!({"action":action,"target":{"app":"current_at_execution"},
        "arguments":args.iter().map(|s|s.to_string_lossy()).collect::<Vec<_>>(),
        "effects":if action=="selector.search" {json!(["read","write_receipt"])} else {
            json!(["read","capture_when_refs","save_existing_edits","write_selector_store","write_new_files","reload_studio","save_and_verify"])
        },"snapshot_after":false});
    Ok(PreparedSelector {
        worker: crate::maintenance::prepare_selector(
            args,
            command.python,
            command.timeout,
            preview,
        )?,
    })
}
