# 02 - State, observations, and the whole rally

[Back to index](README.md)

## 1. Separate the information layers

Maintain five distinct layers:

1. **Observation:** what was read, when, from which entity and source revision, including missing or conflicting fields.
2. **Rally:** the best supported sequence of actual exchanges and motion segments, with unresolved transitions retained as unresolved.
3. **Hypotheses:** possible recipients or future branches, with uncertainty. Hypotheses never overwrite observations.
4. **Threat:** a qualified local danger with contact and timing estimates.
5. **Action:** a revocable proposal and, after dispatch, a durable record of what may have been submitted.

Never encode all five as one `local_target` boolean or one incrementing `pass_generation`.

## 2. Identity contract

Use stable scalar keys on hot paths. Human-readable names are UI metadata, not identity. If the observation source exposes only names for a target, resolve them against the current roster generation; ambiguity produces an unresolved target.

| Key | Meaning | Changes when |
| --- | --- | --- |
| `session_epoch` | One attachment/authorized session | Attach identity changes, detach, or a new session is established |
| `round_epoch` | One supported round identity | Confirmed round change; unknown round state remains explicit |
| `ball_key` | Observed ball identity plus lifecycle generation | Ball replaced/despawned or address reused after invalidation |
| `player_key` | Player identity plus lifecycle generation | Roster entity replaced; respawn has a separate character epoch |
| `exchange_id` | Associated actual rally exchange | New return/hit/retarget event supported by new evidence |
| `motion_epoch` | Continuous model segment | Abrupt trajectory change, release, discontinuity, or teleport |
| `hypothesis_id` | A speculative branch | New or revised conditional prediction |
| `threat_id` | One local incoming threat | A distinct incoming event is established, not just re-observed |
| `ability_session` | One identified activation and lifecycle | New supported activation or explicit session reset |
| `policy_epoch` | Current effective config and control permission | Config change, focus change, disable, or user takeover |
| `action_id` | One action proposal/submission record | A new proposal is created |

A raw memory address alone is not a durable ball identity. An unchanged target label is not proof that no exchange occurred. A changed target label is not by itself proof of an extra physical bounce.

Focus loss increments `policy_epoch` and cancels permits, but does not clear the already-submitted primary ledger for a still-live threat. Clearing that ledger on focus regain could cause the same pass to fire twice.

## 3. Observation schema

The following is a logical schema, not a claim that all fields already exist:

```text
sample<t>:
    value: optional<t>
    sampled_at: monotonic_time
    source_time: optional<monotonic_interval>
    source_revision: optional<u64>
    quality: verified | inferred | conflicting | missing | unsupported
    lineage: source_family + sample_identity
    error: optional<read_error>

ball_observation:
    key: ball_key
    cohort: u64
    read_started_at, read_finished_at: monotonic_time
    position: sample<vec3>
    reported_velocity: sample<vec3>
    command_velocity: sample<vec3>
    target: sample<player_key>
    from: sample<player_key>
    real_ball: sample<bool>
    radius: sample<float>
    coherent: bool

world_observation:
    session_epoch, round_epoch
    ball: optional<ball_observation>
    players: bounded_array<player_observation>
    roster_revision, roster_sampled_at
    local_character_epoch
    focus, authorization, manual_controls
    abilities: bounded_array<effect_observation>
```

`sampled_at` is when the client read a value. It does not prove that the underlying replicated value was generated at that time. Copying cached data into a new DTO must not refresh its source age. If source revision/time is unavailable, record that fact and track observed changes separately.

A repeated position may mean stationary motion, duplicate replication, quantization, or an old observation. Do not derive new zero-velocity samples at the polling rate unless freshness is established independently. Do not increase confidence merely by rereading the same lineage.

### Coherent collection procedure

1. Read cached identity/epoch anchors and begin timestamp.
2. Read the required bounded field set and player cohort.
3. Re-read anchors that can reveal ball/character/target replacement, then end timestamp.
4. If anchors changed or required fields are invalid, discard the decision sample and publish an inconsistency reason. At most one bounded immediate retry is a proposed initial implementation policy; do not loop until success.
5. Publish an immutable snapshot. The reader must not mutate it after publication.

Reading anchors twice detects some torn observations but does not prove transactional atomicity of an external process. Preserve per-field lineage and the read-span uncertainty. Broad discovery and pointer recovery run outside the input hot path.

## 4. Global rally model

Store a bounded history of observed exchanges, not an exponentially expanding tree of complete future matches:

```text
exchange:
    id, ball_key, round_epoch
    sender: optional<player_key>
    recipient: optional<player_key>
    event_time: monotonic_interval
    incoming_motion_epoch, outgoing_motion_epoch
    evidence_ids: bounded_set
    status: candidate | associated | resolved | ambiguous
    related_local_threat: optional<threat_id>
```

Maintain one current exchange context per supported real ball. If the game mode has multiple real balls and the adapter cannot unambiguously identify and schedule them, expose `multi_ball_unsupported` and do not quietly pick a convenient one. A future multi-ball extension needs a shared action resource scheduler; tracking arrays alone is insufficient.

Global tracking must continue when local is not the target. Sample the whole relevant player cohort together, respecting the repository's no-round-robin motion contract. Distance may prioritize expensive conditional computations, but not omit players from the observation model.

### Event evidence

Use a validated event/revision identifier when available. Otherwise combine fresh target/from changes, motion discontinuity, physically supported departure/return, and ability phase evidence. Signals derived from the same snapshot are correlated and must not count as independent votes.

A target switch may occur without a physical bounce. An ability can reverse motion while a label lags. Represent both cases. Do not hard-code `new target = new hit` or `direction change = opponent hit`.

### Event association and deduplication

On new evidence, first ask whether it belongs to an existing candidate event:

- same ball and round;
- event-time intervals overlap after allowed source-lag uncertainty;
- sender/recipient fields do not contradict fresher evidence;
- motion segment and physical turn are compatible;
- existing action/outcome timing is causally possible.

Merge late labels into the existing event when compatible. Preserve the original event and threat IDs. When evidence conflicts, mark ambiguous and revoke affected speculative permits. Allocate a new exchange/threat ID only for an established distinct event.

If a hit identifier is unavailable and two rapid exchanges cannot be separated by the observations, report `exchange_unresolved`. Do not invent an exact count. A conservative hold in that case is an explicit coverage limitation, not proof of zero-loss behavior.

### Reset table

| Event | Preserve | Invalidate |
| --- | --- | --- |
| Cursor target changes | Rally, defensive roster, active local threat, submitted ledger | Optional attack/camera plan |
| Current recipient changes to another player | Ball identity, historical exchanges | Incompatible branch preparations and permits |
| Confirmed new bounce | Rally history, submission history | Old motion fit and old primary proposal |
| Late label for known bounce | Same exchange/threat IDs | Only stale hypothesis values |
| Freeze/hold confirmed | Ball identity, history, scoped ledger | Free-flight extrapolation |
| Release confirmed | Rally history and prior charge records | Hold prediction and charge permits |
| Focus loss | Submitted history for same threat | All unsent permits and optional motion |
| Round/ball replacement | Diagnostic history | Current lifecycle state and old permits |

## 5. Current-target belief versus next-recipient preparation

These are different outputs:

- `current_target_state`: confirmed local, confirmed other, unresolved, or stale/conflicting.
- `next_recipient_prior`: conditional distribution over possible recipients after the next event.

Fresh coherent observed target data is a hard constraint for normal target eligibility. Do not average it with an opponent tendency and conclude local is still likely enough. A target observation without validated freshness remains an observation with uncertainty, not hard truth.

### Preparation horizon

Use only a single next-exchange horizon initially. For each currently eligible player, compute a cheap conditional return estimate; retain a bounded number of expensive branches. Always preserve a local branch and an unknown/other bucket. Do not renormalize away omitted players and make local probability rise merely because computation was pruned.

The budget is `O(n)` cheap recipient evaluation plus `O(k*m)` detailed trajectory work, where `n` is the roster size, `k` the retained branch count, and `m` bounded trajectory subdivisions. No recursive full-rally search or neural model is required for version one.

A preparation contains:

```text
preparation:
    hypothesis_id
    parent_exchange_id
    assumed_sender, assumed_recipient
    assumed_model_and_bounds
    estimated_arrival_interval
    computed_at, expires_at
    input_side_effects: none
```

Opponent response time and outgoing speed are unknown until observed. A conditional arrival interval may therefore be broad or unbounded. That is acceptable: preparation can still cache geometry and candidate context without claiming an exact future impact time.

## 6. Threat state machine

```text
watching -> prepared -> qualifying -> armed -> submitted -> observing
                    \-> watching      \-> cancelled
observing -> resolved
observing -> unresolved
resolved -> watching or a distinct new threat
```

- `watching`: global tracking; no local actionable threat.
- `prepared`: speculative local branch exists; no input permit.
- `qualifying`: new evidence may establish a local incoming event.
- `armed`: target, action semantics, geometry, and timing requirements are satisfied; a revocable proposal exists.
- `submitted`: the platform may have inserted relevant input; the ledger prevents automatic duplication.
- `observing`: outcomes and new exchanges are being associated.
- `resolved`: a supported outcome is observed and attributed with stated confidence.
- `unresolved`: submission/outcome or exchange identity cannot be established. This is not an automatic retry state.

Do not introduce artificial dwell times between states. One fresh observation can move through preparation and qualification if it contains sufficient validated evidence. Hysteresis is for noisy evidence, not a mandatory wait that causes late action.

## 7. Essential scenarios

### Local has not touched the rally

`a -> b -> c -> local`: keep all exchanges; qualify `c -> local` without requiring `from == local` in the previous pass or a selected opponent. There is no dependence on a prior local action.

### Opponent selects somebody else

`local -> a`, then `a -> b`: cancel the conditional `a -> local` preparation. No primary token was consumed, so no recovery is necessary.

### A close pass aimed elsewhere

The path comes near local but a fresh coherent label names b. Keep the geometric near-pass event for diagnostics, but normal local parry is vetoed. Geometry is not target eligibility.

### Delayed local target label

A possible return is observed before a trustworthy target revision. Strict mode stays uncommitted; calibrated experimental inference may qualify only under the separate policy in chapter 04. If a later label confirms the same already-submitted event, merge it; do not create a second threat.

### Two rapid returns with unchanged label

Use distinct supported motion/event evidence to identify the second exchange. Do not suppress it because the label did not toggle. Equally, do not infer a second return from mere position jitter.

## 8. Acceptance contract

The rally layer is correct when the same observation sequence produces identical event associations regardless of cursor selection, renderer FPS, UI visibility, or input owner; when late labels do not duplicate event IDs; and when unsupported ambiguity is visible rather than silently resolved in favor of a shot.
