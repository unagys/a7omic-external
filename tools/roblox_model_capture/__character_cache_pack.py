import argparse
import gzip
import hashlib
import io
import json
import os
import re
import shutil
import sqlite3
import urllib.error
import urllib.request
from compression import zstd
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import datetime, timezone
from pathlib import Path

from PIL import Image


__user_agent = "A7OMIC local character cache capture/1.0"
__zstd_magic = b"\x28\xb5\x2f\xfd"


def fetch_bytes(asset_id):
    url = f"https://assetdelivery.roblox.com/v1/asset/?id={asset_id}"
    request = urllib.request.Request(url, headers={"User-Agent": __user_agent})
    with urllib.request.urlopen(request, timeout=30) as response:
        data = response.read()
        if response.headers.get("Content-Encoding", "").lower() == "gzip":
            data = gzip.decompress(data)
        return data, response.headers.get("Content-Type", "")


def fetch_json(url):
    request = urllib.request.Request(url, headers={"User-Agent": __user_agent})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.loads(response.read().decode("utf-8"))


def cache_path(root, key):
    lower = key.lower()
    return root / lower[:2] / lower


def cache_payload(data):
    offset = 0
    payload = data
    if data.startswith(b"RBXH") and len(data) >= 37:
        offset = 37
        payload = data[offset:]
    compressed = payload.startswith(__zstd_magic)
    if compressed:
        payload = zstd.decompress(payload)
    return payload, offset, compressed


def extension(data):
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return ".png"
    if data.startswith(b"\xff\xd8\xff"):
        return ".jpg"
    if data.startswith(b"RIFF") and data[8:12] == b"WEBP":
        return ".webp"
    if data.startswith(b"OggS"):
        return ".ogg"
    if data.startswith(b"ID3") or data.startswith(b"\xff\xfb"):
        return ".mp3"
    if data.startswith(b"<roblox!"):
        return ".rbxm"
    if data.startswith(b"<roblox"):
        return ".rbxmx"
    if data.startswith(b"version "):
        return ".mesh"
    if data.startswith(b"\xabKTX 11\xbb\r\n\x1a\n"):
        return ".ktx"
    if data.startswith(b"\xabKTX 20\xbb\r\n\x1a\n"):
        return ".ktx2"
    stripped = data.lstrip()
    if stripped.startswith((b"{", b"[")):
        return ".json"
    return ".bin"


def slug(value):
    result = re.sub(r"[^a-zA-Z0-9_.-]+", "_", str(value)).strip("_").lower()
    return result or "asset"


def image_signature(data):
    try:
        with Image.open(io.BytesIO(data)) as image:
            rgba = image.convert("RGBA")
            return {
                "width": rgba.width,
                "height": rgba.height,
                "sha256": hashlib.sha256(rgba.tobytes()).hexdigest(),
            }
    except (OSError, ValueError):
        return None


def add_reference(references, asset_id, source, details):
    identifier = str(asset_id or "")
    if not identifier.isdigit():
        return
    entry = references.setdefault(identifier, {
        "asset_id": identifier,
        "sources": [],
        "probe": None,
        "cache_matches": [],
        "geometry_matches": [],
    })
    entry["sources"].append({"source": source, **details})


def references_from(snapshot, avatar):
    references = {}
    non_numeric = []
    for item in snapshot.get("model", {}).get("asset_references", []):
        identifier = item.get("asset_id")
        if identifier:
            add_reference(references, identifier, "live_model", {
                "path": item.get("path"),
                "class": item.get("class"),
                "property": item.get("property"),
                "value": item.get("value"),
            })
        else:
            non_numeric.append(item)
    for asset in avatar.get("assets", []):
        add_reference(references, asset.get("id"), "avatar_api", {
            "name": asset.get("name"),
            "asset_type": asset.get("assetType", {}).get("name"),
            "asset_type_id": asset.get("assetType", {}).get("id"),
            "current_version_id": asset.get("currentVersionId"),
            "meta": asset.get("meta"),
        })
    for emote in avatar.get("emotes", []):
        add_reference(references, emote.get("assetId"), "avatar_api_emote", {
            "name": emote.get("assetName"),
            "position": emote.get("position"),
        })
    return references, non_numeric


def probe_assets(references):
    results = {}
    with ThreadPoolExecutor(max_workers=8) as pool:
        futures = {pool.submit(fetch_bytes, asset_id): asset_id for asset_id in references}
        for future in as_completed(futures):
            asset_id = futures[future]
            try:
                data, content_type = future.result()
                results[asset_id] = data
                references[asset_id]["probe"] = {
                    "status": "ready",
                    "bytes": len(data),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "content_type": content_type,
                    "image_rgba": image_signature(data),
                }
            except (OSError, urllib.error.URLError) as error:
                references[asset_id]["probe"] = {
                    "status": "unavailable",
                    "error": str(error),
                }
    return results


def write_cache_file(output, source, key, row, payload, offset, compressed, cache_files):
    if key in cache_files:
        return cache_files[key]
    folder = output / "cache_payloads" / key
    folder.mkdir(parents=True, exist_ok=True)
    raw_target = folder / "raw.rbxcache"
    payload_target = folder / f"payload{extension(payload)}"
    shutil.copy2(source, raw_target)
    payload_target.write_bytes(payload)
    result = {
        "cache_key": key,
        "category": row[4],
        "database_size": row[1],
        "hits": row[2],
        "atime_ms": row[3],
        "payload_offset": offset,
        "compressed_zstd": compressed,
        "raw_bytes": source.stat().st_size,
        "payload_bytes": len(payload),
        "payload_sha256": hashlib.sha256(payload).hexdigest(),
        "raw_file": raw_target.relative_to(output).as_posix(),
        "payload_file": payload_target.relative_to(output).as_posix(),
    }
    cache_files[key] = result
    return result


def index_cache(output, references, probes, model_manifest):
    local = Path(os.environ["LOCALAPPDATA"]) / "Roblox"
    root = local / "rbx-storage"
    database = local / "rbx-storage.db"
    connection = sqlite3.connect(database)
    try:
        rows = connection.execute(
            "select hex(id), size, hits, atime, category from files where category = 10"
        ).fetchall()
        row_by_key = {row[0].lower(): row for row in rows}
        wanted = {}
        wanted_images = {}
        for asset_id, data in probes.items():
            wanted.setdefault(hashlib.sha256(data).digest(), []).append(asset_id)
            signature = references[asset_id]["probe"].get("image_rgba")
            if signature:
                key = (signature["width"], signature["height"], signature["sha256"])
                wanted_images.setdefault(key, []).append(asset_id)
        cache_files = {}
        scanned_bytes = 0
        scanned_files = 0
        for row in rows:
            key = row[0].lower()
            source = cache_path(root, key)
            if not source.is_file():
                continue
            data = source.read_bytes()
            scanned_files += 1
            scanned_bytes += len(data)
            try:
                payload, offset, compressed = cache_payload(data)
            except (OSError, zstd.ZstdError):
                continue
            asset_ids = wanted.get(hashlib.sha256(payload).digest())
            match = "content_sha256"
            if not asset_ids and wanted_images:
                signature = image_signature(payload)
                if signature:
                    image_key = (signature["width"], signature["height"], signature["sha256"])
                    asset_ids = wanted_images.get(image_key)
                    match = "image_rgba_sha256"
            if not asset_ids:
                continue
            saved = write_cache_file(output, source, key, row, payload, offset, compressed, cache_files)
            for asset_id in asset_ids:
                references[asset_id]["cache_matches"].append({
                    "match": match,
                    "cache_key": key,
                    "payload_file": saved["payload_file"],
                    "raw_file": saved["raw_file"],
                })

        for part in model_manifest.get("parts", []):
            key = str(part.get("cache_key") or "").lower()
            asset_id = str(part.get("asset_id") or "")
            if part.get("status") == "exact_resident" and asset_id.isdigit():
                add_reference(references, asset_id, "model_export", {
                    "path": part.get("path"),
                    "mesh_id": part.get("asset_key"),
                })
                references[asset_id]["geometry_matches"].append({
                    "match": "exact_resident",
                    "asset_key": part.get("asset_key"),
                    "vertices_file": part.get("vertices_file"),
                    "faces_file": part.get("faces_file"),
                    "resident_obj": part.get("resident_obj"),
                    "vertices_sha256": part.get("vertices_sha256"),
                    "faces_sha256": part.get("faces_sha256"),
                    "vertices": part.get("vertices"),
                    "faces": part.get("triangles"),
                })
                continue
            if not key or not asset_id.isdigit() or key not in row_by_key:
                continue
            row = row_by_key[key]
            source = cache_path(root, key)
            if not source.is_file():
                continue
            data = source.read_bytes()
            try:
                payload, offset, compressed = cache_payload(data)
            except (OSError, zstd.ZstdError):
                continue
            saved = write_cache_file(output, source, key, row, payload, offset, compressed, cache_files)
            add_reference(references, asset_id, "model_export", {
                "path": part.get("path"),
                "mesh_id": part.get("mesh_id"),
            })
            references[asset_id]["geometry_matches"].append({
                "match": part.get("confidence"),
                "cache_key": key,
                "payload_file": saved["payload_file"],
                "raw_file": saved["raw_file"],
                "vertices": part.get("vertices"),
                "faces": part.get("faces"),
            })

        total = connection.execute("select count(*), coalesce(sum(size), 0) from files").fetchone()
        return {
            "database_rows": total[0],
            "database_bytes": total[1],
            "scanned_files": scanned_files,
            "scanned_bytes": scanned_bytes,
            "saved_files": len(cache_files),
        }, list(cache_files.values())
    finally:
        connection.close()


def lua_number(value):
    return format(float(value), ".10g")


def recreate_lua(user, avatar):
    scalar = {
        "Shirt": "Shirt",
        "Pants": "Pants",
        "DynamicHead": "Head",
        "MoodAnimation": "MoodAnimation",
    }
    accessory = {
        "HairAccessory": "HairAccessory",
        "FaceAccessory": "FaceAccessory",
        "Hat": "HatAccessory",
        "NeckAccessory": "NeckAccessory",
        "ShoulderAccessory": "ShouldersAccessory",
        "FrontAccessory": "FrontAccessory",
        "BackAccessory": "BackAccessory",
        "WaistAccessory": "WaistAccessory",
    }
    lines = [
        "-- generated from the captured avatar description",
        "local players = game:GetService(\"Players\")",
        "local description = Instance.new(\"HumanoidDescription\")",
        "",
    ]
    scales = {
        "height": "HeightScale",
        "width": "WidthScale",
        "head": "HeadScale",
        "depth": "DepthScale",
        "proportion": "ProportionScale",
        "bodyType": "BodyTypeScale",
    }
    for key, property_name in scales.items():
        if key in avatar.get("scales", {}):
            lines.append(f"description.{property_name} = {lua_number(avatar['scales'][key])}")
    colors = {
        "headColorId": "HeadColor",
        "torsoColorId": "TorsoColor",
        "rightArmColorId": "RightArmColor",
        "leftArmColorId": "LeftArmColor",
        "rightLegColorId": "RightLegColor",
        "leftLegColorId": "LeftLegColor",
    }
    for key, property_name in colors.items():
        if key in avatar.get("bodyColors", {}):
            lines.append(f"description.{property_name} = BrickColor.new({int(avatar['bodyColors'][key])}).Color")
    lines.append("")
    accessory_values = {}
    for asset in avatar.get("assets", []):
        asset_type = asset.get("assetType", {}).get("name")
        asset_id = int(asset.get("id"))
        if asset_type in scalar:
            lines.append(f"description.{scalar[asset_type]} = {asset_id}")
        elif asset_type in accessory:
            accessory_values.setdefault(accessory[asset_type], []).append(str(asset_id))
    for property_name, values in accessory_values.items():
        lines.append(f"description.{property_name} = \"{','.join(values)}\"")
    rig = "R15" if avatar.get("playerAvatarType") == "R15" else "R6"
    name = str(user.get("name") or "captured_character").replace('"', "")
    lines.extend([
        "",
        f"local character = players:CreateHumanoidModelFromDescription(description, Enum.HumanoidRigType.{rig})",
        f"character.Name = \"{name}\"",
        "character.Parent = workspace",
        "",
        "return character",
        "",
    ])
    return "\n".join(lines)


def write_checksums(output):
    rows = []
    for path in sorted(output.rglob("*")):
        if not path.is_file() or path.name == "SHA256SUMS.txt":
            continue
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        rows.append(f"{digest}  {path.relative_to(output).as_posix()}")
    (output / "SHA256SUMS.txt").write_text("\n".join(rows) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description="Copy a live character's provable assets from the current Roblox cache.")
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--model-manifest", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--user-id", required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    snapshot = json.loads(args.snapshot.read_text(encoding="utf-8"))
    model_manifest = json.loads(args.model_manifest.read_text(encoding="utf-8"))
    user = fetch_json(f"https://users.roblox.com/v1/users/{args.user_id}")
    avatar = fetch_json(f"https://avatar.roblox.com/v1/users/{args.user_id}/avatar")
    references, non_numeric = references_from(snapshot, avatar)
    probes = probe_assets(references)
    cache_scan, cache_files = index_cache(output, references, probes, model_manifest)
    unresolved = [
        asset_id for asset_id, item in references.items()
        if not item["cache_matches"] and not item["geometry_matches"]
    ]
    manifest = {
        "format": 1,
        "captured_at_utc": datetime.now(timezone.utc).isoformat(),
        "source": "saved payloads are copied only from the current local Roblox cache",
        "identity": {
            "user_id": user.get("id"),
            "username": user.get("name"),
            "display_name": user.get("displayName"),
            "place_id": snapshot.get("capture", {}).get("place_id"),
            "model_path": snapshot.get("model", {}).get("source_path"),
            "roblox_pid": snapshot.get("capture", {}).get("pid"),
        },
        "snapshot": {
            "captured_at_utc": snapshot.get("capture", {}).get("captured_at_utc"),
            "instances": snapshot.get("model", {}).get("instance_count"),
            "parts": snapshot.get("model", {}).get("part_count"),
            "classes": snapshot.get("model", {}).get("class_counts"),
        },
        "cache_scan": cache_scan,
        "saved_cache_files": cache_files,
        "references": [references[key] for key in sorted(references, key=int)],
        "non_numeric_live_references": non_numeric,
        "unresolved_reference_ids": unresolved,
        "verification": {
            "numeric_references": len(references),
            "content_exact_references": sum(bool(item["cache_matches"]) for item in references.values()),
            "geometry_matched_references": sum(bool(item["geometry_matches"]) for item in references.values()),
            "saved_unique_cache_files": len(cache_files),
            "unresolved_references": len(unresolved),
        },
    }
    (output / "avatar_reference.json").write_text(
        json.dumps(avatar, indent=2, allow_nan=False) + "\n", encoding="utf-8"
    )
    (output / "user_reference.json").write_text(
        json.dumps(user, indent=2, allow_nan=False) + "\n", encoding="utf-8"
    )
    (output / "recreate_avatar.lua").write_text(recreate_lua(user, avatar), encoding="utf-8")
    (output / "character.cache.manifest.json").write_text(
        json.dumps(manifest, indent=2, allow_nan=False) + "\n", encoding="utf-8"
    )
    readme = """# Character cache snapshot

This package combines a read-only live character snapshot with payloads copied from the Roblox cache that existed during capture. `character.cache.manifest.json` records how every saved cache payload was matched. `content_sha256` and `image_rgba_sha256` are exact content matches. `exact_resident` geometry was read from Roblox's current typed mesh cache and identity-checked by asset ID before and after each read.

Use `recreate_avatar.lua` in Roblox Studio to recreate the account avatar from the captured catalog description. The live hierarchy remains in `model.snapshot.json`, assembled geometry is in `model.obj`, and original cache wrappers plus extracted payloads are under `cache_payloads/`.
"""
    (output / "README.md").write_text(readme, encoding="utf-8")
    write_checksums(output)
    print(json.dumps(manifest["verification"], indent=2))


if __name__ == "__main__":
    main()
