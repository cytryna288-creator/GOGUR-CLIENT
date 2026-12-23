//! Downloads the Java runtime Mojang ships for each game version.
use crate::{
    downloads::{self, Checksum, Task},
    error::{Error, Result},
    paths,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

const INDEX: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Deserialize)]
struct Runtime {
    manifest: Remote,
}
#[derive(Deserialize)]
struct Remote {
    url: String,
    sha1: String,
}
#[derive(Deserialize)]
struct Files {
    files: HashMap<String, Entry>,
}
#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    executable: bool,
    downloads: Option<Downloads>,
    target: Option<String>,
}
#[derive(Deserialize)]
struct Downloads {
    raw: Remote,
}

fn platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => "windows-arm64",
        ("windows", "x86") => "windows-x86",
        ("windows", _) => "windows-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        (_, "x86") => "linux-i386",
        _ => "linux",
    }
}

pub fn java_binary(root: &Path) -> PathBuf {
    if cfg!(windows) {
        root.join("bin/javaw.exe")
    } else if cfg!(target_os = "macos") {
        root.join("jre.bundle/Contents/Home/bin/java")
    } else {
        root.join("bin/java")
    }
}

/// Make sure the runtime `component` exists under `dir` and return the path to `java`.
pub async fn ensure(
    client: &reqwest::Client,
    dir: &Path,
    component: &str,
    cancel: &CancellationToken,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<PathBuf> {
    let root = dir.join(paths::safe_name(component)?);
    let marker = root.join(".complete");
    let bin = java_binary(&root);
    if marker.is_file() && bin.is_file() {
        return Ok(bin);
    }
    let index: HashMap<String, HashMap<String, Vec<Runtime>>> =
        downloads::get_json(client, INDEX).await?;
    let runtime = index
        .get(platform())
        .and_then(|p| p.get(component))
        .and_then(|v| v.first())
        .ok_or_else(|| Error::msg(format!(
            "Mojang nie udostępnia Javy '{component}' dla tego systemu. Wskaż własną Javę w ustawieniach instalacji."
        )))?;
    let manifest_task = Task {
        url: runtime.manifest.url.clone(),
        path: root.join(".manifest.json"),
        checksum: Checksum::Sha1(runtime.manifest.sha1.clone()),
    };
    downloads::fetch(client, &manifest_task).await?;
    let files: Files = serde_json::from_slice(&std::fs::read(&manifest_task.path)?)?;

    let mut tasks = Vec::new();
    for (name, e) in &files.files {
        let path = paths::safe_join(&root, name)?;
        match (e.kind.as_str(), &e.downloads) {
            ("directory", _) => std::fs::create_dir_all(&path)?,
            ("file", Some(d)) => tasks.push(Task {
                url: d.raw.url.clone(),
                path,
                checksum: Checksum::Sha1(d.raw.sha1.clone()),
            }),
            _ => {}
        }
    }
    downloads::fetch_all(client, tasks, cancel, progress).await?;

    #[cfg(unix)]
    for (name, e) in &files.files {
        use std::os::unix::fs::PermissionsExt;
        let path = paths::safe_join(&root, name)?;
        if e.kind == "file" && e.executable {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        } else if e.kind == "link" {
            if let Some(target) = &e.target {
                // Links are relative to their own directory and must stay inside the runtime.
                if link_stays_inside(name, target) {
                    let _ = std::fs::remove_file(&path);
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::os::unix::fs::symlink(target, &path)?;
                }
            }
        }
    }
    #[cfg(not(unix))]
    let _ = files
        .files
        .values()
        .map(|e| (e.executable, &e.target))
        .count();

    std::fs::write(marker, b"ok")?;
    Ok(bin)
}

#[cfg(any(unix, test))]
fn link_stays_inside(name: &str, target: &str) -> bool {
    if target.starts_with('/') {
        return false;
    }
    let mut depth = name.split('/').count() as i64 - 1;
    for part in target.split('/') {
        match part {
            ".." => depth -= 1,
            "." | "" => {}
            _ => depth += 1,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn links() {
        assert!(super::link_stays_inside(
            "legal/a/LICENSE",
            "../java.base/LICENSE"
        ));
        assert!(!super::link_stays_inside("a", "../x"));
        assert!(!super::link_stays_inside("a/b", "/etc/passwd"));
    }
}
