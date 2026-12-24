//! Embedded payload artifacts extracted to a content-addressed cache directory.

use std::path::{Path, PathBuf};

use crate::runtime::{BackendError, Res};

const SHIM: &[u8] = include_bytes!("../../../payload/deploy/XbotShim.dll");
const INJECTEE: &[u8] = include_bytes!("../../../payload/deploy/XbotInjectee.dll");
const RUNTIMECONFIG: &[u8] =
    include_bytes!("../../../payload/deploy/XbotInjectee.runtimeconfig.json");
const IDENTITY: &str = include_str!("../../../payload/deploy/XbotInjectee.identity");
const PAYLOAD_HASH: &str = env!("XBOT_PAYLOAD_HASH");

pub fn build_id() -> &'static str {
    IDENTITY.trim()
}

pub fn ensure_extracted() -> Res<PathBuf> {
    let cache = cache_dir()?;
    std::fs::create_dir_all(&cache).map_err(|e| {
        BackendError::new("INPROC_EXTRACT", format!("mkdir {}: {e}", cache.display()))
    })?;
    // Unique native-module path ensures DllMain runs even when reloading a previous build.
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| BackendError::new("INPROC_EXTRACT", format!("clock: {e}")))?
        .as_nanos();
    let shim = cache.join(format!(
        "XbotShim-bootstrap-{}-{nonce}.dll",
        std::process::id()
    ));
    write_if_changed(&shim, SHIM)?;
    write_if_changed(&cache.join("XbotInjectee.dll"), INJECTEE)?;
    write_if_changed(&cache.join(format!("{}.dll", build_id())), INJECTEE)?;
    write_if_changed(&cache.join("XbotInjectee.identity"), IDENTITY.as_bytes())?;
    write_if_changed(
        &cache.join("XbotInjectee.runtimeconfig.json"),
        RUNTIMECONFIG,
    )?;
    Ok(shim)
}

fn write_if_changed(path: &Path, expected: &[u8]) -> Res<()> {
    if let Ok(existing) = std::fs::read(path) {
        if existing == expected {
            return Ok(());
        }
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, expected).map_err(|e| {
        BackendError::new("INPROC_EXTRACT", format!("write {}: {e}", tmp.display()))
    })?;
    match std::fs::rename(&tmp, path) {
        Ok(_) => Ok(()),
        Err(_) => {
            if let Ok(existing) = std::fs::read(path) {
                if existing == expected {
                    let _ = std::fs::remove_file(&tmp);
                    return Ok(());
                }
            }
            Err(BackendError::new(
                "INPROC_EXTRACT",
                format!(
                    "could not replace {} (loaded by another process)",
                    path.display()
                ),
            ))
        }
    }
}

fn cache_dir() -> Res<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| BackendError::new("INPROC_EXTRACT", "LOCALAPPDATA not set"))?;
    Ok(PathBuf::from(base)
        .join("guanzhu-xbot")
        .join(format!("legacy-payload-{PAYLOAD_HASH}")))
}
