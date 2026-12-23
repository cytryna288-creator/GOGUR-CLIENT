//! Turns a version id into files on disk.
use crate::{
    downloads::{self, Checksum, Task},
    error::{Error, Result},
    minecraft::version::*,
    paths,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

const RESOURCES: &str = "https://resources.download.minecraft.net";
const LIBRARIES: &str = "https://libraries.minecraft.net/";

/// Layout of the shared data directory.
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn runtimes(&self) -> PathBuf {
        self.root.join("runtime")
    }
    pub fn natives(&self, id: &str) -> PathBuf {
        self.root.join("natives").join(id)
    }
    pub fn version_json(&self, id: &str) -> Result<PathBuf> {
        let id = paths::safe_name(id)?;
        Ok(self.versions().join(id).join(format!("{id}.json")))
    }
    pub fn client_jar(&self, id: &str) -> Result<PathBuf> {
        let id = paths::safe_name(id)?;
        Ok(self.versions().join(id).join(format!("{id}.jar")))
    }
}

pub async fn manifest(client: &reqwest::Client, layout: &Layout) -> Result<Manifest> {
    downloads::get_json_cached(
        client,
        MANIFEST_URL,
        &layout.root.join("version_manifest_v2.json"),
    )
    .await
}

/// Read a version JSON from disk, downloading vanilla ones when needed, and resolve inheritance.
pub async fn load_version(
    client: &reqwest::Client,
    layout: &Layout,
    id: &str,
) -> Result<VersionJson> {
    let child = read_or_fetch(client, layout, id).await?;
    match child.inherits_from.clone() {
        Some(parent_id) => {
            let parent = read_or_fetch(client, layout, &parent_id).await?;
            if parent.inherits_from.is_some() {
                return Err(Error::msg("Zbyt głębokie dziedziczenie wersji"));
            }
            Ok(inherit(child, parent))
        }
        None => Ok(child),
    }
}

async fn read_or_fetch(client: &reqwest::Client, layout: &Layout, id: &str) -> Result<VersionJson> {
    let path = layout.version_json(id)?;
    if !path.is_file() {
        let m = manifest(client, layout).await?;
        let entry = m
            .versions
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| Error::msg(format!("Nieznana wersja Minecrafta: {id}")))?;
        let checksum = entry
            .sha1
            .clone()
            .map(Checksum::Sha1)
            .unwrap_or(Checksum::None);
        downloads::fetch(
            client,
            &Task {
                url: entry.url.clone(),
                path: path.clone(),
                checksum,
            },
        )
        .await?;
    }
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// What the launcher needs from a library on this OS.
pub struct LibFile {
    pub task: Option<Task>,
    pub path: PathBuf,
    pub classpath: bool,
    pub extract: bool,
}

pub fn library_files(v: &VersionJson, layout: &Layout, os: Os) -> Result<Vec<LibFile>> {
    let dir = layout.libraries();
    let mut out = Vec::new();
    for lib in v.libraries.iter().filter(|l| allowed(&l.rules, os)) {
        let mut push = |rel: String,
                        url: String,
                        sha1: Option<String>,
                        classpath: bool,
                        extract: bool|
         -> Result<()> {
            let path = paths::safe_join(&dir, &rel)?;
            // Empty URL: the file is produced locally (Forge / NeoForge installer output).
            let task = (!url.is_empty()).then(|| Task {
                url,
                path: path.clone(),
                checksum: sha1.map(Checksum::Sha1).unwrap_or(Checksum::None),
            });
            out.push(LibFile {
                task,
                path,
                classpath,
                extract,
            });
            Ok(())
        };
        let native = lib.native_classifier(os);
        match &lib.downloads {
            Some(d) => {
                if let Some(a) = &d.artifact {
                    let rel = match &a.path {
                        Some(p) => p.clone(),
                        None => maven_path(&lib.name)?,
                    };
                    push(rel, a.url.clone(), a.sha1.clone(), true, false)?;
                }
                if let Some(a) = native.as_ref().and_then(|c| d.classifiers.get(c)) {
                    let rel = match &a.path {
                        Some(p) => p.clone(),
                        None => maven_path(&format!(
                            "{}:{}",
                            lib.name,
                            native.clone().unwrap_or_default()
                        ))?,
                    };
                    push(rel, a.url.clone(), a.sha1.clone(), false, true)?;
                }
            }
            None => {
                let base = lib.url.clone().unwrap_or_else(|| LIBRARIES.to_string());
                let base = if base.ends_with('/') {
                    base
                } else {
                    format!("{base}/")
                };
                let is_native = native.is_some();
                let name = match &native {
                    Some(c) => format!("{}:{c}", lib.name),
                    None => lib.name.clone(),
                };
                let rel = maven_path(&name)?;
                push(
                    rel.clone(),
                    format!("{base}{rel}"),
                    lib.sha1.clone(),
                    !is_native,
                    is_native,
                )?;
            }
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Deserialize)]
pub struct AssetObject {
    pub hash: String,
}

pub type Progress<'a> = &'a (dyn Fn(&str, usize, usize) + Sync);

/// Download client jar, libraries, assets and log config, then unpack legacy natives.
pub async fn install_files(
    client: &reqwest::Client,
    layout: &Layout,
    v: &VersionJson,
    game_dir: &Path,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    let os = Os::current();
    let jar_id = v.jar_id.clone().unwrap_or_else(|| v.id.clone());
    let libs = library_files(v, layout, os)?;
    let mut tasks: Vec<Task> = libs.iter().filter_map(|l| l.task.clone()).collect();
    if let Some(jar) = v.downloads.get("client") {
        tasks.push(Task {
            url: jar.url.clone(),
            path: layout.client_jar(&jar_id)?,
            checksum: jar
                .sha1
                .clone()
                .map(Checksum::Sha1)
                .unwrap_or(Checksum::None),
        });
    }
    if let Some(Logging { client: Some(log) }) = &v.logging {
        if let Some(f) = &log.file {
            let name = f.id.as_deref().unwrap_or("client.xml");
            tasks.push(Task {
                url: f.url.clone(),
                path: layout
                    .assets()
                    .join("log_configs")
                    .join(paths::safe_name(name)?),
                checksum: f.sha1.clone().map(Checksum::Sha1).unwrap_or(Checksum::None),
            });
        }
    }
    downloads::fetch_all(client, tasks, cancel, &|d, t| progress("libraries", d, t)).await?;
    // Loader profiles launch from a jar named after the profile, like the official launcher:
    // Forge/NeoForge exclude `${version_name}.jar` from their module scan.
    if jar_id != v.id && v.downloads.contains_key("client") {
        let (from, to) = (layout.client_jar(&jar_id)?, layout.client_jar(&v.id)?);
        let stale = std::fs::metadata(&to).map(|m| m.len()).ok()
            != std::fs::metadata(&from).map(|m| m.len()).ok();
        if stale {
            std::fs::create_dir_all(layout.versions().join(&v.id))?;
            std::fs::copy(from, to)?;
        }
    }
    if let Some(missing) = libs.iter().find(|l| !l.path.is_file()) {
        return Err(Error::msg(format!(
            "Brak biblioteki: {}",
            missing.path.display()
        )));
    }

    if let Some(idx) = &v.asset_index {
        let index_path = layout
            .assets()
            .join("indexes")
            .join(format!("{}.json", paths::safe_name(&idx.id)?));
        downloads::fetch(
            client,
            &Task {
                url: idx.url.clone(),
                path: index_path.clone(),
                checksum: Checksum::Sha1(idx.sha1.clone()),
            },
        )
        .await?;
        let index: AssetIndex = serde_json::from_slice(&std::fs::read(index_path)?)?;
        let objects = layout.assets().join("objects");
        let mut tasks = Vec::new();
        for o in index.objects.values() {
            if o.hash.len() != 40 || !o.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::msg("Uszkodzony indeks zasobów"));
            }
            let prefix = &o.hash[..2];
            tasks.push(Task {
                url: format!("{RESOURCES}/{prefix}/{}", o.hash),
                path: objects.join(prefix).join(&o.hash),
                checksum: Checksum::Sha1(o.hash.clone()),
            });
        }
        downloads::fetch_all(client, tasks, cancel, &|d, t| progress("assets", d, t)).await?;

        // Very old versions expect assets under their original names.
        if index.is_virtual || index.map_to_resources {
            let target = if index.map_to_resources {
                game_dir.join("resources")
            } else {
                layout.assets().join("virtual").join(&idx.id)
            };
            for (name, o) in &index.objects {
                let dest = paths::safe_join(&target, name)?;
                if !dest.is_file() {
                    if let Some(p) = dest.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    std::fs::copy(objects.join(&o.hash[..2]).join(&o.hash), dest)?;
                }
            }
        }
    }

    let natives = layout.natives(&v.id);
    std::fs::create_dir_all(&natives)?;
    for lib in libs.iter().filter(|l| l.extract) {
        extract_natives(&lib.path, &natives)?;
    }
    Ok(())
}

pub fn extract_natives(jar: &Path, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let name = f.name().to_string();
        if f.is_dir() || name.starts_with("META-INF/") {
            continue;
        }
        let out = paths::safe_join(dest, &name)?;
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::io::copy(&mut f, &mut std::fs::File::create(out)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_selection() {
        let v: VersionJson = serde_json::from_value(json!({"id":"x","libraries":[
            {"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"https://h/b.jar","sha1":"00"}}},
            {"name":"o:lwjgl:2","natives":{"windows":"natives-windows-${arch}"},
             "downloads":{"classifiers":{"natives-windows-64":{"path":"o/n.jar","url":"https://h/n.jar"}}}},
            {"name":"f:loader:3","url":"https://maven.fabricmc.net"},
            {"name":"mac:only:1","rules":[{"action":"allow","os":{"name":"osx"}}]}
        ]})).unwrap();
        let layout = Layout {
            root: PathBuf::from("/r"),
        };
        let libs = library_files(
            &v,
            &layout,
            Os {
                name: "windows",
                arch: "x86_64",
            },
        )
        .unwrap();
        assert_eq!(libs.len(), 3);
        assert!(libs[1].extract && !libs[1].classpath);
        assert_eq!(
            libs[2].task.as_ref().unwrap().url,
            "https://maven.fabricmc.net/f/loader/3/loader-3.jar"
        );
    }

    #[test]
    fn natives_extraction_blocks_zip_slip() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("n.jar");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        z.start_file("../evil.dll", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert!(extract_natives(&jar, &dir.path().join("out")).is_err());
        assert!(!dir.path().join("evil.dll").exists());
    }
}
