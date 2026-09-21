# 06 - Runtime, integration, and configuration

[Back to index](README.md)

## 1. Preserve the existing application

Keep Tauri/React V2, the Rust runtime, existing authorization gates, native overlay, and platform input adapter. This plan is not a reason to rebuild the application or introduce another active source root. Respect `AGENTS.md`, including cohesive `.services.rs` owners, private helpers, and full-display-cadence presentation.

The source baseline currently references fragmented Blade Ball modules while also containing consolidated files. First trace actual `mod`, `#[path]`, and `include!` ownership. Edit the active owner; do not patch an inactive duplicate and claim completion. Any consolidation must be mechanical and separately tested before mixing it with algorithm changes.

## 2. Logical ownership map

These are responsibilities, not a requirement to create one file per function:

| Logical owner | Responsibility | Integration destination |
| --- | --- | --- |
| Rally | Observation quality, identities, exchange association, recipient preparation | One proposed `__rally.services.rs` under the Blade Ball domain |
| Parry | Motion/contact estimates, target qualification, acceptance windows, primary proposals | Existing active auto-parry owner, consolidated only if appropriate |
| Effects | Scoped ability adapters and phase policy | One proposed `__effects.services.rs` or the existing cohesive ability owner |
| Combat | Proposal arbitration, shared action ledger, final permit validation | Existing combat owner |
| Input | Native submission, held-input accounting, cleanup receipts | Existing platform/input adapter; never duplicate it |
| Recorder | Decision/event timeline, loss report, bounded diagnostics export | Existing recorder owner |
| Runtime | Snapshot publication, worker cancellation, lifecycle epochs | Existing runtime/session ownership |
| Settings/UI | Versioned config and effective capability display | Existing settings and `v2_ui_beta` paths |

Proposed module names are new, not assertions that the files already exist. Keep mathematical helpers and focused tests private within their coherent owner. Extract shared math only when there are real multiple callers.

## 3. Worker topology

Use a small fixed number of long-lived workers. Do not spawn per player, ball sample, ability event, or input.

### Observation work

Separate slow scene/entity discovery from bounded reads of known required fields. Publish immutable latest-state snapshots with lineage and capture span. Sample the tracked player-motion cohort together rather than round robin.

If the source does not expose notifications, do not invent a game callback API. Use the existing bounded observation loop, measure its interval/jitter, and wake the decision worker on publication. Polling faster than source replication must not manufacture confidence or throughput claims.

### Decision/input work

One serial owner associates events, evaluates eligible proposals, and writes the action ledger. The native submission path may have its existing dedicated worker, but it must consume revocable permits, not unbounded queued commands. It must recheck permit epochs at the actual send boundary.

### Presentation

Render the latest completed snapshot at the full display cadence required by the repository, independently of slower source updates. Do not throttle the renderer to the observation rate. Use existing shared player projection; do not create a Blade Ball-only incompatible projection path.

### Diagnostics

Use bounded rings and a lower-priority export worker. No JSON serialization, file writes, compression, avatar/mesh work, network calls, or expensive aggregation on the input critical path.

## 4. Latest-only publication and memory safety

Use an immutable snapshot plus a bounded latest-value publication mechanism compatible with the existing code. An `Arc`-based snapshot is acceptable if profiling shows its costs are within budget. Do not add unsafe lock-free code merely for style.

A consumer holds one stable snapshot per evaluation. Publication order and memory visibility must be provided by the chosen synchronization primitive. If a custom atomic pointer is necessary, document lifetime and reclamation invariants and add concurrency tests; a raw pointer with relaxed ordering is not a complete design.

Replace stale pending work instead of enqueuing every update. Add a monotonically increasing publication revision so the decision worker can recognize whether it processed a new cohort.

The action queue is bounded by active tokens. Cancellation must be observable before a stale command is sent; it cannot sit behind old commands in a FIFO. Preserve already-submitted receipts even if their UI snapshot is replaced.

## 5. Scheduling without decorative latency

The decision worker wakes on fresh snapshots, control/authorization changes, effect transitions, or the next necessary action deadline. A proposal scheduled for the future must always be revalidated at dispatch time.

For a supported motion bound, an optional observation-interval target can be derived from a spatial error budget:

```text
v_max*h + 0.5*a_max*h^2 <= allowed_unobserved_displacement
```

Solve for the largest nonnegative h, then respect remaining action deadlines and measured worker limits. This is a proposed scheduling constraint, not a guarantee that polling can force new server data to exist. Invalid or unbounded motion limits require a degraded policy, not a zero-duration busy loop.

Do not add a fixed universal reaction delay, timer-based render cap, catch-up burst, or permanently busy-spinning thread. A required wait until a semantic send window opens is different from an unnecessary delay after a valid action is ready.

Use a monotonic clock for deadlines. Check for suspend/resume, unusually large elapsed intervals, and time-ordering errors; invalidate stale proposals and reacquire before resuming.

## 6. Performance budgeting

Measure the following separately:

```text
read_span_us
source_age_interval_us
snapshot_publish_to_decision_us
decision_compute_us
proposal_to_revalidation_us
final_revalidation_us
permit_to_submit_us
platform_submit_us
owned_key_release_us
presentation_frame_us
export_queue_depth
```

Record counts, maxima, p50/p95/p99, and the covered duration. A 64-sample window can be useful for recent behavior, but does not provide a robust tail estimate by itself. Maintain longer diagnostics off-path for claims about tails.

Suggested initial **local engineering targets**, not measured capabilities: decision compute p99 at or below 0.5 ms and fresh-snapshot-to-submit overhead p99 at or below 2 ms on declared supported hardware under a representative streaming workload. These exclude unknown source/network delay. They are falsifiable proposed targets; measure before accepting or revising them. Do not change units or exclude bad samples to make the target green.

Repository cadence validation remains mandatory for implementation changes: at least a 10-second focused attached active-profile window on the highest detected display, reporting refresh rate, present rate, present p50/p95, render/control/maintenance p95, snapshot age, and dropped-frame delta. Preserve the exact pass/fail criteria in `AGENTS.md`; this documentation commit does not claim that validation was run.

Under load, disable optional diagnostics/shadow work before sacrificing required input correctness or presentation cadence. Report degraded coverage when the supported budget cannot be maintained.

## 7. State and error handling

Do not use strings to drive core control flow. Use typed variants with stable serialized reason codes. Errors must distinguish unsupported binding, missing source field, stale snapshot, invalid numeric state, authorization loss, input busy/not inserted, partial insertion, and unknown outcome.

Recover a failed reader by invalidating affected samples and requesting bounded rediscovery. Do not retain a stale `local_target=true` from an old ball. Conversely, a temporarily missing unrelated player must not reset the entire local action ledger.

Cleanup releases only application-owned held controls, respecting the platform adapter's handling of current physical input. Never solve a stuck key by releasing every physical key on the keyboard. Release attempts and unresolved cleanup must be recorded and retried within a bounded shutdown policy.

## 8. Configuration schema

Version the effective settings. Recommended logical structure:

```text
rally:
    enabled
    max_prepared_branches
    observation_profile_id
    target_policy: strict | calibrated_inference

parry:
    acceptance_profile_id
    timing_profile_id
    placement_policy
    variation_enabled
    variation_fraction

abilities:
    requested_adapter_modes
    enabled_supported_responses

presentation:
    preset
    optional_curve_enabled
    camera_limits_profile_id
    minimal_hud

diagnostics:
    recording_enabled
    retention_profile_id
    shadow_enabled
```

The following are computed read-only state, not user toggles: effective adapter support, calibration validity, source freshness, effective target policy, input ownership, and reason for fallback.

Validation rejects nonfinite values, negative durations/radii, reversed min/max intervals, impossible branch limits, mutually conflicting keybindings, and unsupported acceptance profiles. Apply a configuration transaction atomically and increment `policy_epoch` once. Revalidate unsent actions against the new effective settings.

Avoid exposing every filter coefficient to normal users. Ship a small set of versioned tested profiles. Advanced/Lab settings must clearly identify unvalidated values.

## 9. Calibration artifact schema

Store game- and build-specific measurements separately from generic algorithms. A logical artifact includes:

```text
schema_version
profile_id
source_game_build
adapter_version
capture_environment
sample_count_and_session_count
supported_speed_distance_latency_domains
source_age_model
remaining_action_delay_bounds
acceptance_model_and_parameters
motion_noise_and_maneuver_bounds
target_inference_calibration_if_any
held_out_metrics_and_confidence_method
created_at
expires_or_invalidates_on
status: unvalidated | validated | revoked
```

Unknown parameters remain absent with an explicit status. Do not fill them with legacy constants and call the profile calibrated. Profiles are local/versioned; automatic remote modification is outside this plan and must not bypass existing trust gates.

## 10. Existing setting migration

| Existing concept | New meaning |
| --- | --- |
| Kill pre-parry | Post-kill preparation priority; common primary gate still required |
| Cursor clash | Attack-target context and diagnostics; global rally owns defense |
| Auto-parry accuracy | Legacy timing/config input, not a measured success percentage |
| Humanizer distance min/max | Deprecated distance offset; offer explicit migration to interval variation or keep legacy mode visibly separate |
| Dribble mode | Requested mode plus effective adapter support; unsupported binding cannot be selected silently |
| Ability detection boolean | Enable request for a typed adapter; show unsupported/unknown separately |
| Auto-spam | Supported repeat/charge policy or legacy mode with clear status; no hidden second primary writer |
| Modern/external2 | Migration strategy selector, not two simultaneous input owners |

Preserve existing stored profiles and export a backup before conversion. A migration must be reversible and tested for old payloads. Never silently turn on speculative target inference or automatic ability use while importing an old config.

## 11. Telemetry event schema

Each relevant event records:

- recording-relative monotonic time and optional wall-clock display time;
- session/round/ball/character/exchange/threat/action IDs;
- source revisions/ages and active model/profile versions;
- observed target, inferred target status, candidate scores/probabilities and their provenance;
- relative motion, contact/no-contact alternatives, I/D/W bounds, feasible window, chosen send time;
- effective ability session/phase and scope;
- candidate owner, winning proposal, rejecting gate, cancellation reason;
- input receipt and later outcome evidence as separate records.

Use bounded structured events. Keep high-rate numeric samples in a ring and include a declared pre/post context window around notable failures. Redact license/session secrets and unnecessary identity data. Export is user-controlled; this plan does not authorize uploading telemetry to an external endpoint.

## 12. Shadow and rollout architecture

Implement the new estimator/decision engine in shadow mode first. Its type/interface must not receive an input sink or a callable dispatcher. It consumes the same recorded observations and emits proposals for comparison only.

After gates pass, enable the revised engine for an explicit supported cohort while keeping one shared real dispatcher. Never let legacy and new engines both submit. Rollback changes the selected decision producer and effective profile, revokes unsent permits, and preserves held-input cleanup and submitted-ledger history.

A rollback must not resurrect a stale pre-rollback proposal. Tag all proposals with strategy and policy versions and verify them at dispatch.

## 13. Integration acceptance

The implementation is integrated only when runtime capabilities, settings serialization, UI effective mode, hotkeys, state publication, recorder data, and platform submission agree on the active strategy and support status. A working private helper with no call site does not satisfy a feature.
