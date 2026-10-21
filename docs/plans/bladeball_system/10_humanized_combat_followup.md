# 10 - Humanized Blade Ball combat follow-up

**Status:** implementation in progress. This is the repository execution checklist distilled from the 2026-09-24 revision 4 planning document. It is not a verbatim copy of the ChatGPT attachment and does not claim live acceptance.  
**Source pin:** `966226fb8a9287e79ff3697f1f478f0107786766`.  
**Priority:** Auto Parry, then Auto Spam, then Auto Curve.

## Product contract

- One established local threat owns at most one ordinary primary action. Preparation for a possible return sends no input.
- A faster inbound ball or a nearer relevant sender may move the preferred action earlier only within a supported send window. Humanizer chooses one stable quantile per threat; it never creates target eligibility or deliberate misses.
- Anti Curve and Dot Protection restrict unsupported trajectories using fresh physical evidence. A curved but valid inbound trajectory is not automatically delayed until contact. Record which restriction actually wins.
- Auto Spam starts when its target, rally, resource, distance, and timing conditions are established. Repeat slot readiness is separate from eligibility; a closed slot cannot displace a due primary.
- Auto Curve is optional camera work tied to a valid primary. A camera action or its failure cannot delay, cancel, or falsely mark the primary as sent. Native camera movement and outgoing-ball curvature need separate evidence.
- Keep presentation at the repository's native display cadence. Game cadence, presentation cadence, source age, and input-consumption delay remain separate measurements.

## Executing path and compatibility boundary

The active chain is `runtime/session/bladeball_adapter.rs::update_combat` to `combat/engine/update.rs`, `auto_parry/engine/evaluate.rs`, the sparse or estimated tick, combat ownership and final revalidation, `combat/input.rs`, `ball/service.rs`, and `auto_parry/input_platform.rs`. The large `auto_parry.services.rs` file is not an established active owner. Verify that mapping again after a branch or build change.

Record the executable hash, commit, active combat mode, effective settings and key state, input adapter, calibration support, and trace loss before comparing gameplay. Do not equate a passing unit test, a native insertion receipt, and an accepted parry.

## Ordered work and evidence gates

| Task | Change | Minimum witness before claiming progress |
| --- | --- | --- |
| A4-01 | Extend the existing bounded trace with pre-gate timing candidates, source/deadline readiness, Anti Curve restrictions, owner selection, revalidation, native outcome and source lineage. Preserve `not_evaluated` separately from `false`. | A physical-turn hold, curve hold, and lost owner retain different histories without changing baseline dispatch. |
| A4-02 | Drive continuous observations through `CombatEngine::update`, final revalidation, and scripted input outcomes. Test native event shape through the existing Windows input seam. | W04-W08 distinguish helper readiness, selected owner, and possible native insertion. |
| A4-03 | Trace game FPS and presentation FPS with freshness and support metadata. Compare their latency components in shadow before changing the budget. | W01 varies game cadence while holding presentation constant, then reverses the control. |
| A4-04 | Keep one quantile through sparse/estimated and owner changes. Separate anticipation center, requested spread, feasible spread, absolute due time, and every clamp. | W03 and continuous threats show variation at native submission when real slack exists, without extra tokens. |
| A4-05 | Separate ball, player, relative-motion, and velocity-source freshness. Preserve stationary-but-fresh evidence where its lineage exists. | W02 local-only motion cannot refresh ball-source age; genuine new source evidence can. |
| A4-06 | Characterize the physical-turn and Dot Protection branches, then let new supported inward evidence revise a hold without relaxing target or resource guards. | W03/W04 identify the exact restriction that collapses timing variation. |
| A4-07 | Separate historical swept crossing from current containment and prospective contact. | W05 keeps past contact evidence without treating it as present input permission. |
| A4-08 | Route a replaceable preflight deadline through both the outer runtime wake and combat evaluation-due check. | W06 evaluates at a 5 ms deadline even if the ordinary poll is at 8 ms; revocation cancels it. |
| A4-09 | Make ledger, legacy generation, owner outcomes, and native receipts agree about possible insertion, including one-down-only and opaque errors. | W07 never retries a possibly submitted primary as zero insertion. |
| A4-10 | Publish spam branch eligibility and repeat slot readiness independently. Preserve due-primary ownership and no-catch-up accounting. | W08 does not strand a due primary behind a later spam slot or start on other-target evidence. |
| A4-11 | Establish a mode/key truth table, then make supported camera work independent of primary success and preserve manual takeover/restoration. | Camera-specific failure cannot poison a later due primary; unsupported modes are shown as such. |

Apply one behavioral repair at a time after reproducing its mechanism. Keep the old test characterization and the new contract assertion separate. The first patch is A4-01/A4-02 without timing-number changes. A build is not a live gameplay result.

## Core synthetic witnesses

- **W01:** presentation stays at 240 while game cadence changes between 60 and 240, then the reverse. Record the consumed source and any active lead floor.
- **W02:** ball revision at 0 ms; only the local player moves at 10, 20, 30, and 40 ms. Relative state changes while ball-source age reaches 40 ms. Check a fresh stationary ball separately.
- **W03:** three stable quantiles propose different times in a synthetic `[30, 80] ms` window. A hold lasting until 70 ms may collapse native timing; the trace must attribute the collapse to the hold and retain any other veto.
- **W04:** agreed physical inbound readings produce no physical-turn hold even if command velocity changes. Strong physical outward evidence retains the hold.
- **W05:** a previous-to-current segment crosses a body while the current position is outside and separating. Historical crossing is recorded separately from present action eligibility.
- **W06:** a synthetic native window `[7, 9] ms` with `[2, 3] ms` preflight requires evaluation at 5 ms; an ordinary poll at 8 ms is late. No new source sample is invented.
- **W07:** one down and zero completed pairs preserve possible submission and owned-key cleanup across owner changes.
- **W08:** a due local primary wins when the overlapping spam branch's next repeat slot is later. An other-target control produces no automatic pulse.

These times and distances are test fixtures, not Blade Ball mechanics or calibrated game windows.

## Acceptance

Evaluate at 60 and 240 game FPS across slow/fast ball and near/far relevant sender bins fixed before tuning. Include straight/curved trajectories, sparse/estimated handoffs, preparry, valid/invalid spam, every advertised curve mode, and focus/manual takeover. Report native send distance, body clearance, within-bin spread, endpoint mass, unsent qualified threats, first spam action, false starts, duplicates, unknown outcomes, and display-cadence metrics with denominators and source uncertainty.

Stop on wrong-target input, duplicate primary, blind retry after possible insertion, input from a revoked permit, stuck owned controls, or an optional camera action delaying a due primary. Preserve trace evidence and disable only the affected capability. Live gameplay acceptance requires a build-matched trace and controlled rally observations; helper tests and source inspection alone cannot close it.
