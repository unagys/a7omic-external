const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..', '..');
const cacheRoot = path.join(process.env.LOCALAPPDATA, 'Roblox', 'rbx-storage');
const decoderPath = path.join(root, 'apps/frontend', 'node_modules', 'three', 'examples', 'jsm', 'libs', 'draco', 'draco_decoder.js');
const outPath = path.resolve(process.argv[2] || path.join(root, 'work', 'roblox_model_capture', 'cache_meshes.json'));
const decoderSource = fs.readFileSync(decoderPath, 'utf8');
const decoderModule = { exports: {} };
new Function('module', 'exports', 'require', '__dirname', '__filename', decoderSource)(
  decoderModule,
  decoderModule.exports,
  require,
  path.dirname(decoderPath),
  decoderPath,
);
const draco_decoder_module = decoderModule.exports;

function cache_files() {
  const files = [];
  for (const entry of fs.readdirSync(cacheRoot, { withFileTypes: true })) {
    if (!entry.isDirectory() || !/^[0-9a-f]{2}$/i.test(entry.name)) continue;
    const dir = path.join(cacheRoot, entry.name);
    for (const file of fs.readdirSync(dir, { withFileTypes: true })) {
      if (file.isFile() && /^[0-9a-f]{32}$/i.test(file.name)) files.push(path.join(dir, file.name));
    }
  }
  return files;
}

function payload(buffer) {
  if (buffer.length < 64 || buffer.toString('ascii', 0, 4) !== 'RBXH') return null;
  const start = buffer.indexOf(Buffer.from('version '), 32);
  if (start < 0) return null;
  const mesh = buffer.subarray(start);
  if (!/^version [67]\.00\nCOREMESH/.test(mesh.toString('ascii', 0, 32))) return null;
  const draco = mesh.indexOf(Buffer.from('DRACO'));
  if (draco < 0) return null;
  return { mesh, draco: mesh.subarray(draco) };
}

function decode_bounds(module, bytes) {
  const decoder = new module.Decoder();
  const input = new module.DecoderBuffer();
  input.Init(new Int8Array(bytes), bytes.length);
  const geometryType = decoder.GetEncodedGeometryType(input);
  if (geometryType !== module.TRIANGULAR_MESH) {
    module.destroy(input);
    module.destroy(decoder);
    return null;
  }
  const mesh = new module.Mesh();
  const status = decoder.DecodeBufferToMesh(input, mesh);
  if (!status.ok() || mesh.ptr === 0) {
    module.destroy(mesh);
    module.destroy(input);
    module.destroy(decoder);
    return null;
  }
  const positionId = decoder.GetAttributeId(mesh, module.POSITION);
  const position = positionId >= 0 ? decoder.GetAttribute(mesh, positionId) : null;
  if (!position) {
    module.destroy(mesh);
    module.destroy(input);
    module.destroy(decoder);
    return null;
  }
  const values = new module.DracoFloat32Array();
  decoder.GetAttributeFloatForAllPoints(mesh, position, values);
  const count = mesh.num_points();
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (let index = 0; index < count; index++) {
    for (let axis = 0; axis < 3; axis++) {
      const value = values.GetValue(index * 3 + axis);
      if (value < min[axis]) min[axis] = value;
      if (value > max[axis]) max[axis] = value;
    }
  }
  const result = {
    vertices: count,
    faces: mesh.num_faces(),
    bounds: max.map((value, axis) => value - min[axis]),
  };
  module.destroy(values);
  module.destroy(mesh);
  module.destroy(input);
  module.destroy(decoder);
  return result;
}

async function main() {
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  const module = await draco_decoder_module();
  const rows = [];
  let scanned = 0;
  for (const file of cache_files()) {
    const bytes = fs.readFileSync(file);
    const data = payload(bytes);
    if (!data) continue;
    scanned++;
    try {
      const geometry = decode_bounds(module, data.draco);
      if (!geometry) continue;
      const stat = fs.statSync(file);
      rows.push({
        key: path.basename(file),
        path: file,
        payload_offset: bytes.length - data.mesh.length,
        payload_bytes: data.mesh.length,
        modified_ms: stat.mtimeMs,
        ...geometry,
      });
    } catch (_) {
    }
  }
  fs.writeFileSync(outPath, JSON.stringify({ scanned, decoded: rows.length, rows }));
  console.log(JSON.stringify({ scanned, decoded: rows.length, out: outPath }, null, 2));
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
