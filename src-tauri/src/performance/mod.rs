//! JVM profiles, memory information and Minecraft's graphics options.
use crate::{
    error::{Error, Result},
    paths,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

/// Split user JVM arguments. Only options are accepted, never a class or jar to run,
/// and nothing that makes the JVM execute external commands.
pub fn parse_jvm_args(text: &str) -> Result<Vec<String>> {
    if text.len() > 4000 {
        return Err(Error::msg("Zbyt długie argumenty JVM"));
    }
    let args: Vec<String> = text.split_whitespace().map(String::from).collect();
    for a in &args {
        let lower = a.to_ascii_lowercase();
        let forbidden = !a.starts_with('-')
            || ["-jar", "-cp", "-classpath", "-m", "--module"].contains(&lower.as_str())
            || lower.starts_with("-xx:onerror")
            || lower.starts_with("-xx:onoutofmemoryerror")
            || lower.starts_with("-javaagent")
            || lower.starts_with("-agent")
            || lower.starts_with("-xmx")
            || lower.starts_with("-xms");
        if forbidden {
            return Err(Error::msg(format!(
                "Niedozwolony argument JVM: {a} (RAM ustawia się suwakiem)"
            )));
        }
    }
    Ok(args)
}

#[derive(Serialize)]
pub struct JvmProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub args: &'static str,
}

pub const JVM_PROFILES: &[JvmProfile] = &[
    JvmProfile { id: "default", name: "Domyślny", description: "Ustawienia Mojang i Javy. Dobry wybór dla większości.", args: "" },
    JvmProfile { id: "g1", name: "Zrównoważony (G1)", description: "Krótsze przerwy garbage collectora.", args: "-XX:+UnlockExperimentalVMOptions -XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M" },
    JvmProfile { id: "zgc", name: "Niskie przycięcia (ZGC)", description: "Dla Javy 21+ (MC 1.20.5+) i co najmniej 8 GB RAM w komputerze.", args: "-XX:+UseZGC" },
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total_mb: u64,
    pub used_mb: u64,
    pub recommended_mb: u32,
}

/// Half of the physical memory, between 2 and 8 GB: more rarely helps and can hurt.
pub fn recommended_ram(total_mb: u64) -> u32 {
    ((total_mb / 2).clamp(1024, 8192) / 512 * 512) as u32
}

pub fn memory() -> Memory {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let total_mb = sys.total_memory() / 1_048_576;
    Memory {
        total_mb,
        used_mb: sys.used_memory() / 1_048_576,
        recommended_mb: recommended_ram(total_mb),
    }
}

/// The options.txt keys the launcher may change, with their accepted values.
pub fn valid_option(key: &str, value: &str) -> bool {
    let int = |lo: i32, hi: i32| value.parse::<i32>().is_ok_and(|v| (lo..=hi).contains(&v));
    match key {
        "renderDistance" => int(2, 32),
        "simulationDistance" => int(5, 32),
        "maxFps" => int(10, 260),
        "graphicsMode" | "particles" => int(0, 2),
        "enableVsync" | "entityShadows" | "fullscreen" => value == "true" || value == "false",
        "biomeBlendRadius" => int(0, 7),
        "mipmapLevels" => int(0, 4),
        _ => false,
    }
}

pub fn read_options(game_dir: &Path) -> Result<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(game_dir.join("options.txt")).unwrap_or_default();
    Ok(text
        .lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, v)| valid_option(k, v))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect())
}

#[derive(Deserialize)]
pub struct OptionsPatch(pub BTreeMap<String, String>);

/// Change only the given keys and keep every other line. The first change makes a backup.
pub fn write_options(game_dir: &Path, patch: &OptionsPatch) -> Result<()> {
    if let Some((k, v)) = patch.0.iter().find(|(k, v)| !valid_option(k, v)) {
        return Err(Error::msg(format!("Nieprawidłowa opcja {k}={v}")));
    }
    let path = game_dir.join("options.txt");
    let backup = game_dir.join("options.txt.voxel-backup");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if !backup.exists() {
        paths::write_atomic(&backup, text.as_bytes())?;
    }
    let mut left = patch.0.clone();
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| match l.split_once(':') {
            Some((k, _)) => left
                .remove(k)
                .map(|v| format!("{k}:{v}"))
                .unwrap_or_else(|| l.to_string()),
            None => l.to_string(),
        })
        .collect();
    lines.extend(left.into_iter().map(|(k, v)| format!("{k}:{v}")));
    paths::write_atomic(&path, (lines.join("\n") + "\n").as_bytes())
}

/// Restore options.txt from before the launcher first touched it.
pub fn restore_options(game_dir: &Path) -> Result<()> {
    let backup = game_dir.join("options.txt.voxel-backup");
    if !backup.is_file() {
        return Err(Error::msg(
            "Launcher nie zmieniał jeszcze ustawień tej instalacji",
        ));
    }
    let data = std::fs::read(&backup)?;
    let path = game_dir.join("options.txt");
    if data.is_empty() {
        // There was no options.txt before: let the game create its defaults again.
        let _ = std::fs::remove_file(path);
    } else {
        paths::write_atomic(&path, &data)?;
    }
    std::fs::remove_file(backup)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jvm_args_are_filtered() {
        assert_eq!(parse_jvm_args(" -XX:+UseZGC  -Dfoo=1 ").unwrap().len(), 2);
        for bad in [
            "-jar x.jar",
            "Main",
            "-javaagent:a.jar",
            "-XX:OnError=calc",
            "-Xmx9G",
        ] {
            assert!(parse_jvm_args(bad).is_err(), "{bad}");
        }
        for p in JVM_PROFILES {
            assert!(parse_jvm_args(p.args).is_ok());
        }
    }

    #[test]
    fn options_patch_preserves_and_restores() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("options.txt"), "lang:pl_pl\nmaxFps:120\n").unwrap();
        let patch = OptionsPatch(BTreeMap::from([
            ("maxFps".into(), "60".into()),
            ("renderDistance".into(), "8".into()),
        ]));
        write_options(d.path(), &patch).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join("options.txt")).unwrap(),
            "lang:pl_pl\nmaxFps:60\nrenderDistance:8\n"
        );
        restore_options(d.path()).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join("options.txt")).unwrap(),
            "lang:pl_pl\nmaxFps:120\n"
        );
        assert!(write_options(
            d.path(),
            &OptionsPatch(BTreeMap::from([("lang".into(), "x".into())]))
        )
        .is_err());
        assert_eq!(recommended_ram(16384), 8192);
        assert_eq!(recommended_ram(6000), 2560);
    }
}
