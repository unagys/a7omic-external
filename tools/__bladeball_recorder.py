"""Standalone read-only manual gameplay recorder. No Fatomic build is required."""

import argparse
from collections import Counter, deque
from datetime import datetime, timezone, timedelta
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import threading
import time

from bladeball_recorder.__win32 import Process, foreground, input_state
from bladeball_recorder.__world import World
from bladeball_recorder.__writer import Writer, save_json
from bladeball_recorder.__capture import InputEdges


def utc_now():
    return datetime.now(timezone.utc).isoformat()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, required=True)
    parser.add_argument("--probe", action="store_true")
    args = parser.parse_args()
    config = json.loads(args.config.read_text(encoding="utf-8-sig"))
    root = Path(__file__).resolve().parents[1]
    offsets_path = root / "apps/desktop/offsets/__offsets.json"
    offsets = json.loads(offsets_path.read_text(encoding="utf-8-sig"))
    identity = json.loads((root / config["identity_file"]).read_text(encoding="utf-8-sig"))
    process = Process(config["pid"], config["creation_filetime"])
    writer = None
    stopped = threading.Event()
    input_thread = None
    directory = args.config.resolve().parent
    status = {"state": "starting", "recorder_pid": os.getpid(), "target_pid": process.pid}
    try:
        if offsets["Roblox Version"].lower() not in process.path.lower():
            raise RuntimeError("Executable version does not match repository offsets")
        world = World(process, offsets, identity)
        receipt = world.verify()
        roster = world.refresh()
        first = world.sample(True)
        if args.probe:
            print(json.dumps({"identity": receipt, "roster": roster, "sample": first,
                              "reads": process.reads, "failures": process.failures}, allow_nan=False))
            return
        if list(directory.glob("telemetry_*.jsonl.gz")):
            raise RuntimeError("Recording directory already contains telemetry")
        duration = config.get("duration_seconds", 36000)
        if config.get("planned_end_utc"):
            duration = max(0, (datetime.fromisoformat(config["planned_end_utc"]) - datetime.now(timezone.utc)).total_seconds())
        if not 0 < duration <= 36000:
            raise RuntimeError("Recording duration must be between zero and ten hours")
        start = time.perf_counter_ns()
        wall = time.time_ns()
        deadline = start + int(duration * 1e9)
        sources = [Path(__file__), *Path(__file__).with_name("bladeball_recorder").glob("__*.py"), offsets_path]
        manifest = {"schema": 3, "started_utc": utc_now(),
                    "planned_end_utc": (datetime.now(timezone.utc) + timedelta(seconds=duration)).isoformat(),
                    "clock": {"perf_counter_origin_ns": start, "unix_origin_ns": wall},
                    "target": {**receipt, "pid": process.pid, "creation_filetime": process.creation,
                               "version": offsets["Roblox Version"], "account_hash": identity["sha256"]},
                    "sources": {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sources},
                    "rates_requested_hz": {"input": 250, "ball_camera_local_parried": 125, "all_actor_motion": 62.5, "full_attributes": 10.4, "roster": 2},
                    "limits": {"duration_seconds": duration, "queue_records": 2048,
                               "disk_floor_gib": config.get("disk_floor_gib", 5), "max_gib": config.get("max_gib", 20)},
                    "interpretation": ["Inputs are local intent, not server acceptance.",
                                       "Other actors expose replicated attributes and motion, not their input timestamps.",
                                       "Equipped ability is not proof of ability activation.",
                                       "Parried true edges are observations, not confirmed successful parries.",
                                       "Missing fields remain unknown. Unknown attribute types are not guessed.",
                                       "Polling can miss pulses shorter than the measured sample interval.",
                                       "No video, audio, chat messages, process writes, or injected input.",
                                       "Only actors with positive observed health inside Workspace.Alive are recorded.",
                                       "Local input, camera, and cooldown collection pauses while dead, outside the arena, or unverified.",
                                       "Geometry describes replicated parts, not a verified server parry acceptance radius.",
                                       "Object presence is retained as evidence, not automatic proof of ability activation.",
                                       "Linear time to the local center is an instantaneous descriptor, not collision or curve prediction.",
                                       "FPS is measured from Roblox's render counter. Ping remains unknown until its offset and units are verified.",
                                       "Input polling is restricted to gameplay keys while the exact process is foreground and the local actor is alive.",
                                       "Leaving Blade Ball pauses world collection. Exiting Roblox stops this recorder."]}
        manifest["continued_from"] = config.get("continued_from")
        manifest["attribute_discovery_max_age_seconds"] = 1.0
        manifest["actor_roster_refresh_seconds"] = 0.5
        save_json(directory / "manifest.json", manifest)
        writer = Writer(directory, config.get("rotate_seconds", 300))
        counts = Counter()
        gaps = deque(maxlen=2048)
        input_gaps = deque(maxlen=2048)
        input_counts = Counter()
        world_available = threading.Event()
        world_available.set()

        def emit(kind, **data):
            writer.put({"type": kind, "t_ns": time.perf_counter_ns() - start, **data})
            counts[kind] += 1

        def collect_input():
            edges = InputEdges()
            focused = None
            last = time.perf_counter_ns()
            try:
                while not stopped.is_set():
                    now = time.perf_counter_ns()
                    input_gaps.append((now - last) / 1e6)
                    last = now
                    window = foreground(process.pid)
                    active = bool(window)
                    if active != focused:
                        emit("focus", active=active)
                        focused = active
                    actor = world.local_actor
                    eligible = active and world_available.is_set() and world.health_if_alive(actor) is not None
                    keys, cursor = [], None
                    poll_start = poll_end = now
                    if eligible:
                        poll_start = time.perf_counter_ns()
                        keys, cursor = input_state(window)
                        poll_end = time.perf_counter_ns()
                        current_actor = world.local_actor
                        eligible = (world_available.is_set() and current_actor is not None
                                    and current_actor["model"] == actor["model"]
                                    and current_actor["humanoid"] == actor["humanoid"]
                                    and bool(foreground(process.pid)) and world.health_if_alive(actor) is not None)
                    model = actor["model"] if actor else None
                    changed, transitions = edges.observe(eligible, model, keys)
                    if changed:
                        reason = "alive_and_focused" if eligible else ("world_unavailable" if not world_available.is_set()
                                 else "unfocused" if not active else world.life(actor)[0])
                        emit("local_capture", active=bool(eligible), model=model if eligible else None, reason=reason)
                    for key, down in transitions:
                        emit("input", key=key, down=down, cursor=cursor, poll_interval_ms=input_gaps[-1],
                             local_alive_observed=True, local_model=model,
                             poll_start_ns=poll_start - start, poll_end_ns=poll_end - start)
                        if down:
                            input_counts[key] += 1
                    status["local_input_recording"] = bool(eligible)
                    # event.wait uses a coarse Windows timeout; sleep uses a high-resolution timer.
                    time.sleep(max(0, 0.004 - (time.perf_counter_ns() - now) / 1e9))
            except BaseException as error:
                status["input_error"] = f"{type(error).__name__}: {error}"
                stopped.set()

        emit("session_start", **receipt)
        emit("roster", **roster)
        input_thread = threading.Thread(target=collect_input, name="gameplay-input", daemon=True)
        input_thread.start()
        next_refresh = next_status = start
        last_sample = start
        previous_flags = {}
        previous_attributes = {}
        recorded_actors = set()
        recorded_states = {}
        previous_read_calls = process.reads
        previous_read_failures = process.failures
        sample_index = 0
        reason = "duration_complete"
        available = True
        status.update(state="recording", started_utc=manifest["started_utc"], planned_end_utc=manifest["planned_end_utc"])
        while time.perf_counter_ns() < deadline:
            now = time.perf_counter_ns()
            if stopped.is_set():
                reason = "input_worker_failed"
                break
            if (directory / "stop.request").exists():
                reason = "stop_requested"
                break
            if now >= next_refresh:
                if not process.alive():
                    reason = "target_process_exited"
                    break
                try:
                    roster = world.refresh()
                    emit("roster", **roster)
                    if not available:
                        emit("world_resumed")
                    available = True
                    world_available.set()
                    status.pop("world_error", None)
                except RuntimeError as error:
                    if available:
                        emit("world_gap", reason=str(error))
                    available = False
                    world_available.clear()
                    status["world_error"] = str(error)
                next_refresh = time.perf_counter_ns() + 500_000_000
            if available:
                observed = time.perf_counter_ns()
                gap_ms = (observed - last_sample) / 1e6
                gaps.append(gap_ms)
                last_sample = observed
                sample = world.sample(sample_index % 12 == 0, sample_index % 2 == 0)
                capture_states = sample.pop("capture_states")
                for actor_id, state in capture_states.items():
                    if recorded_states.get(actor_id) != state:
                        emit("actor_life", actor=actor_id, **state)
                recorded_states = capture_states
                sample["quality"] = {"sample_index": sample_index, "sample_gap_ms": gap_ms,
                                     "read_calls_since_previous_sample": process.reads - previous_read_calls,
                                     "read_failures_since_previous_sample": process.failures - previous_read_failures,
                                     "queue_drops_so_far": writer.dropped, "time_source": "client_observation"}
                previous_read_calls, previous_read_failures = process.reads, process.failures
                active_actors = {(a["id"], a["model"]) for a in sample["actors"]}
                for actor_id, model in sorted(recorded_actors - active_actors):
                    emit("actor_capture", actor=actor_id, model=model, active=False,
                         reason=capture_states.get(actor_id, {}).get("reason", "left_roster"))
                for actor_id, model in sorted(active_actors - recorded_actors):
                    emit("actor_capture", actor=actor_id, model=model, active=True, reason="alive")
                recorded_actors = active_actors
                previous_flags = {k: v for k, v in previous_flags.items() if k[:2] in active_actors}
                previous_attributes = {k: v for k, v in previous_attributes.items() if k[:2] in active_actors}
                if sample["full_attributes"]:
                    for actor in sample["actors"]:
                        for source in ("player_attributes", "model_attributes"):
                            key = (actor["id"], actor["model"], source)
                            current = actor[source]
                            old = previous_attributes.get(key)
                            if current != old:
                                emit("attributes", actor=actor["id"], model=actor["model"], source=source, values=current)
                                previous_attributes[key] = current.copy()
                emit("sample", observed_start_ns=observed - start,
                     read_duration_ms=(time.perf_counter_ns() - observed) / 1e6, **sample)
                for actor in sample["actors"]:
                    for source in ("player_attributes", "model_attributes"):
                        for name, value in actor[source].items():
                            if name.lower() in {"parried", "parrying", "serverparrycount", "abilitydurationstart"}:
                                key = (actor["id"], actor["model"], source, name)
                                old = previous_flags.get(key)
                                if old != value:
                                    emit("action_observed", actor=actor["id"], source=source, attribute=name, previous=old, value=value,
                                         rising_edge=old is False and value is True)
                                previous_flags[key] = value
                if sample_index % 125 == 0:
                    active_models = {a["model"] for a in sample["actors"]}
                    previous_flags = {k: v for k, v in previous_flags.items() if k[1] in active_models}
                    previous_attributes = {k: v for k, v in previous_attributes.items() if k[1] in active_models}
                sample_index += 1
                status["last_sample"] = {"actors": len(sample["actors"]), "balls": len(sample["balls"]),
                                         "local_recording": sample["local_recording"],
                                         "camera": sample["camera"] is not None,
                                         "client_metrics": sample["client_metrics"] or
                                             (status.get("last_sample", {}).get("client_metrics") if sample["local_recording"] else {"state": "paused"}),
                                         "abilities": {a["id"]: {k: v for source in ("player_attributes", "model_attributes")
                                                                 for k, v in a[source].items() if "equippedability" in k.lower()}
                                                       for a in sample["actors"]} if sample["full_attributes"] else
                                                      {key: value for key, value in status.get("last_sample", {}).get("abilities", {}).items()
                                                       if any(a["id"] == key for a in sample["actors"])}}
            if now >= next_status:
                size = sum(p.stat().st_size for p in directory.glob("telemetry_*.jsonl.gz"))
                elapsed = (time.perf_counter_ns() - start) / 1e9
                sorted_gaps = sorted(gaps)
                sorted_inputs = sorted(input_gaps)
                status.update(updated_utc=utc_now(), elapsed_seconds=round(elapsed, 3),
                              remaining_seconds=max(0, round(duration - elapsed, 3)), records=dict(counts),
                              input_down=dict(input_counts), compressed_bytes=size, writer_records=writer.written,
                              dropped_records=writer.dropped, queue_depth=writer.queue.qsize(),
                              sample_hz=round(counts["sample"] / max(elapsed, 0.001), 2),
                              sample_gap_ms={"p50": sorted_gaps[len(sorted_gaps) // 2], "p95": sorted_gaps[int((len(sorted_gaps) - 1) * .95)], "max_recent": max(sorted_gaps)} if sorted_gaps else None,
                              input_gap_p95_ms=sorted_inputs[int((len(sorted_inputs) - 1) * .95)] if sorted_inputs else None,
                              read_calls=process.reads, read_failures=process.failures,
                              projected_10h_gib=round(size / max(elapsed, 1) * 36000 / 2**30, 3),
                              state="recording" if available else "waiting_for_blade_ball")
                save_json(directory / "status.json", status)
                if shutil.disk_usage(directory).free < config.get("disk_floor_gib", 5) * 2**30:
                    reason = "disk_floor_reached"
                    break
                if size >= config.get("max_gib", 20) * 2**30:
                    reason = "size_limit_reached"
                    break
                next_status = now + 2_000_000_000
            time.sleep(max(0, 0.008 - (time.perf_counter_ns() - now) / 1e9))
        stopped.set()
        input_thread.join(timeout=3)
        emit("session_end", reason=reason, dropped_records=writer.dropped)
        writer.close()
        writer = None
        status.update(state="stopped", stop_reason=reason, stopped_utc=utc_now(), records=dict(counts),
                      compressed_bytes=sum(p.stat().st_size for p in directory.glob("telemetry_*.jsonl.gz")))
        save_json(directory / "status.json", status)
    except BaseException as error:
        status.update(state="failed", error=f"{type(error).__name__}: {error}", updated_utc=utc_now())
        save_json(directory / "status.json", status)
        raise
    finally:
        stopped.set()
        if input_thread:
            input_thread.join(timeout=3)
        if writer:
            writer.close()
        process.close()


if __name__ == "__main__":
    main()
