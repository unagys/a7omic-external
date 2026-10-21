# 01 - Baseline, scope, and evidence

[Back to index](README.md)

## Evidence boundary

This is a static review of selected source files at commit `278230838097269834945b0230657c9c1ccecfcf`. No live Windows/Roblox session, server acceptance trace, complete build, win-rate trial, or repository-wide execution coverage was performed for this plan. Findings below identify actual source behavior or a narrowly stated integration risk. They do not establish the cause of every reported death.

The branch head was checked before planning. An implementation agent must check it again before patching because source ownership or behavior may have changed.

## Findings and required decisions

### B01 - Cursor exchange tracking is scoped to one selected opponent

Source: [`combat/__cursor_clash.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/__cursor_clash.rs).

`CursorClash` holds a `selected` target. `observe()` distinguishes local and that selected opponent; a target outside those paths reaches `reset_turn()` with `cursor_target_mismatch`. This is a pairwise exchange tracker, not a global multiplayer rally model.

**Decision:** retain selected-target behavior only as an attack/presentation concern. Replace its defensive responsibility with global rally state and an action-ledger adapter. Third-player exchanges must not erase awareness.

### B02 - One predictive-return path requires our earlier outbound action

Source: [`auto_parry/engine/__origin.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/engine/__origin.rs).

`sync_predictive_return()` requires outbound-proof context, an already fired generation, departure evidence, and `ball.from == local`, among other conditions. It is a specialized return path after our earlier action. This does not prove all defense has that restriction; it identifies the scope of this particular predictor.

`arm_outbound_overlap()` can advance a pass and mark a predicted return from outbound context. The revision must distinguish a speculative preparation from an observed new incoming event rather than using one generation counter for both.

**Decision:** derive readiness from any currently observed exchange. Keep the legacy predictor in shadow comparison until its behavior is covered by the new event model.

### B03 - Kill pre-parry is not gated by an impact interval in its readiness function

Sources: [`combat/__kill_pre_parry.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/__kill_pre_parry.rs), [`combat/engine/update.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/engine/update.rs), [`combat/engine/dispatch.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/engine/dispatch.rs).

`KillPreParry::ready()` checks armed state, a later pass or different ball, minimum speed, and supplied blocking conditions. It does not itself check time to impact. The selected owner sends through `dispatch_single()` and calls `commit_external_parry()` rather than the normal `dispatch_ready()` path.

**Decision:** convert this feature into post-kill readiness. A death can increase preparation priority, not authorize a primary input. Use the common threat and timing permit at final dispatch.

### B04 - Generation and acknowledgement protection already exist

Sources: [`auto_parry/engine/intent.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/engine/intent.rs), [`auto_parry/engine/recovery.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/engine/recovery.rs).

The code already tracks `fired_generation`, suppressed generations, pending input acknowledgements, and physical departure evidence. `recover_unaccepted_pass()` explicitly avoids interpreting delayed response as rejection in external2 mode.

**Decision:** reuse the intent of these protections. Make a shared ledger authoritative across every input owner. Do not add a second independent deduplication state machine. Separate `deferred`, `cancelled_before_send`, `submitted`, `submission_unknown`, and `outcome_observed`.

### B05 - Humanizer configuration is not symmetric in its effective distance offset

Sources: [`auto_parry/rules.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/rules.rs), [`auto_parry/engine/recovery.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/engine/recovery.rs), [`settings/types/core.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/settings/types/core.rs).

`humanizer_offset()` clamps negative values to zero; `humanized_trigger_distance()` adds the resulting offset to source distance. A configured negative/positive range therefore is not a symmetric effective timing distribution on this path.

**Decision:** replace the reliability-facing timing variation with a sample constrained to an already valid send interval. Keep presentation smoothing independent of defensive eligibility. Migrate old values without pretending they are success probabilities.

### B06 - Dribble support mode must be traced through runtime wiring

Sources: [`auto_parry/engine/tick.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/engine/tick.rs), [`settings/types/core.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/settings/types/core.rs).

The observed tick path constructs `DribbleConfig` with `HeuristicOnly`; settings expose additional mode names. Existence of an enum entry does not establish that its binding is supported end to end.

**Decision:** support status is an adapter capability, not merely a selected enum. Display requested mode separately from effective supported mode and its reason.

### B07 - Several named detection settings do not receive explicit values in the inspected signal reader

Source: [`auto_parry/reader/cache.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/reader/cache.rs), function `read_signals()`.

The inspected constructor explicitly fills singularity, aerodynamic slash, phantom, and pulse, then uses `..Default::default()`. Bounty, telekinesis, freeze, and martyrdom are not assigned by that constructor. This is a precise finding about this reader, not a claim that no other source file can ever recognize them.

**Decision:** trace each requested detector from settings through source observation, normalization, effect scope, guards, dispatch, telemetry, and tests. Default/absent is `unsupported` or `unknown`, not validated inactive. Require a capability matrix before enabling dependent behavior.

### B08 - There is already owner arbitration and ability takeover

Sources: [`combat/rules/guards.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/rules/guards.rs), [`combat/engine/update.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/engine/update.rs), [`combat/__slashes_fury.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/combat/__slashes_fury.rs).

Manual spam, auto-spam, ability triggerbot, triggerbot, kill pre-parry, and auto-parry compete for ownership. SoF has phase and counter logic. Constants such as the observed terminal count and requested RPS are implementation values, not independently verified server mechanics.

**Decision:** migrate existing owners into action proposals with one permit check. Reuse tested SoF state where possible, but scope its counter and handoff to an ability session and invalidate stale actions atomically.

### B09 - Latency and telemetry foundations already exist

Sources: [`auto_parry/latency.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/latency.rs), [`auto_parry/engine/evaluate.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/auto_parry/engine/evaluate.rs).

There are scheduler, compute, input, frame, and ping windows, plus read/decision timing. The current latency estimate includes half ping and independently summarized components.

**Decision:** preserve instrumentation but replace undocumented timing assumptions with a calibrated budget. Half round-trip latency is an assumption, not a measured one-way delay; sums of marginal p99 values are not automatically an end-to-end p99. Short metric windows must publish their sample counts.

### B10 - Death classification is explicitly heuristic

Source: [`recorder/death.rs`](https://github.com/bimoraa/a7omic-external/blob/278230838097269834945b0230657c9c1ccecfcf/src-tauri/src/games/bladeball/recorder/death.rs).

The classification uses the final alive sample and recent input age. Several decision strings, including `input_acknowledged`, can map to `parry_sent_but_not_accepted`.

**Decision:** export an event timeline and distinguish observation from explanation. Use `outcome_unresolved` when causal evidence is insufficient; never relabel an observed acknowledgement as authoritative rejection solely from the final decision string.

## Ownership and integration constraints

The inspected [`games/mod.rs`](../../../apps/desktop/src/games/mod.rs), [`bladeball/mod.rs`](../../../apps/desktop/src/games/bladeball/mod.rs), and [`auto_parry/mod.rs`](../../../apps/desktop/src/games/bladeball/auto_parry/mod.rs) show the currently referenced modules. The repository also contains consolidated `.services.rs` material, and `AGENTS.md` prefers cohesive service owners. Before implementation, verify actual `mod`, `#[path]`, and `include!` wiring instead of assuming that a larger similarly named file is active.

Do not make both fragmented and consolidated copies active. Do not bulk-restructure the whole repository in the same change as a behavioral fix. The integration chapter specifies cohesive logical owners; physical migration must preserve existing public seams and remove duplicate ownership.

## Scope of this revision

In scope: observation quality, all-player rally tracking, robust contact/timing estimation, primary-input correctness, ability handoff, controlled presentation, explainable telemetry, tests, calibration, migration, and rollback.

Not in scope: a new renderer, authentication redesign, invented offsets, changing server logic, unconditional never-lose guarantees, or bypassing platform restrictions. Preserve authorization and process-identity gates.

The first success criterion is correcting decision and input semantics. Adding a large number of independently firing toggles is not an acceptable substitute.
