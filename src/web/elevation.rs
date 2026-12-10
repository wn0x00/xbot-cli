//! A short-lived UAC helper opens an inaccessible browser pipe. The calling CLI
//! keeps its arguments, stdin, session, output and filesystem operations unchanged.
//! No connected request is replayed and no privileged service is installed.
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::{
    fs::OpenOptionsExt,
    io::{AsRawHandle, FromRawHandle},
};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    SetNamedPipeHandleState, PIPE_NOWAIT, PIPE_REJECT_REMOTE_CLIENTS, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, GetProcessId, OpenProcessToken,
};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};

use super::pipe::{encode_frame, NamedPipe};
use crate::runtime::{BackendError, Res};

const WORKER: &str = "__web-pipe-relay";
const CHANNEL_PREFIX: &str = r"\\.\pipe\xbot-cli-elevated-";

#[derive(Serialize, Deserialize)]
struct Request {
    pipe: String,
    channel: String,
    parent: u32,
    timeout_ms: u64,
}

struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn failed(message: impl std::fmt::Display) -> BackendError {
    BackendError::new(
        "WEB_ELEVATION_FAILED",
        format!("浏览器连接提权失败: {message}"),
    )
    .with_data(json!({"applied":false}))
    .with_retryable(false)
}

pub(super) fn enabled() -> Res<bool> {
    if std::env::var("XBOT_WEB_ELEVATE").is_ok_and(|value| value == "0") {
        return Ok(false);
    }
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(failed)?;
        let token = Process(token);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut length = 0;
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some(&mut elevation as *mut _ as _),
            std::mem::size_of_val(&elevation) as u32,
            &mut length,
        )
        .map_err(failed)?;
        Ok(elevation.TokenIsElevated == 0)
    }
}

fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.encode_wide().chain(Some(0)).collect()
}

fn launch(request: &Request) -> Res<Process> {
    let executable = wide(std::env::current_exe().map_err(failed)?.as_os_str());
    let encoded = base64::engine::general_purpose::STANDARD
        .encode(serde_json::to_vec(request).map_err(failed)?);
    // Base64 contains no whitespace/quotes/metacharacters; no shell is used.
    let args = wide(std::ffi::OsStr::new(&format!("{WORKER} {encoded}")));
    unsafe {
        let initialized =
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(executable.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: 0,
            ..Default::default()
        };
        let result = ShellExecuteExW(&mut info);
        if initialized {
            CoUninitialize();
        }
        result.map_err(|error| {
            if error.code().0 as u32 == 0x800704c7 {
                BackendError::new(
                    "WEB_ELEVATION_CANCELLED",
                    "已取消管理员权限请求；未执行网页动作",
                )
                .with_data(json!({"applied":false}))
                .with_retryable(false)
            } else {
                failed(error)
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err(failed("未获取连接助手进程"));
        }
        Ok(Process(info.hProcess))
    }
}

fn server(channel: &str) -> Res<File> {
    let name = wide(std::ffi::OsStr::new(channel));
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            65536,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        return Err(failed(io::Error::last_os_error()));
    }
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

pub(super) fn connect(path: &str, timeout: Duration) -> Res<NamedPipe> {
    connect_with(path, timeout, launch)
}

fn connect_with(
    path: &str,
    timeout: Duration,
    launch: impl FnOnce(&Request) -> Res<Process>,
) -> Res<NamedPipe> {
    let mut random = [0u8; 16];
    unsafe { BCryptGenRandom(None, &mut random, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(failed)?;
    let channel = format!(
        "{CHANNEL_PREFIX}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random)
    );
    let file = server(&channel)?;
    let request = Request {
        pipe: path.into(),
        channel,
        parent: std::process::id(),
        timeout_ms: timeout.as_millis().min(u64::MAX as u128) as u64,
    };
    // UAC consent time is excluded from the browser operation deadline.
    let process = launch(&request)?;
    let handle = HANDLE(file.as_raw_handle());
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match unsafe { ConnectNamedPipe(handle, None) } {
            Ok(()) => break,
            Err(error) if error.code().0 as u32 == 0x80070217 => break, // ERROR_PIPE_CONNECTED
            Err(error) if error.code().0 as u32 == 0x80070218 => {}     // ERROR_PIPE_LISTENING
            Err(error) => return Err(failed(error)),
        }
        let mut status = 0;
        unsafe { GetExitCodeProcess(process.0, &mut status) }.map_err(failed)?;
        if status != 259 || Instant::now() >= deadline {
            return Err(failed("连接助手未就绪"));
        }
        thread::sleep(Duration::from_millis(20));
    }
    let mut client = 0;
    unsafe { GetNamedPipeClientProcessId(handle, &mut client) }.map_err(failed)?;
    if client != unsafe { GetProcessId(process.0) } {
        return Err(failed("连接助手身份不符"));
    }
    unsafe { SetNamedPipeHandleState(handle, Some(&PIPE_WAIT), None, None) }.map_err(failed)?;
    let mut pipe = NamedPipe {
        file,
        inbuf: Vec::new(),
        deadline: Instant::now() + timeout,
        elevated: true,
    };
    let reply = pipe
        .read_frame(Duration::from_secs(10))
        .map_err(|error| failed(error.message))?;
    if reply["ok"] != true {
        return Err(failed(format!(
            "管理员连接仍不可用，Windows 错误 {}",
            reply["win32_error"]
        )));
    }
    // The helper exits when this private pipe closes, including parent crashes.
    Ok(pipe)
}

pub(crate) fn worker_entry(args: &[OsString]) -> Option<i32> {
    if args.get(1).is_none_or(|arg| arg != WORKER) {
        return None;
    }
    let request = args
        .get(2)
        .and_then(|arg| arg.to_str())
        .filter(|arg| arg.len() < 4096)
        .and_then(|arg| base64::engine::general_purpose::STANDARD.decode(arg).ok())
        .and_then(|bytes| serde_json::from_slice::<Request>(&bytes).ok());
    Some(match request {
        Some(request) if args.len() == 3 => worker(request).map(|_| 0).unwrap_or(1),
        _ => 2,
    })
}

fn worker(request: Request) -> io::Result<()> {
    let valid_name = |path: &str| {
        path.strip_prefix(r"\\.\pipe\").is_some_and(|name| {
            !name.is_empty() && name.len() <= 512 && !name.contains(['\\', '/', '\0'])
        })
    };
    if !request.channel.starts_with(CHANNEL_PREFIX)
        || !valid_name(&request.channel)
        || !valid_name(&request.pipe)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut channel = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags((SECURITY_IDENTIFICATION | SECURITY_SQOS_PRESENT).0)
        .open(&request.channel)?;
    let mut parent = 0;
    unsafe { GetNamedPipeServerProcessId(HANDLE(channel.as_raw_handle()), &mut parent) }
        .map_err(io::Error::other)?;
    if parent != request.parent {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let target = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&request.pipe);
    let reply = match &target {
        Ok(_) => json!({"ok":true}),
        Err(error) => json!({"ok":false,"win32_error":error.raw_os_error()}),
    };
    channel.write_all(&encode_frame(&reply).map_err(io::Error::other)?)?;
    let deadline = Instant::now() + Duration::from_millis(request.timeout_ms);
    let mut target = NamedPipe {
        file: target?,
        inbuf: Vec::new(),
        deadline,
        elevated: false,
    };
    let mut channel = NamedPipe {
        file: channel,
        inbuf: Vec::new(),
        deadline,
        elevated: false,
    };
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let request = channel.read_frame(remaining).map_err(io::Error::other)?;
        let method = request["method"]
            .as_str()
            .ok_or(io::ErrorKind::InvalidData)?;
        let response = match target.send_options(
            method,
            request["params"].clone(),
            request["options"].clone(),
        ) {
            Ok(content) => json!({"code":200,"result":{"content":content,"error":null}}),
            Err(error) => json!({"xbot_relay_error": {"code":error.code,"message":error.message,
                "hint":error.hint,"data":error.data,"retryable":error.retryable}}),
        };
        channel
            .file
            .write_all(&encode_frame(&response).map_err(io::Error::other)?)?;
    }
}

pub(super) fn relay_error(message: &serde_json::Value) -> Option<BackendError> {
    let error = message.get("xbot_relay_error")?;
    Some(BackendError {
        code: error["code"].as_str()?.into(),
        message: error["message"].as_str()?.into(),
        hint: error["hint"].as_str().map(str::to_owned),
        data: error.get("data").filter(|v| !v.is_null()).cloned(),
        retryable: error["retryable"].as_bool(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    fn own_process() -> Res<Process> {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, std::process::id()) }
            .map(Process)
            .map_err(failed)
    }

    #[test]
    fn relay_preserves_frames_and_exits_when_the_calling_connection_closes() {
        let path = format!(
            "{CHANNEL_PREFIX}test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let mut target = server(&path).unwrap();
        let endpoint = thread::spawn(move || {
            let handle = HANDLE(target.as_raw_handle());
            loop {
                match unsafe { ConnectNamedPipe(handle, None) } {
                    Ok(()) => break,
                    Err(error) if error.code().0 as u32 == 0x80070217 => break,
                    Err(_) => thread::sleep(Duration::from_millis(5)),
                }
            }
            unsafe { SetNamedPipeHandleState(handle, Some(&PIPE_WAIT), None, None) }.unwrap();
            let mut length = [0; 4];
            target.read_exact(&mut length).unwrap();
            let mut bytes = vec![0; u32::from_le_bytes(length) as usize];
            target.read_exact(&mut bytes).unwrap();
            let request: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(request["method"], "browser.test");
            assert_eq!(request["params"]["unicode"], "中文");
            target
                .write_all(&encode_frame(&json!({"method":"BridgeGetInterfaceVersion"})).unwrap())
                .unwrap();
            target.read_exact(&mut length).unwrap();
            let mut callback = vec![0; u32::from_le_bytes(length) as usize];
            target.read_exact(&mut callback).unwrap();
            let callback: serde_json::Value = serde_json::from_slice(&callback).unwrap();
            assert_eq!(callback["method"], "Bridge.GetInterfaceVersion");
            target
                .write_all(
                    &encode_frame(&json!({"code":200,"result":{"content":{"answer":"中文 <&>"}}}))
                        .unwrap(),
                )
                .unwrap();
            target.read_exact(&mut length).unwrap();
            let mut second = vec![0; u32::from_le_bytes(length) as usize];
            target.read_exact(&mut second).unwrap();
            target
                .write_all(
                    &encode_frame(
                        &json!({"code":200,"result":{"error":{"message":"native failure"}}}),
                    )
                    .unwrap(),
                )
                .unwrap();
        });
        let mut helper = None;
        let mut pipe = connect_with(&path, Duration::from_secs(5), |request| {
            let request = Request {
                pipe: request.pipe.clone(),
                channel: request.channel.clone(),
                parent: request.parent,
                timeout_ms: request.timeout_ms,
            };
            let encoded = base64::engine::general_purpose::STANDARD
                .encode(serde_json::to_vec(&request).unwrap());
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "web::elevation::tests::relay_child_process",
                    "--ignored",
                ])
                .env("XBOT_TEST_RELAY_REQUEST", encoded)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let process =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, child.id()) }
                    .map(Process)
                    .map_err(failed);
            helper = Some(child);
            process
        })
        .unwrap();
        assert!(pipe.elevated);
        assert_eq!(
            pipe.send("browser.test", json!({"unicode":"中文"}))
                .unwrap(),
            json!({"answer":"中文 <&>"})
        );
        let error = pipe.send("browser.fail", json!({})).unwrap_err();
        assert_eq!(error.code, "WEB_BRIDGE_FAILED");
        assert_eq!(error.message, "native failure");
        drop(pipe);
        endpoint.join().unwrap();
        let mut helper = helper.unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while helper.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                helper.kill().unwrap();
                helper.wait().unwrap();
                panic!("Owned relay did not exit after its parent connection closed");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    #[ignore = "Only launched by the owned relay lifecycle regression"]
    fn relay_child_process() {
        let payload = std::env::var("XBOT_TEST_RELAY_REQUEST").unwrap();
        let args = ["cli".into(), WORKER.into(), payload.into()];
        std::process::exit(worker_entry(&args).unwrap());
    }

    #[test]
    fn cancelled_elevation_returns_without_replaying_or_starting_a_worker() {
        let result = connect_with("unused-test-pipe", Duration::from_secs(1), |_| {
            Err(BackendError::new("WEB_ELEVATION_CANCELLED", "cancelled")
                .with_data(json!({"applied":false}))
                .with_retryable(false))
        });
        let error = result.err().unwrap();
        assert_eq!(error.code, "WEB_ELEVATION_CANCELLED");
        assert_eq!(error.data.unwrap()["applied"], false);
        assert_eq!(error.retryable, Some(false));
    }

    #[test]
    fn relay_rejects_an_unrelated_parent_before_opening_the_target() {
        let mut helper = None;
        let result = connect_with(
            r"\\.\pipe\unused-test-pipe",
            Duration::from_secs(1),
            |request| {
                let request = Request {
                    pipe: request.pipe.clone(),
                    channel: request.channel.clone(),
                    parent: 1,
                    timeout_ms: request.timeout_ms,
                };
                helper = Some(thread::spawn(move || worker(request)));
                own_process()
            },
        );
        assert!(result.is_err());
        assert_eq!(
            helper.unwrap().join().unwrap().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn private_worker_input_rejects_invalid_payloads_and_remote_pipe_names() {
        assert!(worker_entry(&["cli".into(), "version".into()]).is_none());
        assert_eq!(
            worker_entry(&["cli".into(), WORKER.into(), "invalid".into()]),
            Some(2)
        );
        let error = worker(Request {
            pipe: r"\\remote\pipe\not-local".into(),
            channel: format!("{CHANNEL_PREFIX}test"),
            parent: std::process::id(),
            timeout_ms: 1000,
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }
}
