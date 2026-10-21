# Blade Ball External 2 End-to-End Migration

## Objective

Move the recovered Blade Ball behavior from `roblox_external(2).exe` into A7OMIC without replacing the existing modern combat engine. The migration covers combat, overlays, player modifications, FastFlag lifecycle handling, ranked tracking, settings persistence, runtime telemetry, and the React control surface.

The result must remain understandable without the original executable. Every recovered rule is represented by named settings, typed state, a focused backend module, and a visible frontend status. Version-dependent behavior must fail closed instead of reporting a guessed success.

## Runtime boundary

A7OMIC remains a separate Windows process. It does not inject a DLL, run Luau, call Roblox remotes, or subscribe to in-game signals. It reads the target process, sends native focused-window input for combat, and uses explicit process writes only for player modifications and exact-version FastFlags.

This migration does not change Streamproof ownership or the external overlay pipeline. Existing ESP continues to use `player_cache`; Ability ESP extends the cached player record instead of creating a second player scanner.

The current `version-ce0bcd0fbd484804` target was attached during a later authorized pass. Target identity, read-only offset resolution, FastFlag locator support, and app responsiveness were verified. No FastFlag preset was enabled, so live write effects and server-observed gameplay behavior remain outside the verified boundary.

## Feature map

| Feature | Settings | Backend | Runtime event | Frontend |
| --- | --- | --- | --- | --- |
| Combat mode | `combat_logic_mode` | `src-tauri/src/games/universal/engine/combat.rs` | `app://combat-state` | External 2 Logic |
| Auto Parry | `auto_parry` | retired Blade Ball implementation through the shared combat arbiter | `app://ball-state`, `app://combat-state` | Autoparry |
| Auto Spam | `auto_spam` | modern scheduler or recovered source decision, selected by combat mode | `app://combat-state` | Auto Spam |
| Manual Spam | `manual_spam` | recovered immediate, cached-period scheduler | `app://combat-state` | Manual Spam |
| Triggerbot | `triggerbot` | per-ball reaction latch | `app://combat-state` | Triggerbot |
| Ability Triggerbot | `ability_triggerbot` | independent per-ball reaction latch with fixed keyboard Q output | `app://combat-state` | Ability Triggerbot |
| Ball Stats | `ball_stats` | existing external overlay with mode-specific formatting | `app://ball-state` | Ball Stats |
| Ability ESP | `esp` | `src-tauri/src/runtime/session/player_cache.rs` plus `src-tauri/src/games/bladeball/ability_esp.rs` | rendered overlay frame | ESP |
| Player mods | `player_mods` | `src-tauri/src/services/player_mods.rs` | `app://player-mods-state` | Player Mods |
| FastFlags | `fastflags` | `src-tauri/src/services/fastflags.rs` and bundled JSON assets | `app://fastflags-state` | FastFlags |
| Ranked tracker | `ranked_tracker` | retired tracker implementation | `app://ranked-tracker-state` | Ranked Tracker |

## Settings and persistence

`AppSettings` is the single persisted configuration. Serde defaults make older settings files gain the new sections without losing existing values. `SettingsPatch` mirrors every new section so the UI sends narrow transactional updates.

The frontend and backend use `external_2` as the canonical serialized value for both `combat_logic_mode` and `esp.layout`. Rust also accepts the earlier `external2` spelling when loading old settings, then writes the canonical spelling on the next save.

The backend clones the current settings, applies and validates the complete patch, and only replaces the current value after all sections succeed. This prevents a valid FastFlag toggle from being committed when a later player-mod or webhook field in the same patch is invalid.

Important validation rules:

- Manual Spam accepts 1 through 1,000 CPS.
- reaction delays accept 0 through 2,000 ms in the backend;
- player-mod values must be finite and inside their explicit UI-safe ranges;
- ranked webhooks must be empty or an HTTPS URL no longer than 2,048 characters;
- Ability ESP keybind may be unbound with value zero;
- all colors are normalized to uppercase `#RRGGBB`.

## Combat ownership

One arbiter owns native combat input. Its priority is:

```text
Manual Spam
Ability Triggerbot
Triggerbot
Auto Parry
Auto Spam
```

An inactive or ineligible higher-priority feature does not block a ready lower-priority feature. Input is still gated by exact target identity, a consistent snapshot, a live local character, Roblox foreground ownership, and a closed A7OMIC menu.

The arbiter keeps a 100 ms input failure backoff and explicit release handling. A successful `SendInput` call is telemetry for local dispatch only; it is not represented as server acceptance.

## External 2 Auto Spam

The External 2 mode selects `SourceSpamState`. Modern remains the default and keeps the existing predictive clash path.

The recovered counter scans `Workspace/Balls`, `Workspace/TrainingBalls`, and `Workspace/Training Balls`. It stores the ordered ball address list from the previous sample. When the list changes, the counter resets. Each new `RealBall` already targeting the local player increments it. Every 500 ms the counter decays by one without becoming negative.

Eligibility is evaluated in this order:

1. reject an active singularity guard;
2. require a live local character;
3. require a `RealBall` marked as a real ball;
4. require the exact local target;
5. reject a pulsed ball;
6. require a consistent snapshot;
7. require finite speed, ball distance, and nearest-player distance;
8. reject only when both distances exceed `max_spam_distance`;
9. calculate the recovered dynamic distance;
10. require the counter to be at least the integer truncation of `spam_threshold`.

Speed uses the validated command or `zoomies` magnitude first. The combined reported speed, stable estimator, and derived estimator are deterministic fallbacks in that order; a larger stale estimator cannot override a valid command speed.

The distance calculation is:

```text
ping_scale      = clamp(ping_ms / 10, 1, 16)
dynamic         = min(speed / min_speed_divisor, min_spam_distance)
dynamic         = dynamic + ping_scale

if nearest_player_distance > dynamic or ball_distance > dynamic:
    dynamic = 0
else:
    speed_factor = min(speed / max_speed_divisor, 5)
    negative_dot = clamp(ball_dot, -1, 0)
    dynamic       = dynamic - (5 - speed_factor) * negative_dot
```

Telemetry exposes the current reason, counter, dynamic distance, and ping scale. The UI never needs to infer why input was withheld.

## Manual Spam

Manual Spam uses its own scheduler rather than the modern pulse-debt accumulator.

- activation sends one input immediately;
- the period is integer microseconds: `1,000,000 / max(CPS, 1)`;
- the cached CPS refreshes every 500 ms;
- a late runtime tick emits at most one pulse and schedules the next pulse from the current time;
- missed periods are not replayed as a catch-up burst;
- deactivation clears the cached timing state;
- failed or partial input contributes to dropped-pulse telemetry.

Keyboard and left-mouse parry types use the same shared dispatcher and complete down/up pairs.

## Triggerbots

Triggerbot and Ability Triggerbot use separate latches. Each latch handles one observed ball address until a new ball is seen. A configured reaction delay may be fixed or selected inside the configured random range.

`minimum_speed` only gates input when `no_click_on_spawn` is enabled. A slow initial sample is not permanently marked handled, so the same ball may become eligible after it accelerates.

Ability Triggerbot always dispatches keyboard virtual key `0x51` (`Q`). Its activation key only controls whether the feature is active; it does not replace Q as the in-game ability output.

## Ball Stats

The modern mode retains the existing descriptive strings and precision. External 2 mode uses the recovered presentation contract:

```text
Targeting: Yes | No
Ball Speed: <integer> | N/A
Peak Speed: <integer> | 0
Ball Distance: <integer> | N/A
Ball Dot: <four decimals> | N/A
Ball Curved: Yes | No | N/A
```

The overlay remains top-left, GPU-rendered, and part of the existing Streamproof path.

## Ability ESP

`player_cache` now records both an equipped ability attribute and the first equipped Character `Tool`. The default Combined layout preserves A7OMIC's existing single centered line.

External 2 layout draws independent centered lines above the character:

- 15 px text;
- 15 px vertical spacing;
- a 5 px gap above the anchor;
- four one-pixel black outline copies plus the colored foreground copy;
- ability resolution order: equipped ability attribute, equipped tool name, `[DEAD]`.

Names, Ability ESP, and distance remain independent toggles and colors.

## Player modifications

Player modifications use current generated offsets and a separate `ProcessWrite` capability. Process attachment requires only a read/query handle; a second write/operation handle is requested independently and may be absent. Denied write access therefore does not break read-only combat, ESP, Ball Stats, or ranked tracking. Player Mods instead report `write access unavailable` and keep every `*_applied` field false. The module resolves the local Character, Humanoid, root Primitive, and current Camera only when a modification is enabled or a previous value needs restoration.

### Walkspeed

The configured value is rounded and written to both Humanoid Walkspeed fields. Disabling restores both to 32.

### Jump power

The configured value is rounded before write. Disabling restores 50.

### Camera FOV

The configured degree value is rounded, converted to radians, and written to the Camera. Disabling restores 70 degrees in radians.

### Noclip

Every discovered Character part records its original Primitive flags before `CanCollide` is cleared. Disabling, rescan, eject, and shutdown restore the exact captured byte for every recorded part. A failed restoration keeps that address and original byte pending so a later background tick or shutdown path can retry instead of silently forgetting it.

### Fly

WASD uses the current camera basis. Space adds world-up and Shift adds world-down. A nonzero direction is normalized and multiplied by fly speed. With no movement key, the recovered idle velocity is `(0, 2.6, 0)`.

### Spinbot

The initial root rotation and start time are captured on the enable edge. Each update rotates that initial basis by `elapsed_seconds * spinbot_speed` while leaving position storage untouched. Disabling clears the cached basis.

Every `*_applied` telemetry field is true only when its required process write succeeds. A setting being enabled is not treated as proof of application. Disable edges remain pending until restoration succeeds, and background restore telemetry reports either `restored` or `restore_error` with its write count and error text.

## FastFlags

Ten recovered JSON files are bundled under `src-tauri/assets/fastflags` and included as Tauri resources:

1. FPS Boost
2. Gray Sky
3. Force Region
4. Lag Ball
5. Disable Shadows
6. Hide GUI
7. Ping Boost
8. Low Quality
9. Display Roblox FPS
10. FPS + Ping Boost Streamable

The exact lifecycle is preserved:

- enable edge: apply that preset;
- disable edge: restore originals, then reapply every remaining enabled preset;
- no edge for five seconds: periodically reapply enabled presets;
- rescan, eject, and shutdown: restore applied presets.

`src-tauri/offsets/__fastflags.json` contains the exact-version FastFlag metadata used by the build. `build.rs` rejects a FastFlag dump whose client version differs from the main offset dump and generates a sorted direct-RVA table. The current dump contains 14,341 flags and resolves 127 of the 128 distinct values referenced by the recovered presets. `DisablePostFx` is no longer present; it is skipped while the remaining values in that preset are applied, matching the recovered executable's unknown-flag behavior.

`OffsetPort` fails closed unless the attached version matches, the process grants a separate write handle, every generated RVA stays inside the module, the live FastFlag list pointer is non-null, and two known core flags can be read. A write first captures the original four bytes, writes the boolean or integer value, and verifies the read-back. Restore writes every retained original and verifies each read-back before forgetting it. Unsupported targets still use `UnsupportedPort`, keep the switches locked, and never report an applied preset.

The current build passed the read-only live probes and exposed `live_supported = true` in the running UI. All ten switches remained off during that verification. Unit tests cover direct write/read-back/restore against fake memory, exact preset coverage, failure reporting, and the restore/reapply lifecycle.

`enabled` means persisted user intent. `applied` is separate tracked state set only after a successful port call. Failed writes retain the per-preset error.

## Ranked tracker

The recovered constants are:

```text
universe id       4777817887
ranked lobby      14915220621
ranked match      15264892126
stable samples    6
maximum samples   30
poll interval     500 ms
```

The classifier requires the Blade Ball universe, selected game zero, ready DataModel state, and a loaded game. Lobby entry captures display name and any verified Elo attribute. Match entry captures the starting Elo and begins roster sampling. Six consecutive equal player counts establish stability; after 30 match samples the stable roster event is emitted. Returning to lobby or leaving a match emits completion and calculates an Elo delta only when both verified values exist.

Elo lookup accepts numeric or string values from `RankedElo`, `Elo`, `RankedRating`, or `Rating`. If no verified attribute exists, the state reports `elo_status = unavailable`; it never invents a value.

Webhook delivery is disabled unless the tracker is enabled and a valid HTTPS URL is configured. Transition events enter a bounded queue with capacity 16. A dedicated blocking worker posts a Discord-compatible embed with three-second connect and five-second total timeouts. Worker startup and channel failures become tracker errors instead of crashing the runtime, and stale delivery results cannot overwrite the status of a newer queued job. The webhook URL is never included in emitted runtime state.

## Runtime cadence

The runtime uses these cadences while an attached session exists:

| Work | Cadence |
| --- | --- |
| combat evaluation | adaptive 1 ms or 5 ms path |
| ball telemetry event | 50 ms |
| combat telemetry event | state change or 100 ms |
| player modifications | 16 ms |
| player-mod telemetry | state change or 250 ms |
| FastFlag lifecycle | 100 ms |
| FastFlag telemetry | 500 ms |
| ranked tracker | 500 ms |
| player cache | 16 ms while recording, otherwise 50 ms |

Foreground and menu checks still gate combat input and active player-mod writes. Rescan, eject, runtime shutdown, and session replacement clear combat input and invoke available restoration paths.

## Frontend data flow

The React app owns the latest `AppSettings` snapshot. Each panel emits a narrow `settings_patch` through `update_settings`. Tauri persists the validated result and updates the shared runtime state. Runtime events then update status-only local state in panels; event payloads are not written back as settings.

New navigation sections are External 2 Logic, Ability Triggerbot, Player Mods, FastFlags, and Ranked Tracker. Existing Autoparry, Triggerbot, Auto Spam, Manual Spam, Ball Stats, ESP, Settings, Configs, Workspace Debug, and Design Playground remain available.

The FastFlags panel starts locked until runtime explicitly reports `live_supported = true`. The Ranked Tracker webhook input is a password field, validates HTTPS before patching, and describes its redaction behavior.

## Source map

Backend entry points:

- `src-tauri/src/settings.rs`: persisted settings, patch DTOs, validation;
- `src-tauri/src/platform/process.rs`: read and write process capabilities;
- `src-tauri/build.rs`: generated current offsets;
- `src-tauri/src/games/universal/engine/combat.rs`: arbiter, schedulers, reaction latches, telemetry;
- `src-tauri/src/games/universal/engine/combat/combat_math.rs`: recovered Auto Spam counter and distance logic;
- `src-tauri/src/runtime/session/player_cache.rs`: shared player and equipped-tool cache;
- `src-tauri/src/games/bladeball/ability_esp.rs`: Combined and External 2 labels;
- `src-tauri/src/games/esp.rs`: Streamproof overlay and Ball Stats formatting;
- `src-tauri/src/services/player_mods.rs`: write and restoration behavior;
- `src-tauri/src/services/fastflags.rs`: asset parsing, exact-version direct-RVA writes, read-back verification, rollback, and fail-closed fallback;
- retired ranked tracker implementation;
- `src-tauri/src/services/hub.rs`: per-session feature ownership and snapshots;
- `src-tauri/src/runtime/mod.rs`: focus gates, cadence, events, and shutdown restoration.

Frontend entry points:

- `v2_ui_beta/src/lib/__universal.ts`: settings and runtime DTOs;
- `v2_ui_beta/src/lib/__bridge.ts`: commands and event listeners;
- `v2_ui_beta/src/lib/__navigation.ts`: panel registration;
- `v2_ui_beta/src/landing/__app.tsx`: defaults, state merge, and panel composition;
- `v2_ui_beta/src/landing/__universal_combat.tsx`;
- `v2_ui_beta/src/landing/__universal_visuals.tsx`;
- `v2_ui_beta/src/landing/__violence_district.tsx`.

## Offline verification contract

The implementation is complete only when all of these pass without launching the Tauri application or attaching to Roblox:

```text
bun.cmd run test
bun.cmd run typecheck
bun.cmd run build
cargo fmt --all -- --check
cargo test --lib
cargo clippy --lib --all-targets -- -D warnings
cargo build --lib
```

Unit coverage includes settings migration and transactions, source distance parity, Manual Spam cadence, fixed Q output, Ability ESP fallback and outline layout, legacy Ball Stats formatting, typed process writes, player-mod math, FastFlag assets and rollback lifecycle, and ranked phase transitions.

## Live acceptance boundary

Offline success proves compilation, serialization, pure state machines, renderer command construction, and fake-memory port behavior. The read-only live pass additionally proves that the current executable identity matches the generated tables and that the FastFlag locator probes resolve on that build. It does not prove that Roblox accepted an input, that a memory write changed authoritative gameplay, or that a webhook endpoint accepted a payload.

A gameplay acceptance pass must still verify foreground ownership, restoration after actual writes on every exit path, overlay capture behavior, server-observed combat outcomes, FastFlag visual effects after enable/disable, and webhook delivery before any of those are described as live working.
