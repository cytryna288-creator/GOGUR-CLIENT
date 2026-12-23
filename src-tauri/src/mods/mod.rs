//! Mod files of one installation: listing, import, enable/disable, removal and checks.
use crate::{
    error::{Error, Result},
    paths,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub mod compat;
pub mod metadata;
pub mod modrinth;

use metadata::ModMeta;

const DISABLED: &str = ".disabled";

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModFile {
    pub file_name: String,
    pub enabled: bool,
    pub size: u64,
    pub meta: ModMeta,
    pub issues: Vec<compat::Issue>,
}

fn is_mod_name(name: &str) -> bool {
    let base = name.strip_suffix(DISABLED).unwrap_or(name);
    base.to_ascii_lowercase().ends_with(".jar")
}

pub fn mods_dir(game_dir: &Path) -> Result<PathBuf> {
    let dir = game_dir.join("mods");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn list(game_dir: &Path) -> Result<Vec<ModFile>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(mods_dir(game_dir)?)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let info = entry.metadata()?;
        if !info.is_file() || !is_mod_name(&name) {
            continue;
        }
        out.push(ModFile {
            enabled: !name.ends_with(DISABLED),
            size: info.len(),
            meta: metadata::read(&entry.path()),
            issues: Vec::new(),
            file_name: name,
        });
    }
    out.sort_by_key(|m| m.meta.name.to_lowercase());
    Ok(out)
}

/// Copy jars chosen by the user into the installation. All files are validated first.
pub fn import(game_dir: &Path, sources: &[PathBuf]) -> Result<usize> {
    let dir = mods_dir(game_dir)?;
    let mut planned = Vec::new();
    for src in sources {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::msg("Nieprawidłowy plik"))?;
        paths::safe_name(name)?;
        if !name.to_ascii_lowercase().ends_with(".jar") {
            return Err(Error::msg(format!("{name} nie jest plikiem .jar")));
        }
        zip::ZipArchive::new(std::fs::File::open(src)?).map_err(|_| {
            Error::msg(format!("{name} jest uszkodzony (to nie jest archiwum jar)"))
        })?;
        if dir.join(name).exists() || dir.join(format!("{name}{DISABLED}")).exists() {
            return Err(Error::msg(format!(
                "Mod {name} już istnieje w tej instalacji"
            )));
        }
        planned.push((src, dir.join(name)));
    }
    for (src, dest) in &planned {
        std::fs::copy(src, dest)?;
    }
    Ok(planned.len())
}

fn existing(game_dir: &Path, file_name: &str) -> Result<PathBuf> {
    let name = paths::safe_name(file_name)?;
    let path = mods_dir(game_dir)?.join(name);
    if !is_mod_name(name) || !path.is_file() {
        return Err(Error::msg("Nie znaleziono moda"));
    }
    Ok(path)
}

pub fn set_enabled(game_dir: &Path, file_name: &str, enabled: bool) -> Result<()> {
    let path = existing(game_dir, file_name)?;
    let base = file_name.strip_suffix(DISABLED).unwrap_or(file_name);
    let target = if enabled {
        base.to_string()
    } else {
        format!("{base}{DISABLED}")
    };
    let target = path.with_file_name(target);
    if target != path {
        if target.exists() {
            return Err(Error::msg("Plik o tej nazwie już istnieje"));
        }
        std::fs::rename(path, target)?;
    }
    Ok(())
}

pub fn remove(game_dir: &Path, file_name: &str) -> Result<()> {
    Ok(std::fs::remove_file(existing(game_dir, file_name)?)?)
}

/// Assign a mod to another installation by copying it there.
pub fn copy_to(from: &Path, to: &Path, file_name: &str) -> Result<()> {
    let src = existing(from, file_name)?;
    let dest = mods_dir(to)?.join(file_name);
    if dest.exists() {
        return Err(Error::msg("Ta instalacja ma już ten plik"));
    }
    std::fs::copy(src, dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    pub fn jar(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (n, c) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(c.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn import_toggle_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("cool.jar");
        jar(
            &src,
            &[(
                "fabric.mod.json",
                r#"{"id":"cool","name":"Cool","version":"2.0"}"#,
            )],
        );
        let broken = tmp.path().join("broken.jar");
        std::fs::write(&broken, "nope").unwrap();
        let game = tmp.path().join("game");

        assert!(import(&game, &[src.clone(), broken]).is_err());
        assert!(list(&game).unwrap().is_empty(), "import is all-or-nothing");
        assert_eq!(import(&game, std::slice::from_ref(&src)).unwrap(), 1);
        assert!(import(&game, &[src]).is_err());

        set_enabled(&game, "cool.jar", false).unwrap();
        let l = list(&game).unwrap();
        assert!(!l[0].enabled);
        assert_eq!(
            (l[0].meta.name.as_str(), l[0].meta.version.as_str()),
            ("Cool", "2.0")
        );
        set_enabled(&game, "cool.jar.disabled", true).unwrap();
        assert!(remove(&game, "../cool.jar").is_err());
        remove(&game, "cool.jar").unwrap();
        assert!(list(&game).unwrap().is_empty());
    }
}
