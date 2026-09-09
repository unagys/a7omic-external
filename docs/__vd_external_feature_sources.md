# Violence District: external observation feature candidates

Research date: 2026-09-05. This is a feature feasibility review, not an implementation or live acceptance report. No scripts were executed, native state probed, or builds run for this review.

## Recommendation

Prioritize directional threat cues, generator trends and ranking, a resource shortlist, and rescue information, in that order. These can derive useful new presentation from the existing player/world observations without assuming an undocumented gameplay command. Treat cooldown, charge, and projectile displays as conditional research until their actual client-visible signals are demonstrated.

The official game description confirms a five-survivor asymmetric format, cooperative escape objectives, and scarce pallets. It does not publish internal schemas, cooldown constants, projectile classes, or gate-power fields. The game is explicitly described as alpha, so hardcoded behavior needs version-specific evidence. [Official Violence District page](https://www.roblox.com/games/93978595733734/Violence-District)

## Candidates

These are additions to presentation and decision support, not duplicate toggles for existing ESP, nearby alerts, generator progress, prompt automation, or silent aim. The current feature baseline was supplied by the coordinating source audit; each candidate must still be checked for overlapping controls before implementation.

| Priority | Feature | External method | Evidence needed and honest limits |
| --- | --- | --- | --- |
| 1 | Directional threat cue | Put a restrained screen-edge arrow toward an observed offscreen killer and distinguish approaching from moving away using fresh position samples. | This extends a nearby warning with direction and movement. Reject teleports, stale samples, spectate changes, and identity replacement. Facing direction does not prove targeting or attack intent. |
| 1 | Generator trend and priority board | Show whether observed progress is increasing, stationary, or decreasing, and rank a few unfinished generators using progress, player distance, and distance from an observed killer. Show the reason for each ranking. | Compare fresh samples from the same generator generation. Progress-rate and completion-time estimates require stable observations and must reset on pauses or identity changes. A geometric distance is not a walkable route or a guarantee that an objective is safe. Missing killer data must remove the safety implication. This ranking is a proposed heuristic, not a game rule. |
| 1 | Resource shortlist | Summarize nearby observed available or dropped pallets; optionally show known window locations separately. | The current pallet enum distinguishes only Available and Dropped, not Destroyed. Never equate a missing model with destruction. Window proximity does not establish current usability. Do not describe a suggested resource as reachable or safe without path evidence. The official game page establishes why remaining pallets matter. |
| 2 | Rescue HUD | Combine observed downed/carried/hooked state with victim distance, the nearby observed killer, and a stable victim identity. Show who needs attention without forcing a rescue input. | Confirm the victim-to-hook association. A hook countdown needs a verified progress or deadline signal. Time since a hook was first observed is not a death or hook-stage countdown. Health alone is insufficient to infer the special state. |
| 2 | Local item and ability state strip | Mirror verified local HUD values or typed client-visible state for equipped item, remaining charge, cooldown, or temporary status. | No current VD field names, units, cooldown durations, or charge schema were established by public sources. Local HUD values are the best first capture target. Animation playback alone is not an authoritative cooldown clock. Label an unavailable reading as unknown. |
| 3 | Projectile or persistent hazard warning | If VD exposes a confirmed hazard object, display its observed location and a short motion-based trajectory estimate. | Public primary sources inspected here do not establish a VD projectile schema or current projectile mechanic. First demonstrate creation, movement, identity, owner relationship if available, and removal during the actual ability. This remains a candidate, not a promised feature. |

## External boundary and evidence contract

The coordinating source audit found reusable `WorldEntitySnapshot.position`, `distance`, `generator_progress: Option<f32>`, and `pallet_state: Option<PalletState>` in `src-tauri/src/services/world/world_entity.rs`. It also found player role/life state and camera/player motion inputs already consumed by VD targeting. These are source-level availability findings, not new live acceptance evidence.

Roblox attributes are custom properties defined by the experience. Object and property replication order is not generally guaranteed. Consequently, an external reader needs validated types, object identity and generation, and freshness; a plausible field name does not establish semantics. Roblox's documented attribute APIs are engine scripting APIs, not an external Windows memory ABI. [Properties and attributes](https://create.roblox.com/docs/scripting/attributes)

Streaming can load and unload Workspace instances. Absence can therefore mean unavailable observation rather than death, depletion, destruction, or escape. This is a platform constraint; this review did not verify whether the current VD place enables streaming. Historical positions, if retained, must be visibly marked as last seen and must not feed current-state decisions. [Instance streaming](https://create.roblox.com/docs/workspace/streaming)

Prompt visibility can depend on distance, line of sight, and exclusivity. A missing interaction prompt therefore does not establish an unpowered or unusable objective. This generic rule does not prove that VD's custom interaction UI uses a standard ProximityPrompt. [Proximity prompts](https://create.roblox.com/docs/ui/proximity-prompts)

AnimationTrack.TimePosition is documented as not replicated. Observed animation playback can support a visual cue after game-specific validation, but it does not establish a server ability deadline or cooldown. [AnimationTrack](https://create.roblox.com/docs/reference/engine/classes/AnimationTrack)

ServerStorage is explicitly not replicated. A feature must work from information actually available to the client; external observation cannot recover a server-only value merely because an engine class or desired attribute name exists. [ServerStorage](https://create.roblox.com/docs/reference/engine/classes/ServerStorage)

For each new signal, collect one same-identity before/after transition, the displayed game result, and a reset or disappearance case. Record unknown independently of false or zero. Reuse the shared latest-state projection and overlay path. None of these recommendations requires remote-event invocation, injected Luau, or new game-state writes.
