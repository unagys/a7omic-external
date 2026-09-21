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


if __name__ == "__main__":
    unittest.main(verbosity=2)
