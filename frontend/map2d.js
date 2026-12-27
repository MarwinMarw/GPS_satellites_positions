// map2d.js
// Flat OpenStreetMap view: a dot at the point on the ground directly below each
// satellite, and the path that point follows.

import L from 'leaflet';
import 'leaflet/dist/leaflet.css';

import { ecefToGeodetic, splitAtAntimeridian } from './geo.js';

const TILES = 'https://tile.openstreetmap.org/{z}/{x}/{y}.png';
const ATTRIBUTION =
  '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors';

// Web Mercator maps end here, short of the poles.
const MAX_LATITUDE = 85.0511;
// GPS satellites stay below about 56° of latitude.
const VISIBLE_LATITUDE = 60;
// Keeps the file picker off the northernmost satellites.
const TOP_MARGIN = 70;
// Room for the labels of satellites near 180°.
const SIDE_MARGIN = 22;
const GRID_STEP = 30;
// On a narrower world the labels would cover each other.
const MIN_WORLD_WIDTH_FOR_LABELS = 800;

const WORLD = L.latLngBounds([-MAX_LATITUDE, -180], [MAX_LATITUDE, 180]);
const START_VIEW = L.latLngBounds([-VISIBLE_LATITUDE, -180], [VISIBLE_LATITUDE, 180]);

const TRACK_STYLE = {
  color: '#7a1fa2',
  weight: 1.5,
  opacity: 0.45,
  interactive: false,
  smoothFactor: 0 // simplifying the line gives it visible corners
};
const SELECTED_TRACK_STYLE = { ...TRACK_STYLE, color: '#c2185b', weight: 3, opacity: 1 };

const container = document.getElementById('map');

let map;
let satelliteLayer;
let trackLayer;
let info; // coordinates of the selected satellite
let satellites = new Map(); // name -> { marker, geodetic }
let tracks = new Map(); // name -> { past, future }, as lists of polyline parts
let selected = null;
let showAllTracks = false;

function formatDegrees(value, positive, negative, digits) {
  const rounded = Number(Math.abs(value).toFixed(digits));
  const letter = rounded === 0 ? '' : ` ${value > 0 ? positive : negative}`;
  return `${rounded.toFixed(digits)}°${letter}`;
}

function formatLatitude(value, digits = 0) {
  return formatDegrees(value, 'N', 'S', digits);
}

function formatLongitude(value, digits = 0) {
  return formatDegrees(value, 'E', 'W', digits);
}

function describe(name, { latitude, longitude, height }) {
  const element = document.createElement('div');
  const title = document.createElement('strong');
  title.textContent = name;
  element.append(title);
  [
    `Latitude ${formatLatitude(latitude, 2)}`,
    `Longitude ${formatLongitude(longitude, 2)}`,
    `Altitude ${Math.round(height / 1000).toLocaleString('en')} km`
  ].forEach((line) => {
    const row = document.createElement('div');
    row.textContent = line;
    element.append(row);
  });
  return element;
}

function drawTracks() {
  trackLayer.clearLayers();
  const draw = (name, style) => {
    const track = tracks.get(name);
    if (track === undefined) return;
    L.polyline(track.past, style).addTo(trackLayer);
    L.polyline(track.future, { ...style, dashArray: '6 6' }).addTo(trackLayer);
  };
  if (showAllTracks) {
    tracks.forEach((_, name) => {
      if (name !== selected) draw(name, TRACK_STYLE);
    });
  }
  // Last, so that it is on top.
  if (selected !== null) draw(selected, SELECTED_TRACK_STYLE);
}

function select(name) {
  if (name === selected) return;
  satellites.get(selected)?.marker.getElement().classList.remove('selected');
  selected = name;

  const satellite = satellites.get(name);
  if (satellite === undefined) {
    info.remove();
  } else {
    satellite.marker.getElement().classList.add('selected');
    info
      .setLatLng(satellite.marker.getLatLng())
      .setContent(describe(name, satellite.geodetic))
      .addTo(map);
  }
  drawTracks();
}

// Lines every 30°, with labels that stay at the edges of the view.
function addGrid() {
  const style = { color: '#1f2933', weight: 1, opacity: 0.25, interactive: false };
  const labels = [];
  const addLine = (from, to, text, className, place) => {
    L.polyline([from, to], style).addTo(map);
    if (text === null) return;
    const icon = L.divIcon({ className: `grid-label ${className}`, html: text, iconSize: null });
    const marker = L.marker(from, { icon, interactive: false, keyboard: false, pane: 'grid' });
    labels.push({ marker: marker.addTo(map), place });
  };

  // Above the lines, below the satellites.
  map.createPane('grid').style.zIndex = 450;
  for (let latitude = -60; latitude <= 60; latitude += GRID_STEP) {
    addLine([latitude, -180], [latitude, 180], formatLatitude(latitude), 'latitude', (corner) => [
      latitude,
      Math.max(corner.lng, -180)
    ]);
  }
  for (let longitude = -180; longitude <= 180; longitude += GRID_STEP) {
    addLine(
      [-MAX_LATITUDE, longitude],
      [MAX_LATITUDE, longitude],
      // At the map's edges it would run into the latitudes.
      Math.abs(longitude) === 180 ? null : formatLongitude(longitude),
      longitude % (2 * GRID_STEP) === 0 ? 'longitude' : 'longitude minor',
      (corner) => [Math.max(corner.lat, -MAX_LATITUDE), longitude]
    );
  }

  const placeLabels = () => {
    // Leaves room for the attribution at the bottom.
    const corner = map.containerPointToLatLng([0, map.getSize().y - 20]);
    labels.forEach(({ marker, place }) => marker.setLatLng(place(corner)));
  };
  map.on('move zoomend resize', placeLabels);
  placeLabels();
}

function updateLabelVisibility() {
  const worldWidth = map.options.crs.scale(map.getZoom());
  container.classList.toggle('compact', worldWidth < MIN_WORLD_WIDTH_FOR_LABELS);
}

// Zoom out no further than the whole start view.
function fitWorld() {
  const wasZoomedOut = map.getZoom() <= map.getMinZoom() + 0.01;
  map.setMinZoom(0); // getBoundsZoom() doesn't go below the current minimum
  map.setMinZoom(map.getBoundsZoom(START_VIEW, false, L.point(2 * SIDE_MARGIN, TOP_MARGIN)));
  if (wasZoomedOut) showWorld();
}

function showWorld() {
  map.fitBounds(START_VIEW, {
    paddingTopLeft: [SIDE_MARGIN, TOP_MARGIN],
    paddingBottomRight: [SIDE_MARGIN, 0],
    animate: false
  });
}

export function initMap() {
  map = L.map(container, {
    zoomControl: false,
    zoomSnap: 0, // lets the world fill the window exactly
    maxBounds: WORLD,
    maxBoundsViscosity: 1
  });
  L.control.zoom({ position: 'bottomright' }).addTo(map);
  // One copy of the world: the satellites are only drawn on one.
  L.tileLayer(TILES, {
    attribution: ATTRIBUTION,
    maxZoom: 19,
    noWrap: true,
    bounds: WORLD
  }).addTo(map);

  showWorld();
  map.setMinZoom(map.getZoom());
  addGrid();
  trackLayer = L.layerGroup().addTo(map);
  satelliteLayer = L.layerGroup().addTo(map);
  // 'auto' opens it towards the middle of the map, so the edge can't cut it off.
  info = L.tooltip({ direction: 'auto', offset: [8, 0], opacity: 1, className: 'satellite-info' });

  map.on('resize', fitWorld);
  map.on('zoomend', updateLabelVisibility);
  updateLabelVisibility();
  map.on('click', () => select(null));
  map.on('keydown', ({ originalEvent }) => {
    if (originalEvent.key === 'Escape') select(null);
  });
}

// positions: { "PRN01": [x, y, z], ... } in ECEF meters. Drops the old tracks.
export function setSatellites(positions) {
  select(null);
  satelliteLayer.clearLayers();
  satellites = new Map();
  setTracks({});

  Object.entries(positions).forEach(([name, position]) => {
    const geodetic = ecefToGeodetic(position);
    const label = document.createElement('span');
    label.textContent = name;
    const icon = L.divIcon({ className: 'satellite-dot', html: label, iconSize: [12, 12] });
    const marker = L.marker([geodetic.latitude, geodetic.longitude], { icon, riseOnHover: true });
    marker.on('mouseover click', () => select(name));
    marker.on('keypress', ({ originalEvent }) => {
      if (originalEvent.key === 'Enter') select(name);
    });
    marker.addTo(satelliteLayer);
    satellites.set(name, { marker, geodetic });
  });
}

// positions: { "PRN01": [[x, y, z], ...], ... }, oldest first. The middle point
// is the satellite's own position.
export function setTracks(positions) {
  tracks = new Map(
    Object.entries(positions).map(([name, track]) => {
      const points = track.map((position) => {
        const { latitude, longitude } = ecefToGeodetic(position);
        return [latitude, longitude];
      });
      const now = Math.floor(points.length / 2);
      return [
        name,
        {
          past: splitAtAntimeridian(points.slice(0, now + 1)),
          future: splitAtAntimeridian(points.slice(now))
        }
      ];
    })
  );
  drawTracks();
}

export function setShowAllTracks(show) {
  showAllTracks = show;
  drawTracks();
}

export function showMap() {
  container.hidden = false;
  // Leaflet can't notice size changes while its container is hidden.
  map.invalidateSize({ pan: false });
}

export function hideMap() {
  container.hidden = true;
}
