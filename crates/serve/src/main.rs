//! pgclient-serve [--port N] [--open]: PgClient in a browser tab, on this machine only.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pgclient_core::{APP_ID, Workspace};
use pgclient_serve::{Served, router};

const DEFAULT_PORT: u16 = 5480;

/// Kept between runs so a bookmarked address keeps working. Readable by this user only.
fn token(path: &Path) -> std::io::Result<String> {
    if let Ok(saved) = std::fs::read_to_string(path)
        && !saved.trim().is_empty()
    {
        return Ok(saved.trim().to_string());
    }
    std::fs::create_dir_all(path.parent().unwrap())?;
    let fresh = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(fresh.as_bytes())?;
    Ok(fresh)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut port = DEFAULT_PORT;
    let mut open = false;
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--port" => port = words.next().ok_or("--port needs a number")?.parse()?,
            "--open" => open = true,
            _ => return Err(format!("unknown argument {word}; use --port N or --open").into()),
        }
    }

    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    let saved = home
        .join("Library/Application Support")
        .join(APP_ID)
        .join("servers.json");
    let token = token(&home.join(".pgclient").join("serve-token"))?;
    let workspace = Workspace::for_user(&home, saved);
    let core = workspace.core.clone();

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let url = format!("http://127.0.0.1:{port}/?token={token}");
    println!("PgClient is at {url}");
    if open {
        let _ = std::process::Command::new("open").arg(&url).status();
    }

    axum::serve(
        listener,
        router(Arc::new(Served {
            workspace,
            token,
            port,
        })),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    // A port-forward this server started must not outlive it.
    core.stop_tunnels().await;
    Ok(())
}
