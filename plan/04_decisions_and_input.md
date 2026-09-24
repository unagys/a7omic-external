# 04 - Decisions, arbitration, and input correctness

[Back to index](README.md)

This chapter is normative. Every existing automatic owner must pass through these rules, including triggerbot, kill pre-parry, normal spam, predictive return, and ability rescue. The platform writer remains the only place that submits input.

## 1. Preparation does not spend a parry

A speculative branch may precompute recipient geometry, a conditional local arrival envelope, and necessary adapter state. It must not:

- set an observed target to local;
- increment the actual exchange counter;
- consume a primary token;
- enqueue a key press;
- arm a camera turn automatically;
- claim a confirmed return.

Convert a preparation into a threat only using new, sufficiently qualified evidence. Throwing away a preparation must have no gameplay side effect.

## 2. Eligibility before urgency

Evaluate guards in this logical order. Implementations may combine checks efficiently, but semantics must remain identical:

| Gate | Required result |
| --- | --- |
| Authorization and session | Existing lease/process/session gates valid |
| Control | Feature enabled, local alive, intended game focused, user has not revoked control |
| Identity | Ball, character, round, and event associations still match |
| Observation | Required fields finite, coherent, sufficiently fresh for the relevant model |
| Target | Confirmed local or separately qualified experimental inference; never fresh coherent other |
| Ability | Required action permitted by current supported scoped effect phase |
| Resource | Input channel/readiness/cooldown semantics permit this action |
| Geometry/model | Supported contact/acceptance estimate exists |
| Timing | Current time belongs to the chosen adapter's feasible send set |
| Ledger | This threat/action token is not already submitted or uncertain |

Urgency cannot repair invalid identity, a wrong target, missing authorization, or a known blocked action. A minimum speed is not sufficient eligibility. A kill is not sufficient eligibility. A recent local parry is not sufficient eligibility for the next one.

## 3. Target policy

### Strict production baseline

- Fresh coherent target=local: permit threat evaluation, not immediate unconditional input.
- Fresh coherent target=other: hold primary local parry and cancel incompatible unsent proposals.
- Unresolved/stale target: continue global tracking and preparation, but do not spend a primary automatically on a probability guess.
- Known ambiguous identity: return a typed reason and reacquire.

This baseline is intentionally honest about incomplete observation. It is not claimed to handle every target-replication delay without losses.

### Experimental delayed-target inference

This policy is disabled until separately calibrated. It may qualify a threat before a trustworthy target update only when all of the following hold:

1. A fresh physical transition relevant to the current exchange has been observed; opponent tendencies alone are insufficient.
2. The available target label is demonstrably stale/conflicting under validated source semantics, not merely inconvenient.
3. A local-directed contact model fits and alternatives, including nearby collinear players and U, have been considered.
4. Confidence is calibrated on independent sessions with target ground truth, not a hand-labeled heuristic score.
5. The false-target action upper bound meets a predeclared product risk budget in the supported regime.
6. The action remains valid under the adapter's timing/resource rules and the common ledger.
7. No fresh coherent other-target evidence arrives at final revalidation.

Publish `inferred_local`, confidence provenance, and risk mode in telemetry. Do not rewrite `observed_ball_target`. If a later label confirms the already-handled exchange, associate it with the same threat ID.

If evidence cannot distinguish a return to local from a pass to another player, no algorithm in this plan pretends otherwise. Use a clear policy boundary, not invented certainty.

## 4. Action proposal contract

```text
proposal:
    action_id
    kind: primary_parry | ability_action | charge_press | optional_curve
    threat_id: optional<threat_id>
    ability_session: optional<ability_session>
    token: action_token
    source_owner: legacy_feature_id
    context: session + round + ball + character + exchange + policy_epoch
    evidence_revision
    required_capability_version
    send_interval: [earliest, latest]
    chosen_send_at
    expires_at
    input_channel
    expected_input_shape
    dependency: optional<prior_action_id>
    reason
```

A proposal holds no process locks or UI references. Its lifetime is bounded. It may be superseded by a fresher proposal for the same token without increasing the number of allowed submissions.

## 5. Shared action ledger

Key ordinary primary actions by `(session_epoch, round_epoch, ball_key, threat_id, primary)`. Use separate keys for `(ability_session, charge_step)` and explicitly supported compound actions. A new observation revision is not a new token.

States:

```text
available
reserved
cancelled_before_send
not_inserted
submitted
submission_unknown
outcome_supported
outcome_unresolved
```

- `available -> reserved`: arbitrator selects a candidate and assigns exclusive ownership.
- `reserved -> cancelled_before_send`: invalidation happens before platform submission; token can be reconsidered using fresh context.
- `reserved -> not_inserted`: the adapter proves no relevant event was inserted; bounded retry may be considered.
- `reserved -> submitted`: input was inserted and may affect the game; no duplicate automatic primary.
- `reserved -> submission_unknown`: process interruption/partial result/uncertain boundary means submission may have occurred; do not blindly retry.
- Submitted states later receive outcome evidence, without resetting the primary token.

Reservation and the final eligibility check are serialized by the single decision/input owner. The ledger must be changed at the real dispatch boundary, not merely when an intent loses arbitration. This corrects the conceptual problem of equating `suppressed` with `fired`.

Keep terminal records long enough to associate late labels and prevent refire on focus regain. Bound memory by lifecycle and an explicit retention policy; do not evict an unresolved active token just because an LRU cache fills.

## 6. Input receipt is not game acceptance

[Microsoft documents](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) that SendInput reports inserted input events and does not reset existing keyboard state. Check requested/inserted counts and preserve platform errors. Do not interpret that count as a server acknowledgement.

The logical receipt must include action/token identity, start/end monotonic timestamps, requested and inserted events, completion/partial status, and the resulting application-owned held-key state.

Separate:

- transport/submission observation;
- physical/gameplay response observation;
- inferred causal outcome and confidence.

Do not stamp success from a later cooldown alone or a generic bounce somebody else may have caused. Outcome evidence must be compatible with the ball/event/action timing and source scope.

## 7. Bounded retry semantics

A retry is considered only when the adapter establishes zero relevant insertion, the same threat remains valid, and the new time still lies in a feasible send window. Revalidate everything. Limit attempts per token and per session, and expose them.

If key-down may already have been inserted, do not resend a fresh down/up pair as a primary retry. First restore a consistent owned-input state as required by the adapter, then observe the outcome. Cleanup release is not a second primary action.

A pending acknowledgement timeout changes the outcome to unresolved; it does not prove rejection. Repeated primary presses during one unchanged ordinary threat are not a default recovery policy.

## 8. Arbitration

Select from currently valid proposals, not from an unconditional fixed list of enabled toggles.

1. Input cleanup and cancellation are processed first.
2. Explicit manual takeover revokes conflicting automation.
3. Required actions with supported semantics are selected by the earliest latest-send deadline and compatible resource constraints.
4. Valid ability charge actions run only within their scoped ability phase and approved cadence.
5. Optional curve/presentation actions run only if they cannot delay or invalidate required input.

Use deterministic tie-breaking, for example deadline, required-action rank, then action_id. Preserve explanatory owner labels for diagnostics, but do not allow a feature with a high historical priority to bypass an eligible imminent defense accidentally.

If two required actions cannot both be scheduled, record `resource_conflict` with both feasible windows. Select according to an explicit validated adapter policy; do not claim both were handled. A defensive ability plus a parry must be an explicitly supported compound plan with dependencies, not two independently racing owners.

## 9. Clash and repeated-input policy

Normal rapid returns are a sequence of distinct threats, each with its own token. Do not convert a nearby opponent or high speed into an unlimited primary spam license.

Separate three cases:

- ordinary return: one primary token;
- validated ability charge/repeated-input phase: scoped charge-step tokens;
- user-held manual repeat: explicit manual intent with normal focus/authorization/cleanup rules.

Measured requested CPS, inserted-event throughput, and game-observed useful action rate are different metrics. Increasing the first is not proof of improving the third.

On a pause or stall, discard elapsed repeat opportunities. Do not accumulate a debt and dump a catch-up burst after the ball or phase changed. A repeat scheduler may send at most the currently allowed bounded action and recompute from now.

## 10. Full decision loop

The following pseudocode defines ordering, not specific Rust APIs:

```text
on_snapshot_or_deadline(now):
    world = latest_snapshot()
    process_control_invalidations(world, now)
    clean_up_owned_input_if_needed()

    if not session_controls_valid(world):
        revoke_all_unsent_proposals()
        publish_reason()
        return

    quality = validate_observation(world, now)
    events = rally.associate(world, quality, now)
    abilities = effect_state.update(world, events, now)
    ledger.associate_outcomes(events, abilities, now)
    estimates = motion.update_distinct_samples(world, events, now)

    current_target = resolve_observed_target(world, quality)
    branches = prepare_next_exchange(world, events, estimates)
    threat = qualify_local_threat(current_target, estimates, events, abilities)

    proposals = []
    if threat exists:
        acceptance = adapter.acceptance_model(threat, abilities)
        interval = solve_feasible_send_set(threat, acceptance, latency, now)
        proposals += primary_proposal_if_eligible(threat, interval)

    proposals += supported_scoped_ability_proposals(abilities, world, now)
    proposals += explicit_manual_proposals(world, now)
    candidate = arbitrate(proposals, ledger, world, now)

    if candidate does not exist:
        publish_observation_and_decision()
        schedule_next_required_wake_without_stale_queue()
        return

    if now < candidate.chosen_send_at:
        replace_pending_proposal(candidate)
        schedule_revalidation_at_candidate_time()
        return

    current = read_bounded_final_context()
    permit = validate_candidate(candidate, current, now, ledger)
    if permit denied:
        cancel_before_send(candidate, permit.reason)
        return

    reserve_token(candidate)
    receipt = platform_submit(candidate, permit)
    ledger.record_submission(candidate, receipt)
    update_owned_input_state(receipt)
    publish_diagnostics_without_blocking()
```

All expensive work in this diagram must already use bounded cached snapshots or dedicated workers. The final bounded context read is not a full scene scan. Record the age between the last validation and actual submission; a user-space read cannot make the remote game transaction atomic. Minimize and measure that residual race rather than promising it does not exist.

## 11. Revalidation and cancellation

Immediately before submission validate session, round, ball key, local character, focus, authorization, policy epoch, ability phase, input state, target freshness, token status, and remaining timing feasibility. Use the current monotonic time, not the time at the start of a long tick.

Revocation replaces pending work; it does not append a cancellation behind a FIFO of old actions. A single latest proposal per token is sufficient. A new target or ability transition can revoke an imminent proposal before it is sent. Once the platform has inserted an event, record reality rather than pretending cancellation undid it.

## 12. Humanization boundaries

Primary correctness is shared by streamer and aggressive presets. Optional timing variation stays inside an established feasible interval, is sampled once per threat, and vanishes when little slack remains. Camera smoothing cannot postpone a required action.

Never deliberately miss, randomly disable a guard, add a universal reaction delay, or move a camera solely to disguise a wrong decision. Manual control changes take priority over optional presentation actions.

## 13. Required reason codes

Use enums internally and serialize stable lowercase strings. Initial codes:

```text
watching_other_target
prepared_local_branch
target_unresolved
target_stale
target_conflict
identity_changed
exchange_unresolved
motion_unavailable
model_out_of_domain
near_pass_other_target
ability_phase_unknown
ability_hold_confirmed
ability_reacquire
cooldown_unknown
cooldown_active
window_not_open
window_empty
deadline_missed
primary_already_submitted
submission_unknown
cancelled_context_changed
cancelled_manual_takeover
input_not_inserted
input_partial
input_submitted
outcome_supported
outcome_unresolved
resource_conflict
policy_revoked
```

An action record includes the rejecting gate and supporting evidence revision. Avoid inferring a cause later from the final string alone.
