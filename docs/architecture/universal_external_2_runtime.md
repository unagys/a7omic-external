# Universal External 2 Runtime Reference

## Purpose

This document is the readable implementation map for the Universal profile migrated from `Roblox_External (2).exe`. It records what was statically recovered, how the behavior maps into A7OMIC, and where runtime truth is reported.

The legacy executable was not launched. Static evidence came from the unpacked PE, extracted strings, readable reconstruction, and targeted Ghidra decompilation. The executable SHA-256 used for the reconstruction is:

```text
625E5BD47E24B9A83C8DE0B28E5F35C4AC4C7C2D62E600D6F6CE4903ABFA3EFD
```

This is a behavioral reconstruction. It is not the original source tree and does not recover original comments, identifiers, or build intent.

## Runtime ownership

A7OMIC keeps one target attachment, player cache, overlay renderer, input path, settings store, player-modifier engine, and FastFlag rollback engine. The Universal profile does not create a second process scanner or overlay.

The active route is:

```text
frontend control
  -> nested Universal settings patch
  -> transactional Rust validation and persistence
  -> profile-gated hotkey state
  -> shared player/camera sample
  -> Universal engine
  -> native input, process write, or overlay command
  -> runtime DTO and frontend status
```

`selected_game` is runtime-only. It always starts as `null`, so startup exposes only Game Selector and Settings. Persisted feature intent cannot run until the backend acknowledges the matching profile.

Profile switching runs on the runtime thread. It blocks new work, clears input and latches, restores player writes and FastFlags, clears the overlay frame, resets per-profile engines and cached targets, and only then acknowledges the destination profile. A restoration or overlay-clear error leaves the app with no active profile.

## Universal Aimbot

### Recovered modes

`aiming_method` uses the recovered option order:

| Index | Value | Output |
| --- | --- | --- |
| 0 | `memory` | write a smoothed camera rotation |
| 1 | `mouse` | send relative native mouse movement |

`aim_logic` uses the recovered option order:

| Index | Value | Selection metric |
| --- | --- | --- |
| 0 | `closest_player` | smallest world distance after all eligibility checks |
| 1 | `closest_to_fov` | smallest screen distance from the client cursor |

Both modes still enforce configured world range and screen FOV. Stable target address breaks equal-metric ties.

### Target parts

The recovered selector contains 18 choices:

1. Head
2. HumanoidRootPart
3. Upper Torso
4. Lower Torso
5. Left Upper Arm
6. Left Lower Arm
7. Left Hand
8. Right Upper Arm
9. Right Lower Arm
10. Right Hand
11. Left Upper Leg
12. Left Lower Leg
13. Left Foot
14. Right Upper Leg
15. Right Lower Leg
16. Right Foot
17. Random
18. Closest Part

R6 fallback mapping is explicit:

| R15 concept | R6 fallback |
| --- | --- |
| Upper Torso, Lower Torso | Torso |
| left arm parts | Left Arm |
| right arm parts | Right Arm |
| left leg parts | Left Leg |
| right leg parts | Right Leg |

Random selects among the conceptual parts that are available in the current cache. Closest Part projects every available conceptual part and selects the one nearest the current client cursor. A fixed requested part with no exact or documented R6 fallback rejects the sample.

When Air Target Part is enabled, the air bone replaces the normal bone while root vertical velocity is greater than `5` or less than `-5`.

### Prediction

The UI values are percentages in the inclusive range `0..100`.

First, each axis value is divided by 100:

```text
horizontal = prediction_x / 100
vertical   = prediction_y / 100
```

Prediction Math then applies:

```text
multiply: factor stays unchanged
divide:   factor = 1 / factor when factor > 0, otherwise 0
```

Prediction Type applies after Prediction Math:

```text
linear:      factor stays unchanged
exponential: factor = factor * factor
```

The final point is:

```text
predicted.x = position.x + velocity.x * horizontal
predicted.z = position.z + velocity.z * horizontal
predicted.y = position.y + velocity.y * vertical
```

Prediction Only in FOV checks the unpredicted projected part before applying prediction. The final predicted point must still pass the normal FOV check.

### Fall adjustment

Fall controls run only when `velocity.y < -5`. Enabled adjustments stack in this order:

```text
fall multiplier:
  predicted.y += fall_value * velocity.y * 0.1

invert fall:
  predicted.y += -velocity.y * invert_value * 0.1

dampen fall:
  predicted.y += (velocity.y / dampen_value) * 0.1
```

Rust validation prevents a zero dampen divisor.

### Mouse output

The current Windows cursor is converted from screen coordinates into Roblox client coordinates and becomes the crosshair origin.

Mouse smoothness is clamped to `0..0.8` and the recovered movement factor is:

```text
factor = (1 - smoothness) * smoothness_multiplier * 0.1
movement = (target - cursor) * factor + saved_fraction
```

Integer movement is dispatched. The fractional remainder is carried into the next update. When both target deltas are below one pixel, the remainder resets and no input is sent.

Shake uses monotonic elapsed time:

```text
phase    = elapsed_seconds * shake_speed
target_x = sin(phase) * shake_x + cos(phase * 1.3) * shake_x * 0.5
target_y = cos(phase * 0.8) * shake_y + sin(phase * 1.7) * shake_y * 0.3
blend    = shake_smoothness / 100
offset  += (target_offset - offset) * blend
```

The smoothed shake offset is added before mouse movement is calculated.

### Memory output

Memory aiming reads the current camera position and 3x3 rotation. It constructs a look-at basis `[right, up, -forward]`, converts current and desired rotations to normalized quaternions, and performs spherical interpolation.

```text
raw_blend = (1 - clamp(smoothness, 0, 0.99)) ^ 4
blend     = max(raw_blend, 0.01) when smoothness > 0
```

The interpolated quaternion is converted back to a 3x3 matrix and written to current camera rotation. Missing camera data, missing write capability, invalid math, and write failure produce explicit runtime statuses. They never fall back silently to mouse output.

## Universal Triggerbot

Triggerbot is independent from Aimbot. It selects an allowed projected target, optionally applies the same percentage, math, and type prediction strategies, and requires its final screen point to be within the configured cursor threshold.

The target-specific delay starts on entry. The click latch prevents a continuous target from firing every poll. It rearms after the target leaves, changes, or the binding resets. Hitchance is sampled once per armed attempt; zero never passes and 100 always passes.

The output is one complete native left-button click. Runtime telemetry reports armed, waiting, chance miss, input blocked, input error, or fired state. A successful Windows dispatch is not labeled as a server hit.

## Universal ESP

Universal ESP emits commands through the existing Streamproof overlay. Implemented primitives are:

- full or corner box, fill, and box glow;
- overlay chams and outline glow;
- username or display name;
- health bar and health text;
- distance and equipped tool;
- R15/R6 skeleton edges;
- known player flags;
- straight or Bezier tracer;
- china hat polygon;
- off-screen direction indicator;
- bounded sonar pulse.

Text anchors share a stack per side so enabled labels do not overlap. Team, bot, health, distance, projection, and wall filters are applied before drawing.

Generic visibility is currently unavailable from the shared cache. Enabling Wallcheck therefore fails closed for Aimbot and Triggerbot. ESP reports the limitation and either hides unknown targets or draws them with the configured not-visible color, depending on Wall Action.

## Universal player modifiers

The Universal binding surface maps into the existing process-write engine:

| Feature | Runtime behavior | Restoration |
| --- | --- | --- |
| Walkspeed | rounded configured value | prior/default value |
| Jump Power | rounded configured value | prior/default value |
| Camera FOV | degrees converted to radians | prior/default value |
| Noclip | clear captured CanCollide flags | exact captured flags |
| Fly | normalized camera-relative velocity; idle `(0, 2.6, 0)` | stop applying velocity |
| Spinbot | rotate cached initial root basis by elapsed time and speed | stop applying transform |

Every modifier has enabled, keybind, Hold/Toggle mode, and notification state. Writes require Universal profile, authorization, Roblox foreground ownership, and a closed A7OMIC menu. Profile switch, eject, target loss, logout, and shutdown use the shared restoration path.

## Extended Universal features

| Feature | Runtime behavior | Safety and restoration |
| --- | --- | --- |
| Desync | Always-server-sided pulse using the three reserved Universal network FastFlags and a bounded root-position transform; optional walk-animation removal and server-position marker | Exact target/version checks, flag readback, captured-value restoration, and reset on disable, profile change, or target loss |
| Timer | Integer world-step override from 1 through 8 | Supported client/hash gate, writable-page check, readback, and exact captured-value restoration |
| Backtrack | Samples all remote-player poses into one bounded history generation and supplies the requested historical pose to the shared target resolver | Local actors are excluded; respawn or generation change discards history; no round-robin sampling |
| Hitbox Extender | Changes the selected remote-player primitive size and can render its bounds | Local, ally, dead, stale, or replaced actors fail closed; each original size is leased and restored |
| Target Hovering | Selects the closest eligible on-screen enemy and orbits the local root around it at the configured radius and angular speed | Sticky identity checks, bounded transforms, readback, and exact local-position restoration |
| Click TP | Converts one fresh cursor sample into a camera ray, intersects current oriented world geometry, adds root clearance, and performs one teleport | Exact viewport and geometry generation are required; stale clicks, invalid roots, and misses do nothing; the write uses rollback |
| Custom Sky | Applies six existing `Sky` texture strings under Lighting | Asset IDs are canonicalized, every field is verified, and all captured strings restore as one group |
| Custom NPCs | Bounded editor profiles select NPC roots by canonical path, name, distance, player exclusion, and multiplicity; matching actors feed NPC ESP and chams | At most 32 validated profiles; bounded traversal; stale or player-owned instances are rejected |
| Custom Teams | Named teams contain unique validated player identities and feed the shared ally filter | Atomic settings updates prevent a member from belonging to multiple custom teams |
| Server Browser | Uses Roblox's public server endpoint for canonical server IDs, occupancy, ping, FPS, sort order, full-server filtering, pagination, and ten-second auto refresh | Responses are generation checked. The current session region is read from the target's `ServerRegion` or `CountryCode` attribute. Roblox's public list does not expose other servers' regions, so the UI does not invent them or read account cookies |
| Rejoin and Server Hop | Builds a canonical `roblox://experiences/start` URI for the current Job ID or the best listed joinable server, then runs a bounded two-minute reattach monitor | Place ID, UUID, target generation, current session, and exact target identity are revalidated; rescans are spaced by two seconds and still pass the exact-account guard |
| Player Teleport and Fling | Teleport copies the selected current root position; Fling runs a short bounded position, linear-velocity, and angular-velocity state machine | User ID, name, player generation, target generation, character, and root are rechecked; local leases restore after the action |
| Music Player | Plays user-selected browser-local audio with play, pause, seek, and volume controls | Uses an in-memory object URL only; no arbitrary filesystem path or network fetch is exposed |
| Array List | Displays the currently enabled Universal features on the overlay | Derived from confirmed settings and removed when disabled or detached |
| Lag Notifier | Raises a notification from native runtime performance and ping evidence | Requires current non-normal evidence; stale or absent metrics do not create an alert |
| Damage Reticles | Detects same-generation health loss and draws a fading world-space damage marker | Health increases, stale generations, disable, and expired lifetimes clear or suppress events |

### Characterless roster behavior

The Player service remains an identity source while a server temporarily exposes `Player` instances without `Character` children. Those rows keep the verified user ID, username, display name, avatar, and custom-team metadata, but omit `player_generation`, position, distance, health, and every retained world address. The home UI renders the identities and withholds Teleport, Fling, Spectate, and Track until a current character generation exists. The native action command independently rejects a request without the same current player generation.

## Universal FastFlags

The recovered Universal preset families are:

1. FPS Boost
2. Gray Sky
3. Region selection is owned by Server Browser. The old Force Region FastFlag preset was removed because its bundled values only changed loading and preloading behavior.
4. Lag Ball
5. Disable Shadows
6. Ping Boost
7. Low Quality
8. Display Roblox FPS
9. FPS and Ping Boost Streamable

Disable Shadows Value and Low Quality Value are part of the applied preset request. Continuously Set FastFlags controls the verified five-second reapply cycle.

The FastFlag engine requires the exact supported Roblox version, captures original bytes once per attached session, verifies writes, serializes preset changes, restores removed presets, and reapplies presets that remain enabled. Universal and Blade Ball settings are isolated while sharing one original-byte ownership map.

## Source map

| Concern | Main implementation |
| --- | --- |
| profile state and DTO | `apps/desktop/src/app/state/app_state.rs` |
| transition and profile gates | `apps/desktop/src/runtime/mod.rs` |
| settings, patches, validation | `apps/desktop/src/settings.rs` |
| player cache | `apps/desktop/src/runtime/session/player_cache.rs` |
| Universal Aimbot, Triggerbot, ESP | `apps/desktop/src/games/universal/engine.rs` |
| extended Universal runtime | `apps/desktop/src/games/universal/backtrack.services.rs`, `click_tp.services.rs`, `desync.services.rs`, `hitbox.services.rs`, `target_hovering.services.rs`, `timer.services.rs` |
| player writes and rollback | `apps/desktop/src/services/player_mods.services.rs`, `apps/desktop/src/runtime/session/home.rs` |
| FastFlag writes and rollback | `apps/desktop/src/services/fastflags.services.rs` |
| external LuaVM | `apps/desktop/src/services/external_luavm.rs`, `apps/desktop/src/services/external_luavm/` |
| render command contract | `apps/desktop/src/shared/frame.rs` |
| profile-specific configs | `apps/desktop/src/configs.rs` |
| frontend types and API | `apps/frontend/src/lib/__universal.ts`, `apps/frontend/src/lib/bridge/__bridge.ts` |
| profile navigation | `apps/frontend/src/lib/__navigation.ts` |
| selector and panels | `apps/frontend/src/landing/__features.tsx`, `apps/frontend/src/landing/games/universal/__combat.tsx`, `apps/frontend/src/landing/games/universal/visuals/__visuals.tsx` |

## Truth boundary

Offline unit tests prove deterministic formulas, settings wiring, state gates, rollback state machines, and render-command generation. They do not prove current Roblox compatibility, game-side acceptance, server hit registration, or visual quality in a live match.

No DLL injection, Roblox-native Luau injection, Roblox remote invocation, or internal executor is used. The external LuaVM runs Luau in A7OMIC's sandboxed host process. Native input success means Windows accepted the dispatch request. Memory-write success means the target write and local verification path succeeded. Neither is authoritative server telemetry.

The live receipt at `work/__universal_characterless_roster_live_result.json` was captured on the exact guarded `biixiann` account, user ID `9138945623`, Roblox PID `80096`, and target generation `7362df62-ffee-4e6d-9e88-2450c8d811d6`. The native runtime was attached and the roster was ready with 34 remote identities. Roblox exposed no current character for the local player or those roster entries, so all world fields and action generations were absent and the UI exposed no character-dependent player actions. The running place was auto-detected as Hypershot; the Universal template UI was validated separately in preview mode. This receipt proves the identity-only fail-closed path, not character-dependent gameplay behavior in a live Universal session.
