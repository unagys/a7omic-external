# Adaptive Humanized Auto-Parry Design

## Objective

Make the external Blade Ball auto-parry fire earlier and feel less mechanical without returning to excessive early parries, duplicate inputs, or fixed speed-distance tables. The selected profile is balanced: normally fire 25-40 milliseconds before the last safe deadline, while allowing super-fast and clash passes to expand only as required by their real closing motion.

## Scope

This design changes only auto-parry prediction, timing, stationary-ball handling, telemetry, and replay coverage. It does not redesign the UI or change anti-ability, auto-curve, login, or Auto Spam behavior. Auto Spam remains a separate combat owner and may not preempt the first committed auto-parry action.

All target memory remains read-only. Native action delivery remains focused-window `SendInput`; no remote invocation, injection, or target memory write is introduced.

## Current Evidence

The current engine computes a latency-aware hard lead but adds only `max(1 + humanizer_offset, 0)` studs to the preferred trigger. With the saved `-2..2` range, that produces only 0-3 additional studs. A recent live action fired with a conservative TTI of about 92.17 ms against a required lead of about 92.56 ms, leaving less than one millisecond of timing slack. This explains why the behavior feels both deterministic and too close.

The supplied Lua source uses the correct Blade Ball identity signals:

- enumerate `Workspace/Balls` and require `realBall=true`;
- require exact equality between the ball target and the local player;
- scale a distance trigger with ball speed and ping;
- keep curve rejection and close-player spam as separate decisions;
- evaluate on Roblox `Heartbeat` and deliver the action internally.

Its main distance rule is equivalent to:

\[
D_{lua}=pingThreshold+\max(speed/speedDivisor, 9.5)
\]

The source is a behavioral reference, not a formula to copy. It trusts the internal `zoomies.VectorVelocity`, resets its one-parry flag on any target change, and invokes the game action internally. An external process has stale reads, cannot rely on target-change events as physical pass proof, and must include native input dispatch and server-acceptance delay. Copying those details would reintroduce raw-velocity early fires and target-flicker double parries.

## Architecture

The existing engine remains responsible for coherent reads, motion estimation, collision prediction, physical-pass state, and input delivery. A new pure timing policy is placed between prediction and the pass gate:

```text
coherent snapshot
  -> robust motion estimate
  -> linear/curved/swept TOI prediction
  -> timing policy
  -> physical-pass and context gates
  -> combat input arbiter
  -> InputReceipt and telemetry
```

The timing policy has no process reads, Windows calls, heap allocation, or mutable global settings. It accepts a compact `TimingContext` and returns a `TimingEnvelope`.

`TimingContext` contains:

- conservative time to impact;
- required hard lead;
- robust, latest, and high closing speed;
- positional acceleration and motion confidence;
- observation age and replication interval;
- command/derived velocity agreement;
- lag-ball and clash state;
- geometry radius;
- saved humanizer distance range and the generation-stable roll.

`TimingEnvelope` contains:

- required and preferred lead;
- context cushion;
- effective preferred extra distance;
- timing pressure;
- stationary-contact envelope;
- a fixed reason enum for telemetry and replay assertions.

The policy should live in a focused auto-parry timing module. The retired module entry remains the orchestrator, while `physics.rs` remains responsible for geometry and trajectory prediction. This prevents further timing constants from becoming entangled with pass state and input delivery.

## Adaptive Timing Model

### Hard deadline

The current latency model remains the safety boundary:

\[
L_{hard}=L_{scheduler}+L_{read}+L_{input}+L_{frame}+L_{server}+RTT/2+J_{ping}+A_{observation}
\]

The existing lag-ball and stale-observation caps remain in force. Dot Protection, curve confidence, and humanizer logic cannot suppress an eligible action once the hard deadline is reached.

### Context cushion

The preferred action is moved earlier by a smooth 25-40 ms context cushion:

\[
C_{context}=25ms+15ms\cdot P
\]

`P` is a clamped `0..1` pressure value built from normalized closing speed, recent positional acceleration, observation/replication age, command/derived mismatch, and active clash state. Smooth normalization is required; there are no discrete speed bands. A fresh, stable, ordinary pass stays near 25 ms. A true positional speed jump, unstable replication, or close clash moves toward 40 ms immediately.

Low confidence increases pressure. The engine must choose an earlier conservative action instead of waiting for a perfect estimate. Raw command velocity may increase pressure or conservative closing speed only after local-target positional inbound proof; it cannot independently create a distant fire.

### Distance humanizer

The existing Distance Variation remains measured in studs. One triangular value `h` is sampled when a physical generation first becomes valid local-target inbound. Its mode is zero when the configured range contains zero, otherwise the nearest range boundary. The value remains unchanged through repeated polls, target flicker, curve holds, and input deferral.

The preferred lead is:

\[
L_{preferred}=L_{hard}+C_{context}+\frac{h}{\max(c_{high},1)}
\]

The combined cushion is clamped to 18-45 ms. A negative configured offset may make an individual pass slightly closer, but never eliminate the balanced safety margin. A positive offset may make it earlier, but cannot create an unbounded distant trigger.

The approximate preferred spatial envelope exposed in telemetry is:

\[
D_{preferred}\approx R+c_{high}L_{preferred}
\]

Collision and TOI remain the actual decision. This distance is diagnostic only.

Humanizer disabled means the adaptive context cushion remains active but `h=0`. Humanizer enabled adds the generation-stable distance variation. Accuracy is still rolled exactly once per physical generation; accuracy 100 never creates an intentional miss. Saved accuracy and distance settings survive death, respawn, detach, and restart.

### Expected profile

- Ordinary inbound motion should gain roughly 6-14 studs of preferred distance over the hard envelope.
- Fast and clash motion should gain roughly 10-24 studs when the measured closing speed traverses that distance in the 25-40 ms cushion.
- Extreme speed is governed by the time cushion rather than an arbitrary distance cap. A cap that forces a late action is forbidden.
- A late first observation, current geometry intersection, or swept contact fires immediately and may have less than the preferred cushion; telemetry must identify that condition.

## Stationary and Lag-Ball Handling

Motion history is not a prerequisite for a near-body parry. When the exact local player is the target but no reliable TOI exists, the policy computes a stationary-contact envelope from the verified collider and ball geometry plus a bounded ping/replication margin:

\[
M_{stationary}=clamp(4+RTT/25+A_{observation}/20, 4, 10)\;studs
\]

An exact-target ball inside `R_geometry + M_stationary` is eligible even if its reported and derived velocities are zero. A stationary target at a larger distance remains tracking and does not fire merely because the target string matches.

If command velocity provides a lag-ball projection and positional history proves inbound motion, the normal command TOI path remains preferred. Repeated identical positions do not add zero-velocity samples or reset physical-pass evidence.

## Physical Pass and Clash Rules

The physical-pass state machine remains the sole duplicate-prevention authority:

```text
Searching -> Tracking -> Armed -> Committed -> OutboundProof -> Armed(next generation)
```

- Ball identity replacement starts a new tracked pass.
- Target change alone never starts a new generation.
- A full or partial `SendInput` receipt commits the generation.
- Rearm requires an actual distinct outbound segment with distance increase, followed by a direction-reversing inbound segment with distance decrease.
- Focus, menu, or temporary input blocking defers the action without consuming the generation.
- Death and respawn clear transient pass state but preserve saved settings.

Auto Spam remains separate. It may become combat owner only after the current local inbound pass has a committed auto-parry action and its own close-player/ball conditions are satisfied. This mirrors the useful separation in the Lua source without copying its internal 300-RPS remote loop.

## Data Flow and Telemetry

The hot loop reads one coherent ball/player snapshot. Derived motion, command evidence, geometry, and timing are calculated from that same snapshot. The timing result is passed to the existing pass and context gates, then to the combat input arbiter. The resulting receipt is attached directly to the same generation.

Recorder/debug telemetry is extended with:

- `context_cushion_ms`;
- `timing_pressure`;
- `preferred_extra_distance`;
- `stationary_fallback`;
- `timing_reason`.

These fields do not add a new Ball Stats panel. High-frequency telemetry remains internal; strings and DTOs are emitted at the existing bounded UI/recorder cadence.

## Performance and Failure Behavior

- Critical local-target or clash polling remains 2 ms; normal local-target polling remains 4 ms.
- Timing uses fixed-size values and the existing fixed motion history.
- No Workspace traversal, JSON construction, or telemetry string formatting occurs in the combat hot path.
- Invalid pointers, non-finite geometry, wrong target, inactive character, unfocused Roblox, open menu, process/version mismatch, or replaced DataModel fail closed.
- Stale motion beyond its allowed horizon cannot produce a distant action. Only the bounded exact-target stationary envelope remains available without reliable motion.
- Input failure handling remains one bounded retry in the same generation. There is no per-frame retry or global cooldown that blocks a confirmed rebound generation.

## Verification

### Unit and property tests

- Context pressure stays in `0..1`; cushion stays in 25-40 ms before humanizer adjustment.
- Combined preferred cushion stays in 18-45 ms.
- Distance variation is triangular, stable for one generation, and rerolled only for a proven next generation.
- Accuracy 100 never intentionally misses; lower accuracy rolls only once per generation.
- Target local-to-other-to-local without physical reversal does not rearm.
- Confirmed outbound-to-inbound reversal produces exactly one new generation.
- Stationary exact-target inside the near-body envelope fires; the same ball outside it does not.
- Raw velocity flicker cannot independently create an early fire.
- A real positional speed jump immediately raises pressure and contributes latest/fast TOI.
- Dot/curve hold cannot override preferred or hard timing once their deadlines are reached.

### Historical replay

Replay every available recording through the pure predictor and timing policy. The acceptance requirements are:

- zero duplicate action per physical generation;
- zero action in dead, wrong-target, unfocused, menu-open, or invalid-snapshot contexts;
- every eligible fatal inbound path produces `would_fire` before first swept contact;
- normal stable paths usually fire 25-40 ms before the hard deadline;
- any action with less cushion is explained by late observation, current contact, or swept contact;
- stationary and lag-ball recordings do not require a motion sample before a near-body action;
- raw reported velocity spikes do not produce unexplained distant parries.

### Build and runtime validation

Run:

- `cargo test`;
- `cargo clippy --all-targets -- -D warnings`;
- historical replay tests;
- `bun run typecheck`;
- `bun run build`;
- the Tauri release build.

Do not launch the development app during implementation. Live validation is a separate user-approved step. When approved, validate at least 100 local inbound generations, including 30 clash returns below 120 ms and 20 passes above 420 studs/s. Acceptance requires zero duplicate input, zero invalid-context input, no engine-attributable late event, and active hot-tick p99 below 1 ms.

## Non-Goals

- Ability-specific preparry or anti-ability logic.
- Auto-curve behavior.
- Login or UI redesign.
- Replacing Auto Spam with auto-parry rapid repeats.
- Internal remote calls, script injection, or memory writes.
- Automatic mutation of existing saved humanizer ranges.
