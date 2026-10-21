const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const zlib = require("node:zlib");


function crc32(data) {

  let crc = 0xffffffff;
  for (const byte of data) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;

}


function chunk(name, data) {

  const type = Buffer.from(name, "ascii");
  const size = Buffer.alloc(4);
  const checksum = Buffer.alloc(4);
  size.writeUInt32BE(data.length);
  checksum.writeUInt32BE(crc32(Buffer.concat([type, data])));
  return Buffer.concat([size, type, data, checksum]);

}


function png(width, height, rgba) {

  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 6;
  const rows = Buffer.alloc(height * (width * 4 + 1));
  for (let y = 0; y < height; y += 1) {
    const target = y * (width * 4 + 1);
    rows[target] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * width * 4, width * 4).copy(rows, target + 1);
  }
  return Buffer.concat([
    signature,
    chunk("IHDR", header),
    chunk("IDAT", zlib.deflateSync(rows, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);

}


function rgb565(value) {

  return [
    Math.round(((value >>> 11) & 31) * 255 / 31),
    Math.round(((value >>> 5) & 63) * 255 / 63),
    Math.round((value & 31) * 255 / 31),
    255,
  ];

}


function mix(left, right, left_weight, right_weight, divisor) {

  return left.map((value, index) => (
    index === 3 ? 255 : Math.round((value * left_weight + right[index] * right_weight) / divisor)
  ));

}


function color_block(data, offset, force_four) {

  const first = data.readUInt16LE(offset);
  const second = data.readUInt16LE(offset + 2);
  const colors = [rgb565(first), rgb565(second)];
  if (first > second || force_four) {
    colors.push(mix(colors[0], colors[1], 2, 1, 3));
    colors.push(mix(colors[0], colors[1], 1, 2, 3));
  } else {
    colors.push(mix(colors[0], colors[1], 1, 1, 2));
    colors.push([0, 0, 0, 255]);
  }
  return { colors, indices: data.readUInt32LE(offset + 4) };

}


function alpha_block(data, offset) {

  const first = data[offset];
  const second = data[offset + 1];
  const values = [first, second];
  if (first > second) {
    for (let index = 1; index <= 6; index += 1) {
      values.push(Math.round(((7 - index) * first + index * second) / 7));
    }
  } else {
    for (let index = 1; index <= 4; index += 1) {
      values.push(Math.round(((5 - index) * first + index * second) / 5));
    }
    values.push(0, 255);
  }
  let indices = 0n;
  for (let index = 0; index < 6; index += 1) {
    indices |= BigInt(data[offset + 2 + index]) << BigInt(index * 8);
  }
  return { values, indices };

}


function decode_bc(data, width, height, format) {

  const block_size = format === 131 || format === 132 ? 8 : 16;
  const blocks_wide = Math.ceil(width / 4);
  const blocks_high = Math.ceil(height / 4);
  const expected = blocks_wide * blocks_high * block_size;
  if (data.length !== expected) {
    throw new Error(`invalid block payload size ${data.length}/${expected}`);
  }
  const rgba = new Uint8Array(width * height * 4);
  for (let block_y = 0; block_y < blocks_high; block_y += 1) {
    for (let block_x = 0; block_x < blocks_wide; block_x += 1) {
      const offset = (block_y * blocks_wide + block_x) * block_size;
      const alpha = block_size === 16 ? alpha_block(data, offset) : null;
      const color = color_block(data, offset + (alpha ? 8 : 0), Boolean(alpha));
      for (let pixel = 0; pixel < 16; pixel += 1) {
        const x = block_x * 4 + pixel % 4;
        const y = block_y * 4 + Math.floor(pixel / 4);
        if (x >= width || y >= height) {
          continue;
        }
        const selected = color.colors[(color.indices >>> (pixel * 2)) & 3];
        const target = (y * width + x) * 4;
        rgba.set(selected, target);
        if (alpha) {
          rgba[target + 3] = alpha.values[Number((alpha.indices >> BigInt(pixel * 3)) & 7n)];
        }
      }
    }
  }
  return rgba;

}


function raw_ktx2(input) {

  const data = Buffer.from(input.buffer, input.byteOffset, input.byteLength);
  const format = data.readUInt32LE(12);
  if (![131, 132, 137, 138].includes(format)) {
    return null;
  }
  const width = data.readUInt32LE(20);
  const height = data.readUInt32LE(24);
  const supercompression = data.readUInt32LE(44);
  const offset = Number(data.readBigUInt64LE(80));
  const length = Number(data.readBigUInt64LE(88));
  const expected = Number(data.readBigUInt64LE(96));
  let level = data.subarray(offset, offset + length);
  if (supercompression === 2) {
    level = zlib.zstdDecompressSync(level);
  } else if (supercompression !== 0) {
    throw new Error(`unsupported KTX2 supercompression ${supercompression}`);
  }
  if (level.length !== expected) {
    throw new Error(`invalid KTX2 level size ${level.length}/${expected}`);
  }
  return { width, height, rgba: decode_bc(level, width, height, format) };

}


async function basis_module(root) {

  const folder = path.join(
    root,
    "apps/frontend",
    "node_modules",
    "three",
    "examples",
    "jsm",
    "libs",
    "basis",
  );
  const script = path.join(folder, "basis_transcoder.js");
  const sandbox = {
    Buffer,
    Promise,
    TextDecoder,
    URL,
    WebAssembly,
    clearInterval,
    clearTimeout,
    console,
    exports: {},
    module: { exports: {} },
    process,
    require,
    setInterval,
    setTimeout,
    __dirname: folder,
    __filename: script,
  };
  sandbox.globalThis = sandbox;
  vm.runInNewContext(fs.readFileSync(script, "utf8"), sandbox, { filename: script });
  const module = await sandbox.module.exports({
    wasmBinary: fs.readFileSync(path.join(folder, "basis_transcoder.wasm")),
  });
  module.initializeBasis();
  return module;

}


async function main() {

  const [input_arg, output_arg] = process.argv.slice(2);
  if (!input_arg || !output_arg) {
    throw new Error("usage: node __decode_ktx2.cjs <input.ktx2> <output.png>");
  }
  const input = new Uint8Array(fs.readFileSync(path.resolve(input_arg)));
  const raw = raw_ktx2(input);
  if (raw) {
    fs.writeFileSync(path.resolve(output_arg), png(raw.width, raw.height, raw.rgba));
    console.log(JSON.stringify({
      input: input_arg,
      output: output_arg,
      width: raw.width,
      height: raw.height,
    }));
    return;
  }
  const root = path.resolve(__dirname, "..", "..");
  const module = await basis_module(root);
  const file = new module.KTX2File(input);
  try {
    if (!file.isValid() || !file.getWidth() || !file.getHeight()) {
      throw new Error("invalid KTX2 payload");
    }
    if (!file.startTranscoding()) {
      throw new Error("KTX2 transcoder did not start");
    }
    const width = file.getWidth();
    const height = file.getHeight();
    const rgba = new Uint8Array(file.getImageTranscodedSizeInBytes(0, 0, 0, 13));
    if (!file.transcodeImage(rgba, 0, 0, 0, 13, 0, -1, -1)) {
      throw new Error("KTX2 image transcode failed");
    }
    fs.writeFileSync(path.resolve(output_arg), png(width, height, rgba));
    console.log(JSON.stringify({ input: input_arg, output: output_arg, width, height }));
  } finally {
    file.close();
    file.delete();
  }

}


main().catch((error) => {
  console.error(error.message);
  process.exitCode = 1;
});
