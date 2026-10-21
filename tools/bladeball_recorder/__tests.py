"""Focused storage, recovery, and observation tests; no gameplay input is injected."""

import gzip
import json
from pathlib import Path
import sys
import tempfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from bladeball_recorder.__writer import Writer
from bladeball_recorder.__world import World
from bladeball_recorder.__capture import InputEdges
from bladeball_recorder.__signals import FrameRate
from bladeball_recorder.__trajectory import describe
from bladeball_recorder.__ability import AbilityCapture, signal_view, signal_delta
from __bladeball_recording_audit import records, angle


class RecorderTests(unittest.TestCase):
    def test_rotation_preserves_order_and_final_record(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parents[2] / "work") as directory:
            writer = Writer(directory, rotate_seconds=0.02)
            for index in range(4):
                writer.put({"type": "test", "index": index})
                time.sleep(0.03)
            writer.close()
            paths = sorted(Path(directory).glob("*.gz"))
            self.assertGreaterEqual(len(paths), 3)
            content = []
            for path in paths:
                with gzip.open(path, "rt") as stream:
                    content.extend(json.loads(line)["index"] for line in stream)
            self.assertEqual(content, [0, 1, 2, 3])
            self.assertEqual(writer.dropped, 0)

    def test_truncated_tail_preserves_completed_members(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parents[2] / "work") as directory:
            path = Path(directory) / "partial.gz"
            path.write_bytes(gzip.compress(b'{"type":"first"}\n') + gzip.compress(b'{"type":"last"}\n')[:12])
            diagnostics = []
            self.assertEqual(list(records(path, diagnostics)), [{"type": "first"}])
            self.assertTrue(diagnostics[0]["incomplete_tail"])

    def test_writer_failure_is_reported(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parents[2] / "work") as directory:
            writer = Writer(Path(directory) / "missing")
            writer.put({"type": "test"})
            writer.thread.join(timeout=2)
            with self.assertRaises(RuntimeError):
                writer.close()

    def test_relocated_attribute_container_does_not_read_stale_value(self):
        class Memory:
            def ptr(self, address):
                return 99 if address == 100 else 0

        world = World(Memory(), {"Offsets": {}}, {})
        world.attribute_cache[4096] = (time.monotonic(), {"Parrying": (200, 300, [(100, 88)], 400)})
        self.assertEqual(world.attributes(4096, fast=True), {})
        self.assertNotIn(4096, world.attribute_cache)

    def test_curve_angle_handles_stationary_and_turns(self):
        self.assertIsNone(angle([0, 0, 0], [1, 0, 0]))
        self.assertAlmostEqual(angle([1, 0, 0], [0, 1, 0]), 90)
        self.assertAlmostEqual(angle([1, 0, 0], [1, 0, 0]), 0)

    def make_world(self, local_health=100):
        class Memory:
            def __init__(self):
                self.values = {2016: 1000, 3016: 2000, 4016: 3000, 4200: local_health,
                               6016: 2000, 7016: 6000, 7200: 100, 1100: 50000}
                self.read_addresses = []

            def ptr(self, address):
                self.read_addresses.append(address)
                return self.values.get(address, 0)

            def number(self, address, fmt):
                self.read_addresses.append(address)
                return self.values.get(address)

            def floats(self, address, count=3):
                self.read_addresses.append(address)
                return [0] * count

        memory = Memory()
        world = World(memory, {"Offsets": {"Instance": {"Parent": 16}, "Humanoid": {"Health": 200},
                                           "Workspace": {"CurrentCamera": 100},
                                           "Camera": {"Position": 50, "Rotation": 60},
                                           "Player": {"InputLatency": 900}}}, {})
        world.workspace, world.alive_folder, world.local = 1000, 2000, 9000
        local = {"id": "local", "player": 9000, "model": 3000, "humanoid": 4000, "root": 5000}
        other = {"id": "other", "player": 9001, "model": 6000, "humanoid": 7000, "root": 8000}
        world.actors, world.local_actor = [local, other], local
        world.attributes = lambda instance, fast: {"Parrying": False}
        world.motion = lambda part: {"position": [1, 2, 3]}
        world.children = lambda instance: []
        return world

    def test_dead_local_pauses_camera_and_keeps_living_opponent(self):
        world = self.make_world(local_health=0)
        sample = world.sample(True)
        self.assertEqual([actor["id"] for actor in sample["actors"]], ["other"])
        self.assertFalse(sample["local_recording"])
        self.assertIsNone(sample["camera"])
        self.assertEqual(sample["cooldown_gradient_y"], {})
        self.assertIsNone(sample["input_latency_raw"])
        self.assertNotIn(1100, world.p.read_addresses)
        self.assertNotIn(9900, world.p.read_addresses)

    def test_healthy_lobby_and_unknown_health_are_excluded_on_fast_samples(self):
        world = self.make_world()
        world.p.values[3016] = 9999
        world.p.values[7200] = None
        self.assertEqual(world.sample(False, False)["actors"], [])

    def test_death_during_actor_read_discards_actor(self):
        world = self.make_world()
        original = world.attributes

        def attributes(instance, fast):
            if instance == 9000:
                world.p.values[4200] = 0
            return original(instance, fast)

        world.attributes = attributes
        self.assertEqual([actor["id"] for actor in world.sample(True)["actors"]], ["other"])

    def test_alive_status_resumes_without_roster_refresh(self):
        world = self.make_world(local_health=0)
        self.assertFalse(world.sample(False)["local_recording"])
        world.p.values[4200] = 100
        resumed = world.sample(False)
        self.assertTrue(resumed["local_recording"])
        self.assertIsNotNone(resumed["camera"])
        self.assertTrue(all(actor["alive_observed"] and actor["health"] > 0 for actor in resumed["actors"]))

    def test_stale_humanoid_does_not_qualify_replacement_model(self):
        world = self.make_world()
        world.p.values[4016] = 12345
        self.assertIsNone(world.health_if_alive(world.local_actor))

    def test_input_death_and_respawn_do_not_invent_held_key_events(self):
        capture = InputEdges()
        self.assertEqual(capture.observe(True, 10, []), (True, []))
        self.assertEqual(capture.observe(True, 10, ["f"]), (False, [("f", True)]))
        self.assertEqual(capture.observe(False, 10, []), (True, []))
        self.assertEqual(capture.observe(False, 10, ["q"]), (False, []))
        self.assertEqual(capture.observe(True, 20, ["q"]), (True, []))
        self.assertEqual(capture.observe(True, 20, []), (False, []))
        self.assertEqual(capture.observe(True, 20, ["q"]), (False, [("q", True)]))

    def test_character_replacement_resets_input_baseline(self):
        capture = InputEdges()
        capture.observe(True, 10, [])
        self.assertEqual(capture.observe(True, 11, ["mouse1"]), (True, []))

    def test_life_boundary_distinguishes_death_from_lobby(self):
        world = self.make_world(local_health=0)
        self.assertEqual(world.life(world.local_actor), ("health_zero", None))
        world.p.values[4200] = 100
        world.p.values[3016] = 9999
        self.assertEqual(world.life(world.local_actor), ("outside_arena", None))

    def test_frame_counter_measures_fps_and_resets_on_jump(self):
        tracker = FrameRate()
        self.assertIsNone(tracker.update(100, 1.0))
        self.assertAlmostEqual(tracker.update(200, 1.5), 200)
        self.assertIsNone(tracker.update(10, 1.6))
        self.assertIsNone(tracker.update(None, 2.0))

    def test_frame_counter_wrap_is_valid(self):
        tracker = FrameRate()
        tracker.update(0xfffffff0, 1.0)
        self.assertAlmostEqual(tracker.update(84, 1.5), 200)

    def test_linear_timing_uses_relative_closing_speed(self):
        ball = {"motion": {"position": [0, 0, 0], "velocity": [20, 0, 0]}}
        local = {"motion": {"position": [10, 0, 0], "velocity": [10, 0, 0]}}
        result = describe(ball, local, None, 100)
        self.assertEqual(result["closing_speed_to_local"], 10)
        self.assertEqual(result["seconds_to_local_center_linear"], 1)
        local["motion"]["velocity"] = [30, 0, 0]
        self.assertIsNone(describe(ball, local, None, 100)["seconds_to_local_center_linear"])

    def test_curve_descriptor_rejects_stale_velocity(self):
        ball = {"motion": {"position": [0, 0, 0], "velocity": [0, 20, 0]}}
        self.assertAlmostEqual(describe(ball, None, (0, [20, 0, 0]), 10_000_000)["turn_degrees"], 90)
        self.assertIsNone(describe(ball, None, (0, [20, 0, 0]), 200_000_000)["turn_degrees"])

    def test_metrics_and_geometry_stay_unknown_without_valid_sources(self):
        world = self.make_world()
        self.assertEqual(world.signals.geometry(5000)["state"], "unknown")
        self.assertIsNone(world.signals.metrics(True)["local_ping_ms"])
        self.assertIsNone(world.signals.metrics(True)["roblox_render_fps"])
        self.assertEqual(world.signals.metrics(False), {"state": "paused", "reason": "local_not_observed_alive"})


class AbilityCaptureTests(unittest.TestCase):
    def test_listener_ignores_motion_only_changes(self):

        sample = {"equipped_ability": "Freeze", "balls": [{"path": "Balls/ball", "id": 1,
                  "attributes": {"realBall": True}, "motion": {"velocity": [0, 0, 0]}}]}
        before = signal_view(sample)
        sample["balls"][0]["motion"]["velocity"] = [10, 0, 0]
        self.assertIsNone(signal_delta(before, signal_view(sample)))

    def test_listener_records_ability_switch_and_signal_removal(self):

        sample = {"equipped_ability": "Freeze", "balls": [{"path": "Balls/ball", "id": 1,
                  "attributes": {"realBall": True, "Frozen": True}}]}
        before = signal_view(sample)
        sample["equipped_ability"] = "Telekinesis"
        del sample["balls"][0]["attributes"]["Frozen"]
        delta = signal_delta(before, signal_view(sample))
        self.assertEqual(delta["equipped_ability"], "Telekinesis")
        self.assertNotIn("Frozen", delta["changed"]["Balls/ball"]["attributes"])
        sample["balls"] = []
        self.assertEqual(signal_delta(before, signal_view(sample))["removed"], ["Balls/ball"])

    def make_world(self):

        class Memory:
            def __init__(self):

                self.parents = {2016: 1000, 3016: 2000, 4016: 3000, 5016: 6000,
                                7016: 1000, 8016: 3000, 9016: 10000}

            def ptr(self, address):

                return self.parents.get(address, 0)

        class ObservedWorld:
            def __init__(self):

                self.p = Memory()
                self.workspace, self.alive_folder, self.players, self.balls_folder = 1000, 2000, 10000, 6000
                self.actors = [{"id": "local", "player": 9000, "model": 3000}]
                self.balls = [(5000, 0)]
                self.attribute_cache = {}
                self.alive = True
                self.names = {3000: "owner", 4000: "marker", 5000: "ball", 7000: "Runtime", 8000: "effect"}
                self.child_lists = {3000: [4000, 8000], 5000: [], 7000: []}
                self.child_reads = {}
                self.find_reads = 0
                self.attribute_reads = []

            def off(self, group, name):

                return 16

            def name(self, address):

                return self.names.get(address, "unknown")

            def class_name(self, address):

                return "Model" if address == 3000 else "Part"

            def alias(self, name):

                return "local" if name == "owner" else name

            def attributes(self, address):

                self.attribute_reads.append(address)
                if address == 5000:
                    return {"realBall": True}
                return {"CurrentlyEquippedAbility": "Freeze"} if address == 9000 else {}

            def motion(self, address):

                return {"position": [0, 0, 0], "velocity": [0, 0, 0]}

            def children(self, address):

                self.child_reads[address] = self.child_reads.get(address, 0) + 1
                return self.child_lists.get(address, [])

            def find(self, address, name):

                self.find_reads += 1
                return 7000 if name == "Runtime" and 7000 in self.names else 0

            def health_if_alive(self, actor):

                return 100 if self.alive else None

        return ObservedWorld()

    def test_ability_capture_reads_each_child_list_once_per_pass(self):

        world = self.make_world()
        result = AbilityCapture(world).sample("Freeze", "local")
        self.assertTrue(result["requested_ability_equipped"])
        self.assertEqual(result["character"]["name"], "local")
        self.assertTrue(all(reads == 1 for reads in world.child_reads.values()))

    def test_ability_capture_rejects_detached_children(self):

        world = self.make_world()
        world.p.parents[4016] = 999
        result = AbilityCapture(world).sample("Freeze", "local")
        self.assertEqual([child["name"] for child in result["character"]["children"]], ["effect"])
        self.assertNotIn(4000, world.attribute_reads)

    def test_ability_capture_enforces_global_node_bound(self):

        world = self.make_world()
        result = AbilityCapture(world, max_nodes=1).sample("Freeze", "local")
        self.assertEqual(result["nodes_read"], 1)
        self.assertTrue(result["bounded"])
        self.assertEqual(world.child_reads, {5000: 1})

    def test_martyrdom_capture_keeps_ball_evidence_after_actor_death(self):

        world = self.make_world()
        world.alive = False
        result = AbilityCapture(world).sample("Martyrdom", "local")
        self.assertFalse(result["actor_alive"])
        self.assertEqual(result["character"]["state"], "actor_unavailable")
        self.assertEqual(result["balls"][0]["state"], "observed")
        self.assertNotIn(3000, world.attribute_reads)

    def test_ability_capture_does_not_discover_disabled_runtime(self):

        world = self.make_world()
        AbilityCapture(world).sample("Freeze", "local")
        self.assertEqual(world.find_reads, 0)

    def test_ability_capture_caches_runtime_and_bounds_missing_retries(self):

        world = self.make_world()
        capture = AbilityCapture(world)
        capture.sample("Freeze", "local", include_runtime=True)
        capture.sample("Freeze", "local", include_runtime=True)
        self.assertEqual(world.find_reads, 1)
        del world.names[7000]
        capture.sample("Freeze", "local", include_runtime=True)
        capture.sample("Freeze", "local", include_runtime=True)
        self.assertEqual(world.find_reads, 2)

    def test_ability_capture_invalidates_runtime_on_reparenting(self):

        world = self.make_world()
        capture = AbilityCapture(world)
        capture.sample("Freeze", "local", include_runtime=True)
        world.p.parents[7016] = 999
        result = capture.sample("Freeze", "local", include_runtime=True)
        self.assertEqual(result["runtime"]["state"], "detached")
        self.assertEqual(world.find_reads, 2)

    def test_ability_capture_rejects_identity_change_during_read(self):

        world = self.make_world()
        original = world.attributes

        def changed(address):

            result = original(address)
            if address == 3000:
                world.p.parents[3016] = 999
            return result

        world.attributes = changed
        result = AbilityCapture(world).sample("Freeze", "local")
        self.assertEqual(result["character"], {"state": "identity_changed_during_read"})

    def test_stationary_ball_does_not_confirm_any_ability(self):

        world = self.make_world()
        result = AbilityCapture(world).sample("Telekinesis", "local")
        self.assertEqual(result["balls"][0]["motion"]["velocity"], [0, 0, 0])
        self.assertFalse(result["requested_ability_equipped"])
        self.assertNotIn("ability_active", result)


if __name__ == "__main__":
    unittest.main(verbosity=2)
