import argparse
import ctypes
import hashlib
import json
import math
import re
import struct
import sys
from ctypes import wintypes
from pathlib import Path

from __capture import OFFSETS, Reader, children, class_name


__max_nodes = 8192
__max_mesh_bytes = 256 * 1024 * 1024
__rtti_bytes = 1024
__scan_bytes = 1024 * 1024
__local_scan_radius = 512 * 1024 * 1024
__cache_rtti = b".?AV?$MemEnforcedLRUCache@"
__mem_commit = 0x1000
__mem_private = 0x20000
__page_guard = 0x100
__page_noaccess = 0x01


kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)


class MemoryBasicInformation(ctypes.Structure):
    _fields_ = [
        ("base_address", ctypes.c_void_p),
        ("allocation_base", ctypes.c_void_p),
        ("allocation_protect", wintypes.DWORD),
        ("partition_id", wintypes.WORD),
        ("region_size", ctypes.c_size_t),
        ("state", wintypes.DWORD),
        ("protect", wintypes.DWORD),
        ("type", wintypes.DWORD),
    ]


kernel32.VirtualQueryEx.argtypes = [
    wintypes.HANDLE,
    ctypes.c_void_p,
    ctypes.POINTER(MemoryBasicInformation),
    ctypes.c_size_t,
]
kernel32.VirtualQueryEx.restype = ctypes.c_size_t


def heap_address(address):
    return 0x1_0000_0000 <= address < 0x0000_8000_0000_0000 and address % 8 == 0


def module_size(reader, base):
    signature_offset = reader.value("<I", base + 0x3C)
    signature = reader.bytes(base + signature_offset, 4)
    if signature != b"PE\x00\x00":
        raise ValueError("target module has no PE signature")
    size = reader.value("<I", base + signature_offset + 0x50)
    if size <= 0 or size > 2 * 1024 * 1024 * 1024:
        raise ValueError("target module size is invalid")
    return size


def readable_regions(reader, start, end, private_only):
    regions = []
    address = start
    while address < end:
        info = MemoryBasicInformation()
        written = kernel32.VirtualQueryEx(
            reader.handle,
            ctypes.c_void_p(address),
            ctypes.byref(info),
            ctypes.sizeof(info),
        )
        if not written or not info.region_size:
            break
        base = int(info.base_address or 0)
        finish = min(base + info.region_size, end)
        region_start = max(base, start)
        if (
            region_start < finish
            and info.state == __mem_commit
            and (not private_only or info.type == __mem_private)
            and not info.protect & __page_guard
            and not info.protect & __page_noaccess
        ):
            regions.append((region_start, finish))
        next_address = base + info.region_size
        if next_address <= address:
            break
        address = next_address
    return regions


def scan(reader, regions, needle, stride):
    if not needle or stride <= 0:
        return []
    found = set()
    for region_start, region_end in regions:
        address = region_start
        while address < region_end:
            step = min(region_end - address, __scan_bytes)
            length = min(region_end - address, step + len(needle) - 1)
            try:
                data = reader.bytes(address, length)
            except OSError:
                address += step
                continue
            limit = step if address + step < region_end else length - len(needle) + 1
            for index in range(0, max(limit, 0), stride):
                if data.startswith(needle, index):
                    found.add(address + index)
            address += step
    return sorted(found)


def ascii_text(reader, address):
    data = reader.bytes(address, __rtti_bytes)
    end = data.find(b"\x00")
    if end < 0:
        return None
    try:
        return data[:end].decode("ascii")
    except UnicodeDecodeError:
        return None


def in_image(address, image):
    return image[0] <= address < image[1]


def rtti(reader, obj, image):
    try:
        table = reader.ptr(obj)
        if not in_image(table, image) or table % 8:
            return None
        locator = reader.ptr(table - 8)
        if not in_image(locator, image) or locator + 24 > image[1]:
            return None
        if reader.value("<I", locator) != 1:
            return None
        type_rva = reader.value("<I", locator + 12)
        self_rva = reader.value("<I", locator + 20)
        if locator - self_rva != image[0]:
            return None
        address = image[0] + type_rva + 16
        if not in_image(address, image) or address + __rtti_bytes > image[1]:
            return None
        return ascii_text(reader, address)
    except (OSError, ValueError, struct.error):
        return None


def cache_vtables(reader, image, image_regions):
    tables = set()
    print("resident: scanning module RTTI", file=sys.stderr, flush=True)
    for name in scan(reader, image_regions, __cache_rtti, 1):
        try:
            text = ascii_text(reader, name)
            if not text or "CachedItem@CacheableContentProvider@" not in text:
                continue
            descriptor = name - 16
            type_rva = descriptor - image[0]
            if not 0 <= type_rva <= 0xFFFFFFFF:
                continue
            for field in scan(reader, image_regions, struct.pack("<I", type_rva), 4):
                locator = field - 12
                if (
                    reader.value("<I", locator) != 1
                    or reader.value("<I", locator + 20) != locator - image[0]
                ):
                    continue
                for slot in scan(reader, image_regions, struct.pack("<Q", locator), 8):
                    table = slot + 8
                    if in_image(table, image):
                        tables.add(table)
        except (OSError, ValueError, struct.error):
            continue
    return sorted(tables)


def header(reader, cache):
    fields = OFFSETS["MeshContentProvider"]
    try:
        head = reader.ptr(cache + fields["Head"])
        count = reader.ptr(cache + fields["Count"])
        if not heap_address(head) or count > __max_nodes:
            return None
        first = reader.ptr(head)
        last = reader.ptr(head + 8)
        if not heap_address(first) or not heap_address(last):
            return None
        if count == 0 and (first != head or last != head):
            return None
        return (head, count, first, last)
    except (OSError, ValueError, struct.error):
        return None


def root_current(reader, provider, cache, image):
    provider_name = rtti(reader, provider, image)
    cache_name = rtti(reader, cache, image)
    value = header(reader, cache)
    return (
        heap_address(provider)
        and heap_address(cache)
        and provider_name == ".?AVMeshContentProvider@RBX@@"
        and cache_name is not None
        and "MemEnforcedLRUCache@" in cache_name
        and "CachedItem@CacheableContentProvider@" in cache_name
        and value is not None
        and value[1] > 0
    )


def roots_for_regions(reader, provider, image, tables, regions):
    roots = []
    for table in tables:
        for cache in scan(reader, regions, struct.pack("<Q", table), 8):
            if root_current(reader, provider, cache, image):
                roots.append(cache)
    return sorted(set(roots), key=lambda cache: header(reader, cache)[1], reverse=True)


def discover(reader, data_model, image, image_regions, private_regions):
    providers = [item for item in children(reader, data_model) if class_name(reader, item) == "MeshContentProvider"]
    if len(providers) != 1:
        raise RuntimeError(f"expected one MeshContentProvider, found {len(providers)}")
    provider = providers[0]
    tables = cache_vtables(reader, image, image_regions)
    if not tables:
        raise RuntimeError("typed mesh cache vtable was not found")
    local_start = max(0x1_0000, provider - __local_scan_radius)
    local_end = min(0x8000_0000_0000, provider + __local_scan_radius)
    local_regions = [
        (max(start, local_start), min(end, local_end))
        for start, end in private_regions
        if max(start, local_start) < min(end, local_end)
    ]
    total = sum(end - start for start, end in local_regions)
    print(
        f"resident: provider=0x{provider:x} vtables={len(tables)} local_scan_bytes={total}",
        file=sys.stderr,
        flush=True,
    )
    roots = roots_for_regions(reader, provider, image, tables, local_regions)
    if not roots:
        print("resident: local scan missed, scanning all private regions", file=sys.stderr, flush=True)
        roots = roots_for_regions(reader, provider, image, tables, private_regions)
    if not roots:
        raise RuntimeError("current typed mesh cache root was not found")
    return provider, roots


def asset_id(value):
    if value.startswith("rbxassetid://"):
        digits = value[len("rbxassetid://"):]
    elif value.startswith(("http://", "https://")) and "?" in value:
        query = value.split("?", 1)[1].split("#", 1)[0]
        ids = [item.split("=", 1)[1] for item in query.split("&") if item.startswith("id=")]
        if len(ids) != 1:
            return None
        digits = ids[0]
    else:
        digits = value
    return int(digits) if digits.isdigit() and int(digits) else None


def entry_pointers(reader, node, image):
    fields = OFFSETS["MeshContentProvider"]
    try:
        item = reader.ptr(node + fields["CachedItem"])
        item_ref = reader.ptr(node + fields["CachedItemRef"])
        if (
            not heap_address(item_ref)
            or item != item_ref + 0x18
            or "CachedItem@CacheableContentProvider@" not in (rtti(reader, item_ref, image) or "")
        ):
            return None
        mesh = reader.ptr(item_ref + fields["MeshData"])
        mesh_ref = reader.ptr(item_ref + fields["MeshDataRef"])
        if (
            not heap_address(mesh_ref)
            or mesh != mesh_ref + 0x18
            or "FileMeshData@RBX@@" not in (rtti(reader, mesh_ref, image) or "")
        ):
            return None
        return (item, item_ref, mesh, mesh_ref)
    except (OSError, ValueError, struct.error):
        return None


def entries(reader, provider, cache, image):
    fields = OFFSETS["MeshContentProvider"]
    saved_header = header(reader, cache)
    if not saved_header:
        return []
    head, count, node, last = saved_header
    previous = head
    seen = set()
    result = []
    for _ in range(count):
        if node == head or not heap_address(node) or node in seen:
            return []
        seen.add(node)
        try:
            links = (reader.ptr(node), reader.ptr(node + 8))
            if links[1] != previous:
                return []
            key = reader.string(node + fields["AssetID"])
            identifier = asset_id(key)
            pointers = entry_pointers(reader, node, image)
            if identifier and pointers:
                result.append({
                    "asset_id": identifier,
                    "key": key,
                    "node": node,
                    "links": links,
                    "pointers": pointers,
                    "header": saved_header,
                })
            previous = node
            node = links[0]
        except (OSError, ValueError, struct.error, UnicodeDecodeError):
            return []
    if node != head or previous != last:
        return []
    if not root_current(reader, provider, cache, image) or header(reader, cache) != saved_header:
        return []
    return result


def entry_current(reader, provider, cache, image, entry):
    fields = OFFSETS["MeshContentProvider"]
    try:
        node = entry["node"]
        links = entry["links"]
        return (
            root_current(reader, provider, cache, image)
            and header(reader, cache) == entry["header"]
            and reader.ptr(node) == links[0]
            and reader.ptr(node + 8) == links[1]
            and reader.ptr(links[0] + 8) == node
            and reader.ptr(links[1]) == node
            and reader.string(node + fields["AssetID"]) == entry["key"]
            and entry_pointers(reader, node, image) == entry["pointers"]
        )
    except (OSError, ValueError, struct.error, UnicodeDecodeError):
        return False


def valid_span(start, end, capacity, stride):
    size = end - start
    if size < stride or size > __max_mesh_bytes or size % stride:
        raise ValueError("resident mesh span is invalid")
    if not start or capacity < end or capacity - start > __max_mesh_bytes:
        raise ValueError("resident mesh capacity is invalid")
    return size


def read_geometry(reader, provider, cache, image, entry):
    mesh = entry["pointers"][2]
    vertex_start = reader.ptr(mesh)
    vertex_end = reader.ptr(mesh + 0x8)
    vertex_capacity = reader.ptr(mesh + 0x10)
    face_start = reader.ptr(mesh + 0x30)
    face_end = reader.ptr(mesh + 0x38)
    face_capacity = reader.ptr(mesh + 0x40)
    vertex_bytes = reader.bytes(vertex_start, valid_span(vertex_start, vertex_end, vertex_capacity, 40))
    face_bytes = reader.bytes(face_start, valid_span(face_start, face_end, face_capacity, 12))
    spans = [
        (0x00, vertex_start),
        (0x08, vertex_end),
        (0x10, vertex_capacity),
        (0x30, face_start),
        (0x38, face_end),
        (0x40, face_capacity),
    ]
    if any(reader.ptr(mesh + offset) != expected for offset, expected in spans):
        raise RuntimeError("resident mesh spans changed during the read")
    if not entry_current(reader, provider, cache, image, entry):
        raise RuntimeError("resident mesh identity changed during the read")
    vertices = []
    for offset in range(0, len(vertex_bytes), 40):
        row = vertex_bytes[offset:offset + 40]
        position = struct.unpack_from("<3f", row, 0)
        normal = struct.unpack_from("<3f", row, 12)
        uv = struct.unpack_from("<2f", row, 24)
        if not all(math.isfinite(value) for value in (*position, *normal, *uv)):
            raise ValueError("resident mesh has a non-finite vertex")
        vertices.append({
            "position": position,
            "normal": normal,
            "uv": uv,
            "tangent": struct.unpack_from("<4b", row, 32),
            "color": struct.unpack_from("<4B", row, 36),
        })
    indices = list(struct.unpack(f"<{len(face_bytes) // 4}I", face_bytes))
    if not indices or len(indices) % 3 or any(index >= len(vertices) for index in indices):
        raise ValueError("resident mesh indices are invalid")
    return vertex_bytes, face_bytes, vertices, indices


def write_obj(path, vertices, indices):
    lines = ["# exact decoded resident Roblox mesh"]
    lines.extend(f"v {item['position'][0]} {item['position'][1]} {item['position'][2]}" for item in vertices)
    lines.extend(f"vt {item['uv'][0]} {1.0 - item['uv'][1]}" for item in vertices)
    lines.extend(f"vn {item['normal'][0]} {item['normal'][1]} {item['normal'][2]}" for item in vertices)
    for offset in range(0, len(indices), 3):
        refs = [indices[offset + index] + 1 for index in range(3)]
        lines.append("f " + " ".join(f"{index}/{index}/{index}" for index in refs))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def requested_ids(snapshot):
    result = []
    for part in snapshot.get("model", {}).get("parts", []):
        found = re.findall(r"\d+", str(part.get("mesh_id") or ""))
        if found:
            identifier = int(found[-1])
            if identifier not in result:
                result.append(identifier)
    return result


def main():
    parser = argparse.ArgumentParser(description="Copy exact typed resident Roblox mesh geometry by asset id.")
    parser.add_argument("--pid", type=int, required=True)
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    snapshot = json.loads(args.snapshot.read_text(encoding="utf-8"))
    if int(snapshot.get("capture", {}).get("pid") or 0) != args.pid:
        raise RuntimeError("snapshot PID does not match the requested target")
    wanted = requested_ids(snapshot)
    if not wanted:
        raise RuntimeError("snapshot has no mesh asset ids")
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    reader = Reader(args.pid)
    try:
        base = reader.module_base()
        image = (base, base + module_size(reader, base))
        fake = reader.ptr(base + OFFSETS["FakeDataModel"]["Pointer"])
        data_model = reader.ptr(fake + OFFSETS["FakeDataModel"]["RealDataModel"])
        if class_name(reader, data_model) != "DataModel":
            raise RuntimeError("current target DataModel identity is invalid")
        image_regions = readable_regions(reader, image[0], image[1], False)
        private_regions = readable_regions(reader, 0x1_0000, 0x8000_0000_0000, True)
        provider, roots = discover(reader, data_model, image, image_regions, private_regions)
        by_id = {}
        cache_rows = []
        for cache in roots:
            rows = entries(reader, provider, cache, image)
            cache_rows.append({"address": cache, "entries": len(rows)})
            for row in rows:
                if row["asset_id"] in wanted and row["asset_id"] not in by_id:
                    by_id[row["asset_id"]] = (cache, row)
        manifest_rows = []
        for identifier in wanted:
            match = by_id.get(identifier)
            if not match:
                manifest_rows.append({"asset_id": str(identifier), "status": "not_resident"})
                continue
            cache, entry = match
            vertex_bytes, face_bytes, vertices, indices = read_geometry(
                reader, provider, cache, image, entry
            )
            prefix = str(identifier)
            vertex_path = output / f"{prefix}.vertices.bin"
            face_path = output / f"{prefix}.faces.bin"
            obj_path = output / f"{prefix}.obj"
            vertex_path.write_bytes(vertex_bytes)
            face_path.write_bytes(face_bytes)
            write_obj(obj_path, vertices, indices)
            manifest_rows.append({
                "asset_id": prefix,
                "status": "exact_resident",
                "asset_key": entry["key"],
                "cache_address": f"0x{cache:x}",
                "vertex_count": len(vertices),
                "triangle_count": len(indices) // 3,
                "vertex_stride": 40,
                "face_stride": 12,
                "vertices_sha256": hashlib.sha256(vertex_bytes).hexdigest(),
                "faces_sha256": hashlib.sha256(face_bytes).hexdigest(),
                "vertices_file": vertex_path.name,
                "faces_file": face_path.name,
                "obj_file": obj_path.name,
            })
        manifest = {
            "format": 1,
            "source": "current typed MeshContentProvider resident cache",
            "pid": args.pid,
            "module_base": f"0x{base:x}",
            "data_model": f"0x{data_model:x}",
            "provider": f"0x{provider:x}",
            "cache_roots": cache_rows,
            "requested": len(wanted),
            "exact": sum(row["status"] == "exact_resident" for row in manifest_rows),
            "unresolved": sum(row["status"] != "exact_resident" for row in manifest_rows),
            "meshes": manifest_rows,
        }
        (output / "resident_meshes.json").write_text(
            json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
        )
        print(json.dumps({"requested": manifest["requested"], "exact": manifest["exact"], "unresolved": manifest["unresolved"]}))
    finally:
        reader.close()


if __name__ == "__main__":
    main()
