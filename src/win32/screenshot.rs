//! Window-only capture in a bounded Windows PowerShell worker; no UIA dependency.
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

use crate::cli::grammar::Win32Sub;
use crate::runtime::{run_capture, BackendError, CmdOut, Res};

const WORKER: &str = include_str!("assets/screenshot.ps1");

pub(crate) struct PreparedScreenshot {
    hwnd: u64,
    pid: u32,
    output: Option<PathBuf>,
    format: String,
    quality: Option<u8>,
    timeout: u64,
}

pub(crate) fn prepare(sub: Win32Sub) -> Res<PreparedScreenshot> {
    let Win32Sub::Screenshot {
        hwnd,
        pid,
        output,
        image_format,
        quality,
        timeout,
    } = sub
    else {
        return Err(BackendError::new("BAD_ARGS", "需要 win32 screenshot 命令"));
    };
    let hwnd = super::parse_hwnd(&hwnd)?;
    if quality.is_some() && image_format != "jpeg" {
        return Err(BackendError::new(
            "BAD_INPUT",
            "--quality 仅用于 --image-format jpeg",
        ));
    }
    let output = output.map(PathBuf::from);
    if let Some(path) = &output {
        if path.as_os_str().is_empty() || path.exists() {
            return Err(BackendError::new(
                "BAD_INPUT",
                "截图路径必须是新文件，不覆盖已有文件",
            ));
        }
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        if !parent.is_dir() {
            return Err(BackendError::new("BAD_INPUT", "截图输出目录不存在"));
        }
    }
    Ok(PreparedScreenshot {
        hwnd,
        pid,
        output,
        format: image_format,
        quality,
        timeout,
    })
}

impl PreparedScreenshot {
    pub(crate) fn preview(&self) -> Value {
        json!({"action":"win32.screenshot","target":{"hwnd":self.hwnd,"pid":self.pid},
            "arguments":{"output":self.output,"image_format":self.format,"quality":self.quality,"timeout":self.timeout},
            "backend":"PrintWindow","activate":false,"restore":false,"snapshot_after":false})
    }

    pub(crate) fn execute(self) -> Res<CmdOut> {
        if !cfg!(windows) {
            return Err(BackendError::new(
                "WIN32_UNSUPPORTED_PLATFORM",
                "win32 screenshot 仅支持 Windows",
            ));
        }
        let system = std::env::var_os("SystemRoot").ok_or_else(|| {
            BackendError::new(
                "WIN32_DEPENDENCY_MISSING",
                "未找到 Windows PowerShell 系统目录",
            )
        })?;
        let worker = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let request = STANDARD.encode(
            json!({"hwnd":self.hwnd,"pid":self.pid,"format":self.format,"quality":self.quality})
                .to_string(),
        );
        let script = format!("$requestBase64 = '{request}'\n{WORKER}");
        let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut command = Command::new(worker);
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Mta",
            "-EncodedCommand",
            &STANDARD.encode(utf16),
        ]);
        let output = run_capture(command, self.timeout).map_err(|error| {
            // Do not return a partial base64 image as diagnostic output on timeout.
            BackendError::new(
                if error.code == "TIMEOUT" {
                    "TIMEOUT"
                } else {
                    "WIN32_SCREENSHOT_FAILED"
                },
                "窗口截图子进程未完成；未保存截图",
            )
            .with_retryable(false)
        })?;
        if output.stdout_truncated {
            return Err(BackendError::new(
                "WIN32_SCREENSHOT_TOO_LARGE",
                "截图输出超出预算，未保存图像",
            ));
        }
        let payload: Value = serde_json::from_str(
            output.stdout.trim_start_matches('\u{feff}').trim(),
        )
        .map_err(|_| BackendError::new("WIN32_SCREENSHOT_FAILED", "截图子进程未返回有效结果"))?;
        if !output.status.success() || payload["ok"] != true {
            return Err(BackendError::new(
                payload["code"]
                    .as_str()
                    .unwrap_or("WIN32_SCREENSHOT_FAILED"),
                payload["message"].as_str().unwrap_or("窗口截图失败"),
            ));
        }
        let mut data = payload["data"].clone();
        let bytes = STANDARD
            .decode(data["image_base64"].as_str().unwrap_or_default())
            .map_err(|_| {
                BackendError::new("WIN32_SCREENSHOT_FAILED", "截图子进程返回无效图像数据")
            })?;
        let signature: &[u8] = if self.format == "png" {
            b"\x89PNG\r\n\x1a\n"
        } else {
            b"\xff\xd8\xff"
        };
        if !bytes.starts_with(signature)
            || data["width"].as_u64().unwrap_or(0) == 0
            || data["height"].as_u64().unwrap_or(0) == 0
        {
            return Err(BackendError::new(
                "WIN32_SCREENSHOT_FAILED",
                "截图子进程未返回有效图像",
            ));
        }
        data["command"] = json!("win32.screenshot");
        data["bytes"] = json!(bytes.len());
        data["note"] = json!("PrintWindow 截取指定窗口（含边框），不激活或还原窗口；部分硬件加速或受保护窗口可能返回空白，需查看图像核对。截图不创建元素快照。");
        if let Some(path) = self.output {
            let fail = |error: std::io::Error| {
                BackendError::new(
                    "FILE_WRITE",
                    format!("无法保存截图 {}: {error}", path.display()),
                )
            };
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(fail)?;
            file.write_all(&bytes).map_err(fail)?;
            data["screenshot_file"] = json!(path);
            // File consumers do not need a duplicate image in their JSON context.
            data.as_object_mut().unwrap().remove("image_base64");
        }
        Ok((data, vec![]))
    }
}
