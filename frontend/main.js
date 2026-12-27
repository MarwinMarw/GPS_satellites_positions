// main.js
// Three.js viewer for GPS satellite positions.
//
// Shows an Earth globe plus one labelled satellite GLB per entry returned by the
// backend ({ "PRN01": [x, y, z], ... }). It depends on Three.js (npm), the loaders,
// OrbitControls, and the fetch helper in api.js.

import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { OBJLoader } from 'three/examples/jsm/loaders/OBJLoader.js';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { CSS2DObject, CSS2DRenderer } from 'three/examples/jsm/renderers/CSS2DRenderer.js';

import { fetchFiles, fetchSatellitePositions, getApiBaseUrl } from './api.js';

let renderer, labelRenderer, scene, camera;
// Holds the Earth and the satellites. ECEF positions are fixed to the rotating
// Earth, so everything has to turn together.
let earthFrame;
let t = 0;
let satellites = [];

const gltfLoader = new GLTFLoader();
const objLoader = new OBJLoader();

const METERS_PER_UNIT = 1000000;
const EARTH_RADIUS = 6371000 / METERS_PER_UNIT;
// GPS orbits reach about 27200 km from the Earth's centre; the rest is margin
// for the satellite models and labels.
const VIEW_RADIUS = 29;
// The model is a cube 2 units wide. Not to scale, or it would be invisible.
const SATELLITE_SCALE = 0.3;

// Vite serves public/ at the site root and copies it into the build, so these
// paths are relative to the document, not to this JS file.
const SATELLITE_MODEL = './static/3d_models/satLite.glb';
const EARTH_MAP = './static/textures/earth.jpg';

// ECEF has the north pole on +Z, Three.js has up on +Y.
function ecefToScene([x, y, z]) {
  return new THREE.Vector3(x, z, -y).divideScalar(METERS_PER_UNIT);
}

// Loaded once; every satellite is a copy that shares its geometry.
const satelliteModel = gltfLoader.loadAsync(SATELLITE_MODEL);

class Satellite {
  constructor(parent, name, position) {
    this.parent = parent;
    this.model = null;
    this.removed = false;

    const element = document.createElement('div');
    element.className = 'satellite-label';
    element.textContent = name;
    this.label = new CSS2DObject(element);
    this.label.position.copy(ecefToScene(position));
    this.label.center.set(0.5, -0.5); // just below the satellite
    parent.add(this.label);

    satelliteModel.then((object) => {
      if (this.removed) return;
      this.model = object.scene.clone();
      this.model.scale.setScalar(SATELLITE_SCALE);
      this.model.rotateZ(1.5);
      this.model.position.copy(ecefToScene(position));
      parent.add(this.model);
    });
  }

  remove() {
    this.removed = true;
    this.parent.remove(this.label);
    if (this.model != null) this.parent.remove(this.model);
  }
}

function initLights() {
  const ambient = new THREE.AmbientLight(0xffffff, 0.7);
  scene.add(ambient);

  const directionalLight = new THREE.DirectionalLight(0xffffff);
  directionalLight.position.set(0, 1, 1);
  scene.add(directionalLight);
}

function addSatellite(name, pos) {
  satellites.push(new Satellite(earthFrame, name, pos));
}

function animateEarthFrame() {
  earthFrame.rotateY(0.003);
}

function animateSatellite() {
  satellites.forEach((satellite) => {
    if (satellite.model != null) {
      satellite.model.rotateX(-0.01);
    }
  });
}

// Labels are HTML drawn over the canvas, so the Earth can't cover them.
// Hide the ones whose satellite is behind it.
const earthSphere = new THREE.Sphere(new THREE.Vector3(), EARTH_RADIUS);
const ray = new THREE.Ray();
const hit = new THREE.Vector3();
const labelPosition = new THREE.Vector3();

function updateLabelVisibility() {
  satellites.forEach(({ label }) => {
    label.getWorldPosition(labelPosition);
    ray.origin.copy(camera.position);
    ray.lookAt(labelPosition);
    label.visible =
      ray.intersectSphere(earthSphere, hit) === null ||
      camera.position.distanceTo(hit) > camera.position.distanceTo(labelPosition);
  });
}

function animate() {
  t += 0.01;
  animateEarthFrame();
  animateSatellite();
  requestAnimationFrame(animate);
  renderer.render(scene, camera);
  updateLabelVisibility();
  labelRenderer.render(scene, camera);
}

function showError(details) {
  document.getElementById('error-details').textContent = details;
  document.getElementById('error').hidden = false;
}

function clearSatellites() {
  satellites.forEach((satellite) => satellite.remove());
  satellites = [];
}

const fileSelect = document.getElementById('file');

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
  document.getElementById('error').hidden = true;

  try {
    if (fileSelect.options.length === 0) await loadFileList();
    const positions = await fetchSatellitePositions(fileSelect.value);
    if (thisLoad !== latestLoad) return;

    clearSatellites();
    Object.entries(positions).forEach(([name, position]) => addSatellite(name, position));
  } catch (err) {
    if (thisLoad !== latestLoad) return;
    console.error(err);
    // Don't leave another file's satellites on screen.
    clearSatellites();
    // fetch() reports an unreachable server as a TypeError.
    const unreachable = err instanceof TypeError || err.name === 'TimeoutError';
    showError(
      unreachable
        ? `No response from ${getApiBaseUrl()}. Check that the backend is running.`
        : err.message
    );
  }
}

function initEarth() {
  const map = new THREE.TextureLoader().load(EARTH_MAP);
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = renderer.capabilities.getMaxAnisotropy();
  // SphereGeometry puts the middle of the map (0°N 0°E) on +X and 90°E on -Z,
  // which is where ecefToScene() puts them too.
  earthFrame.add(
    new THREE.Mesh(
      new THREE.SphereGeometry(EARTH_RADIUS, 64, 32),
      new THREE.MeshLambertMaterial({ map })
    )
  );
}

function resizeView() {
  // Not window.innerWidth: on phones that includes a canvas that is still too
  // wide, so the view would never shrink when the phone is turned.
  const { clientWidth: width, clientHeight: height } = document.documentElement;
  camera.aspect = width / height;
  camera.updateProjectionMatrix();
  renderer.setSize(width, height);
  labelRenderer.setSize(width, height);
}

// Camera distance at which a sphere around the origin just fits the view, in
// whichever direction is narrower.
function distanceToFit(radius) {
  const halfHeight = THREE.MathUtils.degToRad(camera.fov / 2);
  const halfWidth = Math.atan(Math.tan(halfHeight) * camera.aspect);
  return radius / Math.sin(Math.min(halfHeight, halfWidth));
}

function init() {
  scene = new THREE.Scene();
  scene.background = new THREE.Color(0x5199FF);

  earthFrame = new THREE.Group();
  scene.add(earthFrame);

  camera = new THREE.PerspectiveCamera(
    50,
    1, // set by resizeView()
    0.1,
    2000
  );

  renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(window.devicePixelRatio);
  document.body.appendChild(renderer.domElement);

  labelRenderer = new CSS2DRenderer();
  labelRenderer.domElement.className = 'labels';
  document.body.appendChild(labelRenderer.domElement);

  initLights();
  initEarth();

  const control = new OrbitControls(camera, renderer.domElement);

  window.addEventListener('resize', resizeView);
  resizeView();
  camera.position.set(0, 0, distanceToFit(VIEW_RADIUS));
  control.update();

  document.getElementById('retry').addEventListener('click', load);
  fileSelect.addEventListener('change', load);

  animate();
  load();
}

init();
