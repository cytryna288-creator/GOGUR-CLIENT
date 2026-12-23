//! Install everything an installation needs, then start the game and follow it.
use crate::{
    accounts,
    error::{Error, Result},
    launcher::{self, Instance},
    minecraft::{
        install, java, launch,
        loaders::{self, Loader},
        version::Os,
    },
    performance,
    settings::Settings,
    AppState,
};
use serde::Serialize;
use std::{
    process::Stdio,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio_util::sync::CancellationToken;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    /// idle | preparing | running
    pub state: &'static str,
    pub instance_id: String,
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub error: Option<String>,
}

impl Default for GameStatus {
    fn default() -> Self {
        GameStatus {
            state: "idle",
            instance_id: String::new(),
            stage: String::new(),
            done: 0,
            total: 0,
            error: None,
        }
    }
}

fn publish(app: &AppHandle, status: GameStatus) {
    let state = app.state::<AppState>();
    *state.status.lock().unwrap_or_else(|e| e.into_inner()) = status.clone();
    let _ = app.emit("game-status", status);
}

/// Start in the background; progress and errors arrive as `game-status` events.
pub fn start(app: AppHandle, instance_id: String, offline: bool) -> Result<()> {
    let state = app.state::<AppState>();
    let inst = launcher::get(&state.db, &instance_id)?;
    let cancel = CancellationToken::new();
    {
        // One game at a time, checked and reserved under the same lock.
        let mut status = state.status.lock().unwrap_or_else(|e| e.into_inner());
        if status.state != "idle" {
            return Err(Error::msg("Gra jest już uruchamiana lub działa"));
        }
        status.state = "preparing";
        status.instance_id = instance_id.clone();
        status.error = None;
        *state.cancel.lock().unwrap_or_else(|e| e.into_inner()) = cancel.clone();
    }
    tauri::async_runtime::spawn(async move {
        let result = run(&app, inst, offline, cancel).await;
        let error = match result {
            Ok(()) | Err(Error::Cancelled) => None,
            Err(e) => Some(e.to_string()),
        };
        publish(
            &app,
            GameStatus {
                instance_id,
                error,
                ..Default::default()
            },
        );
    });
    Ok(())
}

pub fn cancel(state: &AppState) {
    state
        .cancel
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cancel();
}

async fn run(
    app: &AppHandle,
    mut inst: Instance,
    offline: bool,
    cancel: CancellationToken,
) -> Result<()> {
    let state = app.state::<AppState>();
    let settings = Settings::load(&state.db)?;
    let layout = launcher::layout(&settings.game_dir, &state.data_dir);
    let client = &state.http;
    let game_dir = inst.dir(&state.data_dir)?;
    std::fs::create_dir_all(&game_dir)?;

    let id = inst.id.clone();
    let report = |stage: &str, done: usize, total: usize| {
        // Keep the UI responsive: thousands of assets must not mean thousands of events.
        if done == total || done % 20 == 0 || total < 50 {
            publish(
                app,
                GameStatus {
                    state: "preparing",
                    instance_id: id.clone(),
                    stage: stage.into(),
                    done,
                    total,
                    error: None,
                },
            );
        }
    };

    report("account", 0, 0);
    let session = accounts::session(&state, offline, &settings.offline_name).await?;

    report("version", 0, 0);
    let vanilla = install::load_version(client, &layout, &inst.mc_version).await?;
    let component = vanilla
        .java_version
        .as_ref()
        .map_or("jre-legacy", |j| j.component.as_str());
    let java = if inst.java_path.is_empty() {
        java::ensure(client, &layout.runtimes(), component, &cancel, &|d, t| {
            report("java", d, t)
        })
        .await?
    } else {
        inst.java_path.clone().into()
    };

    let version_id = match inst.loader {
        Loader::Vanilla => inst.mc_version.clone(),
        Loader::Fabric | Loader::Quilt => {
            loaders::install_meta_profile(
                client,
                &layout,
                inst.loader,
                &inst.mc_version,
                &inst.loader_version,
            )
            .await?
        }
        Loader::Forge | Loader::Neoforge => {
            // The installer patches the vanilla client, so fetch it first.
            install::install_files(client, &layout, &vanilla, &game_dir, &cancel, &report).await?;
            report("loader", 0, 0);
            loaders::install_with_installer(
                client,
                &layout,
                inst.loader,
                &inst.mc_version,
                &inst.loader_version,
                &java,
                &cancel,
            )
            .await?
        }
    };
    let version = install::load_version(client, &layout, &version_id).await?;
    install::install_files(client, &layout, &version, &game_dir, &cancel, &report).await?;

    let mut extra = performance::parse_jvm_args(&settings.jvm_args)?;
    extra.extend(performance::parse_jvm_args(&inst.jvm_args)?);
    let options = launch::LaunchOptions {
        game_dir: &game_dir,
        ram_mb: inst.ram_mb.unwrap_or(settings.ram_mb),
        extra_jvm: extra,
    };
    let args = launch::build_args(&version, &layout, &session, &options, Os::current())?;

    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    report("starting", 0, 0);
    let mut cmd = tokio::process::Command::new(&java);
    cmd.args(&args)
        .current_dir(&game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        Error::msg(format!(
            "Nie można uruchomić Javy ({}): {e}",
            java.display()
        ))
    })?;

    // Game output goes to a log file, with the access token removed.
    let log_path = game_dir.join("logs").join("launcher-output.log");
    if let Some(p) = log_path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let file = tokio::fs::File::create(&log_path).await?;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(256);
    forward(
        child.stdout.take(),
        tx.clone(),
        session.access_token.clone(),
    );
    forward(child.stderr.take(), tx, session.access_token.clone());
    let writer = tauri::async_runtime::spawn(async move {
        let mut file = file;
        while let Some(line) = rx.recv().await {
            if file.write_all(line.as_bytes()).await.is_err()
                || file.write_all(b"\n").await.is_err()
            {
                break;
            }
        }
        let _ = file.flush().await;
    });

    inst.last_played = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs());
    state.db.put_instance(&inst.id, &inst)?;
    publish(
        app,
        GameStatus {
            state: "running",
            instance_id: inst.id.clone(),
            ..Default::default()
        },
    );

    let started = Instant::now();
    let status = tokio::select! {
        s = child.wait() => s?,
        _ = cancel.cancelled() => {
            child.kill().await?;
            return Err(Error::Cancelled);
        }
    };
    let _ = writer.await;
    if !status.success() {
        return Err(Error::msg(format!(
            "Gra zakończyła się błędem ({status}) po {} s. Log: {}",
            started.elapsed().as_secs(),
            log_path.display()
        )));
    }
    Ok(())
}

fn forward<R>(stream: Option<R>, tx: tokio::sync::mpsc::Sender<String>, secret: String)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    let Some(stream) = stream else { return };
    tauri::async_runtime::spawn(async move {
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        // Read bytes, not UTF-8 lines: Java on Windows may print in a local code page.
        while reader
            .read_until(b'\n', &mut buf)
            .await
            .is_ok_and(|n| n > 0)
        {
            let mut line = String::from_utf8_lossy(&buf).trim_end().to_string();
            if secret.len() > 8 {
                line = line.replace(&secret, "<token>");
            }
            buf.clear();
            if tx.send(line).await.is_err() {
                break;
            }
        }
    });
}
