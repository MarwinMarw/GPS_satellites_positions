// main.js
// Loads satellite positions from the backend and shows them in one of two
// views: a flat map (map2d.js) or a globe (globe.js).

import {
  fetchFiles,
  fetchSatellitePositions,
  fetchSatelliteTracks,
  getApiBaseUrl
} from './api.js';
import { hideGlobe, initGlobe, setGlobeSatellites, showGlobe } from './globe.js';
import {
  hideMap,
  initMap,
  setSatellites,
  setShowAllTracks,
  setTracks,
  showMap
} from './map2d.js';

const fileSelect = document.getElementById('file');
const errorPanel = document.getElementById('error');
const viewButtons = document.querySelectorAll('#view button');
const allTracks = document.getElementById('all-tracks');

let view = '2d';
let globeReady = false;
let positions = {}; // what both views show
let shownFile = null; // the file `positions` came from; null while loading
let tracksFile = null; // the file whose tracks are loaded or on their way

function showError(title, err) {
  console.error(err);
  // fetch() reports an unreachable server as a TypeError.
  const unreachable = err instanceof TypeError || err.name === 'TimeoutError';
  document.getElementById('error-title').textContent = title;
  document.getElementById('error-details').textContent = unreachable
    ? `No response from ${getApiBaseUrl()}. Check that the backend is running.`
    : err.message;
  errorPanel.hidden = false;
}

function showPositions(newPositions) {
  positions = newPositions;
  setSatellites(positions);
  if (globeReady) setGlobeSatellites(positions);
}

async function loadFileList() {
  const { default: defaultFile, files } = await fetchFiles();
  if (files.length === 0) {
    throw new Error('The backend has no RINEX files.');
  }
  fileSelect.replaceChildren(...files.map((file) => new Option(file, file)));
  fileSelect.value = files.includes(defaultFile) ? defaultFile : files[0];
  fileSelect.disabled = false;
}

let latestLoad = 0;

// Show the satellites of the selected file.
async function load() {
  // Answers can arrive out of order. Only the latest request may draw.
  latestLoad += 1;
  const thisLoad = latestLoad;
  shownFile = null;
  tracksFile = null;
  errorPanel.hidden = true;

  try {
    if (fileSelect.options.length === 0) await loadFileList();
    const file = fileSelect.value;
    const newPositions = await fetchSatellitePositions(file);
    if (thisLoad !== latestLoad) return;
    showPositions(newPositions);
    shownFile = file;
  } catch (err) {
    if (thisLoad !== latestLoad) return;
    // Don't leave another file's satellites on screen.
    showPositions({});
    showError("Couldn't load satellite positions", err);
    return;
  }
  loadTracks();
}

// Only the map shows tracks, so they wait until it is on screen.
async function loadTracks() {
  if (view !== '2d' || shownFile === null || tracksFile === shownFile) return;
  const thisLoad = latestLoad;
  tracksFile = shownFile;
  errorPanel.hidden = true;

  try {
    const tracks = await fetchSatelliteTracks(shownFile);
    if (thisLoad === latestLoad) setTracks(tracks);
  } catch (err) {
    if (thisLoad !== latestLoad) return;
    tracksFile = null; // try again when asked, or when the map is next shown
    if (view === '2d') showError("Couldn't load satellite tracks", err);
  }
}

function setView(newView) {
  if (newView === view) return;
  // The new view goes first: if it can't start (no WebGL), the old one stays.
  if (newView === '3d') {
    if (!globeReady) {
      try {
        initGlobe();
      } catch (err) {
        showError("Couldn't start the 3D view", err);
        return;
      }
      globeReady = true;
      setGlobeSatellites(positions);
    }
    showGlobe();
    hideMap();
    // Missing tracks don't matter here.
    if (shownFile !== null) errorPanel.hidden = true;
  } else {
    showMap();
    hideGlobe();
  }

  view = newView;
  viewButtons.forEach((button) => {
    button.setAttribute('aria-pressed', String(button.dataset.view === view));
  });
  document.getElementById('all-tracks-option').hidden = view !== '2d';
  document.getElementById('credit').hidden = view !== '3d';
  loadTracks();
}

initMap();

document.getElementById('retry').addEventListener('click', () => {
  // With the satellites on screen, only something else can have failed.
  if (shownFile === null) {
    load();
  } else {
    errorPanel.hidden = true;
    loadTracks();
  }
});
fileSelect.addEventListener('change', load);
viewButtons.forEach((button) => {
  button.addEventListener('click', () => setView(button.dataset.view));
});
// Browsers can restore the checkbox after a reload.
setShowAllTracks(allTracks.checked);
allTracks.addEventListener('change', () => setShowAllTracks(allTracks.checked));

load();
