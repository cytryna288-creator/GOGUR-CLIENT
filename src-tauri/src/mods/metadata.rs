//! Reads mod descriptors from inside a jar.
use serde::Serialize;
use serde_json::Value;
use std::{io::Read, path::Path};

#[derive(Debug, Serialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub id: String,
    /// Alternatives: the dependency is satisfied when any of them matches.
    pub ranges: Vec<String>,
}

#[derive(Debug, Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModMeta {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// Loaders this jar declares support for. Empty = unknown.
    pub loaders: Vec<String>,
    pub depends: Vec<Dependency>,
    pub breaks: Vec<Dependency>,
    /// Extra ids this jar satisfies (bundled or aliased mods).
    pub provides: Vec<String>,
}

fn read_entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let entry = zip.by_name(name).ok()?;
    let mut s = String::new();
    // Descriptors are tiny; the cap protects against decompression bombs.
    entry.take(1 << 20).read_to_string(&mut s).ok()?;
    Some(s)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn ranges(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect(),
        _ => vec!["*".into()],
    }
}

fn fabric(json: &str, meta: &mut ModMeta) {
    // Some mods ship raw newlines inside strings; strip control characters.
    let clean: String = json
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let Ok(v) = serde_json::from_str::<Value>(&clean) else {
        return;
    };
    meta.id = text(&v["id"]);
    meta.name = text(&v["name"]);
    meta.version = text(&v["version"]);
    meta.description = text(&v["description"]);
    let deps = |key: &str| -> Vec<Dependency> {
        v[key]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, r)| Dependency {
                        id: k.clone(),
                        ranges: ranges(r),
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    meta.depends = deps("depends");
    meta.breaks = deps("breaks");
    meta.provides = v["provides"]
        .as_array()
        .map(|a| a.iter().map(text).collect())
        .unwrap_or_default();
}

fn quilt(json: &str, meta: &mut ModMeta) {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return;
    };
    let q = &v["quilt_loader"];
    meta.id = text(&q["id"]);
    meta.version = text(&q["version"]);
    meta.name = text(&q["metadata"]["name"]);
    meta.description = text(&q["metadata"]["description"]);
    meta.depends = q["depends"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|d| d["optional"].as_bool() != Some(true))
                .filter_map(|d| match d {
                    Value::String(s) => Some(Dependency {
                        id: s.clone(),
                        ranges: vec!["*".into()],
                    }),
                    _ => d["id"].as_str().map(|id| Dependency {
                        id: id.into(),
                        ranges: ranges(&d["versions"]),
                    }),
                })
                .collect()
        })
        .unwrap_or_default();
}

fn forge(src: &str, meta: &mut ModMeta) {
    let Ok(v) = src.parse::<toml::Table>() else {
        return;
    };
    let Some(m) = v
        .get("mods")
        .and_then(|m| m.as_array())
        .and_then(|a| a.first())
    else {
        return;
    };
    let s = |k: &str| {
        m.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    meta.id = s("modId");
    meta.name = s("displayName");
    meta.version = s("version");
    meta.description = s("description").trim().to_string();
    let deps = v
        .get("dependencies")
        .and_then(|d| d.get(&meta.id))
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    for d in deps {
        let get = |k: &str| {
            d.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let kind = get("type").to_ascii_lowercase();
        let required =
            d.get("mandatory").and_then(|x| x.as_bool()) == Some(true) || kind == "required";
        let range = get("versionRange");
        let dep = Dependency {
            id: get("modId"),
            ranges: vec![if range.is_empty() { "*".into() } else { range }],
        };
        if kind == "incompatible" {
            meta.breaks.push(dep);
        } else if required && !get("side").eq_ignore_ascii_case("SERVER") {
            meta.depends.push(dep);
        }
    }
}

fn manifest_version(zip: &mut zip::ZipArchive<std::fs::File>) -> Option<String> {
    read_entry(zip, "META-INF/MANIFEST.MF")?
        .lines()
        .find_map(|l| {
            l.strip_prefix("Implementation-Version:")
                .map(|v| v.trim().to_string())
        })
}

/// Never fails: a jar without a readable descriptor is still listed by its file name.
pub fn read(path: &Path) -> ModMeta {
    let mut meta = ModMeta::default();
    let zip = std::fs::File::open(path)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok());
    if let Some(mut zip) = zip {
        // A jar may support several loaders; take details from the first descriptor found.
        type Parser = fn(&str, &mut ModMeta);
        let descriptors: [(&str, &str, Parser); 4] = [
            ("fabric.mod.json", "fabric", fabric),
            ("quilt.mod.json", "quilt", quilt),
            ("META-INF/neoforge.mods.toml", "neoforge", forge),
            ("META-INF/mods.toml", "forge", forge),
        ];
        for (file, loader, parse) in descriptors {
            if let Some(src) = read_entry(&mut zip, file) {
                if meta.loaders.is_empty() {
                    parse(&src, &mut meta);
                }
                meta.loaders.push(loader.into());
            }
        }
        if meta.loaders.is_empty() {
            if let Some(src) = read_entry(&mut zip, "mcmod.info") {
                if let Ok(v) = serde_json::from_str::<Value>(&src) {
                    let m = if v.is_array() {
                        &v[0]
                    } else {
                        &v["modList"][0]
                    };
                    meta.id = text(&m["modid"]);
                    meta.name = text(&m["name"]);
                    meta.version = text(&m["version"]);
                    meta.description = text(&m["description"]);
                }
                meta.loaders.push("forge".into());
            }
        }
        if meta.version.starts_with("${") {
            meta.version = manifest_version(&mut zip).unwrap_or_default();
        }
    }
    if meta.name.is_empty() {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        meta.name = file
            .trim_end_matches(".disabled")
            .trim_end_matches(".jar")
            .to_string();
    }
    meta
}
