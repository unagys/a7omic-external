import argparse
import json
import os
import re
import shutil
import sqlite3
from pathlib import Path

from __character_cache_pack import cache_path, cache_payload, extension


def model_anchor(connection, template_id):
    needle = str(template_id).encode("ascii")
    rows = connection.execute(
        "select hex(id), size, hits, atime, category, content "
        "from files where instr(content, ?) > 0 order by atime desc",
        (needle,),
    ).fetchall()
    matches = []
    for row in rows:
        urls = re.findall(rb"<url>(.*?)</url>", row[5] or b"")
        if any(re.search(rb"(?:id=|rbxassetid://)" + needle + rb"(?:\D|$)", url) for url in urls):
            matches.append(row)
    if not matches:
        raise RuntimeError(f"cached clothing container {template_id} was not found")
    return matches[0]


def main():
    parser = argparse.ArgumentParser(description="Save texture rows from one cached avatar load batch.")
    parser.add_argument("--template-id", action="append", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--window-ms", type=int, default=20)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    roblox = Path(os.environ["LOCALAPPDATA"]) / "Roblox"
    connection = sqlite3.connect(roblox / "rbx-storage.db")
    try:
        anchors = [model_anchor(connection, value) for value in args.template_id]
        anchor_times = [row[3] for row in anchors]
        start = min(anchor_times) - args.window_ms
        finish = max(anchor_times) + args.window_ms
        rows = connection.execute(
            "select hex(id), size, hits, atime, category, content "
            "from files where atime between ? and ? order by atime, id",
            (start, finish),
        ).fetchall()
        candidates = []
        for key, size, hits, atime, category, raw in rows:
            lower = key.lower()
            source = cache_path(roblox / "rbx-storage", lower)
            source_kind = "database"
            if raw is None:
                if not source.is_file():
                    continue
                raw = source.read_bytes()
                source_kind = "external_file"
            payload, offset, compressed = cache_payload(raw)
            payload_extension = extension(payload)
            if payload_extension not in {".ktx2", ".png"}:
                continue
            folder = output / lower
            folder.mkdir(parents=True, exist_ok=True)
            raw_file = folder / "raw.rbxcache"
            payload_file = folder / f"payload{payload_extension}"
            if source.is_file() and source.read_bytes() == raw:
                shutil.copy2(source, raw_file)
            else:
                raw_file.write_bytes(raw)
            payload_file.write_bytes(payload)
            candidates.append({
                "cache_key": lower,
                "size": size,
                "hits": hits,
                "atime_ms": atime,
                "category": category,
                "source_kind": source_kind,
                "payload_offset": offset,
                "compressed_zstd": compressed,
                "payload_extension": payload_extension,
                "raw_file": raw_file.relative_to(output).as_posix(),
                "payload_file": payload_file.relative_to(output).as_posix(),
            })
        manifest = {
            "template_ids": args.template_id,
            "anchor_rows": [
                {
                    "cache_key": row[0].lower(),
                    "size": row[1],
                    "hits": row[2],
                    "atime_ms": row[3],
                    "category": row[4],
                }
                for row in anchors
            ],
            "window_ms": args.window_ms,
            "candidates": candidates,
        }
        (output / "candidates.json").write_text(
            json.dumps(manifest, indent=2) + "\n",
            encoding="utf-8",
        )
        print(json.dumps({
            "anchors": len(anchors),
            "candidates": len(candidates),
            "output": str(output),
        }))
    finally:
        connection.close()


if __name__ == "__main__":
    main()
