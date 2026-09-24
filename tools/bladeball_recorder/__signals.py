"""Observed geometry, effect objects, and client metrics with explicit unknowns."""

from collections import deque
import math
import time


class FrameRate:
    def __init__(self):
        self.samples = deque(maxlen=32)

    def update(self, counter, now):
        if counter is None:
            self.samples.clear()
            return None
        if self.samples and ((counter - self.samples[-1][1]) & 0xffffffff) > 4000:
            self.samples.clear()
        self.samples.append((now, counter))
        while len(self.samples) > 2 and now - self.samples[1][0] >= 0.4:
            self.samples.popleft()
        elapsed = now - self.samples[0][0]
        if elapsed < 0.4:
            return None
        rate = ((counter - self.samples[0][1]) & 0xffffffff) / elapsed
        return rate if math.isfinite(rate) and 0 <= rate <= 2000 else None


class Signals:
    def __init__(self, world):
        self.world = world
        self.render_engine = 0
        self.ping_item = 0
        self.children_cache = {}
        self.fps = FrameRate()

    def refresh(self):
        world = self.world
        engine = world.p.ptr(world.p.base + world.off("VisualEngine", "Pointer"))
        if engine != self.render_engine:
            self.fps.samples.clear()
        self.render_engine = engine
        ping = world.find(world.dm, class_name="Stats")
        for name in ("Network", "ServerStatsItem", "Data Ping"):
            ping = world.find(ping, name=name)
        self.ping_item = ping
        keep = {actor["model"] for actor in world.actors}
        keep.update(actor["root"] for actor in world.actors)
        keep.update(ball for ball, _ in world.balls)
        self.children_cache = {key: value for key, value in self.children_cache.items() if key in keep}

    def geometry(self, part, pose=False):
        world = self.world
        if not part or "BasePart" not in world.o or "Size" not in world.o.get("Primitive", {}):
            return {"state": "unknown", "reason": "part_or_offsets_unavailable"}
        primitive = world.p.ptr(part + world.off("BasePart", "Primitive"))
        size = world.p.floats(primitive + world.off("Primitive", "Size")) if primitive else None
        if not size or any(not math.isfinite(value) or not 0 < value <= 10000 for value in size):
            return {"state": "unknown", "reason": "invalid_size"}
        result = {"state": "observed", "part": part, "size_studs": size}
        if pose:
            result["motion"] = world.motion(part)
        return result

    def children(self, instance):
        if not instance:
            return {"state": "unknown", "reason": "instance_unavailable"}
        world = self.world
        children = world.children(instance)
        signature = tuple(children[:64])
        now = time.monotonic()
        previous = self.children_cache.get(instance)
        if previous and previous[0] == signature and now - previous[1] < 1:
            return {**previous[2], "name_class_age_ms": (now - previous[1]) * 1000}
        rows = [{"id": child, "name": world.name(child), "class": world.class_name(child)} for child in signature]
        result = {"state": "observed" if rows else "unknown_or_empty", "direct_children": rows, "truncated": len(children) > 64,
                  "interpretation": "Object presence only; ability activation is not confirmed."}
        self.children_cache[instance] = (signature, now, result)
        return {**result, "name_class_age_ms": 0}

    def actor(self, actor):
        world = self.world
        parent = world.off("Instance", "Parent")
        root = actor["root"] if world.p.ptr(actor["root"] + parent) == actor["model"] else 0
        parry, colliders = actor.get("parry", 0), actor.get("colliders", 0)
        if not colliders or world.p.ptr(colliders + parent) != actor["model"] or world.p.ptr(parry + parent) != colliders:
            parry = 0
        return {"body_geometry": self.geometry(root),
                "parry_collider": self.geometry(parry, pose=True),
                "model_objects": self.children(actor["model"]),
                "root_objects": self.children(actor["root"]),
                "ability_activation": "unknown",
                "server_parry_acceptance_radius": None}

    def metrics(self, local_alive):
        world = self.world
        if not local_alive:
            self.fps.samples.clear()
            return {"state": "paused", "reason": "local_not_observed_alive"}
        counter = world.p.number(self.render_engine + world.off("VisualEngine", "FrameCounter"), "I") if self.render_engine else None
        now = time.monotonic()
        fps = self.fps.update(counter, now)
        raw_ping = world.p.number(self.ping_item + world.off("StatsItem", "Value"), "d") if self.ping_item else None
        return {"state": "observed", "roblox_render_fps": fps, "frame_counter": counter,
                "fps_source": "VisualEngine.FrameCounter", "fps_state": "measured" if fps is not None else "unknown_or_warming_up",
                "local_ping_ms": None, "ping_state": "unknown_unverified_offset",
                "ping_source": "Stats.Network.ServerStatsItem.Data Ping", "ping_raw_unverified": raw_ping}
