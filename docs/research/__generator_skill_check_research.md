# Generator Skill Check Research

## Scope

This note investigates the live Violence District hierarchy `SkillCheckPromptGui > Check > Goal/Line`, the current external observer, and focused-window keyboard delivery. It does not treat a successful Windows input dispatch as proof that the game accepted the skill check.

The public Violence District page identifies the experience as alpha and explicitly warns that it changes. No public first-party game source or asset definition was found that documents what angular interval counts as a successful generator skill check. Therefore, the semantic meaning of `Goal.Rotation` must be measured from the current live client instead of guessed from the instance name. [Violence District on Roblox](https://www.roblox.com/games/93978595733734/Violence-District)

## Primary-source facts

### Roblox GUI rotation

`GuiObject.Rotation` is the number of degrees applied to the entire GUI object, and Roblox rotates the object around its center rather than its `AnchorPoint`. It does not describe a hit-zone width or say whether an image's visual marker is centered on the object's zero-degree axis. [Roblox `GuiObject.Rotation`](https://create.roblox.com/docs/reference/engine/classes/GuiObject/Rotation)

`GuiBase2d.AbsoluteRotation` is currently documented as the structured `Rotation2D` type, not a scalar `number`. The current observer's fallback reads that field as `f32`, so that fallback is not a documented-safe substitute for `GuiObject.Rotation`. [`read_rotation`](../../apps/desktop/src/games/violence_district/__generator_skill_check_observer.rs#L184-L193), [Roblox `GuiBase2d.AbsoluteRotation`](https://create.roblox.com/docs/reference/engine/classes/GuiBase2d#AbsoluteRotation)

The live read-only explorer snapshot on 2026-09-01 showed both of these complete candidates under the local `PlayerGui` at the same time:

```text
SkillCheckPromptGui > Check > Goal, Line, Space
SkillCheckPromptGui-con > Check > Goal, Line, Space
```

Across inactive snapshots, both `ScreenGui.Enabled` values changed between false and true as the client state respawned, while both `Check.Visible` values remained false. The `Goal` and `Line` objects were `ImageLabel` instances with equal absolute position and size, and all four inactive rotations were `0`. This confirms that `ScreenGui.Enabled` alone is not a QTE start signal and `0 == 0` is an initialization state, not evidence of a valid hit.

The current mapping always selects `SkillCheckPromptGui` whenever it exists and only considers `SkillCheckPromptGui-con` when the first instance is absent. It does not choose the candidate that is actually enabled and visible. [`find_mapping`](../../apps/desktop/src/games/violence_district/__generator_skill_check_observer.rs#L151-L173)

### Roblox frame and input timing

Roblox exposes GUI and script work through a frame-by-frame scheduler. `PreRender` and `RenderStepped` are client render-frame events, while normal script work commonly runs at `Heartbeat`. An external process can sample between those phases, so two process reads do not establish the exact frame on which the game's input listener will evaluate the needle. [Roblox `RunService`](https://create.roblox.com/docs/reference/engine/classes/RunService), [Roblox task scheduler](https://create.roblox.com/docs/performance-optimization/microprofiler/task-scheduler)

Roblox keyboard handling commonly begins at `UserInputService.InputBegan`, which only fires while the client window is focused. The public API does not promise that a Windows input inserted at time `t` is evaluated against the GUI state observed by another process at the same time `t`. [Roblox `UserInputService`](https://create.roblox.com/docs/reference/engine/classes/UserInputService), [Roblox mouse and keyboard input](https://create.roblox.com/docs/input/mouse-and-keyboard)

### Windows input delivery

`SendInput` serially inserts events into the system keyboard or mouse input stream. Its return value is only the count successfully inserted; Microsoft does not define it as target-game processing or gameplay acceptance. Keyboard messages then move through system and target-thread queues before the focused application processes them. [Microsoft `SendInput`](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendinput), [Microsoft keyboard input overview](https://learn.microsoft.com/windows/win32/inputdev/about-keyboard-input)

The repository correctly sends a physical scan-code key-down and schedules key-up separately, after checking foreground ownership. [`keyboard_input`](../../apps/desktop/src/platform/input/output/keyboard.rs#L31-L53), [`dispatch_timed_key`](../../apps/desktop/src/platform/input/output/pulse.rs#L31-L90) The generator runtime uses Space and a 15 ms hold. [`__generator_skill_check_runtime.rs`](../../apps/desktop/src/games/violence_district/__generator_skill_check_runtime.rs#L12-L14) Neither the Windows documentation nor Roblox documentation justifies a universal 8 ms early press.

## Why the current logic can fire early

The current engine intentionally predicts the line 8 ms into the future. It fires now when the predicted angle enters or crosses a 2.5-degree center window, even when the observed line has not reached that window. [`GeneratorSkillCheckEngine::update`](../../apps/desktop/src/games/violence_district/__generator_skill_check.rs#L65-L108), [`predict_delta`](../../apps/desktop/src/games/violence_district/__generator_skill_check.rs#L122-L142)

This is a deterministic explanation for "Space happens before the needle passes":

```text
observed delta       6 degrees before Goal
estimated movement   6 degrees per 8 ms
predicted delta      0 degrees
decision             Fire now
```

The 14-degree crossing window makes this more permissive: a sign change between the observed and predicted delta is accepted even though the sign change has not yet been observed on screen. [`crossed_center`](../../apps/desktop/src/games/violence_district/__generator_skill_check.rs#L144-L149)

The startup arm prevents the exact inactive `0/0` frame from firing, but it can arm solely because the first active sample is separated from the goal. It does not require a stable animation direction or two observed motion samples. [`GeneratorSkillCheckEngine::update`](../../apps/desktop/src/games/violence_district/__generator_skill_check.rs#L87-L97)

## Why rotation equality can miss

1. `Goal.Rotation` rotates an `ImageLabel`; it does not expose the angular width of the visible success region. A fixed `2.5` degree tolerance is unverified.
2. The visual zero-axis may differ between the `Goal` and `Line` image assets. Equality is correct only if both assets encode their marker on the same local axis.
3. The observer can remain mapped to the inactive standard prompt while `SkillCheckPromptGui-con` is the active candidate.
4. The observer timestamps the sample before reading `Line` and `Goal`, so its age and velocity calculation exclude the read duration. [`GeneratorSkillCheckObserver`](../../apps/desktop/src/games/violence_district/__generator_skill_check_observer.rs#L65-L113)
5. Two-sample constant-speed prediction is not authoritative for a GUI tween that can accelerate, decelerate, skip a sampled render state, or restart.
6. Angle wrapping itself is handled correctly by the current `rem_euclid(360)` delta, but the crossing decision still needs the observed travel direction and the correct target interval.

## Actionable logic

The next implementation should use this fail-closed sequence:

1. Discover both prompt candidates and select the one for which `ScreenGui.Enabled && Check.Visible` is currently true. If zero or multiple candidates are active, do not press.
2. On the active rising edge, start a new generation and clear all motion history. Never treat the initial `Goal == Line`, including `0 == 0`, as a hit.
3. Arm only after at least two fresh `Line.Rotation` samples show consistent nonzero movement for the same candidate and generation. Do not arm from separation alone.
4. Remove the unconditional 8 ms forward prediction from the fire decision. Prediction may remain telemetry, but it must not trigger before an observed entry or crossing.
5. Trigger from an observed target interval:
   - preferred: calibrated visual interval `wrap(line - goal - asset_axis_offset) in [zone_start, zone_end]`;
   - temporary narrow fallback: observed center crossing using previous and current unwrapped deltas, restricted to the measured travel direction and a small maximum crossing span.
6. Record the timestamp after the `Goal` and `Line` reads. Reject stale, reversed, duplicate, or implausibly large motion samples.
7. Commit the generation only after the Space key-down was inserted, while reporting that as `submitted`, not accepted.

Do not choose `zone_start`, `zone_end`, `asset_axis_offset`, or an input lead from constants alone. Capture at least one successful manual check and one failed manual check from the current game build with this latest-only trace:

```text
candidate, generation, active, goal_rotation, line_rotation,
wrapped_delta, sample_dt_us, direction, decision, send_receipt
```

If the goal's visual sector is baked into its image, retrieve the current content asset or measure its rendered angular bounds. Until that evidence exists, exact zone-boundary logic cannot truthfully be called 100% matched to Violence District.
