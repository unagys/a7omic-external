# Blade Ball system plan

**Status:** implementation specification, not an implementation or a measured performance claim.  
**Date:** 2026-09-21.  
**Repository:** `bimoraa/a7omic-external`.  
**Target branch:** `codex/bladeball`.  
**Inspected source baseline:** `278230838097269834945b0230657c9c1ccecfcf`.

## Start here

The intended product follows the entire multiplayer rally, prepares for several possible returns, and spends an input only on a sufficiently established local threat at a valid time. It must not assume that the opponent always returns the ball to the local player. A selected attack target is not the boundary of defensive awareness.

This directory is the implementation source of truth for the proposed revision. Existing runtime behavior remains unchanged by this documentation commit. The specification is deliberately explicit about interfaces, mathematics, cancellation, unavailable observations, validation, and migration so an implementation agent does not have to invent the missing logic.

Follow the repository's [agent instructions](../../../AGENTS.md). Documentation is in English; new production code must retain the repository's existing ownership and naming rules. This plan is documentation, not an active production source root.

## Reading map

| Document | Decisions it owns |
| --- | --- |
| [01_baseline.md](01_baseline.md) | Verified source findings, reuse/replace decisions, scope, evidence boundaries |
| [02_state_and_rally.md](02_state_and_rally.md) | Observation contracts, identities, multiplayer rally, target hypotheses, event association |
| [03_math.md](03_math.md) | Motion estimation, uncertainty, geometry, target scoring, impact intervals, acceptance-window derivation |
| [04_decisions_and_input.md](04_decisions_and_input.md) | Threat qualification, preparation versus commitment, arbitration, deduplication, retries, full tick algorithm |
| [05_abilities_and_streamer.md](05_abilities_and_streamer.md) | Ability adapters, Dribble/SoF handoff, feature support, camera and manual control |
| [06_runtime_and_integration.md](06_runtime_and_integration.md) | Module ownership, workers, deadlines, configuration, migration, telemetry |
| [07_tests_and_release.md](07_tests_and_release.md) | Calibration methods, deterministic fixtures, scenario matrix, benchmarks, release gates |
| [08_agent_tasks.md](08_agent_tasks.md) | Ordered implementation work, deliverables, dependencies, ready-to-use agent brief |
| [09_reference_checks.md](09_reference_checks.md) | Executable offline reference checks for the core formulas |
| [10_humanized_combat_followup.md](10_humanized_combat_followup.md) | Revision 4 execution checklist for Humanizer, Anti Curve, Auto Spam, Auto Curve, and their evidence gates |

For a coding agent: read every document before changing decision logic, then execute the phases in `08_agent_tasks.md`. Do not implement the index alone.

## Product requirements

1. Track rallies such as `local -> a -> b -> c -> local`, including rallies the local player has not previously touched.
2. Keep `aim_target`, `observed_ball_target`, and `local_threat` distinct.
3. Prepare possible responses while another player owns the current exchange, without sending speculative inputs merely because that player might choose local next.
4. Re-evaluate target and timing on new evidence, not only on cursor selection or a delayed target-label edge.
5. Preserve normal defense through ability entry, charge, release, recovery, and handoff without leaking stale actions.
6. Eliminate primary-input duplication for one actual incoming threat while allowing a genuinely new rapid return.
7. Make aggressive mode responsive under validated conditions, not a bypass around target, timing, authorization, or input guards.
8. Make streamer mode comfortable: manual control wins, camera motion is bounded, visuals are minimal, and diagnostics do not stall gameplay.
9. Explain each action, hold, cancellation, and uncertainty with machine-readable reasons.
10. Turn reproduced failures into deterministic regression cases before calling the relevant issue fixed.

## Non-negotiable invariants

- **I01:** cursor selection never filters the defensive player roster or resets global rally history.
- **I02:** preparation creates no input and consumes no primary-action token.
- **I03:** fresh, coherent evidence of a different current target vetoes normal local parry. Nearness alone is insufficient.
- **I04:** an unobserved opponent choice remains unknown; a tendency model is only a preparation prior.
- **I05:** all automatic primary parries share the same final eligibility, timing, and action-ledger checks.
- **I06:** repeated observations and late labels do not manufacture new physical exchanges.
- **I07:** a primary action is committed only when submission may actually have occurred; losing arbitration is not equivalent to firing.
- **I08:** uncertain submission is not automatically retried. A delayed gameplay response does not prove rejection.
- **I09:** ability charge presses have a separate, scoped action identity; they are not ordinary incoming-threat parries.
- **I10:** focus loss, disable, detach, authorization loss, and shutdown revoke pending action permits and clean up application-owned held input.
- **I11:** presentation, logging, network diagnostics, and scene discovery never block the decision-to-input path.
- **I12:** missing measurements are explicit unknowns, never fabricated zero values, confirmed inactive effects, or fresh source timestamps.
- **I13:** prediction and latency are expressed on one local monotonic time origin; elapsed delay is counted once.
- **I14:** every timing window has an earliest and latest eligible send time. Earlier is not universally better.
- **I15:** deliberate misses are not a humanization mechanism in a reliability-oriented preset.
- **I16:** experimental target inference cannot silently become confirmed target truth or write back into the observation object.
- **I17:** every support claim is tied to a build, adapter version, calibration envelope, and recorded evidence.
- **I18:** the only production input writer is the existing platform adapter behind the revised common dispatcher.
- **I19:** an unavailable required measurement disables the dependent behavior explicitly; it does not justify guessing an offset, event, or ability formula.
- **I20:** optimization must not trade away the repository's full-display-cadence contract.

## Reliability objective and its limits

Treat zero avoidable implementation failures as the engineering direction, not an unconditional promise of zero losses, zero latency, or perfect account safety. In two situations with identical visible history but different future opponent choices, a client cannot know which future choice will occur. The correct response is preparation, rapid evidence updates, and an explicit uncertainty policy.

A successful input API call is not an authoritative parry acknowledgement. An observed bounce can support an outcome inference, but must not be attributed to our input without temporal and contextual evidence. A replay that changes the chosen action cannot prove the unobserved future match outcome.

The design uses only the existing authorized observation and input interfaces, an owned/authorized simulator for ground truth, and supported operating-system APIs. It does not require anti-cheat bypass, hidden server-state access, or treating capture exclusion as an undetectability guarantee.

## Definition of completion

The revision is complete only when its production wiring, deterministic tests, authorized ground-truth tests, configuration migration, replay export, runtime benchmarks, and rollback path all have evidence. A green unit-test run alone does not establish live parry performance. All unvalidated game-specific parameters remain visibly unvalidated even when every line of the implementation exists.

A capability whose game-specific binding is unavailable must still have a complete adapter contract, a deterministic fake implementation for tests, a capture/calibration procedure, and a defined disabled fallback. This is preferable to a placeholder boolean advertised as working.

## External references

The derivations and proposed algorithms are authored for this plan; they are not official Blade Ball formulas. Platform semantics were checked against primary documentation on 2026-09-21:

- [Microsoft: SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput): insertion counts and keyboard-state caveats.
- [Microsoft: high-resolution timestamps](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps): local duration measurement and clock semantics.
- [Rust: Instant](https://doc.rust-lang.org/std/time/struct.Instant.html): checked monotonic-time operations.
- [Roblox: identifying performance issues](https://create.roblox.com/docs/performance-optimization/identify): network/data ping distinction, profiling, and network simulation.
- [Microsoft: SetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity): scope and limitations of capture exclusion.

Specific source observations and their baseline links are recorded in `01_baseline.md`. Do not reinterpret a source-code constant as a verified game mechanic.
