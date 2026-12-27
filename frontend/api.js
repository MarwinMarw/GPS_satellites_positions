// api.js
// Fetches RINEX file names and satellite positions from the backend, as
// documented in API_CONTRACT.md.
//
// The base URL is configurable via the VITE_API_BASE_URL environment variable
// and defaults to http://localhost:8080 (the Rust backend's port).

const DEFAULT_API_BASE_URL = 'http://localhost:8080';
const TIMEOUT_MS = 10000;

export function getApiBaseUrl() {
  // `import.meta.env` is provided by Vite. Fall back gracefully if absent.
  const configured =
    (typeof import.meta !== 'undefined' && import.meta.env &&
      import.meta.env.VITE_API_BASE_URL) ||
    DEFAULT_API_BASE_URL;

  return configured.replace(/\/$/, ''); // trim any trailing slash
}

async function getJson(path) {
  const response = await fetch(`${getApiBaseUrl()}${path}`, {
    cache: 'no-store',
    signal: AbortSignal.timeout(TIMEOUT_MS)
  });

  if (!response.ok) {
    // The backend explains its errors as { "error": "..." }.
    const body = await response.json().catch(() => null);
    throw new Error(
      body?.error ?? `The backend answered ${response.status} ${response.statusText}`
    );
  }
  return response.json();
}

// { default: "gmez0380.21n", files: ["gmez0380.21n", ...] }
export function fetchFiles() {
  return getJson('/api/v1/files');
}

// { "PRN01": [x, y, z], ... } in ECEF meters
export function fetchSatellitePositions(file) {
  return getJson(`/api/v1/satellites/${encodeURIComponent(file)}`);
}

// { "PRN01": [[x, y, z], ...], ... } in ECEF meters, oldest first
export function fetchSatelliteTracks(file) {
  return getJson(`/api/v1/tracks/${encodeURIComponent(file)}`);
}
