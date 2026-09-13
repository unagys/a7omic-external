import argparse
import json
import math
import os
import re
import sqlite3
from pathlib import Path


def asset_id(value):
    matches = re.findall(r"\d+", value or "")
    return matches[-1] if matches else ""


def score(bounds, size, uniform=False):
    if any(value <= 1e-6 for value in bounds + size):
        return float("inf")
    logs = [math.log(bounds[index] / size[index]) for index in range(3)]
    if uniform:
        center = sum(logs) / 3
        logs = [value - center for value in logs]
    return max(abs(value) for value in logs)


def cache_atimes():
    db = Path(os.environ["LOCALAPPDATA"]) / "Roblox" / "rbx-storage.db"
    connection = sqlite3.connect(db)
    try:
        return {row[0].lower(): row[1] for row in connection.execute("select hex(id), atime from files")}
    finally:
        connection.close()


def collect_parts(live):
    grouped = {}
    model = live.get("model")
    if model is None:
        return []
    for part in model["parts"]:
        identifier = asset_id(part["mesh_id"])
        if not identifier:
            continue
        grouped.setdefault(identifier, {"target": "model", "asset_id": identifier, "observations": []})
        observation = {"name": part["name"], "path": part["path"], "size": part["size"]}
        if not any(existing["size"] == observation["size"] for existing in grouped[identifier]["observations"]):
            grouped[identifier]["observations"].append(observation)
    return list(grouped.values())


def main():
    parser = argparse.ArgumentParser(description="Match a live Roblox Model's MeshParts to persistent cache geometry.")
    parser.add_argument("--capture", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    live = json.loads(args.capture.read_text(encoding="utf-8"))
    cache = json.loads(args.cache.read_text(encoding="utf-8"))["rows"]
    output = args.out.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)

    atimes = cache_atimes()
    rows = []
    for mesh in cache:
        mesh["atime"] = atimes.get(mesh["key"], 0)
    newest = max((mesh["atime"] for mesh in cache), default=0)

    for item in collect_parts(live):
        candidates = []
        for mesh in cache:
            absolute = min(score(mesh["bounds"], observation["size"]) for observation in item["observations"])
            shape = min(score(mesh["bounds"], observation["size"], True) for observation in item["observations"])
            age_minutes = (newest - mesh["atime"]) / 60000 if mesh["atime"] else float("inf")
            candidates.append({
                "key": mesh["key"],
                "bounds": mesh["bounds"],
                "vertices": mesh["vertices"],
                "faces": mesh["faces"],
                "absolute_score": absolute,
                "shape_score": shape,
                "cache_age_minutes": age_minutes,
            })
        absolute = sorted(candidates, key=lambda row: row["absolute_score"])[:8]
        shape = sorted(candidates, key=lambda row: (row["shape_score"], row["cache_age_minutes"]))[:8]
        recent_shape = sorted(
            (row for row in candidates if row["cache_age_minutes"] <= 180),
            key=lambda row: row["shape_score"],
        )[:8]
        live_shape = sorted(
            (row for row in candidates if row["cache_age_minutes"] <= 5),
            key=lambda row: row["shape_score"],
        )[:12]
        rows.append({**item, "absolute": absolute, "shape": shape, "recent_shape": recent_shape, "live_shape": live_shape})

    output.write_text(json.dumps({"newest_atime": newest, "rows": rows}, indent=2), encoding="utf-8")
    exact = []
    for row in rows:
        best = row["absolute"][0]
        if best["absolute_score"] < 1e-4:
            exact.append({"target": row["target"], "asset_id": row["asset_id"], "key": best["key"], "score": best["absolute_score"]})
    print(json.dumps({"assets": len(rows), "exact": len(exact), "exact_rows": exact, "out": str(output)}, indent=2))


if __name__ == "__main__":
    main()
