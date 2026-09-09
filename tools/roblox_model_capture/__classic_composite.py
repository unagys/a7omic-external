import argparse
import hashlib
import json
import struct
from pathlib import Path

import numpy as np
from PIL import Image


__targets = {
    "torso": ("R15CompositTorsoBase.mesh", (388, 264)),
    "left": ("R15CompositLeftArmBase.mesh", (264, 284)),
    "right": ("R15CompositRightArmBase.mesh", (264, 284)),
}


def read_mesh(path):

    data = path.read_bytes()
    if not data.startswith(b"version 2.00\n"):
        raise RuntimeError(f"unsupported compositor mesh: {path}")
    header_size, vertex_size, face_size, vertex_count, face_count = struct.unpack_from(
        "<HBBII", data, 13
    )
    if header_size != 12 or vertex_size != 36 or face_size != 12:
        raise RuntimeError(f"unexpected compositor mesh layout: {path}")
    vertex_offset = 13 + header_size
    face_offset = vertex_offset + vertex_count * vertex_size
    if face_offset + face_count * face_size != len(data):
        raise RuntimeError(f"truncated compositor mesh: {path}")
    positions = np.empty((vertex_count, 2), dtype=np.float64)
    texcoords = np.empty((vertex_count, 2), dtype=np.float64)
    for index in range(vertex_count):
        offset = vertex_offset + index * vertex_size
        positions[index] = struct.unpack_from("<2f", data, offset)
        texcoords[index] = struct.unpack_from("<2f", data, offset + 24)
    faces = np.frombuffer(data, dtype="<u4", count=face_count * 3, offset=face_offset)
    return positions, texcoords, faces.reshape((-1, 3))


def sample(image, x, y):

    height, width, _ = image.shape
    x = np.clip(x, 0.0, width - 1.0)
    y = np.clip(y, 0.0, height - 1.0)
    x0 = np.floor(x).astype(np.int32)
    y0 = np.floor(y).astype(np.int32)
    x1 = np.minimum(x0 + 1, width - 1)
    y1 = np.minimum(y0 + 1, height - 1)
    fx = (x - x0)[..., None]
    fy = (y - y0)[..., None]
    top = image[y0, x0] * (1.0 - fx) + image[y0, x1] * fx
    bottom = image[y1, x0] * (1.0 - fx) + image[y1, x1] * fx
    return top * (1.0 - fy) + bottom * fy


def blend(destination, source):

    source_alpha = source[..., 3:4]
    destination_alpha = destination[..., 3:4]
    output_alpha = source_alpha + destination_alpha * (1.0 - source_alpha)
    color = (
        source[..., :3] * source_alpha
        + destination[..., :3] * destination_alpha * (1.0 - source_alpha)
    )
    destination[..., :3] = np.divide(
        color,
        output_alpha,
        out=np.zeros_like(color),
        where=output_alpha > 1e-8,
    )
    destination[..., 3:4] = output_alpha


def draw_mesh(canvas, source, positions, texcoords, faces):

    source_height, source_width, _ = source.shape
    canvas_height, canvas_width, _ = canvas.shape
    for face in faces:
        target = positions[face]
        uv = texcoords[face]
        minimum = np.floor(target.min(axis=0)).astype(int)
        maximum = np.ceil(target.max(axis=0)).astype(int)
        x0 = max(minimum[0], 0)
        y0 = max(minimum[1], 0)
        x1 = min(maximum[0], canvas_width - 1)
        y1 = min(maximum[1], canvas_height - 1)
        if x0 > x1 or y0 > y1:
            continue
        denominator = (
            (target[1, 1] - target[2, 1]) * (target[0, 0] - target[2, 0])
            + (target[2, 0] - target[1, 0]) * (target[0, 1] - target[2, 1])
        )
        if abs(denominator) <= 1e-10:
            continue
        grid_y, grid_x = np.mgrid[y0:y1 + 1, x0:x1 + 1]
        px = grid_x + 0.5
        py = grid_y + 0.5
        weight0 = (
            (target[1, 1] - target[2, 1]) * (px - target[2, 0])
            + (target[2, 0] - target[1, 0]) * (py - target[2, 1])
        ) / denominator
        weight1 = (
            (target[2, 1] - target[0, 1]) * (px - target[2, 0])
            + (target[0, 0] - target[2, 0]) * (py - target[2, 1])
        ) / denominator
        weight2 = 1.0 - weight0 - weight1
        mask = (weight0 >= -1e-6) & (weight1 >= -1e-6) & (weight2 >= -1e-6)
        if not np.any(mask):
            continue
        source_u = weight0 * uv[0, 0] + weight1 * uv[1, 0] + weight2 * uv[2, 0]
        source_v = weight0 * uv[0, 1] + weight1 * uv[1, 1] + weight2 * uv[2, 1]
        sampled = sample(
            source,
            source_u * (source_width - 1),
            source_v * (source_height - 1),
        )
        region = canvas[y0:y1 + 1, x0:x1 + 1]
        # boolean indexing returns a copy, so put the blended pixels back.
        selected = region[mask]
        blend(selected, sampled[mask])
        region[mask] = selected


def image_data(path):

    with Image.open(path) as image:
        return np.asarray(image.convert("RGBA"), dtype=np.float64) / 255.0


def save(canvas, path):

    data = np.clip(np.rint(canvas * 255.0), 0, 255).astype(np.uint8)
    Image.fromarray(data, "RGBA").save(path)


def compose(shirt_path, pants_path, compositor, output_folder):

    shirt_path = shirt_path.resolve()
    pants_path = pants_path.resolve()
    compositor = compositor.resolve()
    output_folder = output_folder.resolve()
    shirt = image_data(shirt_path)
    pants = image_data(pants_path)
    if shirt.shape[:2] != (559, 585) or pants.shape[:2] != (559, 585):
        raise RuntimeError("classic shirt and pants templates must be 585x559")
    output_folder.mkdir(parents=True, exist_ok=True)
    output = {}
    for name, (mesh_name, size) in __targets.items():
        positions, texcoords, faces = read_mesh(compositor / mesh_name)
        positions[:, 1] = size[1] - positions[:, 1]
        canvas = np.zeros((size[1], size[0], 4), dtype=np.float64)
        if name == "torso":
            draw_mesh(canvas, pants, positions, texcoords, faces)
            draw_mesh(canvas, shirt, positions, texcoords, faces)
        else:
            draw_mesh(canvas, shirt, positions, texcoords, faces)
        target = output_folder / f"{name}_shirt.png"
        save(canvas, target)
        output[f"{name}_shirt"] = target.name
        if name != "torso":
            canvas = np.zeros((size[1], size[0], 4), dtype=np.float64)
            draw_mesh(canvas, pants, positions, texcoords, faces)
            target = output_folder / f"{name}_pants.png"
            save(canvas, target)
            output[f"{name}_pants"] = target.name
    manifest = {
        "format": 1,
        "source": "exact local classic templates mapped through the installed Roblox R15 compositor meshes",
        "shirt": {
            "file": shirt_path.name,
            "sha256": hashlib.sha256(shirt_path.read_bytes()).hexdigest(),
        },
        "pants": {
            "file": pants_path.name,
            "sha256": hashlib.sha256(pants_path.read_bytes()).hexdigest(),
        },
        "compositor_meshes": [
            {
                "file": mesh_name,
                "sha256": hashlib.sha256((compositor / mesh_name).read_bytes()).hexdigest(),
            }
            for mesh_name, _ in __targets.values()
        ],
        "textures": output,
    }
    (output_folder / "composite.manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    return manifest


def main():

    parser = argparse.ArgumentParser(description="Bake classic Roblox clothes for exact R15 body UVs.")
    parser.add_argument("--shirt", type=Path, required=True)
    parser.add_argument("--pants", type=Path, required=True)
    parser.add_argument("--compositor", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = compose(args.shirt, args.pants, args.compositor, args.output)
    output = manifest["textures"]
    print(json.dumps(output))


if __name__ == "__main__":
    main()
