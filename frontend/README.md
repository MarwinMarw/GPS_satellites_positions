# GPS Satellites — Decoupled Frontend

A standalone Three.js frontend that renders GPS satellite positions in a 3D
scene. It talks to the [Rust backend](../backend/README.md)
over HTTP via the shared [`API_CONTRACT.md`](../API_CONTRACT.md).

The scene shows a textured Earth plus one satellite per entry in the selected
RINEX file. The backend returns an object keyed by satellite id with
an `[x, y, z]` ECEF position (meters):

```json
{ "PRN01": [1234567.89, -4567890.12, 8901234.56], "PRN02": [5012345.67, 2345678.9, -6789012.34] }
```

Stack: vanilla JS + [Three.js](https://threejs.org/) + [jQuery (optional)](https://jquery.com/)
bundled with [Vite](https://vitejs.dev/).

## Requirements

- Node.js 18, 20 or 22+ (only needed to build/run — see env var to point at the backend)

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

One environment variable configures the backend connection. It is read at
build time by Vite (`import.meta.env`).

| Variable               | Default                     | Purpose                                   |
| ---------------------- | --------------------------- | ----------------------------------------- |
| `VITE_API_BASE_URL`    | `http://localhost:8080`     | Backend origin (the Rust backend port).   |

### Development

```bash
# Vite dev server: set env vars for the dev server process
$env:VITE_API_BASE_URL = "http://localhost:8080"
npm run dev
```

### Production build

```bash
# Vite injects the value into the built bundle at build time
$env:VITE_API_BASE_URL = "https://api.example.com"
npm run build
```

> The default `VITE_API_BASE_URL` (`http://localhost:8080`) is the Rust backend
> port. Adjust it to wherever your backend is running.

## Project layout

```
frontend/
├── index.html          # File picker, error panel, map credit; loads the built bundle
├── main.js             # Three.js scene: Earth, satellites, OrbitControls, render loop
├── api.js              # Fetches file names and positions from the backend
├── vite.config.js      # Vite build config
├── package.json        # Dependencies + build scripts
├── styles/
│   └── main.css
├── public/             # Copied as is into the build
│   └── static/
│       ├── 3d_models/  # satLite.glb
│       └── textures/   # earth.jpg
└── README.md
```

## API contract

The frontend fills its file picker from `GET /api/v1/files` and loads the
selected file from `GET /api/v1/satellites/{file}`. Both are documented in
[`../API_CONTRACT.md`](../API_CONTRACT.md).

## Credits

The Earth map is from [EARTH](https://sketchfab.com/models/5ce4b1465c83432d9bb7e3c30232c02b)
by [Stéphane Agullo](https://sketchfab.com/sa3d), licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It was flipped vertically and resized.
