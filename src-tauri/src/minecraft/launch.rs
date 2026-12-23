//! Builds the Java command line.
use crate::{
    error::Result,
    minecraft::{
        install::{library_files, Layout},
        version::*,
    },
};
use std::{collections::HashMap, path::Path};

pub struct Session {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: &'static str,
    pub xuid: String,
    pub client_id: String,
}

pub struct LaunchOptions<'a> {
    pub game_dir: &'a Path,
    pub ram_mb: u32,
    pub extra_jvm: Vec<String>,
}

pub fn build_args(
    v: &VersionJson,
    layout: &Layout,
    session: &Session,
    opts: &LaunchOptions<'_>,
    os: Os,
) -> Result<Vec<String>> {
    let sep = if os.name == "windows" { ";" } else { ":" };
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let mut cp: Vec<String> = library_files(v, layout, os)?
        .into_iter()
        .filter(|l| l.classpath)
        .map(|l| text(&l.path))
        .collect();
    cp.push(text(&layout.client_jar(&v.id)?));
    let mut seen = std::collections::HashSet::new();
    cp.retain(|p| seen.insert(p.clone()));

    let assets_id = v
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| v.assets.clone())
        .unwrap_or_default();
    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", session.name.clone()),
        ("auth_uuid", session.uuid.clone()),
        ("auth_access_token", session.access_token.clone()),
        ("auth_session", session.access_token.clone()),
        ("auth_xuid", session.xuid.clone()),
        ("clientid", session.client_id.clone()),
        ("user_type", session.user_type.to_string()),
        ("user_properties", "{}".to_string()),
        ("version_name", v.id.clone()),
        ("version_type", v.kind.clone()),
        ("game_directory", text(opts.game_dir)),
        ("assets_root", text(&layout.assets())),
        ("assets_index_name", assets_id.clone()),
        (
            "game_assets",
            text(&layout.assets().join("virtual").join(&assets_id)),
        ),
        ("natives_directory", text(&layout.natives(&v.id))),
        ("library_directory", text(&layout.libraries())),
        ("classpath_separator", sep.to_string()),
        ("classpath", cp.join(sep)),
        ("launcher_name", "voxel-launcher".to_string()),
        ("launcher_version", env!("CARGO_PKG_VERSION").to_string()),
    ]);

    let mut args = vec![
        format!("-Xmx{}M", opts.ram_mb),
        format!("-Xms{}M", opts.ram_mb.min(1024)),
    ];
    args.extend(opts.extra_jvm.iter().cloned());

    let jvm = v
        .arguments
        .as_ref()
        .map(|a| resolve_args(&a.jvm, os))
        .unwrap_or_default();
    if jvm.is_empty() {
        args.push("-Djava.library.path=${natives_directory}".into());
        args.push("-cp".into());
        args.push("${classpath}".into());
    } else {
        args.extend(jvm);
    }
    if let Some(Logging { client: Some(log) }) = &v.logging {
        if let Some(id) = log.file.as_ref().and_then(|f| f.id.as_ref()) {
            let path = layout
                .assets()
                .join("log_configs")
                .join(crate::paths::safe_name(id)?);
            args.push(log.argument.replace("${path}", &text(&path)));
        }
    }
    args.push(v.main_class.clone());
    match (&v.minecraft_arguments, &v.arguments) {
        (Some(legacy), _) => args.extend(legacy.split_whitespace().map(String::from)),
        (None, Some(a)) => args.extend(resolve_args(&a.game, os)),
        _ => {}
    }
    Ok(args.iter().map(|a| substitute(a, &vars)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session() -> Session {
        Session {
            name: "Alex".into(),
            uuid: "u".into(),
            access_token: "tok".into(),
            user_type: "msa",
            xuid: "x".into(),
            client_id: "c".into(),
        }
    }

    #[test]
    fn modern_and_legacy_command_lines() {
        let layout = Layout {
            root: "/data".into(),
        };
        let opts = LaunchOptions {
            game_dir: Path::new("/games/my pack"),
            ram_mb: 2048,
            extra_jvm: vec!["-XX:+UseG1GC".into()],
        };
        let os = Os {
            name: "linux",
            arch: "x86_64",
        };
        let modern: VersionJson = serde_json::from_value(json!({"id":"1.21.1","mainClass":"Main",
            "libraries":[{"name":"a:b:1"}],
            "arguments":{"jvm":["-cp","${classpath}"],"game":["--username","${auth_player_name}","--gameDir","${game_directory}"]}})).unwrap();
        let a = build_args(&modern, &layout, &session(), &opts, os).unwrap();
        assert_eq!(a[0], "-Xmx2048M");
        assert!(a.contains(
            &"/data/libraries/a/b/1/b-1.jar:/data/versions/1.21.1/1.21.1.jar".to_string()
        ));
        assert!(a.ends_with(&[
            "--username".into(),
            "Alex".into(),
            "--gameDir".into(),
            "/games/my pack".into()
        ]));

        // A loader profile uses the jar under its own id (see `install_files`).
        let mut child = modern.clone();
        child.id = "neoforge-x".into();
        child.jar_id = Some("1.21.1".into());
        let a = build_args(&child, &layout, &session(), &opts, os).unwrap();
        assert!(a
            .iter()
            .any(|x| x.ends_with(":/data/versions/neoforge-x/neoforge-x.jar")));

        let legacy: VersionJson = serde_json::from_value(json!({"id":"1.8.9","mainClass":"Main","minecraftArguments":"--username ${auth_player_name} --session ${auth_session}"})).unwrap();
        let a = build_args(&legacy, &layout, &session(), &opts, os).unwrap();
        assert!(a.contains(&"-Djava.library.path=/data/natives/1.8.9".to_string()));
        assert!(a.ends_with(&["--session".into(), "tok".into()]));
    }
}
