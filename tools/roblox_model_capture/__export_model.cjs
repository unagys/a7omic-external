const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..', '..');
if (process.argv.length < 6) {
  throw new Error('usage: node __export_model.cjs <capture.json> <matches.json> <cache.json> <output>');
}
const capturePath = path.resolve(process.argv[2]);
const capture = JSON.parse(fs.readFileSync(capturePath, 'utf8'));
const matches = JSON.parse(fs.readFileSync(path.resolve(process.argv[3]), 'utf8'));
const cache = JSON.parse(fs.readFileSync(path.resolve(process.argv[4]), 'utf8')).rows;
const decoderPath = path.join(root, 'apps/frontend', 'node_modules', 'three', 'examples', 'jsm', 'libs', 'draco', 'draco_decoder.js');
const decoderSource = fs.readFileSync(decoderPath, 'utf8');
const decoderModule = { exports: {} };
new Function('module', 'exports', 'require', '__dirname', '__filename', decoderSource)(decoderModule, decoderModule.exports, require, path.dirname(decoderPath), decoderPath);
const draco_decoder_module = decoderModule.exports;
const outputRoot = path.resolve(process.argv[5]);

function asset_id(value) {
  const found = String(value || '').match(/\d+/g);
  return found ? found[found.length - 1] : '';
}

function payload(buffer) {
  const start = buffer.indexOf(Buffer.from('version '), 32);
  if (start < 0) throw new Error('mesh payload is missing');
  const mesh = buffer.subarray(start);
  const draco = mesh.indexOf(Buffer.from('DRACO'));
  if (draco < 0) throw new Error('draco payload is missing');
  return { mesh, draco: mesh.subarray(draco) };
}

function decode(module, bytes) {
  const decoder = new module.Decoder();
  const input = new module.DecoderBuffer();
  input.Init(new Int8Array(bytes), bytes.length);
  const mesh = new module.Mesh();
  const status = decoder.DecodeBufferToMesh(input, mesh);
  if (!status.ok() || mesh.ptr === 0) throw new Error(status.error_msg());
  const position = decoder.GetAttribute(mesh, decoder.GetAttributeId(mesh, module.POSITION));
  const values = new module.DracoFloat32Array();
  decoder.GetAttributeFloatForAllPoints(mesh, position, values);
  const vertices = [];
  for (let index = 0; index < mesh.num_points(); index++) {
    vertices.push([values.GetValue(index * 3), values.GetValue(index * 3 + 1), values.GetValue(index * 3 + 2)]);
  }
  const indices = new module.DracoInt32Array();
  const faces = [];
  for (let index = 0; index < mesh.num_faces(); index++) {
    decoder.GetFaceFromMesh(mesh, index, indices);
    faces.push([indices.GetValue(0), indices.GetValue(1), indices.GetValue(2)]);
  }
  module.destroy(indices);
  module.destroy(values);
  module.destroy(mesh);
  module.destroy(input);
  module.destroy(decoder);
  return { vertices, faces };
}

function bounds(vertices) {
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (const vertex of vertices) for (let axis = 0; axis < 3; axis++) {
    min[axis] = Math.min(min[axis], vertex[axis]);
    max[axis] = Math.max(max[axis], vertex[axis]);
  }
  return { min, max, size: max.map((value, axis) => value - min[axis]), center: max.map((value, axis) => (value + min[axis]) / 2) };
}

function cube() {
  return {
    vertices: [[-0.5,-0.5,-0.5],[0.5,-0.5,-0.5],[0.5,0.5,-0.5],[-0.5,0.5,-0.5],[-0.5,-0.5,0.5],[0.5,-0.5,0.5],[0.5,0.5,0.5],[-0.5,0.5,0.5]],
    faces: [[0,1,2],[0,2,3],[4,6,5],[4,7,6],[0,4,5],[0,5,1],[1,5,6],[1,6,2],[2,6,7],[2,7,3],[3,7,4],[3,4,0]],
  };
}

function choose(row) {
  const exact = row.absolute && row.absolute[0];
  if (exact && exact.absolute_score < 0.0001) return { ...exact, confidence: 'bounds_exact' };
  const shape = row.recent_shape && row.recent_shape[0];
  const live = row.live_shape && row.live_shape[0];
  if (live && (!shape || live.shape_score <= shape.shape_score + 0.08)) return { ...live, confidence: 'live_cache_shape' };
  if (shape && shape.shape_score <= 0.36) return { ...shape, confidence: 'shape_inferred' };
  return null;
}

function safe_name(value) {
  return String(value || 'part').replace(/[^a-zA-Z0-9_.-]+/g, '_');
}

function transform(vertex, part, sourceBounds, origin) {
  const local = vertex.map((value, axis) => (value - sourceBounds.center[axis]) * (part.size[axis] / Math.max(sourceBounds.size[axis], 1e-9)));
  const r = part.rotation;
  return [
    part.position[0] - origin[0] + r[0] * local[0] + r[1] * local[1] + r[2] * local[2],
    part.position[1] - origin[1] + r[3] * local[0] + r[4] * local[1] + r[5] * local[2],
    part.position[2] - origin[2] + r[6] * local[0] + r[7] * local[1] + r[8] * local[2],
  ];
}

function write_obj(file, groups) {
  const lines = ['# persistent local Roblox geometry snapshot'];
  let offset = 1;
  for (const group of groups) {
    lines.push(`o ${safe_name(group.name)}`);
    for (const vertex of group.vertices) lines.push(`v ${vertex[0]} ${vertex[1]} ${vertex[2]}`);
    for (const face of group.faces) lines.push(`f ${face[0] + offset} ${face[1] + offset} ${face[2] + offset}`);
    offset += group.vertices.length;
  }
  fs.writeFileSync(file, lines.join('\n') + '\n');
}

async function main() {
  fs.mkdirSync(outputRoot, { recursive: true });
  const model = capture.model;
  if (!model) throw new Error(`model not found: ${capture.capture.selector}`);
  const module = await draco_decoder_module();
  const cacheByKey = new Map(cache.map((row) => [row.key, row]));
  const matchByAsset = new Map(matches.rows.map((row) => [row.asset_id, row]));
  const geometryCache = new Map();
  const geometryFolder = path.join(outputRoot, 'geometry');
  fs.mkdirSync(geometryFolder, { recursive: true });
  const visibleParts = model.parts.filter((part) => Number(part.transparency || 0) < 0.98);
  const origin = visibleParts.reduce((sum, part) => sum.map((value, axis) => value + part.position[axis]), [0,0,0]).map((value) => value / Math.max(visibleParts.length, 1));
  const groups = [];
  const partRows = [];
  const usedKeys = new Set();

  for (const part of visibleParts) {
    const identifier = asset_id(part.mesh_id);
    let geometry;
    let selected = null;
    let source = 'native_part';
    if (identifier) {
      const match = matchByAsset.get(identifier);
      selected = match ? choose(match) : null;
      if (!selected || !cacheByKey.has(selected.key)) {
        partRows.push({
          name: part.name,
          path: part.path,
          mesh_id: part.mesh_id || '',
          texture_id: part.texture_id || '',
          asset_id: identifier,
          status: 'mesh_unresolved',
        });
        continue;
      }
      source = selected.confidence;
      if (!geometryCache.has(selected.key)) {
        const row = cacheByKey.get(selected.key);
        const data = payload(fs.readFileSync(row.path));
        geometryCache.set(selected.key, { ...decode(module, data.draco), mesh: data.mesh });
      }
      geometry = geometryCache.get(selected.key);
      if (!usedKeys.has(selected.key)) {
        usedKeys.add(selected.key);
        fs.writeFileSync(path.join(geometryFolder, `${selected.key}.mesh`), geometry.mesh);
        write_obj(path.join(geometryFolder, `${selected.key}.obj`), [{ name: selected.key, vertices: geometry.vertices, faces: geometry.faces }]);
      }
    } else {
      geometry = cube();
    }
    const sourceBounds = bounds(geometry.vertices);
    const vertices = geometry.vertices.map((vertex) => transform(vertex, part, sourceBounds, origin));
    groups.push({ name: part.path, vertices, faces: geometry.faces });
    partRows.push({
      name: part.name,
      path: part.path,
      mesh_id: part.mesh_id || '',
      texture_id: part.texture_id || '',
      asset_id: identifier || null,
      status: 'exported',
      geometry: identifier ? selected.key : 'native_part',
      cache_key: identifier ? selected.key : null,
      confidence: source,
      color: part.color || null,
      transparency: part.transparency,
      reflectance: part.reflectance,
      vertices: geometry.vertices.length,
      faces: geometry.faces.length,
    });
  }

  const manifest = {
    format: 2,
    status: groups.length ? 'ready' : 'no_visible_geometry',
    source: 'local Roblox cache plus read-only live transforms',
    selector: capture.capture.selector,
    selected_index: capture.capture.index,
    place_id: capture.capture.place_id,
    source_model: model.source_name,
    source_class: model.source_class,
    source_path: model.source_path,
    source_part_count: model.part_count,
    source_instance_count: model.instance_count || null,
    class_counts: model.class_counts || {},
    asset_references: model.asset_references || [],
    visible_source_part_count: visibleParts.length,
    exported_part_count: groups.length,
    unresolved_mesh_parts: partRows.filter((row) => row.status !== 'exported').length,
    vertices: groups.reduce((sum, group) => sum + group.vertices.length, 0),
    faces: groups.reduce((sum, group) => sum + group.faces.length, 0),
    obj: groups.length ? 'model.obj' : null,
    snapshot: 'model.snapshot.json',
    geometry_cache_keys: [...usedKeys].sort(),
    parts: partRows,
  };
  if (groups.length) write_obj(path.join(outputRoot, 'model.obj'), groups);
  fs.writeFileSync(path.join(outputRoot, 'model.snapshot.json'), JSON.stringify(capture, null, 2));
  fs.writeFileSync(path.join(outputRoot, 'model.manifest.json'), JSON.stringify(manifest, null, 2));
  console.log(`model: parts=${groups.length} vertices=${manifest.vertices} faces=${manifest.faces} unresolved=${manifest.unresolved_mesh_parts}`);
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
