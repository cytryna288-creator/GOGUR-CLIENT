//! Launcher-wide configuration (news, links, home text).
//!
//! It is a document signed with the administrator's Ed25519 key. Every launcher verifies the
//! signature with the public key built into it, so editing local files or the hosted JSON
//! without the private key has no effect. The admin session exists only in the backend.
use crate::{
    discord,
    error::{Error, Result},
    youtube, AppState,
};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

const CACHE: &str = "remote_config";

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct NewsItem {
    pub title: String,
    pub body: String,
    pub date: String,
    /// "news" or "update"
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LauncherConfig {
    pub revision: u64,
    pub home_title: String,
    pub home_text: String,
    pub youtube_url: String,
    pub youtube_proxy_url: String,
    pub discord_url: String,
    pub discord_text: String,
    pub news: Vec<NewsItem>,
}

impl LauncherConfig {
    pub fn validate(&self) -> Result<()> {
        if !self.youtube_url.is_empty() {
            youtube::parse_channel(&self.youtube_url)?;
        }
        if !self.discord_url.is_empty() {
            discord::validate(&self.discord_url)?;
        }
        if !self.youtube_proxy_url.is_empty() && !self.youtube_proxy_url.starts_with("https://") {
            return Err(Error::msg("Adres proxy musi zaczynać się od https://"));
        }
        let long = |s: &str, max: usize| s.chars().count() > max;
        if long(&self.home_title, 120)
            || long(&self.home_text, 2000)
            || long(&self.discord_text, 2000)
        {
            return Err(Error::msg("Tekst jest zbyt długi"));
        }
        if self.news.len() > 50
            || self
                .news
                .iter()
                .any(|n| n.title.trim().is_empty() || long(&n.title, 120) || long(&n.body, 4000))
        {
            return Err(Error::msg("Aktualności: maks. 50 wpisów, każdy z tytułem"));
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub struct Signed {
    pub payload: String,
    pub signature: String,
}

pub fn public_key() -> Option<&'static str> {
    option_env!("VOXEL_ADMIN_PUBKEY").filter(|s| !s.is_empty())
}

fn config_url() -> Option<&'static str> {
    option_env!("VOXEL_CONFIG_URL").filter(|s| s.starts_with("https://"))
}

pub fn sign(key: &SigningKey, config: &LauncherConfig) -> Result<Signed> {
    let payload = serde_json::to_string(config)?;
    let signature = hex::encode(key.sign(payload.as_bytes()).to_bytes());
    Ok(Signed { payload, signature })
}

pub fn verify(public_hex: &str, signed: &Signed) -> Result<LauncherConfig> {
    let bad = || Error::msg("Nieprawidłowy podpis konfiguracji");
    let key: [u8; 32] = hex::decode(public_hex)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(bad)?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| bad())?;
    let sig = hex::decode(&signed.signature).map_err(|_| bad())?;
    let sig = Signature::from_slice(&sig).map_err(|_| bad())?;
    key.verify_strict(signed.payload.as_bytes(), &sig)
        .map_err(|_| bad())?;
    let config: LauncherConfig = serde_json::from_str(&signed.payload)?;
    config.validate()?;
    Ok(config)
}

/// The newest verified configuration this computer has seen.
pub fn current(state: &AppState) -> Result<LauncherConfig> {
    let Some(public) = public_key() else {
        return Ok(LauncherConfig::default());
    };
    Ok(state
        .db
        .get::<Signed>(CACHE)?
        .and_then(|s| verify(public, &s).ok())
        .unwrap_or_default())
}

/// Fetch the hosted configuration. Older revisions are ignored (no rollback).
pub async fn refresh(state: &AppState) -> Result<LauncherConfig> {
    if let (Some(url), Some(public)) = (config_url(), public_key()) {
        let resp = state.http.get(url).send().await?.error_for_status()?;
        if resp.content_length().is_some_and(|l| l > 1 << 20) {
            return Err(Error::msg("Konfiguracja jest zbyt duża"));
        }
        let signed: Signed = resp.json().await?;
        let fresh = verify(public, &signed)?;
        if fresh.revision >= current(state)?.revision {
            state.db.set(CACHE, &signed)?;
        }
    }
    current(state)
}

pub fn parse_key(text: &str) -> Result<SigningKey> {
    let seed: [u8; 32] = hex::decode(text.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| Error::msg("To nie jest plik klucza administratora"))?;
    Ok(SigningKey::from_bytes(&seed))
}

/// Unlock the admin session with the private key file.
pub fn login(state: &AppState, key_file: &std::path::Path) -> Result<()> {
    let public = public_key().ok_or_else(|| {
        Error::msg("Ta kompilacja nie ma klucza administratora (VOXEL_ADMIN_PUBKEY)")
    })?;
    if std::fs::metadata(key_file)?.len() > 1024 {
        return Err(Error::msg("To nie jest plik klucza administratora"));
    }
    let key = parse_key(&std::fs::read_to_string(key_file)?)?;
    if !hex::encode(key.verifying_key().to_bytes()).eq_ignore_ascii_case(public) {
        return Err(Error::msg(
            "Ten klucz nie należy do administratora tego launchera",
        ));
    }
    *state.admin.lock().unwrap_or_else(|e| e.into_inner()) = Some(key);
    Ok(())
}

pub fn logout(state: &AppState) {
    *state.admin.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn is_admin(state: &AppState) -> bool {
    state
        .admin
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some()
}

/// Every privileged operation goes through this check.
pub fn require(state: &AppState) -> Result<SigningKey> {
    state
        .admin
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| Error::msg("Brak uprawnień administratora"))
}

/// Sign, apply locally and write the file to publish.
pub fn publish(
    state: &AppState,
    mut config: LauncherConfig,
    export_to: &std::path::Path,
) -> Result<()> {
    let key = require(state)?;
    config.validate()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    config.revision = now.max(current(state)?.revision + 1);
    let signed = sign(&key, &config)?;
    crate::paths::write_atomic(export_to, &serde_json::to_vec_pretty(&signed)?)?;
    state.db.set(CACHE, &signed)?;
    state.db.delete("youtube_cache")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_admin_key_can_change_config() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = hex::encode(key.verifying_key().to_bytes());
        let config = LauncherConfig {
            discord_url: "https://discord.gg/x".into(),
            ..Default::default()
        };
        let mut signed = sign(&key, &config).unwrap();
        assert_eq!(
            verify(&public, &signed).unwrap().discord_url,
            config.discord_url
        );
        let other = sign(&SigningKey::from_bytes(&[8; 32]), &config).unwrap();
        assert!(verify(&public, &other).is_err());
        signed.payload = signed.payload.replace("gg/x", "gg/y");
        assert!(verify(&public, &signed).is_err());
    }
}
