//! Tests against the real Mojang / Fabric / Forge / NeoForge servers. They download
//! hundreds of megabytes, so they only run on request:
//!   cargo test --test online -- --ignored --nocapture
use tokio_util::sync::CancellationToken;
use voxel_launcher_lib::{
    downloads,
    launcher::layout,
    minecraft::{
        install, java, launch,
        loaders::{self, Loader},
        version::Os,
    },
};

async fn check(loader: Loader, game: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let client = downloads::client().unwrap();
    let layout = layout("", tmp.path());
    let cancel = CancellationToken::new();
    let game_dir = tmp.path().join("game");
    let silent = |_: &str, _: usize, _: usize| {};

    let vanilla = install::load_version(&client, &layout, game).await.unwrap();
    let component = vanilla.java_version.as_ref().unwrap().component.clone();
    let java = java::ensure(&client, &layout.runtimes(), &component, &cancel, &|_, _| {})
        .await
        .unwrap();
    let id = match loader {
        Loader::Vanilla => game.to_string(),
        _ => {
            let version = loaders::versions(&client, loader, game)
                .await
                .unwrap()
                .remove(0);
            println!("{} {version}", loader.name());
            if matches!(loader, Loader::Forge | Loader::Neoforge) {
                install::install_files(&client, &layout, &vanilla, &game_dir, &cancel, &silent)
                    .await
                    .unwrap();
                loaders::install_with_installer(
                    &client, &layout, loader, game, &version, &java, &cancel,
                )
                .await
                .unwrap()
            } else {
                loaders::install_meta_profile(&client, &layout, loader, game, &version)
                    .await
                    .unwrap()
            }
        }
    };
    let v = install::load_version(&client, &layout, &id).await.unwrap();
    install::install_files(&client, &layout, &v, &game_dir, &cancel, &silent)
        .await
        .unwrap();

    let session = launch::Session {
        name: "Test".into(),
        uuid: "0".repeat(32),
        access_token: "0".into(),
        user_type: "legacy",
        xuid: String::new(),
        client_id: String::new(),
    };
    let opts = launch::LaunchOptions {
        game_dir: &game_dir,
        ram_mb: 1024,
        extra_jvm: vec![],
    };
    let args = launch::build_args(&v, &layout, &session, &opts, Os::current()).unwrap();
    assert!(
        !args.iter().any(|a| a.contains("${")),
        "unresolved placeholder: {args:?}"
    );
    start_game(&java, &args, &game_dir);
}

/// Start the game and wait for "Setting user", which is printed by Minecraft itself,
/// i.e. after Java, the classpath and the mod loader have all worked.
fn start_game(java: &std::path::Path, args: &[String], dir: &std::path::Path) {
    use std::io::{BufRead, BufReader};
    std::fs::create_dir_all(dir).unwrap();
    let mut child = std::process::Command::new(java)
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).into_owned();
            println!("{line}");
            if line.contains("Setting user") {
                let _ = tx.send(());
            }
        }
    });
    let started = rx.recv_timeout(std::time::Duration::from_secs(240)).is_ok();
    let _ = child.kill();
    let _ = child.wait();
    assert!(started, "the game did not start");
}

const GAME: &str = "1.21.1";

#[tokio::test]
#[ignore]
async fn vanilla() {
    check(Loader::Vanilla, GAME).await
}
#[tokio::test]
#[ignore]
async fn fabric() {
    check(Loader::Fabric, GAME).await
}
#[tokio::test]
#[ignore]
async fn quilt() {
    check(Loader::Quilt, GAME).await
}
#[tokio::test]
#[ignore]
async fn forge() {
    check(Loader::Forge, GAME).await
}
#[tokio::test]
#[ignore]
async fn neoforge() {
    check(Loader::Neoforge, GAME).await
}
