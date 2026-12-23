//! Mojang's version JSON format: parsing, rule evaluation, inheritance and Maven names.
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<ManifestEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    pub release_time: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Os {
    /// "windows" | "osx" | "linux"
    pub name: &'static str,
    /// "x86" | "x86_64" | "arm64"
    pub arch: &'static str,
}

impl Os {
    pub fn current() -> Os {
        let name = if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "osx"
        } else {
            "linux"
        };
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else if cfg!(target_arch = "x86") {
            "x86"
        } else {
            "x86_64"
        };
        Os { name, arch }
    }
}

/// Mojang's rule list: no rules means allowed; otherwise the last matching rule wins.
/// No optional features (demo mode, custom resolution, quick play) are ever enabled.
pub fn allowed(rules: &[Rule], os: Os) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut result = false;
    for r in rules {
        let os_ok = r.os.as_ref().is_none_or(|o| {
            o.name.as_deref().is_none_or(|n| n == os.name)
                && o.arch.as_deref().is_none_or(|a| a == os.arch)
        });
        let feat_ok = r
            .features
            .as_ref()
            .is_none_or(|f| f.values().all(|wanted| !wanted));
        if os_ok && feat_ok {
            result = r.action == "allow";
        }
    }
    result
}

#[derive(Debug, Deserialize, Clone)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: HashMap<String, Artifact>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub natives: HashMap<String, String>,
}

impl Library {
    /// Classifier of the legacy (pre-1.19) natives jar for this OS, if the library has one.
    pub fn native_classifier(&self, os: Os) -> Option<String> {
        let bits = if os.arch == "x86" { "32" } else { "64" };
        self.natives
            .get(os.name)
            .map(|c| c.replace("${arch}", bits))
    }

    fn key(&self) -> String {
        let mut p = self.name.split(':');
        let (g, a, _v, c) = (p.next(), p.next(), p.next(), p.next());
        format!(
            "{}:{}:{}:{}",
            g.unwrap_or(""),
            a.unwrap_or(""),
            c.unwrap_or(""),
            !self.natives.is_empty()
        )
    }
}

/// `group:artifact:version[:classifier][@ext]` -> repository relative path.
pub fn maven_path(name: &str) -> Result<String> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let p: Vec<&str> = coords.split(':').collect();
    if p.len() < 3 {
        return Err(Error::msg(format!(
            "Nieprawidłowa nazwa biblioteki: {name}"
        )));
    }
    let classifier = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Ok(format!(
        "{}/{}/{}/{}-{}{}.{}",
        p[0].replace('.', "/"),
        p[1],
        p[2],
        p[1],
        p[2],
        classifier,
        ext
    ))
}

#[derive(Debug, Deserialize, Clone)]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct JavaVersion {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Value>,
    #[serde(default)]
    pub jvm: Vec<Value>,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct LogClient {
    pub argument: String,
    pub file: Option<Artifact>,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Logging {
    pub client: Option<LogClient>,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default)]
    pub inherits_from: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub main_class: String,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: HashMap<String, Artifact>,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub logging: Option<Logging>,
    /// Id of the vanilla version whose client jar is used (filled by `inherit`).
    #[serde(skip)]
    pub jar_id: Option<String>,
}

/// Merge a mod loader profile (child) on top of the vanilla version it inherits from.
pub fn inherit(child: VersionJson, parent: VersionJson) -> VersionJson {
    let mut out = parent.clone();
    out.jar_id = Some(parent.id);
    out.id = child.id;
    if !child.main_class.is_empty() {
        out.main_class = child.main_class;
    }
    // Loader libraries come first on the classpath and replace the same artifact in vanilla.
    let mine: std::collections::HashSet<String> =
        child.libraries.iter().map(Library::key).collect();
    let mut libs = child.libraries;
    libs.extend(
        parent
            .libraries
            .into_iter()
            .filter(|l| !mine.contains(&l.key())),
    );
    out.libraries = libs;
    if let Some(a) = child.arguments {
        let base = out.arguments.get_or_insert_with(Arguments::default);
        base.game.extend(a.game);
        base.jvm.extend(a.jvm);
    }
    if child.minecraft_arguments.is_some() {
        out.minecraft_arguments = child.minecraft_arguments;
    }
    out
}

/// Flatten `arguments.jvm` / `arguments.game` entries that apply to this OS.
pub fn resolve_args(list: &[Value], os: Os) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        match item {
            Value::String(s) => out.push(s.clone()),
            Value::Object(o) => {
                let rules: Vec<Rule> = o
                    .get("rules")
                    .and_then(|r| serde_json::from_value(r.clone()).ok())
                    .unwrap_or_default();
                if !allowed(&rules, os) {
                    continue;
                }
                match o.get("value") {
                    Some(Value::String(s)) => out.push(s.clone()),
                    Some(Value::Array(a)) => {
                        out.extend(a.iter().filter_map(|v| v.as_str().map(String::from)))
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// Replace `${name}` placeholders.
pub fn substitute(arg: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = arg.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const WIN: Os = Os {
        name: "windows",
        arch: "x86_64",
    };
    const MAC: Os = Os {
        name: "osx",
        arch: "arm64",
    };

    #[test]
    fn rules() {
        let r: Vec<Rule> = serde_json::from_value(
            json!([{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]),
        )
        .unwrap();
        assert!(allowed(&r, WIN));
        assert!(!allowed(&r, MAC));
        let demo: Vec<Rule> =
            serde_json::from_value(json!([{"action":"allow","features":{"is_demo_user":true}}]))
                .unwrap();
        assert!(!allowed(&demo, WIN));
        assert!(allowed(&[], MAC));
    }

    #[test]
    fn maven() {
        assert_eq!(
            maven_path("net.fabricmc:loader:0.16.0").unwrap(),
            "net/fabricmc/loader/0.16.0/loader-0.16.0.jar"
        );
        assert_eq!(
            maven_path("a.b:c:1:natives-linux@zip").unwrap(),
            "a/b/c/1/c-1-natives-linux.zip"
        );
        assert!(maven_path("broken").is_err());
    }

    #[test]
    fn inheritance_overrides_libraries_and_appends_args() {
        let parent: VersionJson = serde_json::from_value(json!({
            "id":"1.21.1","mainClass":"net.minecraft.client.main.Main",
            "libraries":[{"name":"org.ow2.asm:asm:9.3"},{"name":"com.mojang:x:1"}],
            "arguments":{"game":["--a"],"jvm":["-Xa"]}}))
        .unwrap();
        let child: VersionJson = serde_json::from_value(json!({
            "id":"fabric","inheritsFrom":"1.21.1","mainClass":"Knot",
            "libraries":[{"name":"org.ow2.asm:asm:9.7"}],"arguments":{"jvm":["-Xb"]}}))
        .unwrap();
        let m = inherit(child, parent);
        assert_eq!(m.main_class, "Knot");
        assert_eq!(m.jar_id.as_deref(), Some("1.21.1"));
        let names: Vec<_> = m.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["org.ow2.asm:asm:9.7", "com.mojang:x:1"]);
        assert_eq!(m.arguments.unwrap().jvm.len(), 2);
    }

    #[test]
    fn argument_resolution() {
        let args = vec![
            json!("-a"),
            json!({"rules":[{"action":"allow","os":{"name":"osx"}}],"value":["-x","-y"]}),
        ];
        assert_eq!(resolve_args(&args, WIN), ["-a"]);
        assert_eq!(resolve_args(&args, MAC), ["-a", "-x", "-y"]);
        let vars = HashMap::from([("v", "1".to_string())]);
        assert_eq!(substitute("x=${v};${unknown}", &vars), "x=1;${unknown}");
    }
}
