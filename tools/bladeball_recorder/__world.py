"""Client-replicated gameplay observations, never server acceptance claims."""

import hashlib
import math
import struct
import time

from .__signals import Signals
from .__trajectory import describe

__strings = {"target", "EquippedAbility", "CurrentlyEquippedAbility", "LastAbility",
              "lastHit", "LastHit", "LastTarget", "from"}
__fast = {"parried", "parrying", "serverparrycount", "parrytime", "target", "from", "realball",
          "abilitydurationstart", "abilityduration", "cooldownexpiration", "pulsed"}
__bools = {"realball", "parried", "parrycooldown", "blockcooldown", "abilitycooldown",
            "abilityoncooldown", "inabilitycooldown", "abilitydisabled", "disableability",
            "abilityblocked", "noability", "parrydisabled", "blockdisabled", "noparry",
            "abilityready", "abilityavailable", "canuseability", "parryready",
            "parryavailable", "canparry", "canblock", "chargingadrenaline", "inlobbyparrycooldown"}


class World:
    def __init__(self, process, offsets, identity):
        self.p = process
        self.o = offsets["Offsets"]
        self.identity = identity
        self.attribute_cache = {}
        self.actors = []
        self.balls = []
        self.gradients = {}
        self.local = 0
        self.workspace = 0
        self.dm = 0
        self.game_id = None
        self.place_id = None
        self.local_name = None
        self.pseudonyms = {}
        self.tags = {}
        self.alive_folder = 0
        self.local_actor = None
        self.signals = Signals(self)
        self.previous_velocities = {}
        self.balls_folder = 0

    def off(self, group, name):
        value = self.o[group][name]
        return int(value, 0) if isinstance(value, str) else value

    def name(self, instance):
        container = self.p.ptr(instance + self.off("Instance", "NameContainer"))
        return self.p.string(container + self.off("Instance", "Name")) if container else None

    def class_name(self, instance):
        descriptor = self.p.ptr(instance + self.off("Instance", "ClassDescriptor"))
        pointer = self.p.ptr(descriptor + self.off("Instance", "ClassName")) if descriptor else 0
        return self.p.string(pointer) if pointer else None

    def children(self, instance):
        if not instance:
            return []
        listing = self.p.ptr(instance + self.off("Instance", "ChildrenStart"))
        start = self.p.ptr(listing)
        end = self.p.ptr(listing + self.off("Instance", "ChildrenEnd")) if listing else 0
        if not start or not 0 <= end - start <= 65536 or (end - start) % 16:
            return []
        data = self.p.read(start, end - start) if end > start else b""
        return [struct.unpack_from("<Q", data, i)[0] for i in range(0, len(data or b""), 16)]

    def find(self, instance, name=None, class_name=None):
        for child in self.children(instance):
            if (name and self.name(child) == name) or (class_name and self.class_name(child) == class_name):
                return child
        return 0

    def alias(self, name):
        if not name:
            return None
        if name == self.local_name:
            return "local"
        if name not in self.pseudonyms:
            self.pseudonyms[name] = "actor_" + hashlib.sha256(
                (self.identity["run_id"] + ":" + name).encode()).hexdigest()[:12]
        return self.pseudonyms[name]

    def verify(self):
        fake = self.p.ptr(self.p.base + self.off("FakeDataModel", "Pointer"))
        dm = self.p.ptr(fake + self.off("FakeDataModel", "RealDataModel")) if fake else 0
        if not dm:
            raise RuntimeError("DataModel unavailable")
        workspace = self.find(dm, class_name="Workspace")
        players = self.find(dm, class_name="Players")
        local = self.p.ptr(players + self.off("Player", "LocalPlayer")) if players else 0
        user_id = self.p.number(local + self.off("Player", "UserId")) if local else None
        digest = hashlib.sha256(f'{self.identity["run_id"]}:{user_id}'.encode()).hexdigest()
        if digest.lower() != self.identity["sha256"].lower():
            raise RuntimeError("Authorized account identity not verified")
        if not workspace or not self.find(workspace, name="Balls"):
            raise RuntimeError("Blade Ball workspace not available")
        self.dm, self.workspace, self.players, self.local = dm, workspace, players, local
        self.local_name = self.name(local)
        self.game_id = self.p.number(dm + self.off("DataModel", "GameId"))
        self.place_id = self.p.number(dm + self.off("DataModel", "PlaceId"))
        if self.game_id != 4777817887:
            raise RuntimeError("The verified Blade Ball universe changed")
        return {"account_verified": True, "game_id": self.game_id, "place_id": self.place_id}

    def discover_attributes(self, instance):
        component = self.p.ptr(instance + 0x38)
        start, end = self.p.ptr(component), self.p.ptr(component + 8) if component else 0
        found = {}
        if not start or not 0 < end - start <= 1048576:
            return found
        root = [(instance + 0x38, component), (component, start), (component + 8, end)]
        for slot in range(start, end, 16):
            entry = self.p.ptr(slot)
            if not entry:
                continue
            a, b = self.p.ptr(entry), self.p.ptr(entry + 8)
            vector = a >= 0x1000 and 0 < b - a <= 128 * 0x58 and (b - a) % 0x58 == 0
            for lane in ([0] if vector else [0, 8, 16, 24]):
                listing = self.p.ptr(entry + lane)
                if not 0x1000 <= listing < 0x800000000000:
                    continue
                count = (b - a) // 0x58 if vector else 128
                ancestry = root + [(slot, entry), (entry + lane, listing)]
                if vector:
                    ancestry.append((entry + 8, b))
                for index in range(count):
                    address = listing + index * 0x58
                    tag = self.p.ptr(address + 0x10)
                    if not self.p.base <= tag < self.p.base + self.p.module_size:
                        if vector:
                            continue
                        break
                    key = self.p.ptr(address)
                    name = self.p.string(key + 8) if key else None
                    if name and len(name) <= 100 and name.isprintable():
                        found[name] = (address, key, ancestry, tag)
                        # infer tags only from fields verified in this game's live schema.
                        if name in {"target", "from", "EquippedAbility", "CurrentlyEquippedAbility"}:
                            self.tags[tag] = "string"
                        elif name in {"realBall", "Parrying", "PULSED"}:
                            self.tags[tag] = "bool"
                        elif name in {"CooldownExpiration", "ServerParryCount", "ParryTime", "AbilityDurationStart"}:
                            self.tags[tag] = "number"
                    else:
                        if vector:
                            continue
                        break
        return found

    def attributes(self, instance, fast=False):
        if not instance:
            return {}
        now = time.monotonic()
        old = self.attribute_cache.get(instance)
        if old is None or now - old[0] >= 1.0:
            old = (now, self.discover_attributes(instance))
            self.attribute_cache[instance] = old
        result = {}
        pointers = {}
        for name, (address, key, ancestry, tag) in old[1].items():
            if fast and name.lower() not in globals()["__fast"]:
                continue
            valid = True
            for pointer, expected in ancestry + [(address, key)]:
                if pointer not in pointers:
                    pointers[pointer] = self.p.ptr(pointer)
                if pointers[pointer] != expected:
                    valid = False
                    break
            if not valid:
                self.attribute_cache.pop(instance, None)
                continue
            if self.p.ptr(address + 0x10) != tag:
                self.attribute_cache.pop(instance, None)
                continue
            kind = self.tags.get(tag)
            if kind == "string":
                value = self.p.string(address + 0x18)
                result[name] = self.alias(value) if name.lower() in {"target", "lasthit", "lasttarget", "from"} else value
            elif kind == "bool":
                value = self.p.number(address + 0x18, "B")
                result[name] = bool(value) if value in (0, 1) else None
            elif kind == "number":
                result[name] = self.p.number(address + 0x18, "d")
            else:
                result[name] = {"unknown_type_rva": tag - self.p.base}
        return result

    def refresh(self):
        self.verify()
        alive = self.find(self.workspace, name="Alive")
        self.alive_folder = alive
        models = {self.name(m): m for m in self.children(alive)}
        actors = []
        used = set()
        for player in self.children(self.players):
            if self.class_name(player) != "Player":
                continue
            name = self.name(player)
            model = models.get(name) or self.p.ptr(player + self.off("Player", "ModelInstance"))
            actors.append(self.actor(player, model, name, models.get(name) == model))
            used.add(model)
        for name, model in models.items():
            if model not in used:
                actors.append(self.actor(0, model, name, True))
        self.actors = actors
        self.local_actor = next((actor for actor in actors if actor["player"] == self.local), None)
        self.balls = []
        self.balls_folder = self.find(self.workspace, name="Balls")
        for ball in self.children(self.balls_folder):
            if self.class_name(ball) not in {"Part", "MeshPart", "UnionOperation"}:
                continue
            attrs = self.attributes(ball)
            if attrs.get("realBall") is not True:
                continue
            velocity = self.find(ball, name="zoomies") or self.find(ball, class_name="LinearVelocity")
            self.balls.append((ball, velocity))
        hotbar = self.find(self.find(self.local, name="PlayerGui"), name="Hotbar")
        self.gradients = {name: self.find(self.find(hotbar, name=name), class_name="UIGradient")
                          for name in ("Block", "Ability")}
        relevant = {self.local}
        for actor in actors:
            relevant.update((actor["player"], actor["model"]))
        relevant.update(ball for ball, _ in self.balls)
        self.attribute_cache = {k: v for k, v in self.attribute_cache.items() if k in relevant}
        self.signals.refresh()
        return {"actors": [{k: v for k, v in a.items() if k not in {"player", "humanoid", "root"}}
                           | {"alive_observed": True}
                           for a in actors if self.health_if_alive(a) is not None],
                "ball_count": len(self.balls), "game_id": self.game_id, "place_id": self.place_id}

    def health_if_alive(self, actor):
        return self.life(actor)[1]

    def life(self, actor):
        if not actor or not self.alive_folder or not actor["model"] or not actor["humanoid"]:
            return "unknown_character", None
        parent = self.off("Instance", "Parent")
        if self.p.ptr(self.alive_folder + parent) != self.workspace:
            return "unknown_arena", None
        if self.p.ptr(actor["humanoid"] + parent) != actor["model"]:
            return "unknown_humanoid", None
        health = self.p.number(actor["humanoid"] + self.off("Humanoid", "Health"), "f")
        if health is None or not math.isfinite(health):
            return "unknown_health", None
        if health <= 0:
            return "health_zero", None
        model_parent = self.p.ptr(actor["model"] + parent)
        if not model_parent:
            return "unknown_parent", None
        if model_parent != self.alive_folder:
            return "outside_arena", None
        return "alive", health

    def actor(self, player, model, name, alive):
        colliders = self.find(model, name="Colliders")
        return {"id": self.alias(name), "player": player, "model": model, "alive_observed": alive,
                "root": self.find(model, name="HumanoidRootPart"),
                "colliders": colliders, "parry": self.find(colliders, name="Parry"),
                "humanoid": self.find(model, class_name="Humanoid"), "is_player": bool(player)}

    def motion(self, part):
        primitive = self.p.ptr(part + self.off("BasePart", "Primitive")) if part else 0
        if not primitive:
            return None
        start = self.off("Primitive", "Rotation")
        end = self.off("Primitive", "AssemblyAngularVelocity") + 12
        data = self.p.read(primitive + start, end - start)
        if data is None:
            return None
        result = {}
        for key, field, count in (("position", "Position", 3), ("velocity", "AssemblyLinearVelocity", 3),
                                  ("angular_velocity", "AssemblyAngularVelocity", 3), ("rotation", "Rotation", 9)):
            values = struct.unpack_from("<" + "f" * count, data, self.off("Primitive", field) - start)
            result[key] = [round(v, 6) for v in values] if all(math.isfinite(v) for v in values) else None
        return result

    def sample(self, full, all_motion=True):
        observed_ns = time.perf_counter_ns()
        balls = []
        for ball, velocity in self.balls:
            if self.p.ptr(ball + self.off("Instance", "Parent")) != self.balls_folder:
                continue
            before = self.attributes(ball, True)
            item = {"id": ball, "motion": self.motion(ball), "attributes": self.attributes(ball, not full),
                    "command_velocity": self.p.floats(velocity + self.off("LinearVelocity", "VectorVelocity")) if velocity else None,
                    "geometry": self.signals.geometry(ball)}
            if item["attributes"].get("realBall") is not True:
                continue
            item["target_before_read"] = before.get("target")
            item["snapshot_consistent"] = (before.get("target") == item["attributes"].get("target")
                                           and before.get("from") == item["attributes"].get("from")) if before.get("target") else None
            if full:
                item["effect_objects"] = self.signals.children(ball)
            balls.append(item)
        actors = []
        capture_states = {}
        for actor in self.actors:
            life, health = self.life(actor)
            capture_states[actor["id"]] = {"model": actor["model"], "reason": life}
            if health is None:
                continue
            local = actor["player"] == self.local
            item = {"id": actor["id"], "model": actor["model"],
                    "player_attributes": self.attributes(actor["player"], not full),
                    "model_attributes": self.attributes(actor["model"], not full)}
            if all_motion or local:
                item["motion"] = self.motion(actor["root"])
            if full:
                item["observations"] = self.signals.actor(actor)
            life, health = self.life(actor)
            capture_states[actor["id"]]["reason"] = life
            if health is None:
                continue
            item["health"] = health
            item["alive_observed"] = True
            actors.append(item)
        local_alive = any(actor["id"] == "local" for actor in actors)
        camera = self.p.ptr(self.workspace + self.off("Workspace", "CurrentCamera")) if local_alive else 0
        camera_pose = {"position": self.p.floats(camera + self.off("Camera", "Position")),
                       "rotation": self.p.floats(camera + self.off("Camera", "Rotation"), 9)} if camera else None
        cooldown = {name: self.p.number(ptr + 0x144, "f") if ptr else None for name, ptr in self.gradients.items()} if local_alive else {}
        latency = self.p.number(self.local + self.off("Player", "InputLatency"), "f") if local_alive else None
        if local_alive and self.health_if_alive(self.local_actor) is None:
            actors = [actor for actor in actors if actor["id"] != "local"]
            local_alive, camera_pose, cooldown, latency = False, None, {}, None
            capture_states["local"]["reason"] = self.life(self.local_actor)[0]
        if not local_alive:
            self.signals.fps.samples.clear()
        local_actor = next((actor for actor in actors if actor["id"] == "local"), None)
        previous_velocities = {}
        for ball in balls:
            ball["trajectory"] = describe(ball, local_actor, self.previous_velocities.get(ball["id"]), observed_ns)
            previous_velocities[ball["id"]] = (observed_ns, (ball.get("motion") or {}).get("velocity"))
        self.previous_velocities = previous_velocities
        return {"balls": balls, "actors": actors, "full_attributes": full,
                "local_recording": local_alive, "camera": camera_pose,
                "cooldown_gradient_y": cooldown, "input_latency_raw": latency,
                "capture_states": capture_states,
                "client_metrics": self.signals.metrics(local_alive) if full else None,
                "round_context": {"alive_count_observed": len(actors), "two_alive_observed": len(actors) == 2,
                                  "mode": "unknown", "round_id": None}}
