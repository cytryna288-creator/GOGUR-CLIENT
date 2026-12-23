//! Verified, cancellable, parallel downloads.
use crate::{
    error::{Error, Result},
    paths,
};
use futures_util::{stream, StreamExt};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq)]
pub enum Checksum {
    Sha1(String),
    Sha256(String),
    Sha512(String),
    /// The publisher offers no checksum (rare: some Maven mirrors).
    None,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub url: String,
    pub path: PathBuf,
    pub checksum: Checksum,
}

pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("voxel-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .https_only(true)
        .build()?)
}

enum Hasher {
    Sha1(Sha1),
    Sha256(Sha256),
    Sha512(Sha512),
    None,
}

impl Hasher {
    fn new(c: &Checksum) -> Self {
        match c {
            Checksum::Sha1(_) => Hasher::Sha1(Sha1::new()),
            Checksum::Sha256(_) => Hasher::Sha256(Sha256::new()),
            Checksum::Sha512(_) => Hasher::Sha512(Sha512::new()),
            Checksum::None => Hasher::None,
        }
    }
    fn update(&mut self, data: &[u8]) {
        match self {
            Hasher::Sha1(h) => h.update(data),
            Hasher::Sha256(h) => h.update(data),
            Hasher::Sha512(h) => h.update(data),
            Hasher::None => {}
        }
    }
    fn matches(self, c: &Checksum) -> bool {
        let got = match self {
            Hasher::Sha1(h) => hex::encode(h.finalize()),
            Hasher::Sha256(h) => hex::encode(h.finalize()),
            Hasher::Sha512(h) => hex::encode(h.finalize()),
            Hasher::None => return true,
        };
        match c {
            Checksum::Sha1(e) | Checksum::Sha256(e) | Checksum::Sha512(e) => {
                got.eq_ignore_ascii_case(e)
            }
            Checksum::None => true,
        }
    }
}

pub fn verify_file(path: &Path, checksum: &Checksum) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut h = Hasher::new(checksum);
    let mut buf = [0u8; 64 * 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    h.matches(checksum)
}

async fn fetch_once(client: &reqwest::Client, task: &Task, part: &Path) -> Result<()> {
    let resp = client.get(&task.url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(part).await?;
    let mut hasher = Hasher::new(&task.checksum);
    let mut body = resp.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    if !hasher.matches(&task.checksum) {
        return Err(Error::msg(format!("Błędna suma kontrolna: {}", task.url)));
    }
    Ok(())
}

/// Download one file unless a valid copy already exists. Retries transient failures.
pub async fn fetch(client: &reqwest::Client, task: &Task) -> Result<()> {
    if task.path.is_file() {
        let (path, sum) = (task.path.clone(), task.checksum.clone());
        let valid = tokio::task::spawn_blocking(move || verify_file(&path, &sum))
            .await
            .unwrap_or(false);
        if valid {
            return Ok(());
        }
    }
    if let Some(dir) = task.path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let mut part = task.path.clone().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut last = None;
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(500 * attempt)).await;
        }
        match fetch_once(client, task, &part).await {
            Ok(()) => {
                tokio::fs::rename(&part, &task.path).await?;
                return Ok(());
            }
            Err(e) => last = Some(e),
        }
    }
    let _ = tokio::fs::remove_file(&part).await;
    Err(last.unwrap_or_else(|| Error::msg("Pobieranie nieudane")))
}

/// Download many files with bounded concurrency. `progress(done, total)` is called after each.
pub async fn fetch_all(
    client: &reqwest::Client,
    mut tasks: Vec<Task>,
    cancel: &CancellationToken,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<()> {
    // Two tasks writing the same path would corrupt each other.
    tasks.sort_by(|a, b| a.path.cmp(&b.path));
    tasks.dedup_by(|a, b| a.path == b.path);
    let total = tasks.len();
    let done = AtomicUsize::new(0);
    let work = async {
        // Collected first: a borrowing `map` inside the stream makes the future non-Send.
        let pending: Vec<_> = tasks.iter().map(|t| fetch(client, t)).collect();
        let mut results = stream::iter(pending).buffer_unordered(12);
        while let Some(r) = results.next().await {
            r?;
            progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
        }
        Ok(())
    };
    tokio::select! {
        r = work => r,
        _ = cancel.cancelled() => Err(Error::Cancelled),
    }
}

pub async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T> {
    Ok(client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

/// Fetch JSON and keep a copy, so already installed versions still start without a network.
pub async fn get_json_cached<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    cache: &Path,
) -> Result<T> {
    let fresh = async {
        let bytes = client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let value: T = serde_json::from_slice(&bytes)?;
        paths::write_atomic(cache, &bytes)?;
        Ok::<T, Error>(value)
    };
    match fresh.await {
        Ok(v) => Ok(v),
        Err(e) => match std::fs::read(cache) {
            Ok(b) => Ok(serde_json::from_slice(&b)?),
            Err(_) => Err(e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_checksums() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f");
        std::fs::write(&p, b"abc").unwrap();
        assert!(verify_file(
            &p,
            &Checksum::Sha1("a9993e364706816aba3e25717850c26c9cd0d89d".into())
        ));
        assert!(!verify_file(&p, &Checksum::Sha1("00".into())));
        assert!(verify_file(
            &p,
            &Checksum::Sha256(
                "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD".into()
            )
        ));
    }
}
