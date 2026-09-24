"""Stream recorder files into an observation summary without loading a session into RAM."""

import argparse
from collections import Counter
import json
import math
from pathlib import Path
import zlib


def records(path, diagnostics):
    decoder = zlib.decompressobj(31)
    pending = b""
    member_started = False
    with Path(path).open("rb") as stream:
        while block := stream.read(65536):
            while block:
                member_started = True
                try:
                    output = decoder.decompress(block)
                except zlib.error as error:
                    diagnostics.append({"file": Path(path).name, "error": str(error)})
                    return
                pending += output
                lines = pending.split(b"\n")
                pending = lines.pop()
                for line in lines:
                    if line:
                        yield json.loads(line)
                block = decoder.unused_data
                if decoder.eof:
                    decoder = zlib.decompressobj(31)
                    member_started = False
                else:
                    break
    if member_started or pending:
        diagnostics.append({"file": Path(path).name, "incomplete_tail": True})


def angle(a, b):
    if not a or not b:
        return None
    lengths = math.sqrt(sum(v * v for v in a)) * math.sqrt(sum(v * v for v in b))
    if lengths < 1e-6:
        return None
    return math.degrees(math.acos(max(-1, min(1, sum(x * y for x, y in zip(a, b)) / lengths))))


def summarize(directory):
    counts = Counter()
    inputs = Counter()
    attributes = Counter()
    actors = set()
    abilities = {}
    prior_balls = {}
    diagnostics = []
    targets = turns = local_turns = 0
    max_speed = max_gap = 0
    first_sample = last_sample = None
    input_context = []
    last_world = None
    ball_samples = camera_samples = 0
    for path in sorted(Path(directory).glob("telemetry_*.jsonl.gz")):
        for record in records(path, diagnostics):
            kind = record["type"]
            counts[kind] += 1
            if kind == "input" and record["down"]:
                inputs[record["key"]] += 1
                if record["key"] in {"f", "mouse1", "q", "e", "r"} and last_world:
                    local = next((a for a in last_world["actors"] if a["id"] == "local"), {})
                    position = (local.get("motion") or {}).get("position")
                    balls = []
                    for ball in last_world["balls"]:
                        point = (ball.get("motion") or {}).get("position")
                        balls.append({"target": ball["attributes"].get("target"),
                                      "distance": math.dist(position, point) if position and point else None})
                    input_context.append({"t_seconds": record["t_ns"] / 1e9, "key": record["key"],
                                          "context_age_ms": (record["t_ns"] - last_world["observed_start_ns"]) / 1e6,
                                          "balls": balls})
                    if len(input_context) > 50:
                        input_context.pop(0)
            elif kind == "action_observed":
                attributes[f'{record["actor"]}:{record["attribute"]}'] += 1
            elif kind == "attributes":
                actor = record["actor"]
                for name in ("CurrentlyEquippedAbility", "EquippedAbility"):
                    value = record["values"].get(name)
                    if value:
                        abilities.setdefault(actor, set()).add(value)
            elif kind == "sample":
                observed = record["observed_start_ns"]
                first_sample = first_sample if first_sample is not None else observed
                if last_sample is not None:
                    max_gap = max(max_gap, (observed - last_sample) / 1e6)
                last_sample = observed
                last_world = record
                ball_samples += bool(record["balls"])
                camera_samples += record["camera"] is not None
                actors.update(a["id"] for a in record["actors"])
                current_balls = {}
                for ball in record["balls"]:
                    velocity = (ball.get("motion") or {}).get("velocity")
                    if velocity:
                        max_speed = max(max_speed, math.sqrt(sum(v * v for v in velocity)))
                    old = prior_balls.get(ball["id"])
                    if old:
                        changed = old["attributes"].get("target") != ball["attributes"].get("target")
                        targets += changed
                        turn = angle((old.get("motion") or {}).get("velocity"), velocity)
                        if turn is not None and turn > 1 and not changed:
                            turns += 1
                            local_turns += ball["attributes"].get("from") == "local"
                    current_balls[ball["id"]] = ball
                prior_balls = current_balls
    duration = (last_sample - first_sample) / 1e9 if first_sample is not None and last_sample is not None else 0
    return {"records": dict(counts), "duration_seconds": duration,
            "sample_hz": (counts["sample"] - 1) / duration if duration else 0,
            "max_sample_gap_ms": max_gap, "actors_seen": len(actors), "inputs_down": dict(inputs),
            "action_attribute_changes": dict(attributes),
            "abilities_seen": {k: sorted(v) for k, v in abilities.items()},
            "ball_samples": ball_samples, "camera_samples": camera_samples,
            "target_changes_observed": targets, "max_reported_ball_speed": max_speed,
            "direction_changes_over_one_degree_same_target": turns,
            "direction_changes_with_from_local": local_turns,
            "recent_action_context": input_context, "file_diagnostics": diagnostics,
            "interpretation": "Direction changes describe replicated trajectories, not proven intentional curves. Action attributes are observations, not confirmed wins or successful parries."}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    result = json.dumps(summarize(args.directory), indent=2, allow_nan=False)
    if args.output:
        args.output.write_text(result, encoding="utf-8")
    else:
        print(result)


if __name__ == "__main__":
    main()
