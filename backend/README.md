# GPS satellites backend

Reads GPS records from RINEX 2.x and 3.x navigation files and serves satellite
positions as JSON.
Routes and payloads are specified in [`API_CONTRACT.md`](../API_CONTRACT.md).
There is also a `GET /health` probe.

```bash
cargo run     # http://localhost:8080
cargo test
```

| Variable    | Default                             | Purpose                     |
| ----------- | ----------------------------------- | --------------------------- |
| `RINEX_DIR` | `possat3d/rinex_files` in this repo | Directory with RINEX files  |
| `BIND_ADDR` | `127.0.0.1:8080`                    | Address and port to bind    |
| `RUST_LOG`  | `info`                              | Log filter                  |

All positions in a response are for the same instant: the latest ephemeris
reference time in the file. Each satellite is propagated to it from its own
latest ephemeris.

The expected positions in `tests/fixtures/` come from `tests/reference.py`, a
separate implementation. Rerun it after adding sample files.
