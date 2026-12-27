//! End-to-end tests: real sample files, through the router, to JSON.

use std::{collections::BTreeMap, fs, path::PathBuf};

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    response::Response,
};
use backend::api::{router, AppState, DEFAULT_FILE};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");

fn sample_dir() -> PathBuf {
    PathBuf::from(MANIFEST_DIR).join("../possat3d/rinex_files")
}

async fn request(rinex_dir: PathBuf, uri: &str) -> Response {
    let request = Request::get(uri)
        .header(header::ORIGIN, "http://localhost:5173")
        .body(Body::empty())
        .unwrap();
    router(AppState { rinex_dir })
        .oneshot(request)
        .await
        .unwrap()
}

async fn get(rinex_dir: PathBuf, uri: &str) -> (StatusCode, Value) {
    let response = request(rinex_dir, uri).await;
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

type Positions = BTreeMap<String, [f64; 3]>;

/// Expected positions come from `reference.py`, a separate implementation.
fn reference() -> BTreeMap<String, Positions> {
    serde_json::from_str(include_str!("fixtures/reference_positions.json")).unwrap()
}

#[tokio::test]
async fn positions_match_the_reference_for_every_sample_file() {
    let reference = reference();
    assert_eq!(reference.len(), 6);
    for (file, expected) in reference {
        let (status, body) = get(sample_dir(), &format!("/api/v1/satellites/{file}")).await;
        assert_eq!(status, StatusCode::OK, "{file}");
        let actual: Positions = serde_json::from_value(body).unwrap();
        assert!(
            actual.keys().eq(expected.keys()),
            "{file}: satellites differ"
        );
        for (id, want) in &expected {
            for (a, b) in actual[id].iter().zip(want) {
                assert!((a - b).abs() < 0.01, "{file} {id}: {a} != {b}");
            }
        }
    }
}

#[tokio::test]
async fn tracks_pass_through_the_satellite_positions() {
    for file in reference().into_keys() {
        let (_, body) = get(sample_dir(), &format!("/api/v1/satellites/{file}")).await;
        let positions: Positions = serde_json::from_value(body).unwrap();
        let (status, body) = get(sample_dir(), &format!("/api/v1/tracks/{file}")).await;
        assert_eq!(status, StatusCode::OK, "{file}");
        let tracks: BTreeMap<String, Vec<[f64; 3]>> = serde_json::from_value(body).unwrap();

        assert!(
            tracks.keys().eq(positions.keys()),
            "{file}: satellites differ"
        );
        for (id, track) in &tracks {
            assert_eq!(track.len(), 145, "{file} {id}");
            assert_eq!(track[72], positions[id], "{file} {id}");
            for pair in track.windows(2) {
                // GPS satellites move at 2 to 4 km/s relative to the ground.
                let distance = (0..3)
                    .map(|i| (pair[1][i] - pair[0][i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                assert!(
                    (500e3..1300e3).contains(&distance),
                    "{file} {id}: {distance} m in 5 minutes"
                );
            }
        }
    }
}

/// Rewrite a RINEX 2 GPS navigation file in the RINEX 3 layout.
fn to_rinex_3(text: &str) -> String {
    let (_, body) = text.split_once("END OF HEADER").unwrap();
    let mut out = format!(
        "{:<20}{:<20}{:<20}RINEX VERSION / TYPE\n{:60}END OF HEADER\n",
        "     3.04", "N: GNSS NAV DATA", "G: GPS", ""
    );
    let lines = body.lines().skip(1).filter(|line| !line.trim().is_empty());
    for (i, line) in lines.enumerate() {
        if i % 8 == 0 {
            let int = |start, end| line[start..end].trim().parse::<u32>().unwrap();
            out += &format!(
                "G{:02} {} {:02} {:02} {:02} {:02} 00{}\n",
                int(0, 2),
                2000 + int(2, 5),
                int(5, 8),
                int(8, 11),
                int(11, 14),
                int(14, 17),
                &line[22..]
            );
        } else {
            out += &format!(" {line}\n");
        }
    }
    out
}

#[tokio::test]
async fn rinex_3_gives_the_same_positions_as_rinex_2() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rinex_3");
    fs::create_dir_all(&dir).unwrap();
    for file in reference().into_keys() {
        let bytes = fs::read(sample_dir().join(&file)).unwrap();
        let converted = to_rinex_3(&String::from_utf8_lossy(&bytes));
        fs::write(dir.join(&file), converted).unwrap();

        let uri = format!("/api/v1/satellites/{file}");
        let (_, v2) = get(sample_dir(), &uri).await;
        let (status, v3) = get(dir.clone(), &uri).await;
        assert_eq!(status, StatusCode::OK, "{file}: {v3}");
        assert_eq!(v2, v3, "{file}");
    }
}

#[tokio::test]
async fn get_data_serves_the_default_file() {
    let (status, body) = get(sample_dir(), "/get_data").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_object().unwrap().len(), 32);
    let (_, named) = get(sample_dir(), &format!("/api/v1/satellites/{DEFAULT_FILE}")).await;
    assert_eq!(body, named);
}

#[tokio::test]
async fn files_lists_every_sample_file() {
    let (status, body) = get(sample_dir(), "/api/v1/files").await;
    assert_eq!(status, StatusCode::OK);
    let expected: Vec<String> = reference().into_keys().collect();
    assert_eq!(body, json!({ "default": DEFAULT_FILE, "files": expected }));
}

#[tokio::test]
async fn files_leaves_out_folders_and_hidden_files() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("listing");
    fs::create_dir_all(dir.join("folder")).unwrap();
    for name in ["b.21n", "a.21n", ".hidden"] {
        fs::write(dir.join(name), "").unwrap();
    }
    let (_, body) = get(dir, "/api/v1/files").await;
    assert_eq!(body["files"], json!(["a.21n", "b.21n"]));
}

#[tokio::test]
async fn other_origins_may_read_responses() {
    for uri in [
        "/get_data",
        "/api/v1/files",
        "/api/v1/satellites/missing.22n",
    ] {
        let response = request(sample_dir(), uri).await;
        assert_eq!(
            response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            "*",
            "{uri}"
        );
    }
}

#[tokio::test]
async fn missing_parameter_is_400() {
    for uri in [
        "/api/v1/satellites",
        "/api/v1/satellites/",
        "/api/v1/tracks",
        "/api/v1/tracks/",
    ] {
        let (status, body) = get(sample_dir(), uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body, json!({ "error": "missing 'file' parameter" }));
    }
}

#[tokio::test]
async fn unknown_file_is_404() {
    for route in ["satellites", "tracks"] {
        let (status, body) = get(sample_dir(), &format!("/api/v1/{route}/missing.22n")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "file 'missing.22n' not found" }));
    }
}

#[tokio::test]
async fn files_outside_the_directory_are_404() {
    // Encoded: ../../README.md with / and \, an absolute path, and a device name.
    assert!(sample_dir().join("../../README.md").is_file());
    let absolute = format!("{MANIFEST_DIR}/Cargo.toml")
        .replace('\\', "%5C")
        .replace('/', "%2F")
        .replace(':', "%3A")
        .replace(' ', "%20");
    for name in [
        "..%2F..%2FREADME.md",
        "..%5C..%5CREADME.md",
        "..",
        "NUL",
        &absolute,
    ] {
        let (status, _) = get(sample_dir(), &format!("/api/v1/satellites/{name}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{name}");
    }
}

#[tokio::test]
async fn unparseable_file_is_422() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("unparseable");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("broken.22n"), "not RINEX\n").unwrap();
    let (status, body) = get(dir, "/api/v1/satellites/broken.22n").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body,
        json!({ "error": "parse error: not a RINEX file", "file": "broken.22n" })
    );
}

#[tokio::test]
async fn unreadable_directory_is_500_without_details() {
    for uri in ["/get_data", "/api/v1/files"] {
        let (status, body) = get(sample_dir().join("does-not-exist"), uri).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal server error" }));
    }
}
