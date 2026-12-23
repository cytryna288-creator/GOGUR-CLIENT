//! Player accounts. Offline play is unlocked only after a Microsoft login has proven
//! that this computer's user owns Minecraft: Java Edition.
use crate::{
    error::{Error, Result},
    minecraft::launch::Session,
    AppState,
};
use serde::Serialize;

pub mod microsoft;
pub mod store;

pub const OWNERSHIP_KEY: &str = "ownership_verified";

pub fn client_id() -> Option<&'static str> {
    option_env!("VOXEL_MSA_CLIENT_ID").filter(|s| !s.is_empty())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub logged_in: bool,
    pub name: String,
    pub uuid: String,
    /// data: URL of the 8x8 face, upscaled by the UI.
    pub skin_url: String,
    pub offline_allowed: bool,
    pub login_available: bool,
}

pub fn info(state: &AppState) -> Result<AccountInfo> {
    // A broken keyring must not stop the launcher from starting.
    let account = store::load(&state.data_dir).unwrap_or(None);
    Ok(AccountInfo {
        logged_in: account.is_some(),
        name: account.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
        uuid: account.as_ref().map(|a| a.uuid.clone()).unwrap_or_default(),
        skin_url: account.map(|a| a.skin).unwrap_or_default(),
        offline_allowed: state.db.get::<bool>(OWNERSHIP_KEY)?.unwrap_or(false),
        login_available: client_id().is_some(),
    })
}

pub fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Same algorithm the game server uses for offline players (UUID v3 of "OfflinePlayer:<name>").
pub fn offline_uuid(name: &str) -> String {
    use md5::{Digest, Md5};
    let mut h: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    h[6] = (h[6] & 0x0f) | 0x30;
    h[8] = (h[8] & 0x3f) | 0x80;
    hex::encode(h)
}

pub async fn session(state: &AppState, offline: bool, offline_name: &str) -> Result<Session> {
    if offline {
        if !state.db.get::<bool>(OWNERSHIP_KEY)?.unwrap_or(false) {
            return Err(Error::msg(
                "Tryb offline wymaga wcześniejszego zalogowania kontem, które posiada Minecrafta",
            ));
        }
        if !valid_name(offline_name) {
            return Err(Error::msg("Nazwa offline: 3–16 znaków (litery, cyfry, _)"));
        }
        return Ok(Session {
            name: offline_name.into(),
            uuid: offline_uuid(offline_name),
            access_token: "0".into(),
            user_type: "legacy",
            xuid: String::new(),
            client_id: String::new(),
        });
    }
    let account = store::load(&state.data_dir)?
        .ok_or_else(|| Error::msg("Zaloguj się kontem Microsoft w zakładce Konto"))?;
    let account = microsoft::refresh_if_needed(state, account).await?;
    Ok(Session {
        name: account.name,
        uuid: account.uuid,
        access_token: account.access_token,
        user_type: "msa",
        xuid: account.xuid,
        client_id: client_id().unwrap_or_default().into(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn offline_identity() {
        assert_eq!(
            super::offline_uuid("Notch"),
            "b50ad385829d3141a2167e7d7539ba7f"
        );
        assert!(super::valid_name("Steve_1"));
        assert!(!super::valid_name("a b"));
        assert!(!super::valid_name("ab"));
    }
}
