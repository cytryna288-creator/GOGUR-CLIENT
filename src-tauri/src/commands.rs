//! The complete surface the UI can call. Thin wrappers: the logic lives in the modules.
use crate::{
    accounts::{self, microsoft, store},
    admin, discord,
    error::{Error, Result},
    launcher::{self, run, Instance},
    minecraft::{
        install,
        loaders::{self, Loader},
    },
    mods::{self, compat, modrinth},
    performance,
    settings::Settings,
    updater, youtube, AppState,
};
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

type S<'a> = State<'a, AppState>;

#[tauri::command]
pub fn get_settings(state: S) -> Result<Settings> {
    Settings::load(&state.db)
}

#[tauri::command]
pub fn save_settings(state: S, settings: Settings) -> Result<()> {
    settings.save(&state.db)
}

#[tauri::command]
pub fn reset_settings(state: S) -> Result<Settings> {
    let s = Settings::default();
    s.save(&state.db)?;
    Ok(s)
}

#[tauri::command]
pub fn app_info(state: S) -> serde_json::Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "dataDir": state.data_dir,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    })
}

/// Cache = things that are safe to download again. Game files and installations stay.
#[tauri::command]
pub async fn clear_cache(state: S<'_>) -> Result<u64> {
    if state.status.lock().unwrap_or_else(|e| e.into_inner()).state != "idle" {
        return Err(Error::msg("Najpierw zamknij grę"));
    }
    let settings = Settings::load(&state.db)?;
    let layout = launcher::layout(&settings.game_dir, &state.data_dir);
    state.db.delete("youtube_cache")?;
    let mut freed = 0;
    for dir in [layout.root.join("installers"), layout.root.join("natives")] {
        freed += dir_size(&dir);
        if dir.is_dir() {
            std::fs::remove_dir_all(dir)?;
        }
    }
    let manifest = layout.root.join("version_manifest_v2.json");
    freed += std::fs::metadata(&manifest).map(|m| m.len()).unwrap_or(0);
    let _ = std::fs::remove_file(manifest);
    Ok(freed)
}

fn dir_size(path: &std::path::Path) -> u64 {
    std::fs::read_dir(path)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => dir_size(&e.path()),
                    _ => e.metadata().map(|m| m.len()).unwrap_or(0),
                })
                .sum()
        })
        .unwrap_or(0)
}

// ---- installations ----

#[tauri::command]
pub fn list_instances(state: S) -> Result<Vec<Instance>> {
    state.db.list_instances()
}

#[tauri::command]
pub fn save_instance(state: S, instance: Instance) -> Result<Instance> {
    launcher::save(&state.db, &state.data_dir, instance)
}

#[tauri::command]
pub fn delete_instance(state: S, id: String, delete_files: bool) -> Result<()> {
    let status = state
        .status
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if status.state != "idle" && status.instance_id == id {
        return Err(Error::msg("Ta instalacja jest właśnie uruchomiona"));
    }
    launcher::delete(&state.db, &state.data_dir, &id, delete_files)
}

#[tauri::command]
pub fn open_instance_folder(app: AppHandle, state: S, id: String, sub: String) -> Result<()> {
    let mut dir = launcher::get(&state.db, &id)?.dir(&state.data_dir)?;
    if ["mods", "logs"].contains(&sub.as_str()) {
        dir.push(sub);
    }
    std::fs::create_dir_all(&dir)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
pub async fn game_versions(state: S<'_>) -> Result<Vec<crate::minecraft::version::ManifestEntry>> {
    let settings = Settings::load(&state.db)?;
    let layout = launcher::layout(&settings.game_dir, &state.data_dir);
    let manifest = install::manifest(&state.http, &layout).await?;
    Ok(manifest
        .versions
        .into_iter()
        .filter(|v| v.kind == "release" || settings.show_snapshots)
        .collect())
}

#[tauri::command]
pub async fn loader_versions(state: S<'_>, loader: Loader, game: String) -> Result<Vec<String>> {
    loaders::versions(&state.http, loader, &game).await
}

#[tauri::command]
pub fn play(app: AppHandle, instance_id: String, offline: bool) -> Result<()> {
    run::start(app, instance_id, offline)
}

#[tauri::command]
pub fn stop_game(state: S) {
    run::cancel(&state)
}

#[tauri::command]
pub fn game_status(state: S) -> run::GameStatus {
    state
        .status
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

// ---- mods ----

fn game_dir(state: &AppState, id: &str) -> Result<PathBuf> {
    launcher::get(&state.db, id)?.dir(&state.data_dir)
}

#[tauri::command]
pub async fn list_mods(state: S<'_>, instance_id: String) -> Result<Vec<mods::ModFile>> {
    let inst = launcher::get(&state.db, &instance_id)?;
    let mut list = mods::list(&inst.dir(&state.data_dir)?)?;
    compat::check(&mut list, inst.loader, &inst.mc_version);
    Ok(list)
}

#[tauri::command]
pub async fn import_mods(state: S<'_>, instance_id: String, paths: Vec<PathBuf>) -> Result<usize> {
    mods::import(&game_dir(&state, &instance_id)?, &paths)
}

#[tauri::command]
pub fn set_mod_enabled(
    state: S,
    instance_id: String,
    file_name: String,
    enabled: bool,
) -> Result<()> {
    mods::set_enabled(&game_dir(&state, &instance_id)?, &file_name, enabled)
}

#[tauri::command]
pub fn remove_mod(state: S, instance_id: String, file_name: String) -> Result<()> {
    mods::remove(&game_dir(&state, &instance_id)?, &file_name)
}

#[tauri::command]
pub fn copy_mod(state: S, from_id: String, to_id: String, file_name: String) -> Result<()> {
    mods::copy_to(
        &game_dir(&state, &from_id)?,
        &game_dir(&state, &to_id)?,
        &file_name,
    )
}

#[tauri::command]
pub fn recommended_mods() -> &'static [modrinth::Recommendation] {
    modrinth::RECOMMENDED
}

#[tauri::command]
pub async fn install_recommended(
    state: S<'_>,
    instance_id: String,
    slug: String,
) -> Result<Vec<String>> {
    let inst = launcher::get(&state.db, &instance_id)?;
    modrinth::install(
        &state.http,
        &inst.dir(&state.data_dir)?,
        &slug,
        inst.loader,
        &inst.mc_version,
    )
    .await
}

// ---- performance ----

#[tauri::command]
pub fn memory_info() -> performance::Memory {
    performance::memory()
}

#[tauri::command]
pub fn jvm_profiles() -> &'static [performance::JvmProfile] {
    performance::JVM_PROFILES
}

#[tauri::command]
pub fn read_game_options(
    state: S,
    instance_id: String,
) -> Result<std::collections::BTreeMap<String, String>> {
    performance::read_options(&game_dir(&state, &instance_id)?)
}

#[tauri::command]
pub fn write_game_options(
    state: S,
    instance_id: String,
    options: performance::OptionsPatch,
) -> Result<()> {
    let dir = game_dir(&state, &instance_id)?;
    std::fs::create_dir_all(&dir)?;
    performance::write_options(&dir, &options)
}

#[tauri::command]
pub fn restore_game_options(state: S, instance_id: String) -> Result<()> {
    performance::restore_options(&game_dir(&state, &instance_id)?)
}

// ---- account ----

#[tauri::command]
pub fn account_info(state: S) -> Result<accounts::AccountInfo> {
    accounts::info(&state)
}

#[tauri::command]
pub async fn login_start(app: AppHandle, state: S<'_>) -> Result<microsoft::DeviceCode> {
    let code = microsoft::start(&state).await?;
    *state.login.lock().unwrap_or_else(|e| e.into_inner()) = Some(code.clone());
    if code.verification_uri.starts_with("https://") {
        let _ = app.opener().open_url(&code.verification_uri, None::<&str>);
    }
    Ok(code)
}

#[tauri::command]
pub async fn login_wait(state: S<'_>) -> Result<()> {
    let code = state.login.lock().unwrap_or_else(|e| e.into_inner()).take();
    let code = code.ok_or_else(|| Error::msg("Najpierw rozpocznij logowanie"))?;
    let cancel = tokio_util::sync::CancellationToken::new();
    *state.login_cancel.lock().unwrap_or_else(|e| e.into_inner()) = cancel.clone();
    tokio::select! {
        r = microsoft::complete(&state, code) => r,
        _ = cancel.cancelled() => Err(Error::Cancelled),
    }
}

#[tauri::command]
pub fn login_cancel(state: S) {
    state
        .login_cancel
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cancel();
}

#[tauri::command]
pub fn logout(state: S) -> Result<()> {
    store::clear(&state.data_dir)
}

// ---- content: config, youtube, discord ----

#[tauri::command]
pub fn launcher_config(state: S) -> Result<admin::LauncherConfig> {
    admin::current(&state)
}

#[tauri::command]
pub async fn refresh_config(state: S<'_>) -> Result<admin::LauncherConfig> {
    admin::refresh(&state).await
}

#[tauri::command]
pub async fn youtube_feed(state: S<'_>, force: bool) -> Result<youtube::Feed> {
    youtube::feed(&state, force).await
}

#[tauri::command]
pub fn open_video(app: AppHandle, id: String) -> Result<()> {
    app.opener()
        .open_url(youtube::watch_url(&id)?, None::<&str>)
        .map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
pub fn open_discord(app: AppHandle, state: S) -> Result<()> {
    let url = discord::validate(&admin::current(&state)?.discord_url)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| Error::msg(e.to_string()))
}

// ---- admin (every command below checks the session in the backend) ----

#[tauri::command]
pub fn admin_status(state: S) -> serde_json::Value {
    serde_json::json!({
        "available": admin::public_key().is_some(),
        "loggedIn": admin::is_admin(&state),
    })
}

#[tauri::command]
pub fn admin_login(state: S, key_file: PathBuf) -> Result<()> {
    admin::login(&state, &key_file)
}

#[tauri::command]
pub fn admin_logout(state: S) {
    admin::logout(&state)
}

#[tauri::command]
pub fn admin_publish(state: S, config: admin::LauncherConfig, export_to: PathBuf) -> Result<()> {
    admin::publish(&state, config, &export_to)
}

#[tauri::command]
pub fn admin_set_youtube_key(state: S, key: String) -> Result<()> {
    admin::require(&state)?;
    let key = key.trim();
    if !key.is_empty() && !(20..=100).contains(&key.len()) {
        return Err(Error::msg("To nie wygląda na klucz API"));
    }
    state.db.delete("youtube_cache")?;
    store::set_secret(youtube::KEY_NAME, key)
}

// ---- updates ----

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<updater::UpdateInfo> {
    updater::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle, state: S<'_>) -> Result<()> {
    updater::install(&app, &state).await
}

#[tauri::command]
pub fn cancel_update(state: S) {
    state
        .update_cancel
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cancel();
}
