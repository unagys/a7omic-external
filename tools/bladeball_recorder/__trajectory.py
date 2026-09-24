"""Instantaneous geometry descriptors; these do not predict ability behavior."""

import math


def length(vector):
    return math.sqrt(sum(value * value for value in vector))


def describe(ball, local, previous, observed_ns):
    motion = ball.get("motion") or {}
    velocity, position = motion.get("velocity"), motion.get("position")
    result = {"reported_speed": length(velocity) if velocity else None, "turn_degrees": None,
              "distance_to_local_center": None, "closing_speed_to_local": None,
              "seconds_to_local_center_linear": None}
    if previous and velocity:
        old_ns, old_velocity = previous
        elapsed = (observed_ns - old_ns) / 1e9
        if old_velocity and 0 < elapsed <= 0.1:
            lengths = length(velocity) * length(old_velocity)
            if lengths > 1e-6:
                dot = sum(a * b for a, b in zip(velocity, old_velocity)) / lengths
                result["turn_degrees"] = math.degrees(math.acos(max(-1, min(1, dot))))
                result["velocity_interval_ms"] = elapsed * 1000
    local_motion = (local or {}).get("motion") or {}
    local_position, local_velocity = local_motion.get("position"), local_motion.get("velocity")
    if position and velocity and local_position and local_velocity:
        displacement = [b - a for a, b in zip(position, local_position)]
        distance = length(displacement)
        result["distance_to_local_center"] = distance
        if distance > 1e-6:
            relative = [a - b for a, b in zip(velocity, local_velocity)]
            closing = sum(a * b for a, b in zip(relative, displacement)) / distance
            result["closing_speed_to_local"] = closing
            if closing > 1e-6:
                result["seconds_to_local_center_linear"] = distance / closing
    return result
