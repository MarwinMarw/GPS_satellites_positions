// api.js
// Fetches satellite positions from the backend and builds a
// { satelliteId: [x, y, z] } map (ECEF meters), as documented in API_CONTRACT.md.
//
// The base URL is configurable via the VITE_API_BASE_URL environment variable
// so the same build can point at the Flask app during development or the Rust
// backend in production. It defaults to http://localhost:8080 (the Rust port).

const DEFAULT_API_BASE_URL = 'http://localhost:8080';

export function getApiBaseUrl() {
  // `import.meta.env` is provided by Vite. Fall back gracefully if absent.
  const configured =
    (typeof import.meta !== 'undefined' && import.meta.env &&
      import.meta.env.VITE_API_BASE_URL) ||
    DEFAULT_API_BASE_URL;

  return configured.replace(/\/$/, ''); // trim any trailing slash
}

// Default endpoint documented in API_CONTRACT.md. Configurable via the
// VITE_API_ENDPOINT env var (e.g. "/api/v1/satellites/gmez0380.21n").
const DEFAULT_API_ENDPOINT = '/get_data';

export function getApiEndpoint() {
  const configured =
    (typeof import.meta !== 'undefined' && import.meta.env &&
      import.meta.env.VITE_API_ENDPOINT) ||
    DEFAULT_API_ENDPOINT;

  return configured;
}

export async function fetchSatellitePositions() {
  const baseUrl = getApiBaseUrl();
  const endpoint = getApiEndpoint();
  const url = `${baseUrl}${endpoint}`;

  const response = await fetch(url, { method: 'GET', cache: 'no-store' });

  if (!response.ok) {
    throw new Error(
      `Failed to fetch satellite data (${response.status} ${response.statusText}) from ${url}`
    );
  }

  const results = await response.json();
  return results; // { "PRN01": [x, y, z], ... }
}
