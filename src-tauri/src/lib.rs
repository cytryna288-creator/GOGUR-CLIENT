pub mod accounts;
pub mod admin;
mod commands;
pub mod database;
pub mod discord;
pub mod downloads;
pub mod error;
pub mod launcher;
pub mod minecraft;
pub mod mods;
pub mod paths;
pub mod performance;
pub mod settings;
pub mod updater;
pub mod youtube;

use std::{path::PathBuf, sync::Mutex};
use tauri::Manager;
use tokio_util::sync::CancellationToken;

pub struct AppState {
    pub data_dir: PathBuf,
    pub db: database::Db,
    pub http: reqwest::Client,
    pub status: Mutex<launcher::run::GameStatus>,
    pub cancel: Mutex<CancellationToken>,
    pub update_cancel: Mutex<CancellationToken>,
    pub login: Mutex<Option<accounts::microsoft::DeviceCode>>,
    pub login_cancel: Mutex<CancellationToken>,
    pub admin: Mutex<Option<ed25519_dalek::SigningKey>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> error::Result<Self> {
        Ok(AppState {
            db: database::Db::open(&data_dir.join("launcher.db"))?,
            http: downloads::client()?,
            data_dir,
            status: Default::default(),
            cancel: Default::default(),
            update_cancel: Default::default(),
            login: Default::default(),
            login_cancel: Default::default(),
            admin: Default::default(),
        })
    }
}

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            app.manage(AppState::new(data)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::app_info,
            commands::clear_cache,
            commands::list_instances,
            commands::save_instance,
            commands::delete_instance,
            commands::open_instance_folder,
            commands::game_versions,
            commands::loader_versions,
            commands::play,
            commands::stop_game,
            commands::game_status,
            commands::list_mods,
            commands::import_mods,
            commands::set_mod_enabled,
            commands::remove_mod,
            commands::copy_mod,
            commands::recommended_mods,
            commands::install_recommended,
            commands::memory_info,
            commands::jvm_profiles,
            commands::read_game_options,
            commands::write_game_options,
            commands::restore_game_options,
            commands::account_info,
            commands::login_start,
            commands::login_wait,
            commands::login_cancel,
            commands::logout,
            commands::launcher_config,
            commands::refresh_config,
            commands::youtube_feed,
            commands::open_video,
            commands::open_discord,
            commands::admin_status,
            commands::admin_login,
            commands::admin_logout,
            commands::admin_publish,
            commands::admin_set_youtube_key,
            commands::check_update,
            commands::install_update,
            commands::cancel_update,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Voxel Launcher: {e}");
        std::process::exit(1);
    }
}
