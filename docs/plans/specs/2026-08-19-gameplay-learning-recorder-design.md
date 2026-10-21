# Gameplay learning recorder

## Goal

Add a user-controlled local recorder that captures complete manual Roblox gameplay sessions and produces a learned reaction profile for Auto Parry, Humanizer, and Anti Ability behavior. Recording starts and stops only when requested by the user.

## Session control

- Add a Gameplay Recorder section to the Auto Parry page.
- Provide Start Recording and Stop Recording actions plus a configurable global hotkey that defaults to F8.
- Show recording state, elapsed time, event count, output size, and the verified Roblox process identity.
- Temporarily suppress Auto Parry, Auto Curve, and future Anti Ability actions during a learning session so the dataset contains manual user behavior. Restore their prior activation state when recording stops.
- Stop safely if the target process exits, its DataModel changes, or the application closes.

## Synchronized capture

Use one monotonic session clock for every stream:

- Record the exact verified Roblox window as H.264 video at up to 60 FPS, with a 30 FPS fallback when encoding cannot maintain real time.
- Sample the real ball, local character, and relevant world state without writing target memory.
- Record ball identity, target, position, velocity, speed, distance, approach dot, curve score, predicted intercept, and attack epoch.
- Record the local character position, velocity, alive state, and discoverable ability or cooldown state.
- Record characters under Workspace/Alive, including identity, position, velocity, look direction, distance from the local player, and relevant attributes or child-state changes.
- Record dynamic Workspace changes that may represent ability activation or effects. Ability detection must not rely on a single object name.
- Record allowlisted gameplay input transitions only while Roblox is foreground: movement, parry, ability keys, and mouse buttons. Do not record typed chat content or unrelated global keyboard input.
- Record ping, frame timing, focus state, and scan errors.

The recorder does not capture the microphone, clipboard, credentials, other application windows, or upload any session data.

## Ability evidence

Capture both explicit and behavioral ability evidence:

- Object, attribute, and effect changes associated with a character.
- Teleports, abrupt displacement, invisibility-like state changes, dashes, and acceleration spikes.
- Target transitions, nearby enemy geometry, and the user's response inputs.
- Video context for effects that cannot be reliably decoded from memory.

This supports Phantom and similar paid abilities without hardcoding the current session's object layout.

## Session files

Write each session under the application diagnostics directory:

```text
recordings/<session-id>/
  manifest.json
  gameplay.mp4
  telemetry.jsonl
  events.jsonl
  workspace_start.json
  workspace_end.json
  learned_profile.json
```

Flush telemetry and events incrementally so an interrupted session remains recoverable. Finalization writes duration, stream counts, dropped video frames, scan errors, and completion status to the manifest.

## Analysis

After Stop Recording, split the synchronized timeline into attack and threat episodes. Extract features at every user response:

- Ball speed, distance, direction, curve, predicted intercept, and ping.
- Nearest enemy distance, direction, velocity, and recent movement anomaly.
- Ability evidence, local target state, recent parry history, and input sequence.
- Reaction distance, reaction time, selected action, and observed outcome.

Classify standard parries, fast-ball reactions, preparries, panic parries, close-enemy threats, ability responses, repeated inputs, failed attempts, and successful redirects. Exclude corrupt samples and avoid treating every miss as intended behavior.

## Learned behavior

Build a transparent conditional profile rather than an opaque online model. Store robust distributions and quantiles for reaction distance and timing by context. The runtime may use the approved profile to:

- Scale parry distance with ball speed and ping.
- Preserve an emergency path for extreme-speed attacks.
- Randomize distance and reaction timing within the user's observed distributions.
- Reproduce panic or preparry behavior only in matching threat contexts.
- Time Anti Ability responses from observed ability evidence and nearby-enemy conditions.

Never update active behavior during the recorded session. Analyze after recording stops, expose the generated profile for review, and only then allow it to become active.

## Interfaces

Add native recorder state, session metadata, event DTOs, and learned-profile DTOs. Add Tauri commands for starting, stopping, querying, listing, and analyzing recordings. Emit a low-frequency recorder-state event for UI status; write high-frequency samples directly to the session files instead of sending them through React.

## Verification

- Unit-test session state transitions, exact target identity checks, automation suppression and restoration, monotonic timestamps, bounded queues, incremental flushing, target loss, and crash-safe manifests.
- Test ability evidence extraction, nearby-player calculations, input allowlisting, event classification, outcome filtering, and conditional profile fitting.
- Test Start/Stop controls, hotkey behavior, status updates, session listing, and error states.
- Verify a native manual session produces synchronized playable video, telemetry, events, Workspace snapshots, and a deterministic learned profile.
- Run Rust tests and linting, frontend tests and type checking, production web build, and native release build.

## Scope boundary

This phase records and learns manual behavior using read-only target memory. It does not inject into Roblox, write target memory, capture unrelated user input, upload recordings, or activate a learned profile without review.
