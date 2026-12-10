//! Native Windows Registry & ShadowBot config browser discovery and detached startup.
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::runtime::CmdOut;
use crate::runtime::{BackendError, Res};

const CHROME_PIPE: &str = "9F5EDA99-AA91-4278-A19C-3F0227CD119B";
const EDGE_PIPE: &str = "678D1584-66CD-4D54-BFE1-B8D4200147B4";
const BRO360_PIPE: &str = "4EC5A230-F34A-4A85-8EAF-C01403F17483";
const CEF_PIPE: &str = "b99c93f4-6881-4d74-af43-2f3463fe1cc5";
/// 影刀浏览器（cef）不写入注册表或自定义浏览器配置，使用固定安装路径。
const CEF_BROWSER_EXECUTABLE: &str =
    r"C:\Program Files\ShadowBot\ShadowBot Browser\Application\ShadowBotBrowser.exe";

const EXTENSION_IDS: &[&str] = &[
    "hofgfmmdolnmimplihglefekekfcfijf", // ShadowBot V3
    "nhkjnlcggomjhckdeamipedlomphkepc", // ShadowBot V2
    "oflkfeeefiiekppkjkjjphdpbfkphoea", // ShadowBot Store / Legacy
];
const BRIDGE_HOST_NAMES: &[&str] = &["shadowbot.chrome.bridge", "shadowbot.chrome.bridge_v2"];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    pub id: String,
    pub name: String,
    pub installed: Option<bool>,
    pub registered: bool,
    pub pipe_name: Option<String>,
    pub web_supported: bool,
    #[serde(flatten)]
    pub details: Map<String, Value>,
}

#[derive(Clone, Debug)]
pub struct BrowserTarget {
    pub id: String,
    pub pipe_prefix: String,
    pub exe_path: Option<PathBuf>,
}

impl BrowserTarget {
    pub fn start_if_needed(&self) -> Res<bool> {
        let executable = self
            .exe_path
            .as_deref()
            .filter(|path| path.is_absolute() && path.is_file())
            .ok_or_else(|| {
                BackendError::new(
                    "WEB_BROWSER_EXECUTABLE_MISSING",
                    format!("无法启动 {}：未发现有效的浏览器程序路径", self.id),
                )
                .with_data(json!({"browser":self.id,"exePath":self.exe_path,"applied":false}))
                .with_hint("检查浏览器安装和 web browser list --all；不会启动其他浏览器")
            })?;
        if has_visible_window(&executable_processes(executable)?)? {
            return Ok(false);
        }
        launch_detached(executable, "about:blank").map_err(|error| {
            BackendError::new(
                "WEB_BROWSER_START_FAILED",
                format!("启动指定浏览器 {} 失败: {error}", self.id),
            )
            .with_data(json!({"browser":self.id,"exePath":executable,"applied":false}))
            .with_hint("检查浏览器程序路径和运行权限；不会启动其他浏览器")
            .with_retryable(false)
        })?;
        Ok(true)
    }

    /// 无论进程是否已运行都打开一个新窗口；用于恢复无窗口（No current window）会话。
    pub fn open_window(&self) -> Res<()> {
        let executable = self
            .exe_path
            .as_deref()
            .filter(|path| path.is_absolute() && path.is_file())
            .ok_or_else(|| {
                BackendError::new(
                    "WEB_BROWSER_EXECUTABLE_MISSING",
                    format!("无法启动 {}：未发现有效的浏览器程序路径", self.id),
                )
                .with_data(json!({"browser":self.id,"exePath":self.exe_path,"applied":false}))
                .with_hint("检查浏览器安装和 web browser list --all；不会启动其他浏览器")
            })?;
        launch_detached(executable, "about:blank").map_err(|error| {
            BackendError::new(
                "WEB_BROWSER_START_FAILED",
                format!("启动指定浏览器 {} 失败: {error}", self.id),
            )
            .with_data(json!({"browser":self.id,"exePath":executable,"applied":false}))
            .with_hint("检查浏览器程序路径和运行权限；不会启动其他浏览器")
            .with_retryable(false)
        })
    }
}

fn launch_command_line(executable: &Path, arguments: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;

    std::iter::once(b'"' as u16)
        .chain(executable.as_os_str().encode_wide())
        .chain("\" ".encode_utf16())
        .chain(arguments.encode_utf16())
        .chain(Some(0))
        .collect()
}

fn launch_detached(executable: &Path, arguments: &str) -> windows::core::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        CreateProcessW, DETACHED_PROCESS, PROCESS_INFORMATION, STARTUPINFOW,
    };

    let application: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut command_line = launch_command_line(executable, arguments);
    let startup = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // Do not pass CLI/PowerShell capture handles to a long-lived browser.
    unsafe {
        CreateProcessW(
            PCWSTR(application.as_ptr()),
            Some(PWSTR(command_line.as_mut_ptr())),
            None,
            None,
            false,
            DETACHED_PROCESS,
            None,
            PCWSTR::null(),
            &startup,
            &mut process,
        )?;
        let _ = CloseHandle(process.hThread);
        let _ = CloseHandle(process.hProcess);
    }
    Ok(())
}

fn executable_processes(executable: &Path) -> Res<Vec<u32>> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
    };

    let expected = executable
        .canonicalize()
        .unwrap_or_else(|_| executable.into());
    let expected_name = executable.file_name().unwrap_or_default().to_string_lossy();
    let mut processes = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|error| {
            BackendError::new(
                "WEB_BROWSER_PROCESS_QUERY_FAILED",
                format!("检查浏览器进程失败: {error}"),
            )
        })?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut valid = Process32FirstW(snapshot, &mut entry).is_ok();
        while valid {
            let length = entry
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
            if name.eq_ignore_ascii_case(&expected_name) {
                if let Ok(process) = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    entry.th32ProcessID,
                ) {
                    let mut buffer = vec![0u16; 32768];
                    let mut size = buffer.len() as u32;
                    if QueryFullProcessImageNameW(
                        process,
                        PROCESS_NAME_WIN32,
                        PWSTR(buffer.as_mut_ptr()),
                        &mut size,
                    )
                    .is_ok()
                    {
                        let actual =
                            PathBuf::from(String::from_utf16_lossy(&buffer[..size as usize]));
                        let actual = actual.canonicalize().unwrap_or(actual);
                        if actual
                            .to_string_lossy()
                            .eq_ignore_ascii_case(&expected.to_string_lossy())
                        {
                            processes.push(entry.th32ProcessID);
                        }
                    }
                    let _ = CloseHandle(process);
                }
            }
            valid = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    Ok(processes)
}

fn has_visible_window(processes: &[u32]) -> Res<bool> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct Search<'a> {
        processes: &'a [u32],
        found: bool,
    }
    unsafe extern "system" fn find(hwnd: HWND, parameter: LPARAM) -> BOOL {
        let search = &mut *(parameter.0 as *mut Search<'_>);
        if IsWindowVisible(hwnd).as_bool() {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            search.found |= search.processes.contains(&pid);
        }
        true.into()
    }
    let mut search = Search {
        processes,
        found: false,
    };
    if !processes.is_empty() {
        unsafe { EnumWindows(Some(find), LPARAM(&mut search as *mut Search<'_> as isize)) }
            .map_err(|error| {
                BackendError::new(
                    "WEB_BROWSER_PROCESS_QUERY_FAILED",
                    format!("检查浏览器窗口失败: {error}"),
                )
            })?;
    }
    Ok(search.found)
}

// ---------- Native Windows Registry Helpers ----------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn reg_read_string(
    hive: windows::Win32::System::Registry::HKEY,
    subkey: &str,
    value_name: &str,
) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};

    let key_w = wide(subkey);
    let val_w = wide(value_name);
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
    let mut length = 0u32;
    unsafe {
        RegGetValueW(
            hive,
            PCWSTR(key_w.as_ptr()),
            PCWSTR(val_w.as_ptr()),
            flags,
            None,
            None,
            Some(&mut length),
        )
        .ok()
        .ok()?;
        if length == 0 || length > 65_536 {
            return None;
        }
        let mut buf = vec![0u16; (length as usize).div_ceil(2)];
        RegGetValueW(
            hive,
            PCWSTR(key_w.as_ptr()),
            PCWSTR(val_w.as_ptr()),
            flags,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut length),
        )
        .ok()
        .ok()?;
        let text = String::from_utf16_lossy(&buf)
            .trim_end_matches('\0')
            .trim()
            .to_owned();
        (!text.is_empty()).then_some(text)
    }
}

fn reg_enum_string_values(
    hive: windows::Win32::System::Registry::HKEY,
    subkey: &str,
) -> Vec<String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, KEY_READ, REG_EXPAND_SZ, REG_SZ,
    };

    let mut out = Vec::new();
    let key_w = wide(subkey);
    let mut handle = HKEY::default();
    unsafe {
        if RegOpenKeyExW(hive, PCWSTR(key_w.as_ptr()), None, KEY_READ, &mut handle).is_err() {
            return out;
        }
        for index in 0..256 {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let mut val_type = 0u32;
            let mut data_buf = [0u8; 4096];
            let mut data_len = data_buf.len() as u32;
            if RegEnumValueW(
                handle,
                index,
                Some(PWSTR(name_buf.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut val_type),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            )
            .is_err()
            {
                break;
            }
            if val_type == REG_SZ.0 || val_type == REG_EXPAND_SZ.0 {
                let units: Vec<u16> = data_buf[..data_len as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let s = String::from_utf16_lossy(&units)
                    .trim_end_matches('\0')
                    .trim()
                    .to_owned();
                if !s.is_empty() {
                    out.push(s);
                }
            }
        }
        let _ = RegCloseKey(handle);
    }
    out
}

fn strip_quotes(value: &str) -> &str {
    let v = value.trim();
    v.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(v)
}

fn find_app_path(exe_names: &[&str], fallbacks: &[(&str, &str)]) -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    // Prefer HKLM (standard machine-wide install) before HKCU (e.g. Canary/SxS).
    let roots = [
        (HKEY_LOCAL_MACHINE, r"Software"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node"),
        (HKEY_CURRENT_USER, r"Software"),
    ];
    for &exe in exe_names {
        for &(hive, prefix) in &roots {
            let key = format!(r"{prefix}\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
            if let Some(raw) = reg_read_string(hive, &key, "") {
                let candidate = strip_quotes(&raw);
                if Path::new(candidate).is_file() {
                    return Some(candidate.to_owned());
                }
            }
        }
    }
    for &(env_var, rel) in fallbacks {
        if let Some(base) = std::env::var_os(env_var) {
            let candidate = PathBuf::from(base).join(rel);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn has_native_messaging_host(vendor_paths: &[&str], host_names: &[&str]) -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let roots = [
        (HKEY_CURRENT_USER, r"Software"),
        (HKEY_LOCAL_MACHINE, r"Software"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node"),
    ];
    for &vendor in vendor_paths {
        for &host in host_names {
            for &(hive, prefix) in &roots {
                let key = format!(r"{prefix}\{vendor}\NativeMessagingHosts\{host}");
                if let Some(raw) = reg_read_string(hive, &key, "") {
                    let manifest = strip_quotes(&raw);
                    if Path::new(manifest).is_file() {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn has_chromium_extension_installed(vendor_paths: &[&str]) -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let roots = [
        (HKEY_CURRENT_USER, r"Software"),
        (HKEY_LOCAL_MACHINE, r"Software"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node"),
    ];
    for &vendor in vendor_paths {
        for &ext_id in EXTENSION_IDS {
            for &(hive, prefix) in &roots {
                let key = format!(r"{prefix}\{vendor}\Extensions\{ext_id}");
                if let Some(path) = reg_read_string(hive, &key, "path") {
                    if Path::new(strip_quotes(&path)).is_file() {
                        return true;
                    }
                }
                if reg_read_string(hive, &key, "update_url").is_some() {
                    return true;
                }
            }
        }
        for &(hive, prefix) in &roots {
            let policy_key = format!(r"{prefix}\Policies\{vendor}\ExtensionInstallForcelist");
            for entry in reg_enum_string_values(hive, &policy_key) {
                let lower = entry.to_ascii_lowercase();
                if EXTENSION_IDS.iter().any(|id| lower.starts_with(id)) {
                    return true;
                }
            }
        }
    }
    has_native_messaging_host(vendor_paths, BRIDGE_HOST_NAMES)
}

fn builtin_browser(
    id: &str,
    display_name: &str,
    pipe_name: Option<&str>,
    exe_path: Option<String>,
    extension_present: bool,
) -> BrowserInfo {
    let exe_exists = exe_path.as_deref().is_some_and(|p| Path::new(p).is_file());
    let installed = exe_exists && extension_present;
    let mut details = Map::new();
    details.insert("type".into(), json!(id));
    details.insert(
        "status".into(),
        json!(if installed {
            "installed"
        } else {
            "not_installed"
        }),
    );
    details.insert("exePath".into(), exe_path.map_or(Value::Null, |p| json!(p)));
    details.insert("executableExists".into(), json!(exe_exists));
    details.insert("source".into(), json!("windows-registry"));
    BrowserInfo {
        id: id.into(),
        name: display_name.into(),
        installed: Some(installed),
        registered: false,
        pipe_name: pipe_name.map(str::to_owned),
        web_supported: pipe_name.is_some(),
        details,
    }
}

fn builtin_browsers() -> Vec<BrowserInfo> {
    let chrome_exe = find_app_path(
        &["chrome.exe"],
        &[
            ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            ("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe"),
            ("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
        ],
    );
    let edge_exe = find_app_path(
        &["msedge.exe"],
        &[
            (
                "ProgramFiles(x86)",
                r"Microsoft\Edge\Application\msedge.exe",
            ),
            ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
            ("LOCALAPPDATA", r"Microsoft\Edge\Application\msedge.exe"),
        ],
    );
    let bro360_exe = find_app_path(
        &["360chrome.exe", "360chromex.exe"],
        &[
            (
                "LOCALAPPDATA",
                r"360Chrome\Chrome\Application\360chrome.exe",
            ),
            (
                "LOCALAPPDATA",
                r"360ChromeX\Chrome\Application\360chromex.exe",
            ),
        ],
    );
    let firefox_exe = find_app_path(
        &["firefox.exe"],
        &[
            ("ProgramFiles", r"Mozilla Firefox\firefox.exe"),
            ("ProgramFiles(x86)", r"Mozilla Firefox\firefox.exe"),
        ],
    );

    vec![
        builtin_browser(
            "chrome",
            "Google Chrome",
            Some(CHROME_PIPE),
            chrome_exe,
            has_chromium_extension_installed(&[r"Google\Chrome"]),
        ),
        builtin_browser(
            "edge",
            "Microsoft Edge",
            Some(EDGE_PIPE),
            edge_exe,
            has_chromium_extension_installed(&[r"Microsoft\Edge"]),
        ),
        builtin_browser(
            "bro360",
            "360 Browser",
            Some(BRO360_PIPE),
            bro360_exe,
            has_chromium_extension_installed(&["360Chrome", "360ChromeX"]),
        ),
        builtin_browser(
            "firefox",
            "Mozilla Firefox",
            None,
            firefox_exe,
            has_native_messaging_host(&["Mozilla"], &["shadowbot.chrome.bridge"]),
        ),
    ]
}

// ---------- ShadowBot ChromiumBrowser.config XML Parser ----------

fn strip_xml_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 4..];
        if let Some(end) = after.find("-->") {
            rest = &after[end + 3..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn unescape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp + 1..];
        if let Some(semi) = tail.find(';') {
            let entity = &tail[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &tail[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn extract_xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut cursor = block;
    while let Some(pos) = cursor.find(&open) {
        let after_name = &cursor[pos + open.len()..];
        let Some(first) = after_name.as_bytes().first().copied() else {
            break;
        };
        if !matches!(first, b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n') {
            cursor = after_name;
            continue;
        }
        let Some(gt) = after_name.find('>') else {
            break;
        };
        if after_name[..gt].trim_end().ends_with('/') {
            return String::new();
        }
        let content_start = &after_name[gt + 1..];
        if let Some(end) = content_start.find(&close) {
            return unescape_xml(content_start[..end].trim());
        }
        break;
    }
    String::new()
}

fn parse_custom_browsers_xml(xml: &str) -> Vec<BrowserInfo> {
    let cleaned = strip_xml_comments(xml.trim_start_matches('\u{FEFF}'));
    let mut browsers = Vec::new();
    let mut rest = cleaned.as_str();
    while let Some(start) = rest.find("<ChromiumBrowserInfo") {
        let after_open = &rest[start + "<ChromiumBrowserInfo".len()..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let body = &after_open[gt + 1..];
        let Some(end) = body.find("</ChromiumBrowserInfo>") else {
            break;
        };
        let block = &body[..end];
        rest = &body[end + "</ChromiumBrowserInfo>".len()..];

        let product = extract_xml_tag(block, "ProductName");
        if product.is_empty() {
            continue;
        }
        let alias = extract_xml_tag(block, "AliasName");
        let exe_path = extract_xml_tag(block, "ExePath");
        let pipe_name = extract_xml_tag(block, "PipeName");
        let pipe_opt = (!pipe_name.is_empty()).then_some(pipe_name);
        let exe_opt = (!exe_path.is_empty()).then_some(exe_path);
        let exe_exists = exe_opt.as_deref().is_some_and(|p| Path::new(p).is_file());

        let mut details = Map::new();
        details.insert("type".into(), json!("customBrowser"));
        details.insert("productName".into(), json!(product));
        details.insert("status".into(), json!("registered"));
        details.insert("exePath".into(), exe_opt.map_or(Value::Null, |p| json!(p)));
        details.insert("executableExists".into(), json!(exe_exists));
        details.insert("source".into(), json!("ChromiumBrowser.config"));

        browsers.push(BrowserInfo {
            id: product.clone(),
            name: if alias.is_empty() { product } else { alias },
            installed: None,
            registered: true,
            web_supported: pipe_opt.is_some(),
            pipe_name: pipe_opt,
            details,
        });
    }
    browsers
}

fn custom_browsers() -> Res<Vec<BrowserInfo>> {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return Ok(vec![]);
    };
    let config_path = PathBuf::from(local_app_data).join(r"ShadowBot\ChromiumBrowser.config");
    if !config_path.is_file() {
        return Ok(vec![]);
    }
    let content = fs::read_to_string(&config_path).map_err(|error| {
        BackendError::new(
            "BROWSER_QUERY_IO",
            format!(
                "无法读取自定义浏览器配置 {}: {error}",
                config_path.display()
            ),
        )
    })?;
    Ok(parse_custom_browsers_xml(&content))
}

pub fn inventory() -> Res<Vec<BrowserInfo>> {
    let mut browsers = builtin_browsers();
    browsers.extend(custom_browsers()?);
    Ok(browsers)
}

pub fn list(all: bool) -> Res<CmdOut> {
    let browsers = listed(inventory()?, all);
    Ok((
        json!({
            "command":"web.browser.list",
            "backend":"native-registry+config",
            "browsers":browsers,
            "count":browsers.len(),
            "all":all,
            "note":"installed 来自本机注册表扩展/桥接清单判定；registered 仅表示自定义浏览器已注册，不等于插件已启用或已连接"
        }),
        vec![],
    ))
}

fn listed(browsers: Vec<BrowserInfo>, all: bool) -> Vec<BrowserInfo> {
    browsers
        .into_iter()
        .filter(|browser| all || browser.installed == Some(true) || browser.registered)
        .filter(|browser| {
            browser
                .details
                .get("exePath")
                .and_then(Value::as_str)
                .is_some_and(|path| !path.trim().is_empty())
        })
        .collect()
}

pub fn normalize_id(id: &str) -> Res<String> {
    let id = id.trim().to_lowercase();
    if id.is_empty() || id.chars().any(char::is_control) {
        return Err(BackendError::new(
            "BAD_INPUT",
            "浏览器 ID 不能为空或包含控制字符",
        ));
    }
    Ok(match id.as_str() {
        "360" => "bro360".into(),
        "msedge" => "edge".into(),
        _ => id,
    })
}

/// Adds an assertion to this request, never to process-global environment.
pub fn select_argument(arguments: &mut Value, browser: Option<&str>) -> Res<()> {
    let Some(browser) = browser else {
        return Ok(());
    };
    let browser = normalize_id(browser)?;
    for field in ["browser", "mode"] {
        if let Some(existing) = arguments.get(field).and_then(Value::as_str) {
            if normalize_id(existing)? != browser {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    format!("--browser 与 {field} 指定的浏览器不一致"),
                ));
            }
        }
    }
    arguments["browser"] = json!(browser);
    Ok(())
}

fn cef_browser_executable() -> Option<PathBuf> {
    let path = PathBuf::from(CEF_BROWSER_EXECUTABLE);
    path.is_file().then_some(path)
}

/// 按已连接管道反查浏览器 target；影刀浏览器（cef）不入 inventory，按固定管道前缀识别。
pub fn target_for_pipe(path: &str) -> Option<BrowserTarget> {
    if matches_pipe(path, CEF_PIPE) {
        return target("cef").ok();
    }
    let id = inventory().ok()?.iter().find_map(|b| {
        let prefix = b.pipe_name.as_deref().filter(|p| !p.trim().is_empty())?;
        matches_pipe(path, prefix).then(|| b.id.clone())
    })?;
    target(&id).ok()
}

pub fn target(id: &str) -> Res<BrowserTarget> {
    let id = normalize_id(id)?;
    if id == "cef" {
        return Ok(BrowserTarget {
            id,
            pipe_prefix: CEF_PIPE.into(),
            exe_path: cef_browser_executable(),
        });
    }
    target_from(&id, inventory()?)
}

/// With no live connection, prefer the supported system default, then Chrome/Edge.
pub fn default_target() -> Res<BrowserTarget> {
    use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
    let preferred = reg_read_string(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
        "ProgId",
    )
    .and_then(|id| reg_read_string(HKEY_CLASSES_ROOT, &format!(r"{id}\shell\open\command"), ""))
    .and_then(|command| {
        let command = command.trim_start();
        let path = if let Some(quoted) = command.strip_prefix('"') {
            quoted.split('"').next()?
        } else {
            command.get(..command.to_ascii_lowercase().find(".exe")? + 4)?
        };
        Some(PathBuf::from(path))
    });
    default_target_from(inventory()?, preferred.as_deref())
}

fn default_target_from(browsers: Vec<BrowserInfo>, preferred: Option<&Path>) -> Res<BrowserTarget> {
    let mut candidates: Vec<_> = browsers
        .iter()
        .filter(|browser| {
            (browser.installed == Some(true) || browser.registered)
                && browser.web_supported
                && browser
                    .details
                    .get("exePath")
                    .and_then(Value::as_str)
                    .is_some_and(|path| Path::new(path).is_absolute())
        })
        .collect();
    candidates.sort_by_key(|browser| {
        let preferred = preferred.is_some_and(|preferred| {
            browser.details["exePath"]
                .as_str()
                .is_some_and(|path| path.eq_ignore_ascii_case(&preferred.to_string_lossy()))
        });
        (
            !preferred,
            match browser.id.as_str() {
                "chrome" => 0,
                "edge" => 1,
                _ => 2,
            },
        )
    });
    let id = candidates
        .first()
        .ok_or_else(|| {
            BackendError::new(
                "WEB_BROWSER_NOT_INSTALLED",
                "未发现可自动启动且支持影刀插件的浏览器",
            )
            .with_hint("运行 web browser list --all 检查安装，或用 --browser <id> 指定浏览器")
        })?
        .id
        .clone();
    target_from(&id, browsers)
}

fn target_from(id: &str, browsers: Vec<BrowserInfo>) -> Res<BrowserTarget> {
    let matches: Vec<_> = browsers
        .iter()
        .filter(|b| b.id.eq_ignore_ascii_case(id))
        .collect();
    if matches.len() != 1 {
        return Err(BackendError::new(
            if matches.is_empty() {
                "BAD_INPUT"
            } else {
                "WEB_BROWSER_AMBIGUOUS"
            },
            format!("浏览器 ID 不存在或有重复注册: {id}"),
        )
        .with_hint("运行 xbot-cli web browser list --all，使用唯一的 id"));
    }
    let browser = matches[0];
    if browser.installed != Some(true) && !browser.registered {
        return Err(
            BackendError::new("WEB_BROWSER_NOT_INSTALLED", format!("{id} 未安装影刀插件"))
                .with_hint("请在目标浏览器安装影刀插件后再操作"),
        );
    }
    let prefix = browser
        .pipe_name
        .as_deref()
        .filter(|p| !p.trim().is_empty());
    if !browser.web_supported || prefix.is_none() {
        return Err(BackendError::new(
            "WEB_BROWSER_UNSUPPORTED",
            format!("当前 Web 命名管道通道不支持 {id}"),
        )
        .with_hint("插件已安装不代表当前 Web 通道支持该浏览器；不会改用其他浏览器"));
    }
    Ok(BrowserTarget {
        id: browser.id.to_lowercase(),
        pipe_prefix: prefix.unwrap().into(),
        exe_path: browser
            .details
            .get("exePath")
            .and_then(Value::as_str)
            .filter(|path| !path.trim().is_empty())
            .map(PathBuf::from),
    })
}

pub fn matches_pipe(path: &str, prefix: &str) -> bool {
    let name = path.strip_prefix(r"\\.\pipe\").unwrap_or(path);
    name.eq_ignore_ascii_case(prefix)
        || name
            .get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
            && name.as_bytes().get(prefix.len()) == Some(&b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn browser(
        id: &str,
        installed: Option<bool>,
        registered: bool,
        prefix: Option<&str>,
    ) -> BrowserInfo {
        let mut details = Map::new();
        details.insert("exePath".into(), json!(format!(r"C:\Browsers\{id}.exe")));
        BrowserInfo {
            id: id.into(),
            name: id.into(),
            installed,
            registered,
            pipe_name: prefix.map(str::to_owned),
            web_supported: prefix.is_some(),
            details,
        }
    }

    #[test]
    fn custom_browser_xml_trims_multiline_paths_unescapes_entities_and_skips_blank_ids() {
        let xml = "\u{FEFF}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n\
        <BrowserInfoList>\r\n\
          <!-- commented out entry\r\n\
          <ChromiumBrowserInfo><ProductName>ignored</ProductName></ChromiumBrowserInfo>\r\n\
          -->\r\n\
          <ChromiumBrowserInfo>\r\n\
            <ProductName>ziniaobrowser</ProductName>\r\n\
            <PipeName>6a831fff-277e-49f4-8c32-76c2db28d9f8</PipeName>\r\n\
            <ExePath>\r\n      C:\\Apps\\A &amp; B\\ziniaobrowser.exe</ExePath>\r\n\
            <AliasName></AliasName>\r\n\
          </ChromiumBrowserInfo>\r\n\
          <ChromiumBrowserInfo>\r\n\
            <ProductName>waxiang</ProductName>\r\n\
            <PipeName/>\r\n\
            <ExePath>C:\\Apps\\waxiang.exe</ExePath>\r\n\
            <AliasName>挖象浏览器</AliasName>\r\n\
          </ChromiumBrowserInfo>\r\n\
          <ChromiumBrowserInfo>\r\n\
            <ProductName>   </ProductName>\r\n\
            <ExePath>C:\\Apps\\blank.exe</ExePath>\r\n\
          </ChromiumBrowserInfo>\r\n\
        </BrowserInfoList>";

        let rows = parse_custom_browsers_xml(xml);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "ziniaobrowser");
        assert_eq!(rows[0].name, "ziniaobrowser");
        assert_eq!(rows[0].installed, None);
        assert!(rows[0].registered);
        assert!(rows[0].web_supported);
        assert_eq!(
            rows[0].pipe_name.as_deref(),
            Some("6a831fff-277e-49f4-8c32-76c2db28d9f8")
        );
        assert_eq!(
            rows[0].details["exePath"],
            json!(r"C:\Apps\A & B\ziniaobrowser.exe")
        );
        assert_eq!(rows[0].details["source"], json!("ChromiumBrowser.config"));

        assert_eq!(rows[1].id, "waxiang");
        assert_eq!(rows[1].name, "挖象浏览器");
        assert!(!rows[1].web_supported);
        assert_eq!(rows[1].pipe_name, None);
    }

    #[test]
    fn installed_and_registered_are_distinct_and_uninstalled_are_opt_in() {
        let rows = vec![
            browser("chrome", Some(true), false, Some("c")),
            browser("firefox", Some(false), false, None),
            browser("custom", None, true, Some("p")),
        ];
        assert_eq!(listed(rows.clone(), false).len(), 2);
        assert_eq!(listed(rows, true).len(), 3);
        assert_eq!(
            serde_json::to_value(browser("custom", None, true, Some("p"))).unwrap()["installed"],
            Value::Null
        );
    }

    #[test]
    fn list_excludes_missing_or_blank_executable_paths_even_with_all() {
        for path in [
            None,
            Some(Value::Null),
            Some(json!("")),
            Some(json!(" \t\r\n ")),
            Some(json!(42)),
        ] {
            let mut rows = vec![
                browser("installed", Some(true), false, Some("i")),
                browser("registered", None, true, Some("r")),
                browser("uninstalled", Some(false), false, None),
            ];
            for row in &mut rows {
                row.details.remove("exePath");
                if let Some(path) = &path {
                    row.details.insert("exePath".into(), path.clone());
                }
            }
            rows.push(browser("bro360", Some(true), false, Some("b")));
            for all in [false, true] {
                let result = listed(rows.clone(), all);
                assert_eq!(
                    result.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
                    ["bro360"],
                    "exePath={path:?}, all={all}"
                );
            }
        }
    }

    #[test]
    fn selectors_fail_closed_and_preserve_pipe_prefixes() {
        assert_eq!(normalize_id(" 360 ").unwrap(), "bro360");
        assert!(normalize_id(" ").is_err());
        let entry = browser("custom", None, true, Some("unique-guid"));
        assert_eq!(
            target_from("custom", vec![entry.clone()])
                .unwrap()
                .pipe_prefix,
            "unique-guid"
        );
        assert!(target_from("custom", vec![entry.clone(), entry]).is_err());
        assert!(target_from("unknown", vec![]).is_err());
        assert_eq!(
            target_from("firefox", vec![browser("firefox", Some(true), false, None)])
                .unwrap_err()
                .code,
            "WEB_BROWSER_UNSUPPORTED"
        );
        assert!(matches_pipe(
            r"\\.\pipe\unique-guid-user-profile",
            "unique-guid"
        ));
        assert!(!matches_pipe("different-guid-other", "unique-guid"));
        assert!(!matches_pipe("unique-guid2-user", "unique-guid"));
    }

    #[test]
    fn request_selection_rejects_conflicting_modes_and_raw_arguments() {
        let mut args = json!({"mode":"edge"});
        assert!(select_argument(&mut args, Some("chrome")).is_err());
        select_argument(&mut args, Some("msedge")).unwrap();
        assert_eq!(args["browser"], "edge");
        assert!(select_argument(&mut args, Some("chrome")).is_err());
    }

    #[test]
    fn automatic_browser_prefers_supported_system_default_then_chrome_and_edge() {
        let entries = vec![
            browser("firefox", Some(true), false, None),
            browser("edge", Some(true), false, Some(EDGE_PIPE)),
            browser("chrome", Some(true), false, Some(CHROME_PIPE)),
            browser("custom", None, true, Some("custom-pipe")),
        ];
        assert_eq!(
            default_target_from(entries.clone(), None).unwrap().id,
            "chrome"
        );
        assert_eq!(
            default_target_from(entries.clone(), Some(Path::new(r"c:\browsers\EDGE.exe")))
                .unwrap()
                .id,
            "edge"
        );
        assert_eq!(
            default_target_from(entries.clone(), Some(Path::new(r"C:\Browsers\custom.exe")))
                .unwrap()
                .id,
            "custom"
        );
        assert_eq!(
            default_target_from(entries.clone(), Some(Path::new(r"C:\Browsers\firefox.exe")))
                .unwrap()
                .id,
            "chrome"
        );
        let entries: Vec<_> = entries
            .into_iter()
            .filter(|browser| browser.id != "chrome")
            .collect();
        assert_eq!(default_target_from(entries, None).unwrap().id, "edge");
    }

    #[test]
    fn automatic_browser_rejects_unsupported_uninstalled_and_duplicate_targets() {
        assert!(
            default_target_from(vec![browser("firefox", Some(true), false, None)], None).is_err()
        );
        assert!(default_target_from(
            vec![browser("chrome", Some(false), false, Some(CHROME_PIPE))],
            None
        )
        .is_err());
        let entry = browser("chrome", Some(true), false, Some(CHROME_PIPE));
        assert_eq!(
            default_target_from(vec![entry.clone(), entry], None)
                .unwrap_err()
                .code,
            "WEB_BROWSER_AMBIGUOUS"
        );
    }

    #[test]
    fn launching_uses_only_the_selected_executable_and_a_blank_page() {
        let target = target_from(
            "custom",
            vec![browser("custom", None, true, Some("custom-pipe"))],
        )
        .unwrap();
        let executable = target.exe_path.as_deref().unwrap();
        assert_eq!(executable, Path::new(r"C:\Browsers\custom.exe"));
        assert_eq!(
            String::from_utf16_lossy(&launch_command_line(executable, "about:blank")),
            "\"C:\\Browsers\\custom.exe\" about:blank\0"
        );
        assert_eq!(
            String::from_utf16_lossy(&launch_command_line(
                Path::new(r"C:\Program Files\浏览器\chrome.exe"),
                "about:blank"
            )),
            "\"C:\\Program Files\\浏览器\\chrome.exe\" about:blank\0"
        );
    }

    #[test]
    fn startup_rejects_missing_or_relative_executables() {
        for path in [
            None,
            Some(PathBuf::from("chrome.exe")),
            Some(std::env::temp_dir().join("__xbot_missing_browser_executable__.exe")),
        ] {
            let target = BrowserTarget {
                id: "chrome".into(),
                pipe_prefix: "chrome-prefix".into(),
                exe_path: path,
            };
            assert_eq!(
                target.start_if_needed().unwrap_err().code,
                "WEB_BROWSER_EXECUTABLE_MISSING"
            );
        }
    }

    #[test]
    fn startup_distinguishes_background_processes_from_a_visible_browser() {
        let processes = executable_processes(&std::env::current_exe().unwrap()).unwrap();
        assert!(processes.contains(&std::process::id()));
        assert!(!has_visible_window(&processes).unwrap());
        assert!(!has_visible_window(&[]).unwrap());
    }

    #[test]
    fn detached_browser_does_not_hold_cli_output_open() {
        let started = std::time::Instant::now();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "web::browser::tests::detached_parent_helper",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(3),
            "CLI output was held open by the detached child"
        );
    }

    #[test]
    #[ignore = "Only launched as a child process by the detached-output regression test"]
    fn detached_parent_helper() {
        launch_detached(
            &std::env::current_exe().unwrap(),
            "--ignored --exact web::browser::tests::detached_child_helper",
        )
        .unwrap();
    }

    #[test]
    #[ignore = "Only launched by detached_parent_helper"]
    fn detached_child_helper() {
        std::thread::sleep(std::time::Duration::from_secs(6));
    }
}
