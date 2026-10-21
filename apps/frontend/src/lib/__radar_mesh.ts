import {
  BufferGeometry,
  DirectionalLight,
  DoubleSide,
  EdgesGeometry,
  Float32BufferAttribute,
  HemisphereLight,
  Mesh,
  MeshStandardMaterial,
  OrthographicCamera,
  PCFSoftShadowMap,
  Scene,
  SRGBColorSpace,
  WebGLRenderer
} from "three";
import { LineSegments2 } from "three/addons/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/addons/lines/LineSegmentsGeometry.js";
import { LineMaterial } from "three/addons/lines/LineMaterial.js";
import { __radar_height_scale, isometric_point, type radar_geometry, type radar_point } from "./__vd_radar";

type mesh_layer = {
  geometry: BufferGeometry;
  edges: LineSegmentsGeometry;
  material: MeshStandardMaterial;
  halo: LineMaterial;
  outline: LineMaterial;
};

type ghost_layer = {
  edges: LineSegmentsGeometry;
  floor_y: number;
  halo: LineMaterial;
  outline: LineMaterial;
};

type mesh_view = {
  source: radar_geometry;
  origin: radar_point;
  bounds: [number, number, number, number];
  scene: Scene;
  camera: OrthographicCamera;
  layers: mesh_layer[];
  ghosts: ghost_layer[];
};

let __canvas: OffscreenCanvas | null = null;
let __renderer: WebGLRenderer | null = null;
let __view: mesh_view | null         = null;

/**begin observed mesh camera */
export function mesh_camera(bounds: [number, number, number, number], distance: number): OrthographicCamera {

  const camera = new OrthographicCamera(bounds[0], bounds[2], -bounds[1], -bounds[3], 0.1, distance * 4);
  camera.position.set(distance, distance, distance);
  camera.lookAt(0, 0, 0);
  camera.updateMatrixWorld();
  return camera;

}

function build_layer(vertices: radar_point[], indices: number[], origin: radar_point, roof: boolean): mesh_layer {

  const positions = new Float32Array(vertices.length * 3);
  vertices.forEach((point, index) =>
    positions.set(
      [point[0] - origin[0], (point[1] - origin[1]) * __radar_height_scale, point[2] - origin[2]],
      index * 3
    )
  );
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  const material      = new MeshStandardMaterial({
    color: roof ? "#34536a" : "#23394a",
    side: DoubleSide,
    flatShading: true,
    metalness: roof ? 0 : 0.04,
    roughness: roof ? 1 : 0.84,
    polygonOffset: true,
    polygonOffsetFactor: 1,
    polygonOffsetUnits: 1,
    transparent: roof,
    opacity: roof ? 0.025 : 1,
    depthWrite: !roof
  });
  const edge_geometry = new EdgesGeometry(geometry, 35);
  const edges         = new LineSegmentsGeometry().fromEdgesGeometry(edge_geometry);
  edge_geometry.dispose();
  const halo    = new LineMaterial({
    color: roof ? "#07111b" : "#081216",
    depthTest: true,
    depthWrite: false,
    transparent: true,
    opacity: roof ? 0.35 : 0.82
  });
  const outline = new LineMaterial({
    color: roof ? "#58748c" : "#9bd9cf",
    depthTest: true,
    depthWrite: false,
    alphaToCoverage: true,
    transparent: roof,
    opacity: roof ? 0.38 : 0.96
  });
  return { geometry, edges, material, halo, outline };

}

function build_ghost(walls: [number, number, number, number][], floor_y: number, origin: radar_point): ghost_layer {

  const positions: number[] = [];
  const lower               = (floor_y - origin[1]) * __radar_height_scale;
  const upper               = (floor_y + 5 - origin[1]) * __radar_height_scale;
  for (const wall of walls) {
    const x1 = wall[0] - origin[0];
    const z1 = wall[1] - origin[2];
    const x2 = wall[2] - origin[0];
    const z2 = wall[3] - origin[2];
    positions.push(
      x1,
      lower,
      z1,
      x2,
      lower,
      z2,
      x1,
      upper,
      z1,
      x2,
      upper,
      z2,
      x1,
      lower,
      z1,
      x1,
      upper,
      z1,
      x2,
      lower,
      z2,
      x2,
      upper,
      z2
    );
  }
  const edges = new LineSegmentsGeometry();
  edges.setPositions(positions);
  const halo    = new LineMaterial({
    color: "#050b11",
    depthTest: true,
    depthWrite: false,
    transparent: true,
    opacity: 0.42
  });
  const outline = new LineMaterial({
    color: "#4f6c84",
    depthTest: true,
    depthWrite: false,
    transparent: true,
    opacity: 0.3
  });
  return { edges, floor_y, halo, outline };

}

/**begin build observed mesh layers */
export function build_mesh(source: radar_geometry): mesh_view {

  const origin: radar_point = [

    (source.bounds[0] + source.bounds[2]) / 2,
    source.floor_y,
    (source.bounds[1] + source.bounds[3]) / 2

  ];
  const planar_span   = Math.max(source.bounds[2] - source.bounds[0], source.bounds[3] - source.bounds[1]);
  const ghost_gap     = Math.max(48, planar_span * 0.18);
  const ghost_sources = (source.ghost_levels ?? [])
    .filter((level) => level.walls.length)
    .map((level) => ({
      level,
      floor_y: source.floor_y + (level.floor_y < source.floor_y ? -ghost_gap : ghost_gap)
    }));

  let left   = Infinity;
  let top    = Infinity;
  let right  = -Infinity;
  let bottom = -Infinity;
  let extent = 1;
  const include = (point: radar_point) => {

    const relative: radar_point = [point[0] - origin[0], point[1] - origin[1], point[2] - origin[2]];
    const [x, y]                = isometric_point(relative);
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, y);
    bottom = Math.max(bottom, y);
    extent = Math.max(
      extent,
      Math.abs(relative[0]),
      Math.abs(relative[1]) * __radar_height_scale,
      Math.abs(relative[2])
    );

  };
  for (const point of [...(source.mesh_vertices ?? []), ...(source.roof_vertices ?? [])]) include(point);
  for (const ghost of ghost_sources) {
    for (const wall of ghost.level.walls) {
      include([wall[0], ghost.floor_y, wall[1]]);
      include([wall[2], ghost.floor_y + 5, wall[3]]);
    }
  }
  const span     = Math.max(right - left, bottom - top, 1) + 8;
  const center_x = (left + right) / 2;
  const center_y = (top + bottom) / 2;
  const local_bounds: [number, number, number, number] = [

    center_x - span / 2,
    center_y - span / 2,
    center_x + span / 2,
    center_y + span / 2

  ];
  const [origin_x, origin_y] = isometric_point(origin);
  const bounds: mesh_view["bounds"] = [

    local_bounds[0] + origin_x,
    local_bounds[1] + origin_y,
    local_bounds[2] + origin_x,
    local_bounds[3] + origin_y

  ];
  const layers = [build_layer(source.mesh_vertices ?? [], source.mesh_indices ?? [], origin, false)];
  if (source.roof_vertices?.length && source.roof_indices?.length)
    layers.push(build_layer(source.roof_vertices, source.roof_indices, origin, true));
  const ghosts = ghost_sources.map(({ level, floor_y }) => build_ghost(level.walls, floor_y, origin));

  const scene = new Scene();
  for (const [index, ghost] of ghosts.entries()) {
    const halo  = new LineSegments2(ghost.edges, ghost.halo);
    const lines = new LineSegments2(ghost.edges, ghost.outline);
    halo.renderOrder = -4 + index * 2;
    lines.renderOrder = -3 + index * 2;
    scene.add(halo, lines);
  }
  for (const [index, layer] of layers.entries()) {
    const fill  = new Mesh(layer.geometry, layer.material);
    const halo  = new LineSegments2(layer.edges, layer.halo);
    const lines = new LineSegments2(layer.edges, layer.outline);
    fill.castShadow = index === 0;
    fill.receiveShadow = index === 0;
    fill.renderOrder = index * 3;
    halo.renderOrder = index * 3 + 1;
    lines.renderOrder = index * 3 + 2;
    scene.add(fill, halo, lines);
  }
  scene.add(new HemisphereLight("#dceeff", "#071019", 2.35));
  const key = new DirectionalLight("#f4fbff", 3.1);
  key.castShadow = true;
  key.position.set(-extent, extent * 2.2, extent * 1.4);
  key.shadow.mapSize.set(1024, 1024);
  key.shadow.camera.left = -extent * 1.5;
  key.shadow.camera.right = extent * 1.5;
  key.shadow.camera.top = extent * 1.5;
  key.shadow.camera.bottom = -extent * 1.5;
  const rim = new DirectionalLight("#8fe0ce", 1.25);
  rim.position.set(extent, extent * 0.8, -extent);
  scene.add(key, rim);
  return { source, origin, bounds, scene, camera: mesh_camera(local_bounds, extent * 3 + 100), layers, ghosts };

}

/**begin render observed world mesh */
export function render_mesh(
  source: radar_geometry,
  resolution: number,
  scale: number
): { explore: ImageBitmap; explore_bounds: mesh_view["bounds"] } | null {

  if (!source.mesh_vertices?.length || !source.mesh_indices?.length) return null;
  if (!__renderer) {
    __canvas = new OffscreenCanvas(resolution, resolution);
    __renderer = new WebGLRenderer({
      canvas: __canvas,
      alpha: true,
      antialias: true,
      powerPreference: "high-performance"
    });
    __renderer.outputColorSpace = SRGBColorSpace;
    __renderer.shadowMap.enabled = true;
    __renderer.shadowMap.type = PCFSoftShadowMap;
    __renderer.setClearColor("#09121a", 0);
  }
  if (__view?.source !== source) {
    for (const layer of __view?.layers ?? []) {
      layer.geometry.dispose();
      layer.edges.dispose();
      layer.material.dispose();
      layer.halo.dispose();
      layer.outline.dispose();
    }
    for (const ghost of __view?.ghosts ?? []) {
      ghost.edges.dispose();
      ghost.halo.dispose();
      ghost.outline.dispose();
    }
    __view = null;
    __view = build_mesh(source);
  }

  const view = __view;
  __renderer.setSize(resolution, resolution, false);
  for (const layer of view.layers) {
    const width = Math.max(0.7, Math.min(14, (0.82 * resolution) / ((view.bounds[2] - view.bounds[0]) * scale)));
    layer.halo.linewidth = width * 2.8;
    layer.outline.linewidth = width;
    layer.halo.resolution.set(resolution, resolution);
    layer.outline.resolution.set(resolution, resolution);
  }
  for (const ghost of view.ghosts) {
    const width = Math.max(0.55, Math.min(10, (0.6 * resolution) / ((view.bounds[2] - view.bounds[0]) * scale)));
    ghost.halo.linewidth = width * 2.5;
    ghost.outline.linewidth = width;
    ghost.halo.resolution.set(resolution, resolution);
    ghost.outline.resolution.set(resolution, resolution);
  }
  __renderer.render(view.scene, view.camera);
  return { explore: __canvas!.transferToImageBitmap(), explore_bounds: view.bounds };

}
