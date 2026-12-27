//! HTTP API. The routes and payloads are specified in `API_CONTRACT.md`.

use std::{collections::BTreeMap, fs, io, path::Path as FsPath, path::PathBuf};

use axum::{
    extract::{Path, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};

use crate::{
    orbit::{snapshot, tracks, Position},
    parser::{parse_rinex, Ephemeris, ParseError},
};

/// File served by `GET /get_data`.
pub const DEFAULT_FILE: &str = "gmez0380.21n";

#[derive(Debug, Clone)]
pub struct AppState {
    /// Directory that holds the RINEX navigation files.
    pub rinex_dir: PathBuf,
}

#[derive(Debug)]
enum ApiError {
    MissingFile,
    NotFound(String),
    Parse { file: String, source: ParseError },
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            Self::MissingFile => (
                StatusCode::BAD_REQUEST,
                json!({ "error": "missing 'file' parameter" }),
            ),
            Self::NotFound(file) => (
                StatusCode::NOT_FOUND,
                json!({ "error": format!("file '{file}' not found") }),
            ),
            Self::Parse { file, source } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "error": format!("parse error: {source}"), "file": file }),
            ),
            Self::Internal(details) => {
                // Details can include local paths: log them, don't send them.
                tracing::error!("{details}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "internal server error" }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

/// One value per satellite, keyed by its id, such as `PRN01`.
type BySatellite<T> = Json<BTreeMap<String, T>>;

pub fn router(state: AppState) -> Router {
    // The frontend is served from another origin. The data is public and
    // read-only, so any origin may read it.
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET]);

    Router::new()
        .route("/health", get(|| async { Json(json!({ "status": "ok" })) }))
        .route("/get_data", get(default_satellites))
        .route("/api/v1/files", get(files))
        .route("/api/v1/satellites", get(missing_file))
        .route("/api/v1/satellites/", get(missing_file))
        .route("/api/v1/satellites/:file", get(satellites_in_file))
        .route("/api/v1/tracks", get(missing_file))
        .route("/api/v1/tracks/", get(missing_file))
        .route("/api/v1/tracks/:file", get(tracks_in_file))
        .layer(cors)
        .with_state(state)
}

async fn default_satellites(
    State(state): State<AppState>,
) -> Result<BySatellite<Position>, ApiError> {
    compute(state, DEFAULT_FILE.to_string(), snapshot).await
}

async fn satellites_in_file(
    State(state): State<AppState>,
    Path(file): Path<String>,
) -> Result<BySatellite<Position>, ApiError> {
    compute(state, file, snapshot).await
}

async fn tracks_in_file(
    State(state): State<AppState>,
    Path(file): Path<String>,
) -> Result<BySatellite<Vec<Position>>, ApiError> {
    compute(state, file, tracks).await
}

async fn files(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    tokio::task::spawn_blocking(move || {
        let files = list_files(&state.rinex_dir).map_err(|e| {
            ApiError::Internal(format!("listing {}: {e}", state.rinex_dir.display()))
        })?;
        Ok(Json(json!({ "default": DEFAULT_FILE, "files": files })))
    })
    .await
    .map_err(|e| ApiError::Internal(format!("worker failed: {e}")))?
}

async fn missing_file() -> ApiError {
    ApiError::MissingFile
}

/// Read `file` and apply `calculate` to its ephemerides.
async fn compute<T: Send + 'static>(
    state: AppState,
    file: String,
    calculate: fn(&[Ephemeris]) -> BTreeMap<u32, T>,
) -> Result<BySatellite<T>, ApiError> {
    tokio::task::spawn_blocking(move || {
        let bytes = read_listed_file(&state.rinex_dir, &file)
            .map_err(|e| {
                ApiError::Internal(format!(
                    "reading '{file}' in {}: {e}",
                    state.rinex_dir.display()
                ))
            })?
            .ok_or_else(|| ApiError::NotFound(file.clone()))?;

        // Header comments may use any encoding; the data itself is ASCII.
        let ephemerides = parse_rinex(&String::from_utf8_lossy(&bytes))
            .map_err(|source| ApiError::Parse { file, source })?;
        let satellites = calculate(&ephemerides)
            .into_iter()
            .map(|(prn, value)| (format!("PRN{prn:02}"), value))
            .collect();
        Ok(Json(satellites))
    })
    .await
    .map_err(|e| ApiError::Internal(format!("worker failed: {e}")))?
}

/// Names of the files in `dir`, sorted. Hidden files are left out.
fn list_files(dir: &FsPath) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Ok(name) = entry.file_name().into_string() {
            if !name.starts_with('.') && entry.path().is_file() {
                names.push(name);
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Read a file only if `dir` lists exactly that name. The name comes from the
/// client, so it is never used to build a path: `..`, absolute paths and
/// Windows device names simply do not match.
fn read_listed_file(dir: &FsPath, name: &str) -> io::Result<Option<Vec<u8>>> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == name && entry.path().is_file() {
            return fs::read(entry.path()).map(Some);
        }
    }
    Ok(None)
}
