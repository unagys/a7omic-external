# Source External Auto-Parry Parity

## Scope

Port the supplied Auto Parry, curve rejection, and Auto Spam handoff behavior into the existing read-only external runtime. Ability-specific checks, animation manipulation, skin features, Roblox UI activation, Lua remote discovery, and direct `FireServer` calls remain out of scope.

## External substitutions

- `Workspace.Balls:GetChildren()` becomes the cached `Workspace/Balls` enumeration.
- `realBall` and `target` attributes remain the authoritative ball and target signals.
- `zoomies.VectorVelocity` becomes the cached command-velocity read. Position-derived motion is only a fallback when that value is unavailable or invalid.
- `Heartbeat` and attribute-changed connections become high-rate polling with explicit value-edge detection.
- `FireParry()` becomes one focused-window native keyboard or mouse action.
- Internal parry tokens, remotes, animation tracks, and UI cooldown objects are not accessed or emulated.

## Auto Parry

The Accuracy setting is a timing/range control, not a probability of intentionally missing. It uses the source mapping:

```text
speed_divisor_multiplier = 0.7 + (accuracy - 0.8) * (0.35 / 99)
capped_speed_diff        = clamp(speed - 9.5, 0, 650)
speed_divisor            = (2.4 + capped_speed_diff * 0.002) * speed_divisor_multiplier
ping_threshold           = clamp((ping_ms / 10) / 10, 5, 17)
parry_distance           = ping_threshold + max(speed / speed_divisor, 9.5)
```

Humanizer remains an optional per-pass distance offset and is applied after the source distance calculation. It never changes Accuracy and never rerolls within a physical pass.

The existing context gates remain mandatory: live local character, exact local target, consistent snapshot, focused Roblox window, closed menu, and valid native input target.

## Curve state

Each real ball keeps the source state: four velocity samples, interpolated angle, ball-discovery time, and last-warp time. The active command velocity is preferred so the external result follows `zoomies.VectorVelocity`. Curve protection may hold a parry only outside the final configured parry distance. Once the ball is inside the source distance, the target deadline wins so curve rejection cannot cause a late death.

## Pass ownership

One native parry is allowed for each observed target pass. A target value edge rearms the ball immediately, matching the source attribute connection, but repeated identical polls do not rearm. Existing physical outbound-to-inbound evidence remains as the fallback for fast rebounds where the target edge is missed between polls. The one-second Lua timeout is represented as a recovery rearm only after separation evidence; it cannot create a duplicate parry while the same ball remains close.

## Auto Spam handoff

The source ping-band calculation produces `target_check`. Auto Spam is active only when:

```text
distance_to_ball   <= target_check * spam_threshold
distance_to_player <= target_check
recent_parry_count > 1
```

The default `spam_threshold` remains `1.5`, matching the source. The recent parry counter uses a 500 ms rolling window. Existing user-selected RPS and input type are preserved; native input rate remains bounded to complete down/up pairs.

## Verification

Pure unit tests cover the Accuracy mapping, ping bands, stationary targeted balls, curve state, exact target edges, no rearm on identical polls, 500 ms parry counting, and Auto Spam windows. Existing physics and input tests must continue to pass. Rust formatting, tests, clippy, release compilation, frontend tests, typecheck, and build are required before handoff.
