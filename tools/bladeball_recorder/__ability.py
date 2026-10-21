"""Bounded, read-only ability evidence capture. Labels do not prove activation."""

import argparse
import json
import os
from pathlib import Path
import time


__abilities = ("Bounty", "Telekinesis", "Freeze", "Martyrdom")
__phases = ("baseline", "active", "recovery")


def signal_view(sample):

    result = {"equipped_ability": sample.get("equipped_ability"),
              "actor_alive": sample.get("actor_alive"), "nodes": {}}

    def visit(node):

        if not isinstance(node, dict):
            return
        key = node.get("path", str(node.get("id", "unknown")))
        attributes = node.get("attributes", {})
        if not key.startswith("Balls/"):
            attributes = {name: value for name, value in attributes.items()
                          if isinstance(value, bool) or any(word in name.lower() for word in
                          ("ability", "duration", "freeze", "frozen", "kinesis", "martyr", "bounty"))}
        result["nodes"][key] = {"id": node.get("id"), "name": node.get("name"),
                                "class": node.get("class"), "state": node.get("state"),
                                "attributes": dict(attributes)}
        for child in node.get("children", []):
            visit(child)

    for node in [*sample.get("balls", []), sample.get("character"),
                 sample.get("root"), sample.get("runtime")]:
        visit(node)
    result["player_attributes"] = {name: value for name, value in sample.get("player_attributes", {}).items()
                                    if any(word in name.lower() for word in
                                    ("ability", "duration", "freeze", "frozen", "kinesis", "martyr", "bounty"))}
    return result


def signal_delta(previous, current):

    before, after = (previous or {}).get("nodes", {}), current["nodes"]
    changes = {key: value for key, value in after.items() if before.get(key) != value}
    removed = sorted(set(before) - set(after))
    metadata = {key: value for key, value in current.items()
                if key != "nodes" and (previous or {}).get(key) != value}
    return {"changed": changes, "removed": removed, **metadata} if changes or removed or metadata else None


class AbilityCapture:
    def __init__(self, world, max_nodes=96):

        self.world = world
        self.max_nodes = max_nodes
        self.remaining = max_nodes
        self.rows = {}
        self.runtime = 0
        self.runtime_workspace = 0
        self.runtime_checked = None

    def observe(self, address, parent, path, depth=1):

        world = self.world
        if not address or self.remaining <= 0:
            return {"state": "unavailable_or_bounded"}
        if address in self.rows:
            return {"state": "already_observed", "id": address}
        self.remaining -= 1
        parent_offset = world.off("Instance", "Parent")
        if world.p.ptr(address + parent_offset) != parent:
            return {"state": "detached"}
        name, class_name = world.name(address), world.class_name(address)
        # refresh discovery only on this offline capture path.
        world.attribute_cache.pop(address, None)
        attributes = world.attributes(address)
        children = world.children(address)
        row = {"state": "observed", "id": address, "path": path,
               "name": world.alias(name) if class_name in ("Player", "Model") else name,
               "class": class_name, "attributes": attributes,
               "children_truncated": len(children) > 32, "children": []}
        self.rows[address] = row
        for child in children[:32]:
            if self.remaining <= 0:
                row["children_truncated"] = True
                break
            child_name = world.name(child)
            child_path = path + "/" + (child_name or "unknown")
            if depth:
                row["children"].append(self.observe(child, address, child_path, depth - 1))
            elif world.p.ptr(child + parent_offset) == address:
                self.remaining -= 1
                row["children"].append({"id": child, "name": child_name,
                                        "class": world.class_name(child), "path": child_path})
        if (world.p.ptr(address + parent_offset) != parent
                or world.name(address) != name or world.class_name(address) != class_name):
            row.clear()
            row["state"] = "identity_changed_during_read"
        return row

    def sample(self, ability, actor_id, include_runtime=False):

        world = self.world
        self.remaining, self.rows = self.max_nodes, {}
        actor = next((actor for actor in world.actors if actor["id"] == actor_id), None)
        alive = actor is not None and world.health_if_alive(actor) is not None
        model = actor["model"] if actor else 0
        player_attributes = {}
        parent_offset = world.off("Instance", "Parent")
        balls = []
        for ball, velocity in world.balls[:8]:
            row = self.observe(ball, world.balls_folder, "Balls/ball")
            if row.get("attributes", {}).get("realBall") is True:
                row["motion"] = world.motion(ball)
                row["command_velocity"] = (world.p.floats(velocity + world.off("LinearVelocity", "VectorVelocity"))
                                            if velocity and world.p.ptr(velocity + parent_offset) == ball else None)
                if world.p.ptr(ball + parent_offset) != world.balls_folder:
                    row.clear()
                    row["state"] = "detached_during_motion_read"
            balls.append(row)
        if actor and actor["player"] and world.p.ptr(actor["player"] + parent_offset) == world.players:
            world.attribute_cache.pop(actor["player"], None)
            player_attributes = world.attributes(actor["player"])
        character = self.observe(model, world.alive_folder, actor_id, depth=0) if alive else {"state": "actor_unavailable"}
        model_attributes = character.get("attributes", {})
        equipped = (player_attributes.get("CurrentlyEquippedAbility")
                    or player_attributes.get("EquippedAbility")
                    or model_attributes.get("CurrentlyEquippedAbility")
                    or model_attributes.get("EquippedAbility"))
        result = {"state": "observed", "actor": actor_id, "model": model,
                  "actor_alive": alive,
                  "equipped_ability": equipped, "requested_ability_equipped": equipped == ability,
                  "player_attributes": player_attributes,
                  "character": character, "balls": balls, "balls_truncated": len(world.balls) > 8}
        if alive and actor.get("root"):
            result["root"] = self.observe(actor["root"], model, actor_id + "/HumanoidRootPart")
        if include_runtime:
            now = time.monotonic()
            if self.runtime_workspace != world.workspace or (self.runtime and (
                    world.p.ptr(self.runtime + parent_offset) != world.workspace
                    or world.name(self.runtime) != "Runtime")):
                self.runtime, self.runtime_checked = 0, None
            if not self.runtime and (self.runtime_checked is None or now - self.runtime_checked >= 1):
                self.runtime = world.find(world.workspace, name="Runtime")
                self.runtime_workspace, self.runtime_checked = world.workspace, now
            result["runtime"] = self.observe(self.runtime, world.workspace, "Runtime", depth=0)
        if alive and (world.health_if_alive(actor) is None or actor["model"] != model):
            result["character"] = {"state": "actor_changed_during_read"}
            result["actor_alive"] = False
        result["nodes_read"] = self.max_nodes - self.remaining
        result["bounded"] = self.remaining <= 0
        return result


def main():

    from .__win32 import Process
    from .__world import World

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--ability", choices=__abilities, required=True)
    parser.add_argument("--phase", choices=__phases, required=True)
    parser.add_argument("--actor", default="local")
    parser.add_argument("--seconds", type=float, default=10)
    parser.add_argument("--include-runtime", action="store_true")
    parser.add_argument("--listen", action="store_true")
    args = parser.parse_args()
    if not 0 < args.seconds <= 60:
        parser.error("seconds must be greater than zero and at most 60")
    root = Path(__file__).resolve().parents[2]
    config = json.loads(args.config.read_text(encoding="utf-8-sig"))
    offsets = json.loads((root / "apps/desktop/offsets/__offsets.json").read_text(encoding="utf-8-sig"))
    identity = json.loads((root / config["identity_file"]).read_text(encoding="utf-8-sig"))
    output = args.output.resolve()
    if not output.is_relative_to(root / "work"):
        parser.error("output must be inside the repository work directory")
    if not output.parent.is_dir():
        parser.error("output directory must already exist")
    process = Process(config["pid"], config["creation_filetime"])
    try:
        if offsets["Roblox Version"].lower() not in process.path.lower():
            raise RuntimeError("Executable version does not match repository offsets")
        world = World(process, offsets, identity)
        receipt = world.verify()
        capture = AbilityCapture(world)
        scope = (world.dm, world.local, world.game_id, world.place_id)
        started = time.monotonic()
        refreshed = None
        samples = 0
        written = 0
        previous = None
        logged = 0
        stop_reason = "duration_complete"
        status_path = output.with_suffix(".status.json")
        if args.listen and status_path.exists():
            raise RuntimeError("Listener status file already exists")
        with output.open("x", encoding="utf-8") as stream:
            stream.write(json.dumps({"type": "session", "pid": process.pid,
                                    "creation_filetime": process.creation, "identity": receipt,
                                    "ability": args.ability, "phase": args.phase,
                                    "interpretation": "User-labelled capture; activation is unverified."}) + "\n")
            if args.listen:
                print(json.dumps({"state": "listening", "listener_pid": os.getpid(),
                                  "target_pid": process.pid, "output": str(output)}), flush=True)
            while args.listen or time.monotonic() - started < args.seconds:
                if not process.alive():
                    if args.listen:
                        status_path.write_text(json.dumps({"state": "paused_target_exited",
                                                          "listener_pid": os.getpid(), "target_pid": process.pid}), encoding="utf-8")
                        time.sleep(1)
                        continue
                    raise RuntimeError("Verified process exited")
                sample_started = time.monotonic()
                try:
                    world.verify()
                    if refreshed is None or sample_started - refreshed >= 1:
                        world.refresh()
                        refreshed = sample_started
                except (RuntimeError, OSError) as error:
                    if not args.listen:
                        raise
                    status_path.write_text(json.dumps({"state": "paused_verification",
                                                      "listener_pid": os.getpid(), "reason": str(error),
                                                      "updated_at_ms": time.time_ns() // 1_000_000}), encoding="utf-8")
                    time.sleep(1)
                    continue
                if (world.dm, world.local, world.game_id, world.place_id) != scope:
                    if not args.listen:
                        raise RuntimeError("Verified session changed")
                    scope = (world.dm, world.local, world.game_id, world.place_id)
                    world.attribute_cache.clear()
                    capture, previous, refreshed = AbilityCapture(world), None, None
                sample = capture.sample(args.ability, args.actor, args.include_runtime)
                data = sample
                if args.listen:
                    view = signal_view(sample)
                    delta = signal_delta(previous, view)
                    previous = view
                    status = {"state": "listening", "pid": process.pid, "samples": samples + 1,
                              "listener_pid": os.getpid(),
                              "equipped_ability": sample.get("equipped_ability"),
                              "actor_alive": sample.get("actor_alive"), "logged_events": logged,
                              "updated_at_ms": time.time_ns() // 1_000_000,
                              "ball_attributes": [ball.get("attributes") for ball in sample["balls"]]}
                    status_path.write_text(json.dumps(status, allow_nan=False), encoding="utf-8")
                    if delta is None:
                        samples += 1
                        time.sleep(max(0, 0.2 - (time.monotonic() - sample_started)))
                        continue
                    data = {"ability_observed": sample.get("equipped_ability"), "delta": delta,
                            "ball_motion": [{"id": ball.get("id"), "motion": ball.get("motion"),
                                             "command_velocity": ball.get("command_velocity")}
                                            for ball in sample["balls"]]}
                line = json.dumps({"type": "signal_change" if args.listen else "observation", "time_ms": time.time_ns() // 1_000_000,
                                   "read_ms": (time.monotonic() - sample_started) * 1000,
                                   **data}, allow_nan=False) + "\n"
                size = len(line.encode("utf-8"))
                if written + size > (64 if args.listen else 8) * 1024 * 1024:
                    if args.listen:
                        status["state"] = "listening_log_limit_reached"
                        status["latest_signal_change"] = data
                        status_path.write_text(json.dumps(status, allow_nan=False), encoding="utf-8")
                        time.sleep(max(0, 0.2 - (time.monotonic() - sample_started)))
                        continue
                    stop_reason = "capture_size_limit"
                    break
                stream.write(line)
                written += size
                stream.flush()
                samples += 1
                logged += 1
                time.sleep(max(0, 0.2 - (time.monotonic() - sample_started)))
        print(json.dumps({"state": "captured", "samples": samples, "output": str(output),
                          "reads": process.reads, "failures": process.failures,
                          "stop_reason": stop_reason}))
    finally:
        process.close()


if __name__ == "__main__":
    main()
