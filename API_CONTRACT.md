# API Contract (shared contract between frontend and backend)

This file defines the JSON payload shape the frontend expects, so the Rust backend
and the frontend can be developed independently.

## `GET /get_data`

Returns the current set of satellites with their positions in 3D space (meters).
Serves the default file. The frontend itself uses the versioned routes below.
It iterates `Object.entries(positions)` and expects each entry to be
`[satelliteId, position]` where `position` is a 3-element number array
`[x, y, z]`.

### Response: `200 OK`, `Content-Type: application/json`

```json
{
  "PRN01": [ 1234567.89, -4567890.12, 8901234.56 ],
  "PRN02": [ 5012345.67,  2345678.90, -6789012.34 ],
  "PRN03": [ -890123.45,  5678901.23,  3456789.01 ]
}
```

- **Keys**: satellite identifier (RINEX PRN / SV id), e.g. `"PRN01"`.
- **Values**: `[x, y, z]` in **meters**, in ECEF (Earth-Centered Earth-Fixed)
  coordinates. Values must be JSON numbers (not strings).

### Errors

| Status | Meaning | Example body |
|--------|---------|--------------|
| `400`  | Missing RINEX file parameter | `{ "error": "missing 'file' query parameter" }` |
| `404`  | File not found on disk        | `{ "error": "file 'missing.22n' not found" }` |
| `422`  | File exists but could not be parsed | `{ "error": "parse error: ...", "file": "broken.22n" }` |
| `500`  | Internal server error          | `{ "error": "..." }` |

## `GET /api/v1/satellites/{file}`

The `{file}` segment is the URL-encoded name of a RINEX navigation file inside
the configured RINEX directory. It returns the same shape as `GET /get_data` for
that file.

```
GET /api/v1/satellites/gmez0380.21n
```

## `GET /api/v1/tracks/{file}`

The path of each satellite over 12 hours, about one orbit, for the same `{file}`
as above. Errors are the same too.

```json
{ "PRN01": [ [1234567.89, -4567890.12, 8901234.56], ... ], "PRN02": [ ... ] }
```

- **Keys**: the same satellites as in `GET /api/v1/satellites/{file}`.
- **Values**: 145 positions, 5 minutes apart, oldest first, each `[x, y, z]` in
  ECEF meters. The middle one (index 72) equals the satellite's position in
  `GET /api/v1/satellites/{file}`; the others reach 6 hours back and ahead.
- Each path is calculated from a single ephemeris, so it gets less accurate
  towards its ends.

## `GET /api/v1/files`

Lists the files in the configured RINEX directory, sorted by name, for the
frontend's file picker. Hidden files and folders are left out. A listed file may
still fail to parse (`422`). `default` is the file that `/get_data` serves; it is
not guaranteed to be in `files`.

```json
{ "default": "gmez0380.21n", "files": ["gmez0380.21n", "vndp0120.21n"] }
```

## Notes for implementation
- Keep `/get_data` output stable — it must remain the `{id: [x,y,z]}` map so the
  existing frontend works unchanged.
- The default RINEX directory is configurable via an environment variable
  (Rust: `RINEX_DIR`).
- `c` = 2.99792458e8 m/s, `GM` = 3.986005e14 m³/s², `omegae_dot` = 7.2921151467e-5 rad/s.
