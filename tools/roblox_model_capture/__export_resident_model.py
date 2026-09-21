import argparse
import hashlib
import json
import math
import re
import shutil
import struct
from pathlib import Path

from __classic_composite import compose


__body_parts = {
    "Head",
    "UpperTorso",
    "LowerTorso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
}

__identity_rotation = [
    1.0, 0.0, 0.0,
    0.0, 1.0, 0.0,
    0.0, 0.0, 1.0,
]

__neutral_joints = [
    ("HumanoidRootPart", "LowerTorso", "RootRigAttachment"),
    ("LowerTorso", "UpperTorso", "WaistRigAttachment"),
    ("UpperTorso", "Head", "NeckRigAttachment"),
    ("UpperTorso", "LeftUpperArm", "LeftShoulderRigAttachment"),
    ("LeftUpperArm", "LeftLowerArm", "LeftElbowRigAttachment"),
    ("LeftLowerArm", "LeftHand", "LeftWristRigAttachment"),
    ("UpperTorso", "RightUpperArm", "RightShoulderRigAttachment"),
    ("RightUpperArm", "RightLowerArm", "RightElbowRigAttachment"),
    ("RightLowerArm", "RightHand", "RightWristRigAttachment"),
    ("LowerTorso", "LeftUpperLeg", "LeftHipRigAttachment"),
    ("LeftUpperLeg", "LeftLowerLeg", "LeftKneeRigAttachment"),
    ("LeftLowerLeg", "LeftFoot", "LeftAnkleRigAttachment"),
    ("LowerTorso", "RightUpperLeg", "RightHipRigAttachment"),
    ("RightUpperLeg", "RightLowerLeg", "RightKneeRigAttachment"),
    ("RightLowerLeg", "RightFoot", "RightAnkleRigAttachment"),
]

__body_materials = {
    "UpperTorso": "body_torso",
    "LowerTorso": "body_torso",
    "LeftUpperArm": "body_left_arm",
    "LeftLowerArm": "body_left_arm",
    "LeftHand": "body_left_arm",
    "RightUpperArm": "body_right_arm",
    "RightLowerArm": "body_right_arm",
    "RightHand": "body_right_arm",
    "LeftUpperLeg": "body_left_leg",
    "LeftLowerLeg": "body_left_leg",
    "LeftFoot": "body_left_leg",
    "RightUpperLeg": "body_right_leg",
    "RightLowerLeg": "body_right_leg",
    "RightFoot": "body_right_leg",
}


def asset_id(value):
    found = re.findall(r"\d+", str(value or ""))
    return found[-1] if found else None


def safe_name(value):
    result = re.sub(r"[^a-zA-Z0-9_.-]+", "_", str(value or "part")).strip("_")
    return result or "part"


def dot(matrix, vector):
    return [
        matrix[0] * vector[0] + matrix[1] * vector[1] + matrix[2] * vector[2],
        matrix[3] * vector[0] + matrix[4] * vector[1] + matrix[5] * vector[2],
        matrix[6] * vector[0] + matrix[7] * vector[1] + matrix[8] * vector[2],
    ]


def normalize(vector):
    length = math.sqrt(sum(value * value for value in vector))
    if not math.isfinite(length) or length <= 1e-10:
        return [0.0, 1.0, 0.0]
    return [value / length for value in vector]


def canonical_front(vector):
    return [-vector[0], vector[1], -vector[2]]


def read_geometry(folder, row):
    vertex_bytes = (folder / row["vertices_file"]).read_bytes()
    face_bytes = (folder / row["faces_file"]).read_bytes()
    if hashlib.sha256(vertex_bytes).hexdigest() != row["vertices_sha256"]:
        raise RuntimeError(f"resident vertex hash changed for mesh {row['asset_id']}")
    if hashlib.sha256(face_bytes).hexdigest() != row["faces_sha256"]:
        raise RuntimeError(f"resident face hash changed for mesh {row['asset_id']}")
    if len(vertex_bytes) % 40 or len(face_bytes) % 12:
        raise RuntimeError(f"resident geometry stride is invalid for mesh {row['asset_id']}")
    vertices = []
    for offset in range(0, len(vertex_bytes), 40):
        data = vertex_bytes[offset:offset + 40]
        vertices.append({
            "position": struct.unpack_from("<3f", data, 0),
            "normal": struct.unpack_from("<3f", data, 12),
            "uv": struct.unpack_from("<2f", data, 24),
        })
    indices = list(struct.unpack(f"<{len(face_bytes) // 4}I", face_bytes))
    return vertex_bytes, face_bytes, vertices, indices


def bounds(vertices):
    minimum = list(vertices[0]["position"])
    maximum = list(vertices[0]["position"])
    for vertex in vertices[1:]:
        for axis, value in enumerate(vertex["position"]):
            minimum[axis] = min(minimum[axis], value)
            maximum[axis] = max(maximum[axis], value)
    return {
        "minimum": minimum,
        "maximum": maximum,
        "center": [(minimum[index] + maximum[index]) * 0.5 for index in range(3)],
        "extent": [max(maximum[index] - minimum[index], 0.0001) for index in range(3)],
    }


def add(left, right):
    return [left[index] + right[index] for index in range(3)]


def subtract(left, right):
    return [left[index] - right[index] for index in range(3)]


def neutral_pose(snapshot):
    parts = snapshot.get("model", {}).get("parts", [])
    body = {
        part["name"]: part
        for part in parts
        if part.get("name") in __body_parts or part.get("name") == "HumanoidRootPart"
    }
    instances = snapshot.get("model", {}).get("instances", [])
    attachments = {
        (item.get("parent_path"), item.get("name")): item.get("properties", {}).get("position")
        for item in instances
        if item.get("class") == "Attachment"
        and item.get("properties", {}).get("position") is not None
    }

    def attachment(part, name):
        value = attachments.get((part["path"], name))
        if value is None:
            raise RuntimeError(f"neutral pose is missing {part['name']}/{name}")
        return value

    if "HumanoidRootPart" not in body:
        raise RuntimeError("neutral pose has no HumanoidRootPart")
    transforms = {
        body["HumanoidRootPart"]["path"]: {
            "position": [0.0, 0.0, 0.0],
            "rotation": __identity_rotation,
            "source": "neutral_root",
        }
    }
    evidence = []
    for parent_name, child_name, attachment_name in __neutral_joints:
        parent = body.get(parent_name)
        child = body.get(child_name)
        if parent is None or child is None:
            raise RuntimeError(f"neutral pose is missing {parent_name} or {child_name}")
        parent_transform = transforms.get(parent["path"])
        if parent_transform is None:
            raise RuntimeError(f"neutral pose chain reached {child_name} before {parent_name}")
        position = add(
            parent_transform["position"],
            subtract(
                attachment(parent, attachment_name),
                attachment(child, attachment_name),
            ),
        )
        transforms[child["path"]] = {
            "position": position,
            "rotation": __identity_rotation,
            "source": f"{parent_name}/{attachment_name}->{child_name}/{attachment_name}",
        }
        evidence.append({
            "parent": parent_name,
            "child": child_name,
            "attachment": attachment_name,
        })
    head = body["Head"]
    for part in parts:
        if part.get("name") != "Handle" or float(part.get("transparency") or 0.0) >= 0.98:
            continue
        candidates = [
            (name, position)
            for (parent_path, name), position in attachments.items()
            if parent_path == part["path"] and (head["path"], name) in attachments
        ]
        if len(candidates) != 1:
            raise RuntimeError(f"neutral accessory attachment is ambiguous for {part['path']}")
        name, handle_attachment = candidates[0]
        position = add(
            transforms[head["path"]]["position"],
            subtract(attachment(head, name), handle_attachment),
        )
        transforms[part["path"]] = {
            "position": position,
            "rotation": __identity_rotation,
            "source": f"Head/{name}->{part['path']}/{name}",
        }
        evidence.append({
            "parent": "Head",
            "child": part["path"],
            "attachment": name,
        })
    return transforms, evidence


def texture_references(snapshot):
    references = {}
    for part in snapshot.get("model", {}).get("parts", []):
        identifier = asset_id(part.get("texture_id"))
        if identifier:
            references[part["path"]] = identifier
    for item in snapshot.get("model", {}).get("instances", []):
        if item.get("class") != "SurfaceAppearance":
            continue
        identifier = asset_id(item.get("properties", {}).get("color_map"))
        parent = item.get("parent_path")
        if identifier and parent:
            references[parent] = identifier
    return references


def material_for(part, textures, body_textures):
    path = part["path"]
    name = part["name"]
    texture = textures.get(path)
    if texture:
        return f"asset_{texture}", texture
    body_material = __body_materials.get(name)
    if body_material and body_material in body_textures:
        return body_material, None
    if "RoundGlasses" in path:
        return "round_glasses", None
    if "Accessory (cat)" in path:
        return "cat_hat", None
    if "Messy Curly Hair" in path:
        return "messy_curly_hair", None
    if name == "Head":
        return "head", None
    if name in __body_parts:
        return "body", None
    return "default", None


def default_materials(body_color, face_material):
    colors = {
        "body": body_color,
        "body_torso": body_color,
        "body_left_arm": body_color,
        "body_right_arm": body_color,
        "body_left_leg": body_color,
        "body_right_leg": body_color,
        "head": body_color,
        "round_glasses": [0.08, 0.07, 0.06],
        "cat_hat": [0.55, 0.34, 0.20],
        "messy_curly_hair": [0.07, 0.045, 0.03],
        "default": [0.55, 0.57, 0.62],
    }
    if face_material:
        colors[face_material] = body_color
    return colors


def parse_color(value):
    values = [float(item.strip()) for item in value.split(",")]
    if len(values) != 3:
        raise RuntimeError("body color must contain three comma-separated channels")
    if any(item > 1.0 for item in values):
        values = [item / 255.0 for item in values]
    if not all(math.isfinite(item) and 0.0 <= item <= 1.0 for item in values):
        raise RuntimeError("body color channels must be in 0..1 or 0..255")
    return values


def transform_geometry(vertices, part, transform):
    source = bounds(vertices)
    scale = [abs(part["size"][axis]) / source["extent"][axis] for axis in range(3)]
    transformed = []
    normals = []
    for vertex in vertices:
        local = [
            (vertex["position"][axis] - source["center"][axis]) * scale[axis]
            for axis in range(3)
        ]
        world = dot(transform["rotation"], local)
        world = [world[axis] + transform["position"][axis] for axis in range(3)]
        transformed.append(canonical_front(world))
        normal = [vertex["normal"][axis] / max(scale[axis], 1e-10) for axis in range(3)]
        transformed_normal = dot(transform["rotation"], normal)
        normals.append(normalize(canonical_front(transformed_normal)))
    return source, scale, transformed, normals


def write_mtl(path, used_materials, texture_files, body_color, face_material):
    colors = default_materials(body_color, face_material)
    lines = ["# materials for exact resident Roblox character snapshot"]
    for material in sorted(used_materials):
        color = colors.get(material, [1.0, 1.0, 1.0])
        lines.extend([
            f"newmtl {material}",
            f"Kd {color[0]} {color[1]} {color[2]}",
            "Ka 0.03 0.03 0.03",
            "Ks 0.08 0.08 0.08",
            "Ns 24",
        ])
        texture = texture_files.get(material)
        if texture:
            lines.append(f"map_Kd {texture}")
        lines.append("")
    path.write_text("\n".join(lines), encoding="utf-8")


def write_checksums(output):
    rows = []
    for path in sorted(output.rglob("*")):
        if path.is_file() and path.name != "SHA256SUMS.txt":
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            rows.append(f"{digest}  {path.relative_to(output).as_posix()}")
    (output / "SHA256SUMS.txt").write_text("\n".join(rows) + "\n", encoding="utf-8")


def copy_cache_texture(source, wrapper, output, cache_key):
    folder = output / "cache_payloads" / cache_key
    folder.mkdir(parents=True, exist_ok=True)
    payload = folder / "payload.png"
    shutil.copy2(source, payload)
    raw = None
    if wrapper:
        raw = folder / "raw.rbxcache"
        shutil.copy2(wrapper, raw)
    return {
        "cache_key": cache_key,
        "payload_file": payload.relative_to(output).as_posix(),
        "payload_sha256": hashlib.sha256(payload.read_bytes()).hexdigest(),
        "raw_file": raw.relative_to(output).as_posix() if raw else None,
        "raw_sha256": hashlib.sha256(raw.read_bytes()).hexdigest() if raw else None,
    }


def prepare_clothes(args, output):
    values = [
        args.shirt_template,
        args.pants_template,
        args.compositor,
        args.shirt_asset_id,
        args.pants_asset_id,
        args.shirt_cache_key,
        args.pants_cache_key,
    ]
    if not any(values):
        return {}, [], []
    if not all(values):
        raise RuntimeError("shirt, pants, compositor, asset IDs, and cache keys must be supplied together")
    shirt = copy_cache_texture(
        args.shirt_template.resolve(),
        args.shirt_cache_wrapper.resolve() if args.shirt_cache_wrapper else None,
        output,
        args.shirt_cache_key,
    )
    pants = copy_cache_texture(
        args.pants_template.resolve(),
        args.pants_cache_wrapper.resolve() if args.pants_cache_wrapper else None,
        output,
        args.pants_cache_key,
    )
    compositor_folder = output / "compositor"
    compositor_folder.mkdir(parents=True, exist_ok=True)
    compositor_rows = []
    for name in (
        "R15CompositTorsoBase.mesh",
        "R15CompositLeftArmBase.mesh",
        "R15CompositRightArmBase.mesh",
    ):
        source = args.compositor.resolve() / name
        target = compositor_folder / name
        shutil.copy2(source, target)
        compositor_rows.append({
            "file": target.relative_to(output).as_posix(),
            "sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
        })
    composite_folder = output / "textures" / "classic_clothes"
    composite = compose(
        output / shirt["payload_file"],
        output / pants["payload_file"],
        compositor_folder,
        composite_folder,
    )
    files = composite["textures"]
    body_textures = {
        "body_torso": f"textures/classic_clothes/{files['torso_shirt']}",
        "body_left_arm": f"textures/classic_clothes/{files['left_shirt']}",
        "body_right_arm": f"textures/classic_clothes/{files['right_shirt']}",
        "body_left_leg": f"textures/classic_clothes/{files['left_pants']}",
        "body_right_leg": f"textures/classic_clothes/{files['right_pants']}",
    }
    appearance = [
        {
            "kind": "shirt",
            "asset_id": str(args.shirt_asset_id),
            "catalog_item_id": str(args.shirt_catalog_id) if args.shirt_catalog_id else None,
            "source": "exact_cache",
            **shirt,
            "body_materials": ["body_torso", "body_left_arm", "body_right_arm"],
        },
        {
            "kind": "pants",
            "asset_id": str(args.pants_asset_id),
            "catalog_item_id": str(args.pants_catalog_id) if args.pants_catalog_id else None,
            "source": "exact_cache",
            **pants,
            "body_materials": ["body_torso", "body_left_leg", "body_right_leg"],
        },
    ]
    return body_textures, appearance, compositor_rows


def main():
    parser = argparse.ArgumentParser(description="Assemble a live character from exact resident Roblox meshes.")
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--resident", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--texture-map", type=Path)
    parser.add_argument("--shirt-template", type=Path)
    parser.add_argument("--pants-template", type=Path)
    parser.add_argument("--compositor", type=Path)
    parser.add_argument("--shirt-cache-wrapper", type=Path)
    parser.add_argument("--pants-cache-wrapper", type=Path)
    parser.add_argument("--shirt-asset-id")
    parser.add_argument("--pants-asset-id")
    parser.add_argument("--shirt-catalog-id")
    parser.add_argument("--pants-catalog-id")
    parser.add_argument("--shirt-cache-key")
    parser.add_argument("--pants-cache-key")
    parser.add_argument("--body-color", default="0.64,0.64,0.66")
    parser.add_argument("--body-color-id")
    parser.add_argument("--body-color-source", default="capture_unavailable_fallback")
    args = parser.parse_args()
    snapshot = json.loads(args.snapshot.read_text(encoding="utf-8"))
    body_color = parse_color(args.body_color)
    resident_file = args.resident.resolve()
    resident = json.loads(resident_file.read_text(encoding="utf-8"))
    if resident.get("pid") != snapshot.get("capture", {}).get("pid"):
        raise RuntimeError("resident geometry PID does not match the live snapshot")
    exact = {
        row["asset_id"]: row
        for row in resident.get("meshes", [])
        if row.get("status") == "exact_resident"
    }
    output = args.output.resolve()
    geometry_output = output / "geometry"
    geometry_output.mkdir(parents=True, exist_ok=True)
    texture_files = {}
    if args.texture_map:
        texture_files = json.loads(args.texture_map.read_text(encoding="utf-8"))
    body_textures, appearance, compositor_rows = prepare_clothes(args, output)
    transforms, pose_evidence = neutral_pose(snapshot)
    textures = texture_references(snapshot)
    obj_lines = [
        "# exact typed-resident Roblox character snapshot",
        "mtllib model.mtl",
    ]
    part_rows = []
    used_materials = set()
    offset = 1
    visible = [
        part for part in snapshot.get("model", {}).get("parts", [])
        if float(part.get("transparency") or 0.0) < 0.98
    ]
    for part in visible:
        identifier = asset_id(part.get("mesh_id"))
        row = exact.get(identifier)
        if not identifier or row is None:
            part_rows.append({
                "path": part.get("path"),
                "asset_id": identifier,
                "status": "unresolved",
            })
            continue
        vertex_bytes, face_bytes, vertices, indices = read_geometry(resident_file.parent, row)
        transform = transforms.get(part["path"])
        if transform is None:
            raise RuntimeError(f"visible mesh has no exact neutral transform: {part['path']}")
        source, scale, points, normals = transform_geometry(vertices, part, transform)
        material, texture = material_for(part, textures, body_textures)
        used_materials.add(material)
        group = safe_name(part["path"])
        obj_lines.extend([f"o {group}", f"g {group}", f"usemtl {material}"])
        obj_lines.extend(f"v {point[0]} {point[1]} {point[2]}" for point in points)
        obj_lines.extend(f"vt {vertex['uv'][0]} {1.0 - vertex['uv'][1]}" for vertex in vertices)
        obj_lines.extend(f"vn {normal[0]} {normal[1]} {normal[2]}" for normal in normals)
        for face in range(0, len(indices), 3):
            values = [indices[face + index] + offset for index in range(3)]
            obj_lines.append("f " + " ".join(f"{value}/{value}/{value}" for value in values))
        offset += len(vertices)
        raw_prefix = f"{identifier}_{safe_name(part['name']).lower()}"
        vertex_target = geometry_output / f"{raw_prefix}.vertices.bin"
        face_target = geometry_output / f"{raw_prefix}.faces.bin"
        obj_target = geometry_output / f"{raw_prefix}.resident.obj"
        vertex_target.write_bytes(vertex_bytes)
        face_target.write_bytes(face_bytes)
        shutil.copy2(resident_file.parent / row["obj_file"], obj_target)
        part_rows.append({
            "name": part["name"],
            "path": part["path"],
            "asset_id": identifier,
            "asset_key": row["asset_key"],
            "status": "exact_resident",
            "material": material,
            "texture_asset_id": texture,
            "neutral_position": transform["position"],
            "neutral_rotation": transform["rotation"],
            "pose_source": transform["source"],
            "vertices": len(vertices),
            "triangles": len(indices) // 3,
            "source_bounds": source,
            "fit_scale": scale,
            "vertices_sha256": row["vertices_sha256"],
            "faces_sha256": row["faces_sha256"],
            "vertices_file": vertex_target.relative_to(output).as_posix(),
            "faces_file": face_target.relative_to(output).as_posix(),
            "resident_obj": obj_target.relative_to(output).as_posix(),
        })
    (output / "model.obj").write_text("\n".join(obj_lines) + "\n", encoding="utf-8")
    material_textures = {}
    for path, asset in textures.items():
        file = texture_files.get(asset)
        if file:
            material_textures[f"asset_{asset}"] = file
    material_textures.update(body_textures)
    head = next(
        (part for part in snapshot.get("model", {}).get("parts", []) if part.get("name") == "Head"),
        None,
    )
    face_asset = textures.get(head["path"]) if head else None
    face_file = texture_files.get(face_asset) if face_asset else None
    if face_asset and face_file:
        face_path = output / face_file
        if not face_path.is_file() and args.texture_map:
            face_path = args.texture_map.resolve().parent / face_file
        if not face_path.is_file():
            raise RuntimeError(f"exact face texture is missing: {face_file}")
        appearance.append({
            "kind": "face",
            "asset_id": str(face_asset),
            "source": "exact_cache",
            "cache_key": Path(face_file).parent.name,
            "payload_file": face_file,
            "payload_sha256": hashlib.sha256(face_path.read_bytes()).hexdigest(),
            "body_materials": [f"asset_{face_asset}"],
        })
    face_material = f"asset_{face_asset}" if face_asset else None
    write_mtl(
        output / "model.mtl",
        used_materials,
        material_textures,
        body_color,
        face_material,
    )
    shutil.copy2(args.snapshot, output / "model.snapshot.json")
    shutil.copy2(resident_file, output / "resident_meshes.json")
    manifest = {
        "format": 3,
        "status": "ready" if part_rows and all(row["status"] == "exact_resident" for row in part_rows) else "partial",
        "source": "exact typed resident Roblox meshes reconstructed in a neutral attachment pose",
        "selector": snapshot.get("capture", {}).get("selector"),
        "source_model": snapshot.get("model", {}).get("source_name"),
        "source_path": snapshot.get("model", {}).get("source_path"),
        "pid": snapshot.get("capture", {}).get("pid"),
        "place_id": snapshot.get("capture", {}).get("place_id"),
        "root_localized": True,
        "pose": {
            "mode": "neutral",
            "source": "captured exact R15 rig and accessory attachments",
            "rotations": "identity",
            "joints": pose_evidence,
        },
        "up_axis": "+Y",
        "front_axis": "+Z",
        "canonical_yaw_degrees": 180,
        "visible_source_part_count": len(visible),
        "exported_part_count": sum(row["status"] == "exact_resident" for row in part_rows),
        "unresolved_mesh_parts": sum(row["status"] != "exact_resident" for row in part_rows),
        "vertices": sum(row.get("vertices", 0) for row in part_rows),
        "faces": sum(row.get("triangles", 0) for row in part_rows),
        "obj": "model.obj",
        "mtl": "model.mtl",
        "snapshot": "model.snapshot.json",
        "resident_manifest": "resident_meshes.json",
        "asset_references": snapshot.get("model", {}).get("asset_references", []),
        "appearance": appearance,
        "body_color": {
            "brick_color_id": int(args.body_color_id) if args.body_color_id else None,
            "rgb_srgb": body_color,
            "source": args.body_color_source,
        },
        "compositor_meshes": compositor_rows,
        "parts": part_rows,
    }
    (output / "model.manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    write_checksums(output)
    print(json.dumps({
        "status": manifest["status"],
        "parts": manifest["exported_part_count"],
        "vertices": manifest["vertices"],
        "faces": manifest["faces"],
        "unresolved": manifest["unresolved_mesh_parts"],
    }))


if __name__ == "__main__":
    main()
