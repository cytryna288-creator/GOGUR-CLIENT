//! Self update through Tauri's updater, which verifies the signature of every package.
use crate::{
    error::{Error, Result},
    AppState,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio_util::sync::CancellationToken;

fn endpoint() -> Option<(&'static str, &'static str)> {
    let url = option_env!("VOXEL_UPDATE_URL").filter(|s| !s.is_empty())?;
    let key = option_env!("VOXEL_UPDATE_PUBKEY").filter(|s| !s.is_empty())?;
    Some((url, key))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub configured: bool,
    pub current: String,
    pub available: Option<String>,
    pub notes: String,
}

async fn find(app: &AppHandle) -> Result<Option<Update>> {
    let Some((url, key)) = endpoint() else {
        return Ok(None);
    };
    let fail = |e: tauri_plugin_updater::Error| Error::msg(format!("Aktualizacje: {e}"));
    let url = url
        .parse()
        .map_err(|_| Error::msg("Błędny adres aktualizacji"))?;
    app.updater_builder()
        .pubkey(key)
        .endpoints(vec![url])
        .map_err(fail)?
        .build()
        .map_err(fail)?
        .check()
        .await
        .map_err(fail)
}

pub async fn check(app: &AppHandle) -> Result<UpdateInfo> {
    let update = find(app).await?;
    Ok(UpdateInfo {
        configured: endpoint().is_some(),
        current: env!("CARGO_PKG_VERSION").into(),
        notes: update
            .as_ref()
            .and_then(|u| u.body.clone())
            .unwrap_or_default(),
        available: update.map(|u| u.version),
    })
}

/// Download with progress events, verify, install and restart. Cancellable until install starts.
pub async fn install(app: &AppHandle, state: &AppState) -> Result<()> {
    let update = find(app)
        .await?
        .ok_or_else(|| Error::msg("Brak nowej wersji"))?;
    let cancel = CancellationToken::new();
    *state
        .update_cancel
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = cancel.clone();
    let mut received = 0u64;
    let handle = app.clone();
    let download = update.download(
        move |chunk, total| {
            received += chunk as u64;
            let _ = handle.emit("update-progress", (received, total.unwrap_or(0)));
        },
        || {},
    );
    let bytes = tokio::select! {
        r = download => r.map_err(|e| Error::msg(format!("Pobieranie aktualizacji: {e}")))?,
        _ = cancel.cancelled() => return Err(Error::Cancelled),
    };
    update
        .install(bytes)
        .map_err(|e| Error::msg(format!("Instalacja aktualizacji: {e}")))?;
    app.restart()
}
