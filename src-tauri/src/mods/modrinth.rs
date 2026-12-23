//! Optional optimisation mods from Modrinth. Nothing is installed without a click and a confirmation.
use crate::{
    downloads::{self, Checksum, Task},
    error::{Error, Result},
    minecraft::loaders::Loader,
    paths,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

const API: &str = "https://api.modrinth.com/v2";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub slug: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub loaders: &'static [&'static str],
}

pub const RECOMMENDED: &[Recommendation] = &[
    Recommendation {
        slug: "sodium",
        name: "Sodium",
        description: "Nowy silnik renderowania, zwykle największa poprawa płynności.",
        loaders: &["fabric", "quilt", "neoforge"],
    },
    Recommendation {
        slug: "lithium",
        name: "Lithium",
        description: "Optymalizuje logikę gry bez zmiany jej zachowania.",
        loaders: &["fabric", "quilt", "neoforge"],
    },
    Recommendation {
        slug: "ferrite-core",
        name: "FerriteCore",
        description: "Zmniejsza zużycie pamięci, głównie w dużych paczkach.",
        loaders: &["fabric", "quilt", "forge", "neoforge"],
    },
    Recommendation {
        slug: "entityculling",
        name: "Entity Culling",
        description: "Nie renderuje niewidocznych bytów.",
        loaders: &["fabric", "quilt", "forge", "neoforge"],
    },
];

#[derive(Deserialize)]
struct Version {
    version_type: String,
    files: Vec<File>,
    #[serde(default)]
    dependencies: Vec<Dep>,
}
#[derive(Deserialize)]
struct Dep {
    project_id: Option<String>,
    dependency_type: String,
}
#[derive(Deserialize)]
struct File {
    url: String,
    filename: String,
    primary: bool,
    hashes: Hashes,
}
#[derive(Deserialize)]
struct Hashes {
    sha512: String,
}

async fn newest(
    client: &reqwest::Client,
    project: &str,
    loader: Loader,
    mc: &str,
) -> Result<Version> {
    let mut url = url::Url::parse(&format!(
        "{API}/project/{}/version",
        paths::safe_name(project)?
    ))
    .map_err(|_| Error::msg("Błędny adres"))?;
    url.query_pairs_mut()
        .append_pair("loaders", &serde_json::to_string(&[loader.name()])?)
        .append_pair("game_versions", &serde_json::to_string(&[mc])?);
    let mut list: Vec<Version> = downloads::get_json(client, url.as_str()).await?;
    // The API returns newest first; prefer a stable release.
    let index = list
        .iter()
        .position(|v| v.version_type == "release")
        .unwrap_or(0);
    if list.is_empty() {
        return Err(Error::msg(format!(
            "Brak wydania {project} dla {} {mc}",
            loader.name()
        )));
    }
    Ok(list.swap_remove(index))
}

/// Install a recommended mod and its required dependencies. Returns the new file names.
pub async fn install(
    client: &reqwest::Client,
    game_dir: &Path,
    slug: &str,
    loader: Loader,
    mc: &str,
) -> Result<Vec<String>> {
    if !RECOMMENDED
        .iter()
        .any(|r| r.slug == slug && r.loaders.contains(&loader.name()))
    {
        return Err(Error::msg(
            "Ten mod nie jest dostępny dla wybranego loadera",
        ));
    }
    let dir = super::mods_dir(game_dir)?;
    let mut queue = vec![slug.to_string()];
    let mut seen = std::collections::HashSet::new();
    let mut added = Vec::new();
    while let Some(project) = queue.pop() {
        if !seen.insert(project.clone()) || seen.len() > 8 {
            continue;
        }
        let version = newest(client, &project, loader, mc).await?;
        queue.extend(
            version
                .dependencies
                .into_iter()
                .filter(|d| d.dependency_type == "required")
                .filter_map(|d| d.project_id),
        );
        let file = version
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| version.files.first())
            .ok_or_else(|| Error::msg("Wydanie bez plików"))?;
        let name = paths::safe_name(&file.filename)?;
        if !name.ends_with(".jar") {
            return Err(Error::msg("Nieoczekiwany typ pliku"));
        }
        if dir.join(name).exists() || dir.join(format!("{name}.disabled")).exists() {
            continue;
        }
        downloads::fetch(
            client,
            &Task {
                url: file.url.clone(),
                path: dir.join(name),
                checksum: Checksum::Sha512(file.hashes.sha512.clone()),
            },
        )
        .await?;
        added.push(name.to_string());
    }
    Ok(added)
}
