# API Contract (shared contract between frontend and backend)

This file defines the JSON payload shape the frontend expects, so the Rust backend
and the (as-of-yet undefined) frontend can be developed independently.

## `GET /get_data`

Returns the current set of satellites with their positions in 3D space (meters).
The frontend (`rinex_get.js`) iterates `Object.entries(results)` and expects
each entry to be `[satelliteId, position]` where `position` is a 3-element
number array `[x, y, z]`.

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

Rust-only extension (not used by the current frontend). The `{file}` segment is
the RINEX navigation filename inside the configured RINEX directory. It returns
the same shape as `GET /get_data` for a specific file, allowing the frontend to
select which RINEX file to visualize instead of using a hardcoded one.

```
GET /api/v1/satellites/gmez0380.21n
```

## Notes for implementation
- Keep `/get_data` output stable — it must remain the `{id: [x,y,z]}` map so the
  existing frontend works unchanged.
- The default RINEX directory is configurable via an environment variable
  (Rust: `RINEX_DIR`).
- `c` = 2.99792458e8 m/s, `GM` = 3.986005e14 m³/s², `omegae_dot` = 7.2921151467e-5 rad/s
  (ported constants from the old Python parser).
