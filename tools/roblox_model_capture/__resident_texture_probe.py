import argparse
import json
import re
import struct

from __capture import Reader
from __resident_mesh import module_size, readable_regions


__heap_start = 0x1_0000_0000
__heap_end = 0x0000_8000_0000_0000
__scan_bytes = 1024 * 1024


def region_for(regions, address):
    for start, end in regions:
        if start <= address < end:
            return start, end
    return None


def safe_string(reader, address):
    if not __heap_start <= address < __heap_end or address % 8:
        return None
    try:
        value = reader.string(address)
    except (OSError, ValueError, struct.error, UnicodeDecodeError):
        return None
    if not value or len(value) > 255:
        return None
    if not re.fullmatch(r"[ -~]+", value):
        return None
    return value


def related_strings(reader, address, regions, asset_id):
    region = region_for(regions, address)
    if not region:
        return []
    start = max(region[0], address - 512)
    end = min(region[1], address + len(asset_id) + 512)
    try:
        data = reader.bytes(start, end - start)
    except OSError:
        return []
    result = set()
    for value in re.findall(rb"[ -~]{4,255}", data):
        text = value.decode("ascii", errors="ignore")
        if asset_id in text:
            result.add(text[-255:])
    for offset in range(0, len(data) - 8, 8):
        pointer = struct.unpack_from("<Q", data, offset)[0]
        text = safe_string(reader, pointer)
        if text and asset_id in text:
            result.add(text)
    return sorted(result)


def find_assets(reader, regions, asset_ids):
    needles = {asset_id: asset_id.encode("ascii") for asset_id in asset_ids}
    found = {asset_id: set() for asset_id in asset_ids}
    overlap = max(len(value) for value in needles.values()) - 1
    for region_start, region_end in regions:
        address = region_start
        while address < region_end:
            step = min(region_end - address, __scan_bytes)
            length = min(region_end - address, step + overlap)
            try:
                data = reader.bytes(address, length)
            except OSError:
                address += step
                continue
            for asset_id, needle in needles.items():
                offset = data.find(needle)
                while 0 <= offset < step:
                    found[asset_id].add(address + offset)
                    offset = data.find(needle, offset + 1)
            address += step
    return found


def main():
    parser = argparse.ArgumentParser(description="Find redacted resident texture fetch keys by asset ID.")
    parser.add_argument("--pid", type=int, required=True)
    parser.add_argument("--asset-id", action="append", required=True)
    args = parser.parse_args()
    reader = Reader(args.pid)
    try:
        base = reader.module_base()
        image_end = base + module_size(reader, base)
        regions = readable_regions(reader, __heap_start, __heap_end, True)
        matches = find_assets(reader, regions, args.asset_id)
        payload = {"pid": args.pid, "assets": []}
        for asset_id in args.asset_id:
            if not asset_id.isdigit():
                raise ValueError(f"invalid asset ID {asset_id}")
            hits = sorted(matches[asset_id])
            payload["assets"].append({
                "asset_id": asset_id,
                "occurrences": len(hits),
                "hits": [
                    {
                        "address": f"0x{address:x}",
                        "strings": related_strings(reader, address, regions, asset_id),
                    }
                    for address in hits[:128]
                ],
            })
        print(json.dumps(payload, indent=2))
    finally:
        reader.close()


if __name__ == "__main__":
    main()
