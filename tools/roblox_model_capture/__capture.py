import ctypes
import argparse
import json
import math
import re
import struct
from ctypes import wintypes
from datetime import datetime, timezone
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
OFFSETS = json.loads((ROOT / "apps/desktop" / "offsets" / "__offsets.json").read_text(encoding="utf-8"))["Offsets"]

PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_READ = 0x0010
LIST_MODULES_ALL = 0x03

kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)


class Reader:
    def __init__(self, pid):
        self.pid = pid
        self.handle = kernel32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
        if not self.handle:
            raise OSError(ctypes.get_last_error(), "OpenProcess failed")

    def close(self):
        if self.handle:
            kernel32.CloseHandle(self.handle)
            self.handle = None

    def bytes(self, address, size):
        buffer = (ctypes.c_ubyte * size)()
        read = ctypes.c_size_t()
        if not kernel32.ReadProcessMemory(self.handle, ctypes.c_void_p(address), buffer, size, ctypes.byref(read)):
            raise OSError(ctypes.get_last_error(), f"ReadProcessMemory failed at 0x{address:x}")
        if read.value != size:
            raise OSError(f"short read at 0x{address:x}: {read.value}/{size}")
        return bytes(buffer)

    def value(self, fmt, address):
        return struct.unpack(fmt, self.bytes(address, struct.calcsize(fmt)))[0]

    def ptr(self, address):
        return self.value("<Q", address)

    def string(self, address):
        length = self.value("<Q", address + OFFSETS["Misc"]["StringLength"])
        if length > 255:
            raise ValueError("invalid Roblox string")
        data = self.ptr(address) if length >= 16 else address
        return self.bytes(data, length).decode("utf-8")

    def module_base(self):
        modules = (wintypes.HMODULE * 1024)()
        needed = wintypes.DWORD()
        if not psapi.EnumProcessModulesEx(
            self.handle,
            modules,
            ctypes.sizeof(modules),
            ctypes.byref(needed),
            LIST_MODULES_ALL,
        ):
            raise OSError(ctypes.get_last_error(), "EnumProcessModulesEx failed")
        return ctypes.cast(modules[0], ctypes.c_void_p).value


def processes_named(executable):
    ids = (wintypes.DWORD * 4096)()
    needed = wintypes.DWORD()
    if not psapi.EnumProcesses(ids, ctypes.sizeof(ids), ctypes.byref(needed)):
        raise OSError(ctypes.get_last_error(), "EnumProcesses failed")
    matches = []
    for pid in ids[: needed.value // ctypes.sizeof(wintypes.DWORD)]:
        if not pid:
            continue
        handle = kernel32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
        if not handle:
            continue
        try:
            path = ctypes.create_unicode_buffer(32768)
            size = wintypes.DWORD(len(path))
            if kernel32.QueryFullProcessImageNameW(handle, 0, path, ctypes.byref(size)):
                if Path(path.value).name.lower() == executable.lower():
                    matches.append(pid)
        finally:
            kernel32.CloseHandle(handle)
    return matches


def safe(call, fallback=None):
    try:
        return call()
    except (OSError, ValueError, struct.error, UnicodeDecodeError):
        return fallback


def instance_name(reader, address):
    container = safe(lambda: reader.ptr(address + OFFSETS["Instance"]["NameContainer"]), 0)
    return safe(lambda: reader.string(container + OFFSETS["Instance"]["Name"]), "") if container else ""


def class_name(reader, address):
    descriptor = safe(lambda: reader.ptr(address + OFFSETS["Instance"]["ClassDescriptor"]), 0)
    name = safe(lambda: reader.ptr(descriptor + OFFSETS["Instance"]["ClassName"]), 0) if descriptor else 0
    return safe(lambda: reader.string(name), "") if name else ""


def children(reader, address):
    listing = safe(lambda: reader.ptr(address + OFFSETS["Instance"]["ChildrenStart"]), 0)
    if not listing:
        return []
    start = safe(lambda: reader.ptr(listing), 0)
    end = safe(lambda: reader.ptr(listing + OFFSETS["Instance"]["ChildrenEnd"]), 0)
    if not start or end < start:
        return []
    count = min((end - start) // 0x10, 4096)
    result = []
    for index in range(count):
        child = safe(lambda index=index: reader.ptr(start + index * 0x10), 0)
        if child:
            result.append(child)
    return result


def descendants(reader, root, limit=50000):
    found = []
    stack = list(reversed(children(reader, root)))
    while stack and len(found) < limit:
        address = stack.pop()
        found.append(address)
        stack.extend(reversed(children(reader, address)))
    return found


def find_child_class(reader, root, wanted):
    for child in children(reader, root):
        if class_name(reader, child) == wanted:
            return child
    return 0


def vector(reader, address, count):
    return list(struct.unpack("<" + "f" * count, reader.bytes(address, count * 4)))


def mesh_id(reader, address, klass):
    if klass == "MeshPart":
        return safe(lambda: reader.string(address + OFFSETS["MeshPart"]["MeshId"]), "")
    if klass == "UnionOperation":
        return safe(lambda: reader.string(address + OFFSETS["UnionOperation"]["AssetId"]), "")
    for child in children(reader, address):
        if class_name(reader, child) == "SpecialMesh":
            return safe(lambda: reader.string(child + OFFSETS["SpecialMesh"]["MeshId"]), "")
    return ""


def special_mesh_scale(reader, address):
    for child in children(reader, address):
        if class_name(reader, child) == "SpecialMesh":
            return safe(lambda: vector(reader, child + OFFSETS["SpecialMesh"]["Scale"], 3), None)
    return None


def string_property(reader, address, section, key):
    return safe(lambda: reader.string(address + OFFSETS[section][key]), "")


def color_property(reader, address, section, key):
    if section == "BasePart":
        packed = safe(lambda: reader.value("<I", address + OFFSETS[section][key]), None)
        if packed is None:
            return None
        return [
            (packed & 0xff) / 255.0,
            ((packed >> 8) & 0xff) / 255.0,
            ((packed >> 16) & 0xff) / 255.0,
        ]
    color = safe(lambda: vector(reader, address + OFFSETS[section][key], 3), None)
    if color is None or not all(math.isfinite(value) and 0.0 <= value <= 1.0 for value in color):
        return None
    return color


def capture_part(reader, address, path):
    klass = class_name(reader, address)
    base_parts = {
        "MeshPart", "Part", "UnionOperation", "WedgePart", "CornerWedgePart",
        "TrussPart", "Seat", "VehicleSeat", "SpawnLocation",
    }
    if klass not in base_parts:
        return None
    primitive = safe(lambda: reader.ptr(address + OFFSETS["BasePart"]["Primitive"]), 0)
    if not primitive:
        return None
    position = safe(lambda: vector(reader, primitive + OFFSETS["Primitive"]["Position"], 3), None)
    rotation = safe(lambda: vector(reader, primitive + OFFSETS["Primitive"]["Rotation"], 9), None)
    size = safe(lambda: vector(reader, primitive + OFFSETS["Primitive"]["Size"], 3), None)
    if position is None or rotation is None or size is None:
        return None
    return {
        "address": address,
        "name": instance_name(reader, address),
        "class": klass,
        "path": path,
        "position": position,
        "rotation": rotation,
        "size": size,
        "transparency": safe(lambda: reader.value("<f", address + OFFSETS["BasePart"]["Transparency"]), 0.0),
        "reflectance": safe(lambda: reader.value("<f", address + OFFSETS["BasePart"]["Reflectance"]), None),
        "color": color_property(reader, address, "BasePart", "Color3"),
        "shape": safe(lambda: reader.value("<B", address + OFFSETS["BasePart"]["Shape"]), None),
        "mesh_id": mesh_id(reader, address, klass),
        "texture_id": string_property(reader, address, "MeshPart", "Texture") if klass == "MeshPart" else "",
        "special_mesh_scale": special_mesh_scale(reader, address),
    }


def capture_properties(reader, address, klass, part):
    properties = {}
    if part:
        properties.update({
            "position": part["position"],
            "rotation": part["rotation"],
            "size": part["size"],
            "transparency": part["transparency"],
            "reflectance": part["reflectance"],
            "color": part["color"],
            "shape": part["shape"],
            "mesh_id": part["mesh_id"],
            "texture_id": part["texture_id"],
            "special_mesh_scale": part["special_mesh_scale"],
        })
    elif klass in {"Shirt", "Pants", "ShirtGraphic"}:
        properties.update({
            "template": string_property(reader, address, "Clothing", "Template"),
            "color": color_property(reader, address, "Clothing", "Color3"),
        })
    elif klass == "CharacterMesh":
        properties.update({
            "base_texture_id": string_property(reader, address, "CharacterMesh", "BaseTextureId"),
            "overlay_texture_id": string_property(reader, address, "CharacterMesh", "OverlayTextureId"),
            "mesh_id": string_property(reader, address, "CharacterMesh", "MeshId"),
            "body_part": safe(lambda: reader.value("<i", address + OFFSETS["CharacterMesh"]["BodyPart"]), None),
        })
    elif klass in {"Decal", "Texture"}:
        properties["texture"] = string_property(reader, address, "Textures", f"{klass}_Texture")
    elif klass == "SurfaceAppearance":
        properties.update({
            "alpha_mode": safe(lambda: reader.value("<i", address + OFFSETS["SurfaceAppearance"]["AlphaMode"]), None),
            "color": color_property(reader, address, "SurfaceAppearance", "Color"),
            "color_map": string_property(reader, address, "SurfaceAppearance", "ColorMap"),
            "metalness_map": string_property(reader, address, "SurfaceAppearance", "MetalnessMap"),
            "normal_map": string_property(reader, address, "SurfaceAppearance", "NormalMap"),
            "roughness_map": string_property(reader, address, "SurfaceAppearance", "RoughnessMap"),
            "emissive_mask": string_property(reader, address, "SurfaceAppearance", "EmissiveMaskContent"),
            "emissive_strength": safe(lambda: reader.value("<f", address + OFFSETS["SurfaceAppearance"]["EmissiveStrength"]), None),
            "emissive_tint": color_property(reader, address, "SurfaceAppearance", "EmissiveTint"),
        })
    elif klass == "SpecialMesh":
        properties.update({
            "mesh_id": string_property(reader, address, "SpecialMesh", "MeshId"),
            "scale": safe(lambda: vector(reader, address + OFFSETS["SpecialMesh"]["Scale"], 3), None),
        })
    elif klass == "Attachment":
        properties["position"] = safe(lambda: vector(reader, address + OFFSETS["Attachment"]["Position"], 3), None)
    elif klass == "Humanoid":
        properties.update({
            "display_name": string_property(reader, address, "Humanoid", "DisplayName"),
            "rig_type": safe(lambda: reader.value("<i", address + OFFSETS["Humanoid"]["RigType"]), None),
            "hip_height": safe(lambda: reader.value("<f", address + OFFSETS["Humanoid"]["HipHeight"]), None),
        })
    elif klass == "Animation":
        properties["animation_id"] = string_property(reader, address, "Misc", "AnimationId")
    elif klass == "StringValue":
        properties["value"] = string_property(reader, address, "Misc", "Value")
    elif klass == "NumberValue":
        properties["value"] = safe(lambda: reader.value("<d", address + OFFSETS["Misc"]["Value"]), None)
    elif klass == "Vector3Value":
        properties["value"] = safe(lambda: vector(reader, address + OFFSETS["Misc"]["Value"], 3), None)
    elif klass == "Sound":
        properties.update({
            "sound_id": string_property(reader, address, "Sound", "SoundId"),
            "volume": safe(lambda: reader.value("<f", address + OFFSETS["Sound"]["Volume"]), None),
            "playback_speed": safe(lambda: reader.value("<f", address + OFFSETS["Sound"]["PlaybackSpeed"]), None),
        })
    elif klass in {"Weld", "Motor6D"}:
        properties.update({
            "part0_address": safe(lambda: reader.ptr(address + OFFSETS["Weld"]["Part0"]), 0),
            "part1_address": safe(lambda: reader.ptr(address + OFFSETS["Weld"]["Part1"]), 0),
        })
    elif klass == "WeldConstraint":
        properties.update({
            "part0_address": safe(lambda: reader.ptr(address + OFFSETS["WeldConstraint"]["Part0"]), 0),
            "part1_address": safe(lambda: reader.ptr(address + OFFSETS["WeldConstraint"]["Part1"]), 0),
        })
    return properties


def asset_references(instances):
    references = []
    seen = set()
    for item in instances:
        for key, value in item["properties"].items():
            if not isinstance(value, str) or not value:
                continue
            lower = key.casefold()
            if not any(token in lower for token in ("asset", "mesh", "texture", "map", "template", "emissive", "animation", "sound")):
                continue
            identifiers = re.findall(r"\d+", value)
            identifier = identifiers[-1] if identifiers else None
            unique = (item["path"], key, value)
            if unique in seen:
                continue
            seen.add(unique)
            references.append({
                "path": item["path"],
                "class": item["class"],
                "property": key,
                "value": value,
                "asset_id": identifier,
            })
    return references


def capture_model(reader, address, source_path):
    root_name = instance_name(reader, address)
    parts = []
    instances = [{
        "address": address,
        "name": root_name,
        "class": class_name(reader, address),
        "path": root_name,
        "parent_path": None,
        "properties": {},
    }]
    stack = [(child, root_name) for child in reversed(children(reader, address))]
    while stack:
        current, parent_path = stack.pop()
        name = instance_name(reader, current)
        path = f"{parent_path}/{name}" if name else parent_path
        part = capture_part(reader, current, path)
        if part:
            parts.append(part)
        klass = class_name(reader, current)
        instances.append({
            "address": current,
            "name": name,
            "class": klass,
            "path": path,
            "parent_path": parent_path,
            "properties": capture_properties(reader, current, klass, part),
        })
        stack.extend((child, path) for child in reversed(children(reader, current)))
    path_by_address = {item["address"]: item["path"] for item in instances}
    for item in instances:
        properties = item["properties"]
        if "part0_address" in properties:
            properties["part0_path"] = path_by_address.get(properties["part0_address"])
            properties["part1_path"] = path_by_address.get(properties["part1_address"])
    counts = {}
    for item in instances:
        counts[item["class"]] = counts.get(item["class"], 0) + 1
    references = asset_references(instances)
    return {
        "address": address,
        "source_name": root_name,
        "source_class": class_name(reader, address),
        "source_path": source_path,
        "part_count": len(parts),
        "instance_count": len(instances),
        "class_counts": dict(sorted(counts.items())),
        "asset_reference_count": len(references),
        "asset_references": references,
        "instances": instances,
        "parts": parts,
    }


def model_candidates(reader, workspace, selector):
    wanted = selector.replace("\\", "/").strip("/").casefold()
    path_match = "/" in wanted
    result = []
    stack = [(child, "Workspace") for child in reversed(children(reader, workspace))]
    while stack:
        address, parent_path = stack.pop()
        name = instance_name(reader, address)
        current_path = f"{parent_path}/{name}" if name else parent_path
        normalized = current_path.casefold()
        if class_name(reader, address) == "Model":
            matched = normalized.endswith(wanted) if path_match else name.casefold() == wanted
            if matched:
                result.append({"address": address, "path": current_path})
        stack.extend((child, current_path) for child in reversed(children(reader, address)))
    return result


def main():
    parser = argparse.ArgumentParser(description="Capture one Roblox Model and all descendant BaseParts.")
    parser.add_argument("--model", required=True)
    parser.add_argument("--index", type=int, default=0)
    parser.add_argument("--pid", type=int)
    parser.add_argument("--username")
    parser.add_argument("--user-id", type=int)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    output = args.out.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)

    pids = processes_named("RobloxPlayerBeta.exe")
    if not pids:
        raise SystemExit("RobloxPlayerBeta.exe is not running")
    if args.pid is None and len(pids) != 1:
        raise SystemExit("multiple Roblox clients are running; pass --pid and the expected account identity")
    pid = args.pid if args.pid is not None else pids[0]
    if pid not in pids:
        raise SystemExit(f"Roblox PID {pid} is not running")
    if (args.username is None) != (args.user_id is None):
        raise SystemExit("--username and --user-id must be provided together")
    reader = Reader(pid)
    try:
        base = reader.module_base()
        fake = reader.ptr(base + OFFSETS["FakeDataModel"]["Pointer"])
        data_model = reader.ptr(fake + OFFSETS["FakeDataModel"]["RealDataModel"])
        players = find_child_class(reader, data_model, "Players")
        if not players:
            raise RuntimeError("Players is unavailable")
        local_player = reader.ptr(players + OFFSETS["Player"]["LocalPlayer"])
        username = instance_name(reader, local_player)
        user_id = reader.value("<Q", local_player + OFFSETS["Player"]["UserId"])
        if args.username is not None and (
            not username.casefold() == args.username.casefold() or user_id != args.user_id
        ):
            raise RuntimeError(
                f"target identity changed: expected {args.username}/{args.user_id}, "
                f"got {username}/{user_id}"
            )
        workspace = find_child_class(reader, data_model, "Workspace")
        if not workspace:
            raise RuntimeError("Workspace is unavailable")

        candidates = model_candidates(reader, workspace, args.model)
        if args.index < 0:
            raise ValueError("model index cannot be negative")
        if candidates and args.index >= len(candidates):
            raise ValueError(f"model index {args.index} is outside the {len(candidates)} matching models")
        selected = candidates[args.index] if candidates else None
        model = capture_model(reader, selected["address"], selected["path"]) if selected else None

        payload = {
            "capture": {
                "captured_at_utc": datetime.now(timezone.utc).isoformat(),
                "pid": pid,
                "module_base": base,
                "place_id": safe(lambda: reader.value("<Q", data_model + OFFSETS["DataModel"]["PlaceId"]), None),
                "game_id": safe(lambda: reader.value("<Q", data_model + OFFSETS["DataModel"]["GameId"]), None),
                "job_id": safe(lambda: reader.string(data_model + OFFSETS["DataModel"]["JobId"]), ""),
                "username": username,
                "user_id": user_id,
                "selector": args.model,
                "index": args.index,
                "candidate_count": len(candidates),
            },
            "candidate_paths": [candidate["path"] for candidate in candidates[:64]],
            "model": model,
        }
        output.write_text(json.dumps(payload, indent=2), encoding="utf-8")
        summary = {
            "pid": pid,
            "selector": args.model,
            "candidate_count": len(candidates),
            "selected": None if model is None else {"path": model["source_path"], "parts": model["part_count"]},
            "out": str(output),
        }
        print(json.dumps(summary, indent=2))
    finally:
        reader.close()


if __name__ == "__main__":
    main()
