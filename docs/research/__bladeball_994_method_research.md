# Blade Ball 994 method recovery

## Scope

This note records the static behavior recovered from the user-owned
`Roblox_External_UNIQUEID_994.exe`. The file was inspected as PE32+ data and
decompiled from the retained Ghidra project. It was never executed or uploaded.

The original input and the retained analysis copy both have SHA-256
`AD13DBAFEFB921AC52F40C1667C722FF96468221EDB1470B2A361F44E2DEB839` and a
file size of 15,343,616 bytes.

The newly supplied `Roblox_External (3).exe` was hashed again on 2026-09-09.
Its size and SHA-256 match this reference and the retained 217 analysis input
exactly. The new input was read as data, never launched. The retained Ghidra
project was opened read-only to recover the random engine at `0x14023F1D0`.

## Active timing changes after the follow-up request

The follow-up request prioritizes natural timing, aggressive returns, and
predictive parry over exact reproduction of the executable. The active core
therefore deliberately differs from the reconstruction baseline below:

- Randomized timing selects one multiplier per physical ball pass. Additional
  scans and dispatch rechecks keep that choice; changing the configured bounds
  or observing a new physical return permits a new choice.
- A committed ball rearms after two distinct outward position samples followed
  by an inward sample. Position change and velocity direction must agree.
  Target changes alone and the old one-second timer cannot repeat the input.
  The reader now observes non-local real balls for this motion history, while
  keeping them out of the local input candidate list.
- Predictive parry uses two observed inward segments and the remaining time
  until the next observed motion step. It requires a direct approach, caps
  closing speed by current radial velocity, and refuses intervals longer than
  travel through the ordinary trigger window. It does not add another ping
  allowance to the existing distance formula.
- Dispatch rechecks can cancel prediction for changed motion, expired sample
  timing, or any existing ability/identity/input gate. They do not replace the
  sampled motion interval with the time between host rechecks.
- Outbound motion is rejected. A zero-speed ball needs the explicit stationary
  protection option. A failed generation or unavailable ability cache drops
  prediction history while retaining already-committed input state. A changed
  local character resets the pass state so a respawn can act again.
- Decision receipts expose `preparry`, `closing_speed`, and
  `sample_interval_ms` alongside the existing distance and input receipts.

No artificial reaction sleeps, intentional misses, automatic post-kill clicks,
or new spam path were added. This is bounded linear anticipation of the
existing trigger window, not a learned player model or a verified server
parry deadline. The base distance/curve formula and existing Auto Curve wait
remain inherited from the reconstruction.

Three deterministic core tests first failed on changing timing choices, a
150 ms physical return, and a next-step window crossing. The implementation
then passed these scenarios and additional checks for target flicker, a single
outward sample, stale prediction, non-local targets, long gaps, changed
direction at dispatch recheck, and preservation of committed input during a
signal outage. These are synthetic source regressions, not a reproduction of
the user's live misses.

Native verification remains deferred. A live trace must still establish
whether outgoing and returning motion is sampled densely enough, measure the
extra real-ball reads, verify server acceptance, and compare missed/early
parries during slow approaches, curves, close rallies, and changing ping.
Missing physical return proof intentionally leaves a committed ball latched.
The final source receipt is retained in
[`timing_validation.json`](../../work/bladeball_reference_3/timing_validation.json).

Final timing validation:

- The final core and MT19937 source pass all 20 deterministic tests through
  `python work/bladeball_reference_3/check_core.py`. The harness extracts both
  modules unchanged and retains the actual `Vec3::distance` body. Serialization
  derives and OS entropy acquisition are outside this harness; entropy calls
  fail explicitly, while the random tests supply deterministic seeds.
- Frontend typecheck, six focused settings tests, and production build pass.
  The build retains the existing large-chunk warning.
- The final full Blade Ball suite passes all 68 tests, including the
  character-reset regression. `cargo check --lib` passes with existing
  repository warnings. A transient test import error in concurrent world-depth
  work was resolved before this final rerun; that source was not edited here.
- Scoped whitespace checks pass. Native/dev mode and live gameplay remain
  untested as requested.

### Reconstruction baseline

- `FUN_140269630` seeds a persistent MT19937 stream from `std::_Random_device`.
  The multiplier uses the upper 24 bits of each output multiplied by `2^-24`,
  then `(maximum - minimum)`, then adds the minimum. The host's fixed-seed
  xorshift and inclusive unit endpoint have been replaced. Tracking resets
  retain the stream. Each selected multiplier is retained through dispatch
  revalidation rather than resampled by the host's additional checks.
- `FUN_14026A320` owns a separate MT19937 stream for random camera coordinates.
  Its integer distribution uses the high half of a product with rejection of
  low products below the remainder threshold. The host now uses that mapping
  for `[-2000, 2000]` and `[-500, 500]` instead of a modulo mapping.
- `FUN_140263260` clamps the direction delta to `[-1, 1]`. Without the clamp,
  the host could incorrectly hold a directly approaching ball whose delta
  reached `2`. Its elapsed comparisons truncate to complete milliseconds
  before converting to floating-point seconds; the host now does the same.
- `FUN_14026B8F0` does not add an outbound-dot or epsilon-speed rejection before
  its recovered curve, distance, target and latch gates. Those host-only
  rejections have been removed. Finite observations, exact local target,
  `realBall`, container identity, and dispatch revalidation remain required.
- `FUN_140269EE0` consumes `autoparry_aerodynamic_slash_detection`. The host now
  exposes and persists this switch instead of locking it on in the UI. The
  default remains enabled for existing profiles. Scan and dispatch rechecks
  honor the switch, including the recovered per-ball protection release.
  Its elapsed detector time also uses the reference's whole-millisecond
  conversion.
- A failed aerodynamic refresh now clears the cached result immediately.
  Subsequent reads during the cache window remain unavailable instead of
  reusing an earlier clear signal. Failed or non-finite `TornadoTime` reads
  remain unavailable; a genuinely missing or zero attribute retains the
  recovered one-second fallback. This is an explicit host read-integrity
  safeguard, not a claim about the legacy process's error handling.

These baseline changes preserve the recovered response timing and random distributions.
They do not establish subjective human likeness, live reliability, or exact
visual parity. Dribble/Bounty gameplay consumers remain unresolved as described
below. Native/dev-mode verification is deferred at the user's request.

Current supporting artifacts are retained in
[`work/bladeball_reference_3`](../../work/bladeball_reference_3).

### Validation for the reconstruction baseline

- `cargo test --lib bladeball -- --test-threads=1`: 61 passed.
- `cargo test --lib applies_blade_ball_combat_and_ability_esp_atomically -- --test-threads=1`:
  one additional settings integration test passed.
- Frontend `bun.cmd run typecheck`: passed.
- Frontend Blade Ball and settings-store tests: two files, six tests passed.
- Frontend `bun.cmd run build`: passed with the existing large-chunk warning.
- Scoped Git whitespace check passed; the consolidated untracked Blade Ball
  owner was checked separately for trailing whitespace.

The MT19937 rollover vectors were checked against Python's independent
standard-library MT19937 implementation initialized with the recovered seed
expansion. The multiplier test pins its exact binary32 output bits. Other
focused regressions cover the dot clamp, millisecond boundaries, stream
continuity, aerodynamic disable/release, stale-cache failures, persisted
defaults, JSON roundtrip, and atomic rejection.

No reference executable or application dev mode was launched. No Roblox
inputs or native gameplay tests were performed. These are source/build/unit
test results, not live acceptance. The source hashes and command results are
recorded in [`validation.json`](../../work/bladeball_reference_3/validation.json).

Static equivalence does not establish native input delivery or gameplay
acceptance. Those claims require the configured application and an attached
Blade Ball session.

## Recovered behavior

### Manual Spam

`FUN_14026DC80` truncates the configured CPS to an integer, divides
`1_000_000` by that value, and truncates the microsecond interval. The recovered
UI range is 20 through 1000 CPS. Its worker uses Windows priority value `0x0f`,
which is `THREAD_PRIORITY_TIME_CRITICAL`, and refreshes its configured interval
on the recovered 500 ms boundary.

The host implementation is in
[`auto_parry.services.rs`](../../apps/desktop/src/games/bladeball/auto_parry.services.rs). It uses a
dedicated latest-command worker, the same interval formula, the recovered
priority, and complete F-key or left-mouse pulses through the shared input
owner.

Primary retained evidence:

- [`manual_interval.txt`](../../work/bb994_method/manual_interval.txt)
- [`manual_activation.txt`](../../work/bb994_method/manual_activation.txt)
- [`key_state_tick.txt`](../../work/bb994_method/key_state_tick.txt)

### Auto Spam counter

The reference compares the full ordered normal-ball child list with the prior
list. A changed list resets the counter. Newly observed locally targeted balls
increment it. At most one decrement is applied when 500 ms has elapsed, and the
decay timestamp is then replaced with the current time. The initial timestamp
is seeded by the reference CRT initializer rather than by the first combat
scan.

The host implementation is in
[`auto_parry.services.rs`](../../apps/desktop/src/games/bladeball/auto_parry.services.rs). Application
startup initializes the shared process clock before runtime construction so the
counter epoch is not first-use lazy.

Primary retained evidence:

- [`spam_counter.txt`](../../work/bb994_method/spam_counter.txt)
- [`counter_initializer.txt`](../../work/bb994_method/counter_initializer.txt)
- [`crt_initializers.txt`](../../work/bb994_method/crt_initializers.txt)

### Auto Spam dynamic distance

The exact helper at `FUN_140268480` computes:

```text
speed_distance = speed / min_distance_speed_divisor
speed_distance = min_distance if min_distance <= speed_distance else speed_distance
base = speed_distance + ping_adjustment

if peer_distance <= base and ball_distance <= base:
    speed_scale = speed / max_speed_divisor
    speed_scale = 5 if 5 <= speed_scale else speed_scale
    dot = -1 if dot <= -1 else 0 if 0 <= dot else dot
    result = base - (5 - speed_scale) * dot
else:
    result = 0
```

The ordered comparisons matter at the recovered zero-divisor endpoints. They
preserve the reference's unordered NaN fallthrough instead of applying Rust
`min` semantics. The ping adjustment is prepared by the caller before this
helper.

Primary retained evidence:

- [`dynamic_distance.c`](../../work/bb994_method/dynamic_distance.c)
- [`max_spam_distance_refs.txt`](../../work/bb994_method/max_spam_distance_refs.txt)

### Nearest Alive player

The selector reads direct children of `Workspace/Alive`, skips the exact local
player name, requires `HumanoidRootPart`, and retains the first minimum-distance
candidate. It reads `Pulsed` from the selected character. The retained
`COMISS`/`JBE` branch rejects unordered distance candidates, including NaN,
without discarding an earlier valid candidate.

The host implementation is in
[`auto_parry.services.rs`](../../apps/desktop/src/games/bladeball/auto_parry.services.rs) and is
consumed in the same completed reader generation as the selected ball.

Primary retained evidence:

- [`nearest_player.txt`](../../work/bb994_method/nearest_player.txt)
- [`max_spam_distance_refs.txt`](../../work/bb994_method/max_spam_distance_refs.txt)

### Triggerbot and Ability Triggerbot

The reference reaction helper at `0x14026C5D0` returns the truncated fixed
delay when randomization is disabled. When enabled, it orders the two bounds
and scales a `0..32767` random sample across that inclusive floating-point
range before truncation. The recovered UI range is 0 through 1000 ms. The
minimum-speed control range is 0 through 100.

Both trigger paths select the first locally targeted real ball from the normal
container before the training container. Ordinary Triggerbot sends the
configured F-key or mouse pulse. Ability Triggerbot sends a Q-key pulse. Each
path owns its latch and pending reaction delay. The shared singularity setting
is a final fail-closed gate.

Primary retained evidence:

- [`trigger_reaction.txt`](../../work/bb994_method/trigger_reaction.txt)
- [`trigger_selector.txt`](../../work/bb994_method/trigger_selector.txt)
- [`activation_state_range_refs.txt`](../../work/bb994_method/activation_state_range_refs.txt)

### Dribble and Bounty boundary

The retained constructor, configuration visitors, UI callbacks, complete
`FUN_1401CA7E0` body, boolean-value users, and direct xrefs prove configuration
labels and activation-state storage. They do not prove a gameplay reader,
remote signal, or decision consumer for Dribble or Bounty.

The contiguous activation-state range `0x140E72F00..0x140E72F60` was checked for
direct references. The four relevant activation values are written by the
shared activation/notification tick, with no recovered gameplay read. The
host therefore keeps these controls visibly unavailable and rejects unknown
detector patch fields instead of silently accepting a no-op setting.

Primary retained evidence:

- [`activation_state_range_refs.txt`](../../work/bb994_method/activation_state_range_refs.txt)
- [`remaining_1ca7e0.c`](../../work/bb994_method/remaining_1ca7e0.c)
- [`bool_value_users.txt`](../../work/bb994_method/bool_value_users.txt)
- [`config_jump_slots.md`](../../work/bb994_method/config_jump_slots.md)
- [`spam_dribble_widget_disasm.txt`](../../work/bb994_method/spam_dribble_widget_disasm.txt)
- [`trigger_dribble_widget_disasm.txt`](../../work/bb994_method/trigger_dribble_widget_disasm.txt)

## Acceptance boundary

The retained artifacts support source-level reconstruction only. Completion
still requires focused Rust and frontend gates, configured native application
startup, an eligible attached Blade Ball session, observed input/gameplay
effects, rollback and no-held-input checks, and the full-refresh cadence gate.
