//! Path handling. Every path built from downloaded or imported data goes through `safe_join`.
use crate::error::{Error, Result};
use std::path::{Component, Path, PathBuf};

/// Join an untrusted relative path to `base`, rejecting anything that could escape it.
pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let bad = || Error::msg(format!("Niebezpieczna ścieżka: {rel}"));
    if rel.is_empty() || rel.contains('\\') || rel.contains(':') || rel.contains('\0') {
        return Err(bad());
    }
    let mut out = base.to_path_buf();
    for c in Path::new(rel).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

/// A single file name (no directories), e.g. a mod jar or a version id.
pub fn safe_name(name: &str) -> Result<&str> {
    let ok = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
        && name.len() <= 200;
    if ok {
        Ok(name)
    } else {
        Err(Error::msg(format!("Nieprawidłowa nazwa: {name}")))
    }
}

/// Write through a temporary file so a crash never leaves a half-written file behind.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp-write");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal() {
        let base = Path::new("/data");
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/x", "a\\..\\b", ""] {
            assert!(safe_join(base, bad).is_err(), "{bad}");
        }
        assert_eq!(
            safe_join(base, "a/./b.jar").unwrap(),
            Path::new("/data/a/b.jar")
        );
        assert!(safe_name("..").is_err());
        assert!(safe_name("a/b").is_err());
        assert!(safe_name("sodium-0.6.jar").is_ok());
    }
}
