//! Installations and the running game process.
use crate::{
    database::Db,
    error::{Error, Result},
    minecraft::{install::Layout, loaders::Loader},
    paths,
    settings::validate_ram,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub mod run;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: Loader,
    pub loader_version: String,
    /// Empty = `<data>/instances/<id>`.
    pub game_dir: String,
    /// None = use the global setting.
    pub ram_mb: Option<u32>,
    pub jvm_args: String,
    /// Empty = the Java runtime Mojang recommends.
    pub java_path: String,
    pub last_played: Option<u64>,
}

impl Default for Instance {
    fn default() -> Self {
        Instance {
            id: String::new(),
            name: String::new(),
            mc_version: String::new(),
            loader: Loader::Vanilla,
            loader_version: String::new(),
            game_dir: String::new(),
            ram_mb: None,
            jvm_args: String::new(),
            java_path: String::new(),
            last_played: None,
        }
    }
}

impl Instance {
    pub fn validate(&self) -> Result<()> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err(Error::msg("Nazwa musi mieć od 1 do 64 znaków"));
        }
        paths::safe_name(&self.mc_version)?;
        if self.loader != Loader::Vanilla {
            paths::safe_name(&self.loader_version)
                .map_err(|_| Error::msg("Wybierz wersję loadera"))?;
        }
        if let Some(r) = self.ram_mb {
            validate_ram(r)?;
        }
        crate::performance::parse_jvm_args(&self.jvm_args)?;
        for p in [&self.game_dir, &self.java_path] {
            if !p.is_empty() && !Path::new(p).is_absolute() {
                return Err(Error::msg("Ścieżki muszą być bezwzględne"));
            }
        }
        Ok(())
    }

    pub fn dir(&self, data: &Path) -> Result<PathBuf> {
        if self.game_dir.is_empty() {
            Ok(data.join("instances").join(paths::safe_name(&self.id)?))
        } else {
            Ok(PathBuf::from(&self.game_dir))
        }
    }
}

pub fn get(db: &Db, id: &str) -> Result<Instance> {
    db.list_instances::<Instance>()?
        .into_iter()
        .find(|i| i.id == id)
        .ok_or_else(|| Error::msg("Nie znaleziono instalacji"))
}

/// Create (empty id) or update an installation.
pub fn save(db: &Db, data: &Path, mut inst: Instance) -> Result<Instance> {
    inst.name = inst.name.trim().to_string();
    if inst.id.is_empty() {
        inst.id = uuid::Uuid::new_v4().simple().to_string();
        inst.last_played = None;
    } else {
        // `last_played` is owned by the backend.
        inst.last_played = get(db, &inst.id)?.last_played;
    }
    if inst.loader == Loader::Vanilla {
        inst.loader_version.clear();
    }
    inst.validate()?;
    std::fs::create_dir_all(inst.dir(data)?.join("mods"))?;
    db.put_instance(&inst.id, &inst)?;
    Ok(inst)
}

/// Remove the installation. Files are deleted only for launcher-managed folders;
/// a folder chosen by the user is never wiped.
pub fn delete(db: &Db, data: &Path, id: &str, delete_files: bool) -> Result<()> {
    let inst = get(db, id)?;
    if delete_files && inst.game_dir.is_empty() {
        let dir = inst.dir(data)?;
        if dir.is_dir() {
            std::fs::remove_dir_all(dir)?;
        }
    }
    db.delete_instance(id)
}

pub fn layout(settings_dir: &str, data: &Path) -> Layout {
    let root = if settings_dir.is_empty() {
        data.join("minecraft")
    } else {
        PathBuf::from(settings_dir)
    };
    Layout { root }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_and_safe_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Db::open(&tmp.path().join("db")).unwrap();
        let inst = Instance {
            name: " Test ".into(),
            mc_version: "1.21.1".into(),
            ..Default::default()
        };
        let saved = save(&db, tmp.path(), inst).unwrap();
        assert_eq!(saved.name, "Test");
        assert!(saved.dir(tmp.path()).unwrap().join("mods").is_dir());
        delete(&db, tmp.path(), &saved.id, true).unwrap();
        assert!(!saved.dir(tmp.path()).unwrap().exists());

        let own = tmp.path().join("own");
        let inst = Instance {
            name: "B".into(),
            mc_version: "1.21.1".into(),
            game_dir: own.to_string_lossy().into(),
            ..Default::default()
        };
        let saved = save(&db, tmp.path(), inst).unwrap();
        delete(&db, tmp.path(), &saved.id, true).unwrap();
        assert!(own.exists(), "user folders must survive");

        let bad = Instance {
            name: "x".into(),
            mc_version: "../..".into(),
            ..Default::default()
        };
        assert!(save(&db, tmp.path(), bad).is_err());
    }
}
