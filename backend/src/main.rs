use std::{env, path::PathBuf};

use backend::api::{router, AppState};
use tracing_subscriber::EnvFilter;

const DEFAULT_ADDR: &str = "127.0.0.1:8080";
const DEFAULT_RINEX_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../possat3d/rinex_files");

#[tokio::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let rinex_dir =
        env::var_os("RINEX_DIR").map_or_else(|| DEFAULT_RINEX_DIR.into(), PathBuf::from);
    let addr = env::var("BIND_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_string());

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(
        "listening on http://{}, serving RINEX files from {}",
        listener.local_addr()?,
        rinex_dir.display()
    );
    axum::serve(listener, router(AppState { rinex_dir })).await
}
