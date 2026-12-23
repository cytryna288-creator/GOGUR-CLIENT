use crate::{
    database::Db,
    error::{Error, Result},
};
use serde::{Deserialize, Serialize};

const KEY: &str = "settings";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub ram_mb: u32,
    pub jvm_args: String,
    /// Shared game data (versions, libraries, assets, runtimes). Empty = default location.
    pub game_dir: String,
    pub check_updates: bool,
    pub show_snapshots: bool,
    pub offline_name: String,
    pub selected_instance: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "pl".into(),
            theme: "emerald".into(),
            ram_mb: 4096,
            jvm_args: String::new(),
            game_dir: String::new(),
            check_updates: true,
            show_snapshots: false,
            offline_name: String::new(),
            selected_instance: None,
        }
    }
}

impl Settings {
    pub fn load(db: &Db) -> Result<Self> {
        Ok(db.get(KEY)?.unwrap_or_default())
    }

    pub fn save(&self, db: &Db) -> Result<()> {
        self.validate()?;
        db.set(KEY, self)
    }

    pub fn validate(&self) -> Result<()> {
        if !["pl", "en"].contains(&self.language.as_str()) {
            return Err(Error::msg("Nieobsługiwany język"));
        }
        if !["emerald", "violet", "ocean", "light"].contains(&self.theme.as_str()) {
            return Err(Error::msg("Nieznany motyw"));
        }
        validate_ram(self.ram_mb)?;
        crate::performance::parse_jvm_args(&self.jvm_args)?;
        if !self.game_dir.is_empty() && !std::path::Path::new(&self.game_dir).is_absolute() {
            return Err(Error::msg("Katalog gry musi być ścieżką bezwzględną"));
        }
        Ok(())
    }
}

pub fn validate_ram(mb: u32) -> Result<()> {
    if (512..=65536).contains(&mb) {
        Ok(())
    } else {
        Err(Error::msg("RAM musi mieścić się w zakresie 512 MB – 64 GB"))
    }
}
