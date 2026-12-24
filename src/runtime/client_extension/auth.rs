//! Per-user loopback bridge token with a protected current-user-only DACL.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::Security::{
    GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::runtime::{BackendError, Res};

pub const TOKEN_HEADER: &str = "X-Xbot-Token";
const TOKEN_BYTES: usize = 32;
const MIN_TOKEN_LEN: usize = 32;

pub fn token_path() -> Res<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| BackendError::new("INPROC_AUTH", "LOCALAPPDATA not set"))?;
    Ok(PathBuf::from(base)
        .join("guanzhu-xbot")
        .join("legacy-bridge.token"))
}

/// Returns the active bridge token from `XBOT_INPROC_TOKEN` or the ACL-protected file.
pub fn ensure_token() -> Res<String> {
    if let Ok(env) = std::env::var("XBOT_INPROC_TOKEN") {
        let trimmed = env.trim();
        if !trimmed.is_empty() {
            if trimmed.len() < MIN_TOKEN_LEN {
                return Err(BackendError::new(
                    "INPROC_AUTH",
                    format!("XBOT_INPROC_TOKEN 长度不足 {MIN_TOKEN_LEN} 字符"),
                )
                .with_retryable(false));
            }
            return Ok(trimmed.to_owned());
        }
    }
    ensure_token_at(&token_path()?)
}

fn ensure_token_at(path: &Path) -> Res<String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            BackendError::new("INPROC_AUTH", format!("mkdir {}: {e}", parent.display()))
        })?;
        // Protect parent dir only when we are writing the token there.
        let _ = apply_current_user_only_dacl(parent, true);
    }

    if path.is_file() {
        if let Ok(existing) = std::fs::read_to_string(path) {
            let trimmed = existing.trim();
            if is_valid_hex_token(trimmed) {
                apply_current_user_only_dacl(path, false)?;
                return Ok(trimmed.to_owned());
            }
        }
    }

    let token = generate_hex_token()?;
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, format!("{token}\n"))
        .map_err(|e| BackendError::new("INPROC_AUTH", format!("write {}: {e}", tmp.display())))?;
    if let Err(err) = apply_current_user_only_dacl(&tmp, false) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        // Handle concurrent first-run creation by re-reading the winner.
        if let Ok(existing) = std::fs::read_to_string(path) {
            let trimmed = existing.trim();
            if is_valid_hex_token(trimmed) {
                apply_current_user_only_dacl(path, false)?;
                return Ok(trimmed.to_owned());
            }
        }
        return Err(BackendError::new(
            "INPROC_AUTH",
            format!("rename {}: {e}", path.display()),
        ));
    }
    Ok(token)
}

fn is_valid_hex_token(value: &str) -> bool {
    value.len() == TOKEN_BYTES * 2 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn generate_hex_token() -> Res<String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    let status = unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.is_err() {
        return Err(BackendError::new(
            "INPROC_AUTH",
            format!("BCryptGenRandom failed: {status:?}"),
        ));
    }
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn current_user_sid_string() -> Res<String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|e| BackendError::new("INPROC_AUTH", format!("OpenProcessToken: {e}")))?;

    let result = (|| {
        let mut needed: u32 = 0;
        let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
        if needed == 0 {
            return Err(BackendError::new(
                "INPROC_AUTH",
                "GetTokenInformation(TokenUser) returned size 0",
            ));
        }
        let mut buf = vec![0u8; needed as usize];
        unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr().cast()),
                needed,
                &mut needed,
            )
        }
        .map_err(|e| BackendError::new("INPROC_AUTH", format!("GetTokenInformation: {e}")))?;

        let user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
        let mut sid_str = PWSTR::null();
        unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid_str) }.map_err(|e| {
            BackendError::new("INPROC_AUTH", format!("ConvertSidToStringSidW: {e}"))
        })?;
        let text = unsafe { sid_str.to_string() }.map_err(|e| {
            let _ = unsafe { LocalFree(Some(HLOCAL(sid_str.0.cast()))) };
            BackendError::new("INPROC_AUTH", format!("SID UTF-16 decode: {e}"))
        });
        unsafe {
            let _ = LocalFree(Some(HLOCAL(sid_str.0.cast())));
        }
        text
    })();

    unsafe {
        let _ = CloseHandle(token);
    }
    result
}

fn apply_current_user_only_dacl(path: &Path, inherit_to_children: bool) -> Res<()> {
    let sid = current_user_sid_string()?;
    let ace = if inherit_to_children {
        format!("D:P(A;OICI;FA;;;{sid})")
    } else {
        format!("D:P(A;;FA;;;{sid})")
    };
    let sddl_wide = wide(&ace);
    let path_wide = wide(&path.as_os_str().to_string_lossy());

    let mut sd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl_wide.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
    }
    .map_err(|e| {
        BackendError::new(
            "INPROC_AUTH",
            format!("ConvertStringSecurityDescriptorToSecurityDescriptorW: {e}"),
        )
    })?;

    let result = (|| {
        let mut present = false.into();
        let mut defaulted = false.into();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        unsafe { GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted) }.map_err(
            |e| BackendError::new("INPROC_AUTH", format!("GetSecurityDescriptorDacl: {e}")),
        )?;
        if !present.as_bool() || dacl.is_null() {
            return Err(BackendError::new("INPROC_AUTH", "SDDL produced empty DACL"));
        }
        let err = unsafe {
            SetNamedSecurityInfoW(
                PCWSTR(path_wide.as_ptr()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(dacl),
                None,
            )
        };
        if err.is_err() {
            return Err(BackendError::new(
                "INPROC_AUTH",
                format!("SetNamedSecurityInfoW({}): {err:?}", path.display()),
            ));
        }
        Ok(())
    })();

    unsafe {
        let _ = LocalFree(Some(HLOCAL(sd.0)));
    }
    result
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_persists_and_protects_token_file() {
        let dir = std::env::temp_dir().join(format!(
            "xbot-auth-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("legacy-bridge.token");
        let first = ensure_token_at(&path).expect("create token");
        assert_eq!(first.len(), 64);
        assert!(is_valid_hex_token(&first));
        let second = ensure_token_at(&path).expect("reuse token");
        assert_eq!(first, second);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
