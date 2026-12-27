# GPS satellite positions

Shows where the GPS satellites were: on a flat map, or in 3D around a globe you
can rotate and zoom. Positions are calculated from RINEX navigation files, the
standard format GPS receivers use to record the orbit data that satellites broadcast.

```
RINEX file  ->  Rust backend  ->  JSON over HTTP  ->  Leaflet / Three.js frontend
```

- **[backend/](backend/README.md)** reads a RINEX file, calculates each
  satellite's position and serves the results.
- **[frontend/](frontend/README.md)** draws the map, the globe and the labelled
  satellites in the browser.
- **[API_CONTRACT.md](API_CONTRACT.md)** describes the API between them.
- **[possat3d/rinex_files/](possat3d/rinex_files)** holds the sample data: six
  files from 2018 and 2021.

## Run it

You need [Rust](https://rustup.rs/) and [Node.js](https://nodejs.org/) 18, 20 or
22+. On Windows, Rust also needs the Visual Studio C++ build tools.

Start the backend:

```bash
cd backend
cargo run
```

In a second terminal, start the frontend:

```bash
cd frontend
npm install
npm run dev
```

Then open <http://localhost:5173>. The page starts with the flat map; the **2D**
and **3D** buttons switch between it and the globe. Drag to move the map or rotate
the globe, and scroll to zoom. The map's background comes from OpenStreetMap, so
it needs an internet connection. If the page can't load the satellites, check that
the backend is running on port 8080, then press **Try again**.

## Use another file

Pick a file from the list in the top-left corner of the page. It shows everything
in `possat3d/rinex_files/`, starting with `gmez0380.21n`.

You can add your own files to that folder, then reload the page. They
must be unpacked navigation files in RINEX 2 or RINEX 3 format. Only GPS
satellites are shown: other systems in a RINEX 3 file, such as GLONASS, are
skipped.

## What the picture shows

- All satellites are shown at one moment: the latest reference time in the file.
  It is a snapshot, not live tracking.
- On the flat map, each dot is the point on the ground directly below a satellite.
  Point at a dot, or tap it, to see its latitude, longitude and altitude.
- That also draws the satellite's path over the ground: a solid line for the 6
  hours before the snapshot, a dashed line for the 6 hours after. **All tracks**
  shows every path. Paths are approximate towards their ends.
- On the globe, the Earth and the orbits are to scale. The satellites are drawn
  far larger than they are, so that you can see them.
- The globe's spin is only for show. The Earth and the satellites turn together, so each
  satellite stays above the right place on the map.
- Labels such as `PRN05` are the satellites' GPS identification numbers.

## Test

```bash
cd backend
cargo test
```

The tests compare the calculated positions for every sample file with those from
a separate Python implementation. The frontend has no automated tests.

## Credits

The flat map is © [OpenStreetMap](https://www.openstreetmap.org/copyright)
contributors. The globe's Earth map is by Stéphane Agullo, licensed under CC BY
4.0. See the
[frontend README](frontend/README.md#credits) for details.
