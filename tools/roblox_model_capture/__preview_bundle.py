import argparse
import base64
import io
import json
import os
import struct
from pathlib import Path

from PIL import Image


def parse_mtl(path):

    materials = {}
    current = None
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        words = line.split(maxsplit=1)
        if words[0] == "newmtl" and len(words) == 2:
            current = words[1]
            materials[current] = {"color": [1.0, 1.0, 1.0], "texture": None}
        elif words[0] == "Kd" and current:
            values = [float(value) for value in words[1].split()]
            if len(values) != 3:
                raise RuntimeError(f"material {current} has an invalid color")
            materials[current]["color"] = values
        elif words[0] == "map_Kd" and current and len(words) == 2:
            materials[current]["texture"] = words[1]
    return materials


def parse_face(value):

    fields = value.split("/")
    if len(fields) != 3 or not all(field.isdigit() for field in fields):
        raise RuntimeError(f"unsupported OBJ face vertex {value}")
    return tuple(int(field) - 1 for field in fields)


def parse_obj(path):

    positions = []
    texcoords = []
    normals = []
    objects = []
    current = None
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        words = line.split()
        if words[0] == "o":
            current = {"name": "_".join(words[1:]), "material": None, "faces": []}
            objects.append(current)
        elif words[0] == "v":
            positions.append(tuple(float(value) for value in words[1:4]))
        elif words[0] == "vt":
            texcoords.append(tuple(float(value) for value in words[1:3]))
        elif words[0] == "vn":
            normals.append(tuple(float(value) for value in words[1:4]))
        elif words[0] == "usemtl" and current:
            current["material"] = words[1]
        elif words[0] == "f" and current:
            vertices = [parse_face(value) for value in words[1:]]
            if len(vertices) < 3:
                raise RuntimeError(f"object {current['name']} has an invalid face")
            for index in range(1, len(vertices) - 1):
                current["faces"].append((vertices[0], vertices[index], vertices[index + 1]))
    if not positions or not texcoords or not normals or not objects:
        raise RuntimeError("exact preview OBJ is incomplete")
    return positions, texcoords, normals, objects


def pack_f32(values):

    flat = [component for value in values for component in value]
    return base64.b64encode(struct.pack(f"<{len(flat)}f", *flat)).decode("ascii")


def pack_u32(values):

    return base64.b64encode(struct.pack(f"<{len(values)}I", *values)).decode("ascii")


def material_texture(root, name, material, flatten):

    relative = material.get("texture")
    if not relative:
        return None, False
    source = (root / relative).resolve()
    if not source.is_file() or root not in source.parents:
        raise RuntimeError(f"material {name} texture is unavailable")
    with Image.open(source) as opened:
        image = opened.convert("RGBA")
    if flatten:
        color = tuple(round(max(0.0, min(1.0, value)) * 255) for value in material["color"])
        background = Image.new("RGBA", image.size, (*color, 255))
        image = Image.alpha_composite(background, image)
    transparent = image.getextrema()[3][0] < 255
    stream = io.BytesIO()
    image.save(stream, format="PNG", optimize=True)
    return {
        "key": name,
        "mime": "image/png",
        "data": base64.b64encode(stream.getvalue()).decode("ascii"),
    }, transparent


def build_mesh(source, positions, texcoords, normals, material, texture, transparent):

    remap = {}
    mesh_positions = []
    mesh_texcoords = []
    mesh_normals = []
    indices = []
    for face in source["faces"]:
        for vertex in face:
            if vertex not in remap:
                position_index, texture_index, normal_index = vertex
                try:
                    position = positions[position_index]
                    texcoord = texcoords[texture_index]
                    normal = normals[normal_index]
                except IndexError as error:
                    raise RuntimeError(f"object {source['name']} references missing geometry") from error
                remap[vertex] = len(mesh_positions)
                mesh_positions.append(position)
                mesh_texcoords.append(texcoord)
                mesh_normals.append(normal)
            indices.append(remap[vertex])
    if not mesh_positions or not indices:
        raise RuntimeError(f"object {source['name']} has no geometry")
    color = [round(max(0.0, min(1.0, value)) * 255) for value in material["color"]]
    return {
        "vertex_count": len(mesh_positions),
        "index_count": len(indices),
        "positions": pack_f32(mesh_positions),
        "normals": pack_f32(mesh_normals),
        "indices": pack_u32(indices),
        "uvs": pack_f32(mesh_texcoords),
        "color": [*color, 255],
        "texture": texture,
        "transparent": transparent,
    }


def exact_materials(manifest):

    result = set()
    for appearance in manifest.get("appearance", []):
        result.update(appearance.get("body_materials", []))
    return result


def model_key(manifest):

    ids = {
        int(part["asset_id"])
        for part in manifest.get("parts", [])
        if part.get("asset_id") is not None
    }
    if not ids:
        raise RuntimeError("preview bundle has no model assets")
    return ",".join(str(asset_id) for asset_id in sorted(ids))


def build_bundle(root, user):

    manifest = json.loads((root / "model.manifest.json").read_text(encoding="utf-8"))
    if manifest.get("status") != "ready" or manifest.get("pose", {}).get("mode") != "neutral":
        raise RuntimeError("preview bundle requires a ready neutral exact model")
    materials = parse_mtl(root / "model.mtl")
    positions, texcoords, normals, objects = parse_obj(root / "model.obj")
    flattened = exact_materials(manifest)
    textures = []
    material_state = {}
    meshes = []
    for source in objects:
        name = source.get("material")
        material = materials.get(name)
        if not name or material is None:
            raise RuntimeError(f"object {source['name']} has no exact material")
        if name not in material_state:
            texture, transparent = material_texture(root, name, material, name in flattened)
            material_state[name] = (texture["key"] if texture else None, transparent)
            if texture:
                textures.append(texture)
        texture, transparent = material_state[name]
        meshes.append(build_mesh(
            source,
            positions,
            texcoords,
            normals,
            material,
            texture,
            transparent,
        ))
    return {
        "format": 2,
        "source": "exact_local_cache",
        "textures": textures,
        "avatars": [{
            "user_id": int(user["id"]),
            "model_key": model_key(manifest),
            "username": user["name"],
            "display_name": user.get("displayName") or user["name"],
            "is_local": True,
            "health": 100.0,
            "max_health": 100.0,
            "distance": 0.0,
            "weapon": None,
            "meshes": meshes,
        }],
    }


def write_atomic(path, data):

    path.parent.mkdir(parents=True, exist_ok=True)
    pending = path.with_suffix(path.suffix + ".tmp")
    pending.write_bytes(data)
    os.replace(pending, path)


def main():

    parser = argparse.ArgumentParser(description="Build the app's exact local ESP preview bundle.")
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--user", type=Path, required=True)
    parser.add_argument("--install", action="store_true")
    args = parser.parse_args()
    root = args.model.resolve()
    user = json.loads(args.user.resolve().read_text(encoding="utf-8"))
    bundle = build_bundle(root, user)
    data = (json.dumps(bundle, separators=(",", ":")) + "\n").encode("utf-8")
    output = root / "esp_preview_scene.json"
    write_atomic(output, data)
    installed = None
    if args.install:
        local = Path(os.environ["LOCALAPPDATA"]) / "A7OMIC" / "avatar_models" / str(user["id"])
        installed = local / "esp_preview_scene.json"
        write_atomic(installed, data)
    print(json.dumps({
        "output": str(output),
        "installed": str(installed) if installed else None,
        "meshes": len(bundle["avatars"][0]["meshes"]),
        "textures": len(bundle["textures"]),
        "bytes": len(data),
    }))


if __name__ == "__main__":
    main()
