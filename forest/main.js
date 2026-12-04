import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

const SIZE = 200;
const SKY = 0xa9c8d8;

const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.shadowMap.enabled = true;
document.body.appendChild(renderer.domElement);

const scene = new THREE.Scene();
scene.background = new THREE.Color(SKY);
scene.fog = new THREE.Fog(SKY, 40, 140);

const camera = new THREE.PerspectiveCamera(60, window.innerWidth / window.innerHeight, 0.1, 500);
camera.position.set(0, 14, 42);

const controls = new OrbitControls(camera, renderer.domElement);
controls.target.set(0, 3, 0);
controls.enableDamping = true;
controls.maxPolarAngle = Math.PI * 0.48; // stay above the ground
controls.minDistance = 8;
controls.maxDistance = 90;
controls.autoRotate = true;
controls.autoRotateSpeed = 0.4;

scene.add(new THREE.HemisphereLight(0xdcefff, 0x3a4a2a, 1.4));
const sun = new THREE.DirectionalLight(0xfff0d0, 2.2);
sun.position.set(40, 60, 20);
sun.castShadow = true;
sun.shadow.mapSize.set(4096, 4096);
Object.assign(sun.shadow.camera, { left: -100, right: 100, top: 100, bottom: -100, far: 200 });
sun.shadow.bias = -0.0005;
scene.add(sun);

// Rolling hills. Everything placed on the ground uses the same function.
const height = (x, z) =>
  2.5 * Math.sin(x * 0.05) * Math.cos(z * 0.04) + 0.8 * Math.sin(x * 0.13 + z * 0.11);

const groundGeometry = new THREE.PlaneGeometry(SIZE, SIZE, 150, 150).rotateX(-Math.PI / 2);
const vertices = groundGeometry.attributes.position;
for (let i = 0; i < vertices.count; i++) {
  vertices.setY(i, height(vertices.getX(i), vertices.getZ(i)));
}
groundGeometry.computeVertexNormals();
const ground = new THREE.Mesh(groundGeometry, new THREE.MeshLambertMaterial({ color: 0x4f6b32 }));
ground.receiveShadow = true;
scene.add(ground);

// Random spots on the ground, leaving a clearing in the middle.
function scatter(count, clearing) {
  const spots = [];
  while (spots.length < count) {
    const x = (Math.random() - 0.5) * SIZE;
    const z = (Math.random() - 0.5) * SIZE;
    if (Math.hypot(x, z) < clearing) continue;
    spots.push({
      position: new THREE.Vector3(x, height(x, z), z),
      turn: Math.random() * Math.PI * 2,
      scale: 0.6 + Math.random() * 0.8,
    });
  }
  return spots;
}

// One InstancedMesh draws every copy of a shape in a single call.
function plant(geometry, color, spots) {
  const material = new THREE.MeshLambertMaterial({ flatShading: true });
  const mesh = new THREE.InstancedMesh(geometry, material, spots.length);
  const dummy = new THREE.Object3D();
  const tint = new THREE.Color();
  spots.forEach(({ position, turn, scale }, i) => {
    dummy.position.copy(position);
    dummy.rotation.y = turn;
    dummy.scale.setScalar(scale);
    dummy.updateMatrix();
    mesh.setMatrixAt(i, dummy.matrix);
    mesh.setColorAt(i, tint.set(color).offsetHSL((Math.random() - 0.5) * 0.04, 0, (Math.random() - 0.5) * 0.08));
  });
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  scene.add(mesh);
}

const trunk = (radius, length) =>
  new THREE.CylinderGeometry(radius * 0.7, radius, length, 7).translate(0, length / 2, 0);

const pines = scatter(900, 12);
plant(trunk(0.3, 2), 0x5a3d28, pines);
plant(
  mergeGeometries([
    new THREE.ConeGeometry(1.8, 2.8, 8).translate(0, 2.8, 0),
    new THREE.ConeGeometry(1.4, 2.4, 8).translate(0, 4.1, 0),
    new THREE.ConeGeometry(0.9, 2.0, 8).translate(0, 5.3, 0),
  ]),
  0x23512f,
  pines,
);

const oaks = scatter(350, 12);
plant(trunk(0.35, 3), 0x6b4a30, oaks);
plant(new THREE.IcosahedronGeometry(1.9, 1).translate(0, 4.2, 0), 0x5d8a34, oaks);

plant(new THREE.DodecahedronGeometry(0.6).scale(1, 0.6, 1).translate(0, 0.15, 0), 0x7d7f7a, scatter(250, 4));
plant(new THREE.ConeGeometry(0.12, 0.6, 4).translate(0, 0.3, 0), 0x7da844, scatter(5000, 0));

window.addEventListener('resize', () => {
  camera.aspect = window.innerWidth / window.innerHeight;
  camera.updateProjectionMatrix();
  renderer.setSize(window.innerWidth, window.innerHeight);
});

renderer.setAnimationLoop(() => {
  controls.update();
  renderer.render(scene, camera);
});
