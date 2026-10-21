# Violence District role feature candidates

Date: 2026-09-02. Scope: product research only. No gameplay implementation, build, or live validation.

## Evidence and limits

The official game description establishes five survivors against one killer, cooperative survivor objectives, and limited pallets used to stun the killer and escape pursuit. It does not specify cooldown tables, hook stages, exact generator requirements, hatch conditions, or pathfinding rules. Those mechanics remain unverified here. [Official game description](https://www.roblox.com/games/93978595733734/Violence-District)

Current source exposes world positions, distances, optional generator progress, optional pallet state, and world snapshot timestamps. That model does not itself establish navigable routes, generator occupancy, or gate power. [World snapshot](../../apps/desktop/src/services/world/world_entity.rs#L78)

Player snapshots expose life state, optional position/velocity/visibility, sequence, and observation time. Field availability is not evidence that its live semantics or accuracy have been validated. [Player snapshot](../../apps/desktop/src/services/players/player_types.rs#L27)

The existing killer-nearby alert detects range entry with a separate rearm range. Existing target selection supports nearest and closest-to-crosshair selection with role and life-state filtering. These are baselines to extend, not new feature ideas. [Nearby alert](../../apps/desktop/src/games/violence_district/alerts.rs#L58), [Target selection](../../apps/desktop/src/games/violence_district/__targeting.rs#L40)

## Six proposals

Every row is a product proposal and inference, not a claim of current implementation, guaranteed safety, or server feasibility. The distinction column describes the additional behavior, not proof of absence throughout the repository.

| Role | Proposal | Practical output and distinction | Required limits |
| --- | --- | --- | --- |
| Survivor | Next-generator advisor | Highlight one candidate using observed progress, distance, and fresh killer proximity. Explain the recommendation with a short reason. Adds a decision aid beyond displaying generator percentages. | Call it a recommendation, never a safe objective. Unknown progress or threat data must remain unknown. Grounding: [world](../../apps/desktop/src/services/world/world_entity.rs#L78), [players](../../apps/desktop/src/services/players/player_types.rs#L38). |
| Survivor | Chase compass | Show the killer's bearing and whether the measured gap is closing or widening. Adds direction and movement context beyond a range-entry alert. | Use relative motion, including local-player motion. Do not claim time-to-hit, attack reach, or exact chase state. Grounding: [motion fields](../../apps/desktop/src/services/players/player_types.rs#L59), [current alert](../../apps/desktop/src/games/violence_district/alerts.rs#L58). |
| Survivor | Escape-option shortlist | Highlight one or two nearby observed pallet/window options with distance and available state, where known. Adds prioritization beyond showing every world marker. | This is an option shortlist, not a safe route. Distance does not prove reachability, and proximity does not prove a pallet is usable. Grounding: [world](../../apps/desktop/src/services/world/world_entity.rs#L78), [pallet purpose](https://www.roblox.com/games/93978595733734/Violence-District). |
| Killer | Generator-pressure shortlist | Show the generators with the highest observed progress or recent measured progress increase, plus distance and observation age. Helps choose the next patrol target instead of comparing all markers manually. | Progress change is not a worker count. Do not invent repair ETA, occupancy, regression rules, or a guaranteed best patrol route. Grounding: [world observations](../../apps/desktop/src/services/world/world_entity.rs#L78). |
| Killer | Injured-first target priority | Add an optional injured-first informational highlight, with distance as a tiebreaker, while retaining current validity filters. This extends existing nearest/crosshair selection rather than re-pitching auto attack. | Do not promise one-hit downs or optimal targets. Uncertain life state must not receive an inferred priority. Grounding: [life states](../../apps/desktop/src/services/players/player_types.rs#L27), [existing selector](../../apps/desktop/src/games/violence_district/__targeting.rs#L40). |
| Killer | Last-visible marker | Retain the last confirmed visible position briefly with an explicit age and expiry after visual contact is lost. Adds bounded history rather than another live player marker. | Validate what visibility means first. Never advance the marker as an invented current position. Reset on identity/round changes and expire stale observations. Grounding: [visibility and timestamps](../../apps/desktop/src/services/players/player_types.rs#L38). |

## Shared presentation recommendation

Use a contextual ESP focus mode as the presentation rule for these proposals: emphasize the current one or two useful decisions and dim unrelated labels. This is a design recommendation, not a verified game mechanic. Manual focus can come first; automatic switching needs a validated context signal.

Suggested first product experiments: next-generator advisor for survivors and generator-pressure shortlist for killers. They share an observed-progress comparison problem while serving different decisions. This is prioritization judgment, not an effort estimate or a claim that implementation is already feasible.

No cooldown values, unseen survivor intentions, guaranteed escape routes, or server outcomes were inferred. No exploit-script or third-party wiki claims were used as evidence.
