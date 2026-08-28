# User-Configurable Combat Settings

## Goal

Make every gameplay-facing combat value configurable by the user while preserving the runtime invariants that prevent invalid input, memory corruption, and accidental duplicate actions. Auto Parry, Auto Spam, Manual Spam, and Triggerbot must use persisted settings as their single source of truth.

The design follows the running reference application's per-feature layout: `Common`, `Settings`, and `Ability Detections`. It does not copy its branding or internal names.

## Scope

This work covers:

- Auto Parry activation, input, timing math, distance math, curve checks, dot protection, humanizer, recovery, and ability guards.
- Auto Spam activation, input, rate, distance windows, speed divisors, clash timing, and ability guards.
- Manual Spam activation, input, rate, pulse behavior, and timing.
- Triggerbot activation, input, reaction timing, speed requirements, and ability guards.
- Per-feature reset, presets, config persistence, config import/export, validation, telemetry, and tests.

This work does not change ESP, login, recorder controls, Auto Curve behavior beyond exposing its existing values, process attachment, or memory access architecture.

## Product Structure

Each combat feature keeps its own page and uses compact tabs inside the existing panel.

### Common

Contains controls needed during ordinary use:

- Enabled
- Keybind
- Activation mode
- Notification
- Parry type
- The feature's primary rate or timing control

### Settings

Contains the complete gameplay math for that feature. Controls show their real unit, accepted range, current value, and a short explanation of whether increasing the value makes the action earlier, later, wider, or faster.

### Ability Detections

Contains only guards relevant to that feature. Each guard retains its enabled state, keybind, activation mode, and notification setting.

Auto Parry may use a fourth `Curve` tab because its curve and dot controls form a distinct group and would overload the math page.

## Configurable Values

### Auto Parry

Common:

- Activation settings
- Keyboard or mouse input
- Shared Roblox parry key
- Base parry timing value
- Humanizer enabled and distance range

Settings:

- Base speed divisor
- Speed divisor multiplier
- Capped speed
- Minimum parry distance
- Maximum trigger distance
- Minimum required lead
- Fast-ball lead start speed
- Fast-ball lead base
- Lead added per speed unit
- Lag-ball lead bonus
- Stationary target distance
- Clash distance and speed thresholds
- Clash lead bonuses
- Re-entry distance hysteresis
- Unaccepted-input recovery delay
- Recovery deadline
- Recovery distance
- Recovery enabled

Curve:

- Dot Protection enabled
- Curve multiplier
- Randomized multiplier range
- Curve minimum speed
- Curve dot threshold
- Curve distance threshold
- Curve speed divisor
- Curve duration and warning windows
- Warping duration divisor
- Dot Protection minimum speed, dot threshold, and distance threshold
- Existing Auto Curve mode, camera sensitivity, yaw, pitch, and hotkey controls

Ability Detections:

- Existing Singularity, Dribble, Bounty, Aerodynamic Slash, Telekinesis, Freeze, Martyrdom, and Phantom controls

### Auto Spam

Common:

- Activation settings
- Keyboard or mouse input
- Target CPS
- Spam threshold

Settings:

- Minimum spam distance
- Maximum spam distance
- Minimum-distance speed divisor
- Maximum-distance speed divisor
- Ball window
- Nearby-player window
- Post-parry grace
- Contact-rescue grace
- Contact-rescue distance
- Clash confirmation speed
- Clash latch duration

Ability Detections:

- Existing Singularity, Dribble, and Pulse controls

### Manual Spam

Common:

- Activation settings
- Keyboard or mouse input
- Target CPS

Settings:

- Key hold duration for keyboard input

Manual Spam remains independent of ball targeting.

### Triggerbot

Common:

- Activation settings
- Keyboard or mouse input
- Reaction time
- Minimum speed
- No Click on Spawn
- Auto Parry override behavior

Settings:

- Randomized reaction time enabled
- Reaction time range
- Target transition debounce
- Snapshot consistency requirement
- No Double Click

Ability Detections:

- Existing Singularity and Dribble controls

## Locked Runtime Invariants

The following values are not exposed as user settings:

- Exact process, version, and DataModel validation
- Read-only target memory policy
- Local player alive check
- Exact target identity check
- Foreground-window and menu-focus gates
- Pointer, finite-value, and geometry validation
- Input release cleanup after focus loss, process loss, or shutdown
- Physical-generation lock that prevents repeated actions on one confirmed pass
- Maximum bounded allocation and traversal limits

These are correctness constraints, not gameplay preferences. Presets and imported configs cannot override them.

The input dispatcher also retains a fixed maximum of eight catch-up pulses per tick, one unaccepted-input recovery per physical pass, and a bounded input-error backoff. Users control target CPS and recovery timing, but cannot remove these process-level limits.

## Presets and Ownership

Every feature supports:

- `Default`: current verified defaults
- `Close`: later and closer timing without changing context gates
- `Clash`: faster re-entry and spam behavior for nearby-player exchanges
- `Custom`: automatically selected after any manual edit

Applying a preset updates only the selected feature. Existing saved values are never replaced during migration. A per-feature reset requires confirmation and restores only that feature.

The Rust `AppSettings` object is authoritative. React renders returned values and sends partial patches through the existing settings command. Successful patches are validated, persisted under the existing Fatomic settings file, and returned to the UI. Invalid patches change nothing.

## Validation

Each setting has a finite allowed range and cross-field rules. Examples:

- Minimum values cannot exceed corresponding maximum values.
- Distance and duration values cannot be negative unless the control explicitly represents a signed humanizer offset.
- CPS and batch settings must remain within the input dispatcher's bounded capacity.
- Recovery attempts remain bounded.
- A preset must pass the same validation as a manual patch.
- Imported configs ignore unknown fields, reject invalid known fields transactionally, and report the exact failing path.

Initial validation ranges are:

- Distance: `0..200` studs, except signed humanizer offsets which remain `-20..30` studs
- Time: `0..1000` ms
- Speed: `0..2000` studs/s
- Divisors: `0.1..50`
- Curve multipliers: `0.1..5`
- CPS: `50..1000`
- Recovery enabled: boolean; the process-level attempt limit remains one

## Telemetry

Combat telemetry includes the effective values used for each decision:

- Active preset
- Trigger distance and lead
- Speed divisor inputs
- Humanizer offset
- Clash and spam windows
- Requested and actual CPS
- Recovery attempt and reason
- Exact action owner and input result

Telemetry reports settings at the existing UI emission rate. The hot loop uses a validated immutable snapshot and does not build setting labels or allocate UI strings.

## Migration

New fields use serde defaults. Existing users keep every saved value already present in their config. Missing values receive the verified defaults. Renamed fields receive explicit migration aliases when needed. Loading an old config, editing one value, and saving it must not remove unrelated settings.

## Testing and Acceptance

Backend tests cover:

- Defaults, migration, partial patches, transactional validation, presets, and import/export
- Every setting reaching the decision or dispatch calculation it controls
- Cross-field validation and non-finite rejection
- Locked invariants remaining unaffected by config input
- One physical action per pass unless a configured, bounded recovery is physically justified
- Requested and actual CPS behavior under fake time

Frontend tests cover:

- Common, Settings, Curve, and Ability Detections tab content
- Every control emitting the correct settings patch
- Values refreshing from authoritative backend state
- Per-feature presets and reset behavior
- Invalid patch notices without optimistic UI drift

Acceptance requires:

- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --release`
- `bun run test`
- `bun run typecheck`
- `bun run build`
- Live verification that changing one gameplay value changes the matching telemetry field while focus, death, target, and duplicate-action gates remain enforced

## Reference Binary Finding

The running reference application confirmed the per-feature `Common`, `Ability Detections`, and `Settings` organization. Static inspection of `Roblox_External (2).exe` found standard MSVC sections, an ordinary import table, and plaintext combat configuration keys. The executable is not wholly encrypted or wholly packed. A high-entropy data section and Windows cryptography imports indicate that selected resources, authentication data, or payload data may be encrypted or compressed; this design does not depend on or copy those internals.
