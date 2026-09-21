import argparse
import hashlib
import json
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont


def geometry(path):

    points = []
    texcoords = []
    faces = []
    materials = []
    material = "default"
    with path.open("r", encoding="utf-8") as stream:
        for line in stream:
            if line.startswith("v "):
                points.append([float(value) for value in line.split()[1:4]])
            elif line.startswith("vt "):
                texcoords.append([float(value) for value in line.split()[1:3]])
            elif line.startswith("usemtl "):
                material = line.split(maxsplit=1)[1].strip()
            elif line.startswith("f "):
                values = [value.split("/") for value in line.split()[1:]]
                if len(values) == 3:
                    faces.append([(int(value[0]) - 1, int(value[1]) - 1) for value in values])
                    materials.append(material)
    return (
        np.asarray(points, dtype=np.float64),
        np.asarray(texcoords, dtype=np.float64),
        np.asarray(faces, dtype=np.int64),
        materials,
    )


def read_mtl(path):

    materials = {}
    current = None
    with path.open("r", encoding="utf-8") as stream:
        for line in stream:
            words = line.strip().split(maxsplit=1)
            if not words:
                continue
            if words[0] == "newmtl" and len(words) == 2:
                current = words[1]
                materials[current] = {"color": np.ones(3), "texture": None}
            elif words[0] == "Kd" and current:
                materials[current]["color"] = np.asarray(
                    [float(value) for value in words[1].split()], dtype=np.float64
                )
            elif words[0] == "map_Kd" and current:
                materials[current]["texture"] = words[1]
    return materials


def load_textures(output, materials):

    textures = {}
    for material, row in materials.items():
        if not row["texture"]:
            continue
        with Image.open(output / row["texture"]) as image:
            textures[material] = np.asarray(image.convert("RGBA"), dtype=np.float64) / 255.0
    return textures


def sample(texture, uv):

    height, width, _ = texture.shape
    x = np.clip(uv[:, 0], 0.0, 1.0) * (width - 1)
    y = (1.0 - np.clip(uv[:, 1], 0.0, 1.0)) * (height - 1)
    x0 = np.floor(x).astype(np.int32)
    y0 = np.floor(y).astype(np.int32)
    x1 = np.minimum(x0 + 1, width - 1)
    y1 = np.minimum(y0 + 1, height - 1)
    fx = (x - x0)[:, None]
    fy = (y - y0)[:, None]
    top = texture[y0, x0] * (1.0 - fx) + texture[y0, x1] * fx
    bottom = texture[y1, x0] * (1.0 - fx) + texture[y1, x1] * fx
    return top * (1.0 - fy) + bottom * fy


def textured_base(material):

    return (
        material.startswith("body_")
        or material == "body"
        or material.startswith("asset_78443815752991")
    )


def draw_triangle(pixels, depth_buffer, screen, depths, uv, normal, material, row, texture):

    height, width, _ = pixels.shape
    minimum = np.floor(screen.min(axis=0)).astype(int)
    maximum = np.ceil(screen.max(axis=0)).astype(int)
    x0 = max(minimum[0], 0)
    y0 = max(minimum[1], 36)
    x1 = min(maximum[0], width - 1)
    y1 = min(maximum[1], height - 1)
    if x0 > x1 or y0 > y1:
        return
    denominator = (
        (screen[1, 1] - screen[2, 1]) * (screen[0, 0] - screen[2, 0])
        + (screen[2, 0] - screen[1, 0]) * (screen[0, 1] - screen[2, 1])
    )
    if abs(denominator) <= 1e-10:
        return
    grid_y, grid_x = np.mgrid[y0:y1 + 1, x0:x1 + 1]
    px = grid_x + 0.5
    py = grid_y + 0.5
    weight0 = (
        (screen[1, 1] - screen[2, 1]) * (px - screen[2, 0])
        + (screen[2, 0] - screen[1, 0]) * (py - screen[2, 1])
    ) / denominator
    weight1 = (
        (screen[2, 1] - screen[0, 1]) * (px - screen[2, 0])
        + (screen[0, 0] - screen[2, 0]) * (py - screen[2, 1])
    ) / denominator
    weight2 = 1.0 - weight0 - weight1
    inside = (weight0 >= -1e-6) & (weight1 >= -1e-6) & (weight2 >= -1e-6)
    pixel_depth = weight0 * depths[0] + weight1 * depths[1] + weight2 * depths[2]
    region_depth = depth_buffer[y0:y1 + 1, x0:x1 + 1]
    visible = inside & (pixel_depth < region_depth)
    if not np.any(visible):
        return
    count = int(visible.sum())
    color = np.repeat(row["color"][None, :], count, axis=0)
    alpha = np.ones(count, dtype=np.float64)
    if texture is not None:
        pixel_uv = (
            weight0[..., None] * uv[0]
            + weight1[..., None] * uv[1]
            + weight2[..., None] * uv[2]
        )
        sampled = sample(texture, pixel_uv[visible])
        if textured_base(material):
            color = sampled[:, :3] * sampled[:, 3:4] + color * (1.0 - sampled[:, 3:4])
        else:
            color = sampled[:, :3] * row["color"]
            alpha = sampled[:, 3]
    light = np.asarray([0.35, 0.55, -0.82], dtype=np.float64)
    light /= np.linalg.norm(light)
    lighting = np.clip(abs(float(normal @ light)), 0.18, 1.0)
    color = np.clip(color * (0.38 + 0.72 * lighting), 0.0, 1.0)
    keep = alpha >= 0.08
    if not np.any(keep):
        return
    region_pixels = pixels[y0:y1 + 1, x0:x1 + 1]
    chosen_y, chosen_x = np.nonzero(visible)
    chosen_y = chosen_y[keep]
    chosen_x = chosen_x[keep]
    region_pixels[chosen_y, chosen_x] = np.rint(color[keep] * 255.0).astype(np.uint8)
    region_depth[chosen_y, chosen_x] = pixel_depth[chosen_y, chosen_x]


def render_view(points, texcoords, faces, face_materials, materials, textures, yaw, size):

    angle = math.radians(yaw)
    rotation = np.asarray([
        [math.cos(angle), 0.0, math.sin(angle)],
        [0.0, 1.0, 0.0],
        [-math.sin(angle), 0.0, math.cos(angle)],
    ])
    rotated = points @ rotation.T
    target = (rotated.min(axis=0) + rotated.max(axis=0)) * 0.5
    centered = rotated - target
    xy = centered[:, :2]
    extent = np.ptp(xy, axis=0)
    viewport_top = 46
    viewport_bottom = size[1] - 16
    scale = min(
        (size[0] - 42) / max(extent[0], 1e-6),
        (viewport_bottom - viewport_top) / max(extent[1], 1e-6),
    )
    screen = xy * scale
    screen[:, 0] += size[0] / 2
    screen[:, 1] = (viewport_top + viewport_bottom) / 2 - screen[:, 1]
    pixels = np.empty((size[1], size[0], 3), dtype=np.uint8)
    pixels[:, :] = (10, 12, 16)
    depth_buffer = np.full((size[1], size[0]), np.inf, dtype=np.float64)
    indices = faces[:, :, 0]
    uv_indices = faces[:, :, 1]
    triangles = rotated[indices]
    normals = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    lengths = np.linalg.norm(normals, axis=1)
    for index in range(len(faces)):
        if lengths[index] <= 1e-10:
            continue
        material = face_materials[index]
        row = materials.get(
            material,
            {"color": np.asarray([0.5, 0.57, 0.66]), "texture": None},
        )
        draw_triangle(
            pixels,
            depth_buffer,
            screen[indices[index]],
            -triangles[index, :, 2],
            texcoords[uv_indices[index]],
            normals[index] / lengths[index],
            material,
            row,
            textures.get(material),
        )
    return Image.fromarray(pixels, "RGB")


def preview(output, label, size=(1000, 760)):

    points, texcoords, faces, face_materials = geometry(output / "model.obj")
    materials = read_mtl(output / "model.mtl")
    textures = load_textures(output, materials)
    view_size = (size[0] // 2, size[1])
    front = render_view(
        points, texcoords, faces, face_materials, materials, textures, 0.0, view_size
    )
    back = render_view(
        points, texcoords, faces, face_materials, materials, textures, 180.0, view_size
    )
    image = Image.new("RGB", size, (10, 12, 16))
    image.paste(front, (0, 0))
    image.paste(back, (size[0] // 2, 0))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, size[0], 35), fill=(18, 22, 29))
    draw.text(
        (14, 10),
        f"{label}  |  neutral pose",
        fill=(235, 240, 248),
        font=ImageFont.load_default(),
    )
    counts = f"{len(points):,} vertices  {len(faces):,} faces"
    draw.text(
        (size[0] - 14, 10),
        counts,
        fill=(150, 162, 180),
        anchor="ra",
        font=ImageFont.load_default(),
    )
    draw.text(
        (size[0] // 4, 48),
        "front",
        fill=(180, 190, 206),
        anchor="ma",
        font=ImageFont.load_default(),
    )
    draw.text(
        (size[0] * 3 // 4, 48),
        "back",
        fill=(180, 190, 206),
        anchor="ma",
        font=ImageFont.load_default(),
    )
    target = output / "model.preview.png"
    image.save(target)
    rows = []
    for path in sorted(output.rglob("*")):
        if path.is_file() and path.name != "SHA256SUMS.txt":
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            rows.append(f"{digest}  {path.relative_to(output).as_posix()}")
    (output / "SHA256SUMS.txt").write_text(
        "\n".join(rows) + "\n", encoding="utf-8"
    )
    return image


def main():

    parser = argparse.ArgumentParser(description="Render a textured preview for one captured Roblox Model.")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    manifest = json.loads((output / "model.manifest.json").read_text(encoding="utf-8"))
    if manifest["status"] != "ready":
        raise SystemExit(f"model has no previewable geometry: {manifest['status']}")
    preview(output, manifest["source_model"])
    print(output / "model.preview.png")


if __name__ == "__main__":
    main()
