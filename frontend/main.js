// main.js
// Decoupled Three.js viewer for GPS satellite positions.
//
// This is the module-based port of possat3d/static/js/main.js. It builds an
// Earth model plus one satellite GLB per entry returned by the backend
// ({ "PRN01": [x, y, z], ... }). It depends on Three.js (npm), the loaders,
// OrbitControls, and the fetch helper in api.js.
//
// No Flask / Jinja usage here — the app is fully standalone.

import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { OBJLoader } from 'three/examples/jsm/loaders/OBJLoader.js';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';

import { fetchSatellitePositions } from './api.js';

let renderer, scene, camera;
let PLANET = null;
let t = 0;
const satellites = [];

const gltfLoader = new GLTFLoader();
const objLoader = new OBJLoader();

// The models are served from the project root by Vite (see index.html), so the
// paths are relative to the document root, not to this JS file.
const SATELLITE_MODEL = './static/3d_models/satLite.glb';
const EARTH_MODEL = './static/3d_models/earthLite.glb';

class Satellite {
  constructor(dirScene, name, position) {
    this.name = name;
    this.SATELLITE = null;
    gltfLoader.load(SATELLITE_MODEL, (object) => {
      this.scaleConst = 1000000;
      this.SATELLITE = object;
      this.SATELLITE.scene.rotateZ(1.5);
      this.SATELLITE.scene.position.set(
        position[0] / this.scaleConst,
        position[1] / this.scaleConst,
        position[2] / this.scaleConst
      );

      console.log(this.name + ' added to scene');
      dirScene.add(this.SATELLITE.scene);
    });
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
  satellites.push(new Satellite(scene, name, pos));
}

function animatePlanet() {
  if (PLANET != null) {
    PLANET.scene.rotateY(0.003);
  }
}

function animateSatellite() {
  satellites.forEach((satellite) => {
    if (satellite.SATELLITE != null && PLANET != null) {
      satellite.SATELLITE.scene.rotateX(-0.01);
    }
  });
}

function animate() {
  t += 0.01;
  animatePlanet();
  animateSatellite();
  requestAnimationFrame(animate);
  renderer.render(scene, camera);
}

async function loadSatellites() {
  try {
    const results = await fetchSatellitePositions();
    Object.entries(results).forEach(([name, position]) => {
      addSatellite(name, position);
    });
  } catch (err) {
    console.error(err);
  }
}

function init() {
  scene = new THREE.Scene();
  scene.background = new THREE.Color(0x5199FF);

  camera = new THREE.PerspectiveCamera(
    50,
    window.innerWidth / window.innerHeight,
    0.1,
    2000
  );
  camera.position.set(0, 0, 45);

  renderer = new THREE.WebGLRenderer();
  renderer.setSize(window.innerWidth, window.innerHeight);
  document.body.appendChild(renderer.domElement);

  initLights();

  const control = new OrbitControls(camera, renderer.domElement);
  control.update();

  gltfLoader.load(
    EARTH_MODEL,
    (object) => {
      object.scene.scale.set(2.0, 2.0, 2.0);
      PLANET = object;
      scene.add(PLANET.scene);
    }
  );

  window.addEventListener(
    'resize',
    () => {
      renderer.setSize(window.innerWidth, window.innerHeight);
    },
    false
  );

  animate();
  loadSatellites();
}

init();
