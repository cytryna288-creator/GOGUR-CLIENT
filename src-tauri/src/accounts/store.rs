//! Tokens are encrypted on disk (ChaCha20-Poly1305); the key lives in the OS keychain.
//! Storing the tokens directly in the keychain is not possible: Windows limits entry size.
use crate::{
    error::{Error, Result},
    paths,
};
use chacha20poly1305::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    ChaCha20Poly1305, Key, Nonce,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SERVICE: &str = "gg.voxel.launcher";

#[derive(Serialize, Deserialize, Clone)]
pub struct Account {
    pub name: String,
    pub uuid: String,
    pub skin: String,
    pub xuid: String,
    pub access_token: String,
    pub refresh_token: String,
    /// Unix seconds.
    pub expires_at: u64,
}

fn entry(name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, name)
        .map_err(|e| Error::msg(format!("Magazyn kluczy systemu: {e}")))
}

pub fn get_secret(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::msg(format!("Magazyn kluczy systemu: {e}"))),
    }
}

pub fn set_secret(name: &str, value: &str) -> Result<()> {
    if value.is_empty() {
        return match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(Error::msg(format!("Magazyn kluczy systemu: {e}"))),
        };
    }
    entry(name)?
        .set_password(value)
        .map_err(|e| Error::msg(format!("Magazyn kluczy systemu: {e}")))
}

fn cipher() -> Result<ChaCha20Poly1305> {
    let key = match get_secret("token-key")? {
        Some(k) => k,
        None => {
            let k = hex::encode(ChaCha20Poly1305::generate_key(&mut OsRng));
            set_secret("token-key", &k)?;
            k
        }
    };
    let bytes = hex::decode(key)
        .ok()
        .filter(|b| b.len() == 32)
        .ok_or_else(|| Error::msg("Uszkodzony klucz szyfrujący"))?;
    Ok(ChaCha20Poly1305::new(Key::from_slice(&bytes)))
}

pub fn seal(c: &ChaCha20Poly1305, plain: &[u8]) -> Result<Vec<u8>> {
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
    let mut out = nonce.to_vec();
    out.extend(
        c.encrypt(&nonce, plain)
            .map_err(|_| Error::msg("Szyfrowanie nieudane"))?,
    );
    Ok(out)
}

pub fn open(c: &ChaCha20Poly1305, data: &[u8]) -> Result<Vec<u8>> {
    let bad = || Error::msg("Zapisana sesja jest uszkodzona, zaloguj się ponownie");
    if data.len() < 12 {
        return Err(bad());
    }
    let (nonce, body) = data.split_at(12);
    c.decrypt(Nonce::from_slice(nonce), body).map_err(|_| bad())
}

pub fn load(data_dir: &Path) -> Result<Option<Account>> {
    match std::fs::read(data_dir.join("account.bin")) {
        Ok(raw) => Ok(Some(serde_json::from_slice(&open(&cipher()?, &raw)?)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn save(data_dir: &Path, account: &Account) -> Result<()> {
    paths::write_atomic(
        &data_dir.join("account.bin"),
        &seal(&cipher()?, &serde_json::to_vec(account)?)?,
    )
}

pub fn clear(data_dir: &Path) -> Result<()> {
    match std::fs::remove_file(data_dir.join("account.bin")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encryption_detects_tampering() {
        let c = ChaCha20Poly1305::new(&ChaCha20Poly1305::generate_key(&mut OsRng));
        let mut sealed = seal(&c, b"secret").unwrap();
        assert!(!sealed.windows(6).any(|w| w == b"secret"));
        assert_eq!(open(&c, &sealed).unwrap(), b"secret");
        *sealed.last_mut().unwrap() ^= 1;
        assert!(open(&c, &sealed).is_err());
    }
}
