# 07 - Calibration, tests, and release evidence

[Back to index](README.md)

## 1. Keep three levels of evidence separate

1. **Pure mathematics and deterministic decision tests:** prove properties of the specified algorithms under their stated assumptions.
2. **Owned/authorized instrumented simulator:** supplies controlled target choices, action acceptance rules, input latency, and outcome ground truth. It tests closed-loop behavior under declared rules.
3. **Supported target/build evaluation:** establishes whether observation bindings and calibrated models match the actual authorized target and operating conditions.

A simulator with an invented 80 ms window is not evidence that Blade Ball has an 80 ms window. A private server subscription is not automatically access to the game's server implementation. If actual acceptance semantics cannot be measured or obtained through authorized instrumentation, mark that profile unvalidated rather than claiming the simulator established them.

This plan contains no measured live win rate. The standalone reference checks validate formulas only.

## 2. Baseline capture procedure

Before changing runtime behavior:

- record commit, effective config, adapter versions, game build, Windows version, hardware, display topology/refresh, and streaming workload;
- capture the current reader, decision, input, and outcome timeline using existing recorder facilities;
- reproduce the reported distant premature parry, repeated primary, rapid-return miss, third-player retarget, and SoF handoff cases where possible;
- annotate missing data explicitly instead of inferring an unobserved target choice;
- keep a frozen baseline corpus for comparisons and a separate held-out corpus not used to tune thresholds.

Use the same observation inputs for shadow comparisons. Keep actual manual/automatic input receipts in the trace; source data may be affected by those actions, so do not treat it as an action-independent future.

## 3. Fixture schema

A fixture has a header and ordered steps. Ground-truth labels are available to the test harness, not to the production decision function.

```text
header:
    schema_version
    scenario_id
    source: synthetic | authorized_capture
    baseline_commit
    model_parameters_with_units
    random_seed

step:
    monotonic_offset_us
    observations_visible_to_engine
    control_events
    input_adapter_result_if_called
    expected_public_decision_constraints
    hidden_test_labels
```

Examples of hidden labels are the true next recipient, authoritative hit ID, true effect phase, and whether the test server accepted an action. Do not leak them into feature extraction or use future labels during online inference.

A fixture is deterministic: no wall-clock sleeps, network calls, process reads, or unseeded randomness. Simulate timer deadlines and delayed target labels with a fake clock.

## 4. Calibration procedures

### 4.1 Observation identity and freshness

Use known entity replacement, respawn, target changes, and deliberately repeated/stale snapshots. Measure read span and the difference between source revision time and local observation time when a valid source time is available. Validate how each field's timestamp is derived.

Where source timestamps are unavailable, collect the observable lag envelope using controlled transitions and retain its uncertainty. Never certify repeated values as fresh merely because reads succeeded.

Required deliverable: per-field freshness semantics, supported lifecycle keys, missing-data behavior, and tests proving cached DTO publication does not refresh source age.

### 4.2 Motion and geometry

Use controlled straight approaches, misses, tangencies, moving local players, abrupt reversals, held/released motion, and curvature regimes. Fit motion-noise and maneuver bounds using training sessions. Measure impact-time error and interval coverage on held-out sessions.

Measure actual supported collision-reference geometry separately from root-part size and parry acceptance geometry. Use near-edge and corner cases to detect an overgenerous broad-phase approximation.

Required deliverable: model domains, residual distributions, error bounds, and separate counts for missed contact, false contact, and unresolved contact.

### 4.3 Action acceptance and remaining delay

In an instrumented owned target, record input insertion, client consumption, server/action activation, window start/end, and impact timestamps under a valid clock-mapping procedure. Vary send offsets around contact, network delay, frame stalls, readiness, and key-down/up shape.

Estimate the acceptance predicate from repeated controlled runs, not a single successful press. For window semantics, estimate D and W with uncertainty and test the interval derivation against held-out runs. For instantaneous or state-dependent acceptance, implement the corresponding predicate and feasible-set solver.

If only final successes/failures are observable, D, W, hypothetical unmodified impact time, and server processing may be non-identifiable separately. Fit only what the evidence identifies, such as an empirical net acceptance region under a declared regime, and label it empirical. Do not decompose one observed delay into several exact-looking parameters without evidence.

A post-parry ball path is altered by the action. Estimating its unmodified impact time requires controlled ground truth or a validated model; it cannot be read directly from the successful future trajectory.

Required deliverable: calibrated profile or an explicit unsupported/unvalidated status with strict/legacy fallback behavior. No placeholder timing constant is considered a completed calibration.

### 4.4 Ability adapters

For each named capability collect: successful activation, failed activation, equipped-but-inactive, unrelated player's effect, missing/stale signal, release, overlapping effects, and repeated activation after reset.

For SoF, include unrelated counter labels, repeated identical count reads, lost counter, terminal transition, and release before/after expected counter progression. Establish whether repeated presses are actually required and what constitutes a useful accepted step.

For hold/freeze-like behavior, distinguish genuinely fresh stationary state from a replication stall. Do not use identical positions as the ground-truth effect label.

Required deliverable: activation/release confusion matrix, phase latency, scope correctness, bounded unknown-state behavior, and input-handoff traces.

### 4.5 Delayed-target inference

Split data by session and sender, not by random adjacent frames. Keep nearby collinear recipients and surprise third-party selections in held-out evaluation. Include U and cases outside the modeled player set.

Measure false-target action rate, missed true local threats, calibration reliability, and action outcomes separately. A model trained on its own inferred labels is invalid. Do not enable this policy until a declared false-target risk budget and supported-domain report are approved.

A suggested experimental gate is a one-sided 95% upper confidence bound at or below 0.1% false-target actions in the tested domain; this is a proposed product risk target, not achieved performance or a suitable budget for every user. Report session clustering and effective sample count. Strict mode remains available regardless of experimental performance.

## 5. Deterministic scenario matrix

All rows are required. Expected primary counts refer to ordinary primary actions, not separately validated charge steps. When a fixture intentionally lacks a valid timing model or sufficient evidence, the expected result is an explicit hold/unresolved state rather than a fabricated success.

| ID | Scenario | Required assertion |
| --- | --- | --- |
| S01 | Local -> a -> b -> c -> local | Track every exchange; one eligible primary for c -> local |
| S02 | a -> b -> local before local has acted | No prior-local-action dependency |
| S03 | Cursor remains a, actual sender c | Cursor choice does not change defense result |
| S04 | Cursor changes repeatedly during one threat | No new threat ID or primary token |
| S05 | a chooses b instead of local | Prepared local branch is discarded without input |
| S06 | Ball passes close to local while fresh target=b | Zero local primary actions |
| S07 | Collinear b and local, target unresolved | No false confidence from geometric alignment alone |
| S08 | Fresh target=other contradicts a strong local prior | Fresh-other veto wins |
| S09 | Local label arrives late for an already associated event | Merge label; no duplicate action |
| S10 | Two actual returns with unchanged target label | Distinct supported event IDs allow two separate actions |
| S11 | Position jitter without a new return | No new event or primary |
| S12 | Repeated same source revision at high polling rate | Independent sample count/confidence does not grow |
| S13 | Ball address reused after lifecycle replacement | Old action/proposal cannot affect new ball |
| S14 | Local respawn while action is pending | Character epoch revokes proposal |
| S15 | Round changes while delayed input is pending | Old round token is rejected |
| S16 | Target fields change during a read | Inconsistent sample is rejected, bounded retry only |
| S17 | Target changes after planning but before final check | Proposal canceled before send |
| S18 | Target changes after actual insertion | Receipt preserved; cancellation is not claimed to undo it |
| S19 | Cold start with no valid velocity/history | Explicit unavailable estimate; no fake zero-speed certainty |
| S20 | Cold start with a validated velocity source | No arbitrary history wait if all other gates pass |
| S21 | Straight sphere approach | Analytical TTI agrees with fixture geometry |
| S22 | Tangent and near-miss | Correct classification within documented numeric tolerance |
| S23 | Local moves toward/away from ball | Relative velocity changes TTI correctly |
| S24 | Fast ball crosses collider between sample endpoints | Continuous collision path does not miss the crossing |
| S25 | Curve initially points away then returns | Model transition respected; no stale straight-ray certainty |
| S26 | Implausible acceleration from a torn sample | Reject/widen; do not synthesize an urgent false contact |
| S27 | OBB corner inside expanded box but outside exact sphere/box contact | Broad-phase hit is not labeled exact contact |
| S28 | NaN, infinity, negative radius, reversed time | Typed invalid input, no panic or submit |
| S29 | Send window has not opened | No premature primary; scheduled work is revalidated |
| S30 | Send interval is empty | `window_empty`, not zero-clamped fake validity |
| S31 | Deadline already passed | `deadline_missed`; any best effort remains separately labeled |
| S32 | Source age already propagated to current state | Age is not added again to lead |
| S33 | Frame/network delay jumps beyond calibration domain | Profile degrades; no unsupported guarantee |
| S34 | Auto-parry and triggerbot both propose same primary | One shared token, at most one submission |
| S35 | Kill readiness competes with normal parry | Same target/timing/ledger permit; no early bypass |
| S36 | A proposal loses arbitration | It is not marked submitted merely because suppressed |
| S37 | Adapter proves zero inserted events | Bounded retry only with fresh valid context/window |
| S38 | Partial insertion with possible key-down | Cleanup/uncertain state; no blind primary resend |
| S39 | Acknowledgement is delayed or missing | Unresolved outcome, not automatic rejection/retry |
| S40 | Focus loss and regain during same threat | Release/revoke; preserve submitted ledger, no refire |
| S41 | Authorization expires before send | Permit denied and owned input cleaned up |
| S42 | Shutdown/worker cancellation while key held | Bounded owned-key cleanup is attempted and recorded |
| S43 | Dribble/ability intent fails to activate | No false permanent takeover |
| S44 | Verified hold then release to somebody else | Reacquire and watch; no automatic local parry |
| S45 | Verified hold then rapid local return | New motion epoch and common timing path without decorative delay |
| S46 | SoF counter from wrong owner or old session | Counter cannot grant charge-step permits |
| S47 | SoF release occurs while repeats are pending | All stale charge work canceled; repeat debt cleared |
| S48 | Ability effect evidence expires | Unknown/reacquire, not permanent hold or assumed inactive |
| S49 | Freeze-like stationary values caused by stale replication | No verified-freeze claim from position alone |
| S50 | Unrelated player's effect occurs nearby | No global suppression without validated scope |
| S51 | Manual camera movement during optional curve | Curve cancels; inverse restore does not fight user |
| S52 | Optional curve cannot meet movement caps before action deadline | Skip curve, preserve primary schedule |
| S53 | Config/preset switches with pending proposals | Atomic epoch invalidation; no stale strategy send |
| S54 | New and legacy engines both run in shadow comparison | Exactly one real input producer exists |
| S55 | Repeated-input worker wakes after a long stall | No catch-up burst |
| S56 | Recorder export is slow or disk is full | Input/presentation remain unblocked; diagnostics loss visible |
| S57 | Display move/hot-plug/refresh change | Cadence contract updates without restart |
| S58 | Multi-ball mode lacks supported joint scheduler | Explicit unsupported status, not silent arbitrary selection |
| S59 | Supported geometry/acceptance profile changes after game update | Old calibration revoked or explicitly revalidated |
| S60 | Death follows observed input acknowledgement | Timeline retained; heuristic cannot assert rejection as fact |

## 6. Property and concurrency tests

Add property tests for:

- primary submission count at most one per token across arbitrary owner orderings;
- event association invariant under UI/cursor-only changes;
- proposal cancellation idempotence;
- no negative feasible duration and no accepted reversed interval;
- interval endpoints satisfy the action coverage inequalities;
- translation/rotation invariance of supported contact calculations;
- constant-acceleration polynomial matches direct vector evaluation;
- covariance symmetry/positive-semidefiniteness under valid filter operations;
- uncertainty does not shrink solely because stale data was republished;
- omitted candidate mass remains in U/other;
- no input after a revoked policy/session/ability epoch;
- no obsolete camera restore after manual takeover.

Test all dispatch boundary interleavings with a fake input adapter: before reservation, after reservation, before insertion, after partial insertion, after complete insertion, before receipt publication, and during cleanup. Model the unavoidable distinction between cancel-before-insert and cancel-after-insert.

## 7. Replay versus closed-loop simulation

An observational replay can prove what the algorithm would decide given the recorded observations and can expose premature/duplicate/wrong-target proposals. It cannot establish the alternate future after an action that differs from the original action.

Use a closed-loop simulator with explicit rules for causal outcome tests. Compare strategies using matched seeds and equivalent initial states, while allowing their later trajectories to diverge. Keep simulator rule versions in results. Do not present counterfactual replay survival as measured win rate.

The real supported target/build evaluation remains separate because a simplified simulator may omit important mechanics.

## 8. Performance matrix

Measure at least: low/high supported hardware tiers; low and high display refresh; OBS/recording off and on; minimal and debug HUD; small and large supported rosters; normal rally and rapid exchange; active effect takeover; elevated latency/jitter; brief source stalls; export pressure; and display transitions.

Report absolute timings and differences from the pinned baseline. Preserve the repository's full-display-cadence gate from `AGENTS.md`. Do not reduce visual refresh to make CPU metrics look better. Do not include debug-only heavy instrumentation in the production path without measuring its effect.

## 9. Release gates

### Gate A - Semantics

All invariants and S01-S60 have passing deterministic tests. Every automatic primary owner passes through the same permit and ledger. New shadow components have no access to a real input sink.

### Gate B - Support

Every enabled ability/acceptance profile has a complete capability chain and validated scope/domain. Unsupported capabilities remain visibly unsupported and do not appear as successful detections.

### Gate C - Numerical validity

Reference checks pass; production Rust equivalents pass; model residual and interval coverage meet predeclared acceptance criteria in held-out data. No silent NaN recovery or wrong-unit coercion.

### Gate D - Runtime

Documented local overhead targets and exact repository cadence gates have measured evidence on supported hardware/workloads. No stuck application-owned keys, input after revocation, or catch-up bursts in fault injection.

### Gate E - Outcome and reporting

False-target actions, duplicate primaries, missed deadlines, unresolved submissions, model out-of-domain events, observed parry outcomes, and actual match results are separately reported with sample and session counts. Zero observed failures are accompanied by uncertainty rather than an absolute guarantee.

### Gate F - Rollback

Profile migration, backup, downgrade/rollback, restart, and pending-action cleanup are tested. Rollback cannot revive an old proposal.

## 10. Evidence packet per release

Store the exact commit and profile versions; test commands and complete results; scenario coverage table; calibrated artifacts; held-out evaluation; performance/cadence captures; unresolved limitations; and rollback rehearsal. A green checkbox without a trace, test, or measurement is not evidence.
