mod app;
mod browser_auth;
mod diagnostics;
mod download_media;
mod downloads;
mod fetch;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod glibc_compat;
mod lifecycle;
mod methods;
mod offline;
mod server;
mod sink;
mod tidy;
mod tray;
mod tray_icon;
mod web;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;

use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

/// glibc keeps up to eight heaps per core and gives none of them back by itself. Two are plenty
/// for a player, and [`app`] hands the free memory back now and then.
fn frugal() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 256 * 1024);
    }
}

fn main() -> anyhow::Result<()> {
    frugal();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(("video", rest)) = args.split_first().map(|(a, r)| (a.as_str(), r)) {
        std::process::exit(player::video::run(rest))
    }
    diagnostics::install_panic_hook();
    let logs_dir = app::paths().data_dir.join("logs");
    let _diagnostics = diagnostics::Diagnostics::install(&logs_dir);
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .with(tracing_subscriber::fmt::layer().with_writer(|| diagnostics::Terminal))
        .with(diagnostics::CaptureLayer)
        .init();

    let path = duskytunes_protocol::socket_path();
    let lock = match acquire_or_show(&path)? {
        Some(lock) => lock,
        None => return Ok(()),
    };

    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
    let sink = Arc::new(sink::SocketSink::default());
    let web = web::Web::default();
    let js: Arc<dyn duskytunes_core::host::JsBridge> = Arc::new(web.clone());
    let login: Arc<dyn duskytunes_core::host::LoginFlow> = Arc::new(web);

    rt.block_on(async {
        let (quit_tx, mut quit_rx) = tokio::sync::mpsc::unbounded_channel();
        let lifecycle = lifecycle::Lifecycle::new(quit_tx.clone());

        let paths = app::paths();
        let data_dir = paths.data_dir.clone();
        let (state, events, media_rx, lt_rx) =
            app::build(paths, sink.clone(), js, login, &tokio::runtime::Handle::current())?;
        app::spawn_pumps(state.clone(), events, media_rx, lt_rx, sink.clone(), lifecycle.clone());

        // Optional Soloist event observer. Deliberately namespaced: no MPV state,
        // Spotify sign-in state, client or existing provider routing is changed.
        // Enable only for a manual integration test: DUSKYTUNES_SOLOIST_EVENTS=1.
        if std::env::var("DUSKYTUNES_SOLOIST_EVENTS").ok().as_deref() == Some("1") {
            let observer_state = state.clone();
            tokio::spawn(async move {
                let bridge = duskytunes_core::soloist::SoloistBridge::discover();
                loop {
                    if let Err(error) = bridge
                        .watch_stream(|event| observer_state.emit("soloist-event", event))
                        .await
                    {
                        tracing::debug!(%error, "Soloist event stream ended; reconnecting");
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                }
            });
        }
        tray::spawn(state.clone(), quit_tx.clone(), sink.clone());

        {
            let state = state.clone();
            tokio::spawn(async move {
                match state.spotify.restore().await {
                    Ok(true) => {
                        tracing::info!("spotify: restored a cached session");
                        let premium = state.spotify.premium();
                        state.emit(
                            "spotify-auth",
                            serde_json::json!({ "state": "restored", "premium": premium }),
                        );
                    }
                    Ok(false) => tracing::debug!("spotify: no cached session to restore"),
                    Err(e) => {
                        tracing::warn!("spotify: restore failed: {:#}", e);
                        if state.spotify.stored() {
                            state.emit(
                                "spotify-auth",
                                serde_json::json!({
                                    "state": "restore_failed",
                                    "message": format!("Spotify sign-in no longer works: {e:#}"),
                                }),
                            );
                        }
                    }
                }
            });
        }

        let downloads = downloads::Downloads::new(
            sink.clone(),
            state.soundcloud.clone(),
            data_dir,
            lifecycle.clone(),
            Some(state.clone()),
        )?;

        let server = server::Server::bind(&path, sink.clone(), lifecycle)?;
        let methods = Arc::new(methods::Methods {
            state: state.clone(),
            quit: quit_tx,
            downloads: downloads.clone(),
        });
        let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        tokio::select! {
            _ = server.run(methods) => {}
            _ = quit_rx.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
            _ = sigterm.recv() => {}
        }
        tokio::join!(downloads.shutdown(), state.shutdown_for_quit());
        Ok::<(), anyhow::Error>(())
    })?;

    drop(lock);
    if !server::socket_activated() {
        let _ = std::fs::remove_file(&path);
    }
    Ok(())
}

fn acquire_or_show(path: &Path) -> anyhow::Result<Option<std::fs::File>> {
    let dir = path.parent().expect("socket path has a parent");
    std::fs::create_dir_all(dir)?;
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    let lock_path = dir.join("duskytunesd.sock.lock");
    let file =
        std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock_path)?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        return Ok(Some(file));
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() != Some(libc::EWOULDBLOCK) {
        return Err(anyhow::anyhow!("locking {}: {err}", lock_path.display()));
    }
    match forward_show(path) {
        Ok(response) => println!("{response}"),
        Err(e) => eprintln!("duskytunesd already running; `show` request failed: {e}"),
    }
    Ok(None)
}

fn forward_show(path: &Path) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(b"{\"id\":1,\"method\":\"show\"}\n")?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(line.trim_end().to_string())
}
