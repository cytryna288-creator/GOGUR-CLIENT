//! Fabric, Quilt, Forge and NeoForge.
use crate::{
    downloads::{self, Checksum, Task},
    error::{Error, Result},
    minecraft::{install::Layout, version::maven_path},
    paths,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{io::Read, path::Path};

const FABRIC: &str = "https://meta.fabricmc.net/v2/versions/loader";
const QUILT: &str = "https://meta.quiltmc.org/v3/versions/loader";
const FORGE_META: &str =
    "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const NEO_META: &str =
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
const NEO_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    Neoforge,
}

impl Loader {
    pub fn name(self) -> &'static str {
        match self {
            Loader::Vanilla => "vanilla",
            Loader::Fabric => "fabric",
            Loader::Quilt => "quilt",
            Loader::Forge => "forge",
            Loader::Neoforge => "neoforge",
        }
    }
}

#[derive(Deserialize)]
struct MetaEntry {
    loader: MetaLoader,
}
#[derive(Deserialize)]
struct MetaLoader {
    version: String,
}

pub fn parse_maven_versions(xml: &str) -> Result<Vec<String>> {
    let doc =
        roxmltree::Document::parse(xml).map_err(|e| Error::msg(format!("Błędny XML: {e}")))?;
    Ok(doc
        .descendants()
        .filter(|n| n.has_tag_name("version"))
        .filter_map(|n| n.text().map(String::from))
        .collect())
}

/// NeoForge encodes the game version in its own: 1.21.1 -> 21.1.x, 1.21 -> 21.0.x,
/// and since the year-based scheme 26.1 -> 26.1.0.x, 26.1.2 -> 26.1.2.x.
pub fn neoforge_prefix(game: &str) -> Option<String> {
    let parts: Vec<&str> = game.split('.').collect();
    if parts.iter().any(|p| p.parse::<u32>().is_err()) {
        return None;
    }
    match parts.as_slice() {
        ["1", minor] => Some(format!("{minor}.0.")),
        ["1", minor, patch] => Some(format!("{minor}.{patch}.")),
        [year, drop] => Some(format!("{year}.{drop}.0.")),
        [year, drop, patch] => Some(format!("{year}.{drop}.{patch}.")),
        _ => None,
    }
}

/// Numeric comparison of dotted versions; a suffix like "-beta" sorts below the plain release.
pub fn version_key(v: &str) -> (Vec<u64>, bool, String) {
    let (main, pre) = v.split_once('-').map_or((v, ""), |(a, b)| (a, b));
    let nums = main.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    (nums, pre.is_empty(), pre.to_string())
}

/// Available loader versions for a game version, newest first.
pub async fn versions(client: &reqwest::Client, loader: Loader, game: &str) -> Result<Vec<String>> {
    paths::safe_name(game)?;
    let mut list = match loader {
        Loader::Vanilla => Vec::new(),
        Loader::Fabric | Loader::Quilt => {
            let base = if loader == Loader::Fabric {
                FABRIC
            } else {
                QUILT
            };
            let resp = client.get(format!("{base}/{game}")).send().await?;
            if !resp.status().is_success() {
                return Err(Error::msg(format!(
                    "{} nie obsługuje Minecrafta {game}",
                    loader.name()
                )));
            }
            // Both APIs already return newest first.
            resp.json::<Vec<MetaEntry>>()
                .await?
                .into_iter()
                .map(|e| e.loader.version)
                .collect()
        }
        Loader::Forge => {
            let xml = client
                .get(FORGE_META)
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            let prefix = format!("{game}-");
            let mut v: Vec<String> = parse_maven_versions(&xml)?
                .into_iter()
                .filter_map(|x| x.strip_prefix(&prefix).map(String::from))
                .collect();
            v.sort_by_key(|x| std::cmp::Reverse(version_key(x)));
            v
        }
        Loader::Neoforge => {
            let prefix = neoforge_prefix(game)
                .ok_or_else(|| Error::msg("NeoForge jest dostępny tylko dla pełnych wydań"))?;
            let xml = client
                .get(NEO_META)
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            let mut v: Vec<String> = parse_maven_versions(&xml)?
                .into_iter()
                .filter(|x| x.starts_with(&prefix))
                .collect();
            v.sort_by_key(|x| std::cmp::Reverse(version_key(x)));
            v
        }
    };
    list.truncate(100);
    Ok(list)
}

/// Id under which the profile is stored in `versions/`.
pub fn profile_id(loader: Loader, game: &str, loader_version: &str) -> String {
    match loader {
        Loader::Vanilla => game.to_string(),
        _ => format!("{}-{game}-{loader_version}", loader.name()),
    }
}

pub fn installer_url(loader: Loader, game: &str, ver: &str) -> Option<String> {
    match loader {
        Loader::Forge => {
            let full = format!("{game}-{ver}");
            Some(format!("{FORGE_MAVEN}/{full}/forge-{full}-installer.jar"))
        }
        Loader::Neoforge => Some(format!("{NEO_MAVEN}/{ver}/neoforge-{ver}-installer.jar")),
        _ => None,
    }
}

/// Fabric and Quilt publish a ready-made launch profile.
pub async fn install_meta_profile(
    client: &reqwest::Client,
    layout: &Layout,
    loader: Loader,
    game: &str,
    ver: &str,
) -> Result<String> {
    let id = profile_id(loader, paths::safe_name(game)?, paths::safe_name(ver)?);
    let path = layout.version_json(&id)?;
    if !path.is_file() {
        let base = if loader == Loader::Fabric {
            FABRIC
        } else {
            QUILT
        };
        let mut profile: Value =
            downloads::get_json(client, &format!("{base}/{game}/{ver}/profile/json")).await?;
        profile["id"] = Value::String(id.clone());
        paths::write_atomic(&path, &serde_json::to_vec_pretty(&profile)?)?;
    }
    Ok(id)
}

/// Forge / NeoForge: run the official installer (it patches the game locally with Java),
/// then keep the profile it produced under our own id.
pub async fn install_with_installer(
    client: &reqwest::Client,
    layout: &Layout,
    loader: Loader,
    game: &str,
    ver: &str,
    java: &Path,
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<String> {
    let id = profile_id(loader, paths::safe_name(game)?, paths::safe_name(ver)?);
    let profile_path = layout.version_json(&id)?;
    if profile_path.is_file() {
        return Ok(id);
    }
    let url = installer_url(loader, game, ver)
        .ok_or_else(|| Error::msg("Ten loader nie ma instalatora"))?;
    // Both Maven repositories publish a .sha1 next to each installer.
    let sha1 = client
        .get(format!("{url}.sha1"))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let installer = layout.root.join("installers").join(format!("{id}.jar"));
    downloads::fetch(
        client,
        &Task {
            url,
            path: installer.clone(),
            checksum: Checksum::Sha1(sha1.trim().to_string()),
        },
    )
    .await?;

    let (profile, legacy) = read_installer_profile(&installer)?;
    if let Some(legacy) = legacy {
        // Pre-1.13 installers: copy the bundled universal jar into the library folder.
        let dest = paths::safe_join(&layout.libraries(), &maven_path(&legacy.library)?)?;
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&installer)?)?;
        let mut data = Vec::new();
        zip.by_name(&legacy.file)?.read_to_end(&mut data)?;
        paths::write_atomic(&dest, &data)?;
        let mut profile = profile;
        profile["id"] = Value::String(id.clone());
        profile["inheritsFrom"] = Value::String(game.to_string());
        if let Some(libs) = profile["libraries"].as_array_mut() {
            for lib in libs {
                // The universal jar is local; it must not be downloaded.
                if lib["name"].as_str() == Some(&legacy.library) {
                    lib["downloads"] = serde_json::json!({"artifact":{"url":""}});
                } else if lib.get("url").and_then(Value::as_str)
                    == Some("http://files.minecraftforge.net/maven/")
                {
                    lib["url"] = Value::String("https://maven.minecraftforge.net/".into());
                }
            }
        }
        paths::write_atomic(&profile_path, &serde_json::to_vec_pretty(&profile)?)?;
        return Ok(id);
    }

    // Modern installers refuse to run without a launcher profile file in the target.
    let stub = layout.root.join("launcher_profiles.json");
    if !stub.is_file() {
        paths::write_atomic(&stub, br#"{"profiles":{}}"#)?;
    }
    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-jar")
        .arg(&installer)
        .arg("--installClient")
        .arg(&layout.root);
    cmd.current_dir(layout.root.join("installers"))
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // no console window
    let output = tokio::select! {
        o = cmd.output() => o?,
        _ = cancel.cancelled() => return Err(Error::Cancelled),
    };
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        let mut tail: Vec<&str> = text.lines().rev().take(8).collect();
        tail.reverse();
        return Err(Error::msg(format!(
            "Instalator {} nie powiódł się:\n{}",
            loader.name(),
            tail.join("\n")
        )));
    }
    let mut profile = profile;
    profile["id"] = Value::String(id.clone());
    paths::write_atomic(&profile_path, &serde_json::to_vec_pretty(&profile)?)?;
    Ok(id)
}

pub struct LegacyInstall {
    pub library: String,
    pub file: String,
}

/// Modern installers carry `version.json`; legacy ones embed it in `install_profile.json`.
pub fn read_installer_profile(installer: &Path) -> Result<(Value, Option<LegacyInstall>)> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(installer)?)?;
    if let Ok(f) = zip.by_name("version.json") {
        return Ok((serde_json::from_reader(f)?, None));
    }
    let install: Value = serde_json::from_reader(zip.by_name("install_profile.json")?)?;
    let library = install["install"]["path"].as_str();
    let file = install["install"]["filePath"].as_str();
    match (library, file, install.get("versionInfo")) {
        (Some(l), Some(f), Some(v)) => Ok((
            v.clone(),
            Some(LegacyInstall {
                library: l.into(),
                file: f.into(),
            }),
        )),
        _ => Err(Error::msg("Ta wersja Forge ma nieobsługiwany instalator")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_versions() {
        assert_eq!(neoforge_prefix("1.21.1").unwrap(), "21.1.");
        assert_eq!(neoforge_prefix("1.21").unwrap(), "21.0.");
        assert_eq!(neoforge_prefix("26.1").unwrap(), "26.1.0.");
        assert_eq!(neoforge_prefix("26.1.2").unwrap(), "26.1.2.");
        assert!(neoforge_prefix("24w14a").is_none());
    }

    #[test]
    fn ordering_and_xml() {
        let mut v = vec!["21.1.9", "21.1.100-beta", "21.1.100", "21.1.10"];
        v.sort_by_key(|x| std::cmp::Reverse(version_key(x)));
        assert_eq!(v, ["21.1.100", "21.1.100-beta", "21.1.10", "21.1.9"]);
        let xml = "<metadata><versioning><versions><version>1</version><version>2</version></versions></versioning></metadata>";
        assert_eq!(parse_maven_versions(xml).unwrap(), ["1", "2"]);
    }
}
