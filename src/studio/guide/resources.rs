//! Build-time resource loader for the embedded Skill catalog.
use std::fs;
use std::io;
use std::path::Path;

pub type Bundle = (String, Vec<(String, String)>);

pub fn load(root: &Path) -> io::Result<Vec<Bundle>> {
    let mut bundles = Vec::new();
    for name in ["xbot-cli", "xbot-activity-dev", "xbot-activity-fix"] {
        let dir = root.join(name);
        let mut files = Vec::new();
        collect(&dir, &dir, &mut files)?;
        for required in ["SKILL.md", "openai.yaml"] {
            if !files.iter().any(|(path, _)| path == required) {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Missing Skill file: {}", dir.join(required).display()),
                ));
            }
        }
        files.sort_by_cached_key(|(path, _)| path.to_ascii_lowercase());
        bundles.push((name.to_owned(), files));
    }
    Ok(bundles)
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<(String, String)>) -> io::Result<()> {
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            dir.display().to_string(),
        ));
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(root, &path, files)?;
        } else if kind.is_file()
            && matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("md" | "yaml")
            )
        {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            files.push((relative, fs::read_to_string(&path)?));
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unexpected Skill resource: {}", path.display()),
            ));
        }
    }
    Ok(())
}
