# GPS Satellites — Decoupled Frontend

A standalone Three.js frontend that renders GPS satellite positions in a 3D
scene. It is **decoupled from the Flask app** and talks to the (Rust) backend
over HTTP via the shared [`API_CONTRACT.md`](../API_CONTRACT.md).

The scene shows an Earth model plus one satellite per entry returned by the
`/get_data` endpoint. The backend returns an object keyed by satellite id with
an `[x, y, z]` ECEF position (meters):

```json
{ "PRN01": [1234567.89, -4567890.12, 8901234.56], "PRN02": [5012345.67, 2345678.9, -6789012.34] }
```

Stack: vanilla JS + [Three.js](https://threejs.org/) + [jQuery (optional)](https://jquery.com/)
bundled with [Vite](https://vitejs.dev/). No Flask, Jinja, or `url_for`
anywhere in this project.

## Requirements

- Node.js 18+ (only needed to build/run — see env var to point at the backend)

## Setup

```bash
npm install
```

## Run (development)

```bash
npm run dev
```

This starts the Vite dev server (default `http://localhost:5173`).

## Build (production)

```bash
npm run build
```

Emits static assets to `dist/`.

## Point at the backend

Two environment variables configure the backend connection. They are read at
build time by Vite (`import.meta.env`).

| Variable               | Default                     | Purpose                                   |
| ---------------------- | --------------------------- | ----------------------------------------- |
| `VITE_API_BASE_URL`    | `http://localhost:8080`     | Backend origin (the Rust backend port).   |
| `VITE_API_ENDPOINT`    | `/get_data`                 | Endpoint returning the `{ id: [x,y,z] }` map. |

### Development

```bash
# Vite dev server: set env vars for the dev server process
$env:VITE_API_BASE_URL = "http://localhost:8080"
npm run dev
```

### Production build

```bash
# Vite injects the values into the built bundle at build time
$env:VITE_API_BASE_URL = "https://api.example.com"
$env:VITE_API_ENDPOINT = "/api/v1/satellites/gmez0380.21n"
npm run build
```

> The default `VITE_API_BASE_URL` (`http://localhost:8080`) is the Rust backend
> port. Adjust it to wherever your backend is running.

## Project layout

```
frontend/
├── index.html          # Mounts the #info panel; loads the built bundle
├── main.js             # Three.js scene: Earth, satellites, OrbitControls, render loop
├── api.js              # fetch({ id: [x, y, z] }) from the backend
├── vite.config.js      # Vite build config
├── package.json        # Dependencies + build scripts
├── styles/
│   └── main.css
├── static/
│   └── 3d_models/      # satLite.glb, earthLite.glb
└── README.md
```

## API contract

The backend must expose `GET /get_data` (configurable via `VITE_API_ENDPOINT`)
and return the `{ id: [x, y, z] }` object documented in
[`../API_CONTRACT.md`](../API_CONTRACT.md).
