//! OAuth 2.0 device code flow -> Xbox Live -> XSTS -> Minecraft services.
//! The password is typed only on microsoft.com; the launcher never sees it.
use super::{
    client_id,
    store::{self, Account},
    OWNERSHIP_KEY,
};
use crate::{
    error::{Error, Result},
    AppState,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEVICE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Deserialize, Serialize, Clone)]
pub struct DeviceCode {
    pub user_code: String,
    #[serde(skip_serializing)]
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
}

fn id() -> Result<&'static str> {
    client_id().ok_or_else(|| {
        Error::msg("Ta kompilacja nie ma identyfikatora aplikacji Microsoft (VOXEL_MSA_CLIENT_ID)")
    })
}

pub async fn start(state: &AppState) -> Result<DeviceCode> {
    let resp = state
        .http
        .post(DEVICE)
        .form(&[("client_id", id()?), ("scope", SCOPE)])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(Error::msg("Microsoft odrzucił identyfikator aplikacji"));
    }
    Ok(resp.json().await?)
}

/// Wait until the user confirms the code in the browser, then finish the login.
pub async fn complete(state: &AppState, code: DeviceCode) -> Result<()> {
    let deadline = std::time::Instant::now() + Duration::from_secs(code.expires_in.min(900));
    let mut interval = code.interval.max(1);
    loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if std::time::Instant::now() > deadline {
            return Err(Error::msg("Kod wygasł, spróbuj ponownie"));
        }
        let resp = state
            .http
            .post(TOKEN)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", id()?),
                ("device_code", &code.device_code),
            ])
            .send()
            .await?;
        if resp.status().is_success() {
            let tokens: Tokens = resp.json().await?;
            let account = minecraft_account(state, tokens).await?;
            store::save(&state.data_dir, &account)?;
            state.db.set(OWNERSHIP_KEY, &true)?;
            return Ok(());
        }
        let body: Value = resp.json().await?;
        match body["error"].as_str() {
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            Some("authorization_declined") => return Err(Error::msg("Logowanie odrzucone")),
            Some("expired_token") => return Err(Error::msg("Kod wygasł, spróbuj ponownie")),
            _ => return Err(Error::msg("Logowanie Microsoft nie powiodło się")),
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub async fn refresh_if_needed(state: &AppState, account: Account) -> Result<Account> {
    if account.expires_at > now() + 300 {
        return Ok(account);
    }
    let resp = state
        .http
        .post(TOKEN)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", id()?),
            ("refresh_token", &account.refresh_token),
            ("scope", SCOPE),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(Error::msg(
            "Sesja wygasła, zaloguj się ponownie w zakładce Konto",
        ));
    }
    let fresh = minecraft_account(state, resp.json().await?).await?;
    store::save(&state.data_dir, &fresh)?;
    Ok(fresh)
}

async fn post_json(state: &AppState, url: &str, body: Value, what: &str) -> Result<Value> {
    let resp = state
        .http
        .post(url)
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await?;
    let status = resp.status();
    let value: Value = resp.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(value);
    }
    let message = match value["XErr"].as_u64() {
        Some(2148916233) => "To konto Microsoft nie ma profilu Xbox. Załóż go na xbox.com.".into(),
        Some(2148916235) => "Xbox Live jest niedostępny w kraju tego konta.".into(),
        Some(2148916238) => {
            "Konto dziecka musi zostać dodane do rodziny Microsoft przez dorosłego.".into()
        }
        _ if what == "Minecraft" && status.as_u16() == 403 => {
            "Mojang nie zatwierdził jeszcze tej aplikacji do API Minecrafta (patrz README).".into()
        }
        _ => format!("{what}: błąd logowania ({status})"),
    };
    Err(Error::msg(message))
}

fn string(v: &Value, what: &str) -> Result<String> {
    v.as_str()
        .map(String::from)
        .ok_or_else(|| Error::msg(format!("Nieoczekiwana odpowiedź: {what}")))
}

async fn minecraft_account(state: &AppState, tokens: Tokens) -> Result<Account> {
    let xbl = post_json(state, "https://user.auth.xboxlive.com/user/authenticate", json!({
        "Properties": {"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket": format!("d={}", tokens.access_token)},
        "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
    }), "Xbox Live").await?;
    let xsts = post_json(
        state,
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({
            "Properties": {"SandboxId":"RETAIL","UserTokens":[string(&xbl["Token"], "Xbox")?]},
            "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
        }),
        "XSTS",
    )
    .await?;
    let uhs = string(&xsts["DisplayClaims"]["xui"][0]["uhs"], "uhs")?;
    let mc = post_json(
        state,
        "https://api.minecraftservices.com/authentication/login_with_xbox",
        json!({
            "identityToken": format!("XBL3.0 x={uhs};{}", string(&xsts["Token"], "XSTS")?)
        }),
        "Minecraft",
    )
    .await?;
    let access_token = string(&mc["access_token"], "access_token")?;

    let owns: Value = state
        .http
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .bearer_auth(&access_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let resp = state
        .http
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&access_token)
        .send()
        .await?;
    let has_game = owns["items"].as_array().is_some_and(|i| !i.is_empty());
    if !resp.status().is_success() {
        return Err(Error::msg(if has_game {
            "Nie masz jeszcze nazwy gracza. Ustaw ją na minecraft.net."
        } else {
            "To konto nie posiada Minecraft: Java Edition."
        }));
    }
    let profile: Value = resp.json().await?;
    let skin = profile["skins"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["state"] == "ACTIVE"))
        .and_then(|s| s["url"].as_str())
        .unwrap_or_default();
    Ok(Account {
        name: string(&profile["name"], "name")?,
        uuid: string(&profile["id"], "id")?,
        skin: skin_data_url(state, skin).await.unwrap_or_default(),
        xuid: string(&mc["username"], "xuid").unwrap_or_default(),
        access_token,
        refresh_token: tokens.refresh_token,
        expires_at: now() + mc["expires_in"].as_u64().unwrap_or(3600),
    })
}

/// The skin is embedded as a data URL so the UI needs no extra network permissions.
async fn skin_data_url(state: &AppState, url: &str) -> Option<String> {
    let url = url.replacen("http://", "https://", 1);
    if !url.starts_with("https://textures.minecraft.net/") {
        return None;
    }
    let bytes = state
        .http
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    (bytes.len() < 100_000).then(|| format!("data:image/png;base64,{}", base64(&bytes)))
}

fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_vectors() {
        for (i, o) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(super::base64(i.as_bytes()), o);
        }
    }
}
