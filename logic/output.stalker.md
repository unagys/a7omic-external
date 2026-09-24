# Stalker: outgoing activation lead

Requirement: K07, still pending. Research September 7; source integration September 8, 2026. Tests and live validation are deferred at the user's request.

The source now has a stateful `StalkerController` and production preview integration through `__external_killers.rs` and `__runtime_render.rs`. Each subtype, phase, progress, resource, explicit availability and view observation retains its own source/generation/age. Attempts bind the exact player/character and visible target part without silent retargeting. Runtime uses one accepted frame roster and updates the marker from that same bound part in the current render snapshot.

The actual Stalker producer is still empty in `__mechanic_observer::scan`. Template identity remains candidate evidence. Camera dispatch is absent until calibrated response and shared input ownership exist; production passes `input_available: false`. This is integrated preview plumbing, not a functioning Stalker assist.

Read the [shared external contract](output.external_contract.md) first. The current product is a requested Stalker assist; its request key does not automatically activate the game's skill.

## New Lua evidence

The [published Fallens Lua artifact](https://xenoscripts.com/script/fallens-hub-aim-lock-and-aimbot), rendered lines 1972-2020, selects the nearest other player with a character, root and health above 30, within its configured range. On every Heartbeat it attempts an outgoing call to `ReplicatedStorage.Remotes.Killers.Stalker.StartStalking`, passing the selected Player object. Its default range is 150, not a verified game limit.

This is an activation attempt, unlike FIKO's previously documented incoming listener. The selected argument is a Player, not a character, user ID, position, or direction. This distinction is evidence about this artifact only; neither transport proves the server contract.

The selector does not verify Survivor role, visibility, gauge, readiness, or an accepted effect. Errors are discarded. Disconnecting its local loop does not demonstrate a server-side stop action. No grab sequence is established here.

Provenance limitation: this is the posted code itself, but no immutable original repository revision was established. Its linked Obsidian repository supplies UI code, not the Stalker implementation. Do not execute it or treat repeated requests as success.

## External implementation consequence

### User-supplied FLNS source, inspected September 7, 2026

The supplied [FLNS.VD.FREE.lua](../../FLNS.VD.FREE.lua) is a separate, locally fingerprinted artifact. SHA-256: `EBC6D707B0D656A6DC88877CA4AFDCA3584065A3237E1896FDCEED0B4F10F7CA`. Do not assume it is identical to the earlier published Fallens version.

| Lines | Actual behavior |
| --- | --- |
| 289 | Default configured range is 150; this is a script setting, not verified game range |
| 710-752 | Registers the callback in a shared task array serviced by `RunService.Heartbeat` |
| 890-894 | `safeCall` runs `pcall`, warns on an error, and returns the local call result |
| 4998-5015 | Chooses the nearest other Player with a character, Humanoid, root and `Health > 30`, inside configured range |
| 5016-5033 | Attempts `StartStalking(target)` only when at least two seconds have elapsed since `LastStalkFire` |
| 5034-5036 | Stops its local callback; does not send `StopStalking` |
| 6026-6037 | Seeds the candidate cache from all Players and appends each new Player |
| 8005-8009 | UI toggle invokes start/stop; its optional key picker toggles the script, not a documented native skill key |

This corrects the cadence interpretation for this supplied version: its callback runs on Heartbeat, but outgoing attempts have a nominal two-second minimum interval. Actual scheduling can delay them further. The timestamp is advanced before `safeCall`, so even a locally failed call consumes that interval. The caller does not use `safeCall`'s result, and a successful `FireServer` call is not a server acceptance receipt. The two-second value does not establish cooldown, charge duration, polling rate or the native display cadence.

The cache is not prefiltered to Survivors. The selector itself checks neither role nor exact local Stalker identity, LOS, a target-bound resource, or a supported active phase. `Health > 30` is the source's heuristic, not an established downed-state rule. It reruns nearest-player selection on each eligible attempt without carrying an accepted target/phase record. No `UpdateStalking`, `ConsumeReady`, progress consumer or accepted grab result is supplied by this block.

For the external implementation, keep the existing target-bound observation/controller method below. These lines corroborate the Player-argument discovery lead and expose failure cases; they do not authorize direct remote calls or replace the missing normal-input/phase mapping. Add regression cases for a nearer non-Survivor, a locally failed attempt, target replacement between attempts, toggle-off with unknown game activity, and the distinction between callback frequency and accepted progress. Do not transplant the script's two-second delay into rendering or state freshness.

The current `__mechanic_observer.rs` and `__external_features.rs` provide killer identity/status scaffolding. This research does not upgrade that to functional Stalker support.

Use a target-bound attempt record only after the normal input and persistent state can be established:

1. Identify the current local Stalker and a valid Survivor by player key and character generation.
2. Establish the real native binding, target acquisition rule and observable resource state independently.
3. Bind any accepted start observation to that exact target and the input attempt. A remote object's existence is insufficient.
4. Record charge progression, loss of target, release/cancellation and readiness from observed transitions. Keep unknown values absent.
5. Treat grab as a separate action requiring its own availability and result evidence. Charge completion alone is not a successful grab.

Required cases: wrong role, occluded target, target replacement during charging, released activation, stale state, insufficient resource, and grab rejection. No constants or remote dispatch from this script should be copied into the native worker.

The original research pass only added this file. Its later expansion adds implementation guidance. No application source, build, test execution, or live session was changed by this documentation work.

## Retained native discovery evidence

The [retained field capture](../work/vd_shot_fields_1788665858278.json) records `captured_at_ms=1788665858278` (2026-09-06 03:37:38.278 UTC), PID 64588 and client `version-e7d81637d42c4b23`. This is historical discovery evidence, not the current process or an activation trial. Never reuse its addresses as current pointers.

Under the exact prefix `ReplicatedStorage/Remotes/Killers/Stalker/`, the capture contains:

| Child | Observed class | Next persistent-effect question, not established semantics |
| --- | --- | --- |
| `StartStalking` | RemoteEvent | Which current HUD/state/animation changes when normal stalking starts? |
| `StopStalking` | RemoteEvent | Which persistent state distinguishes stop from temporary observation loss? |
| `UpdateStalking` | RemoteEvent | Is progress exposed in a readable HUD/state consumer? |
| `EvolveStage` | RemoteEvent | Is a stage represented persistently and bound to the current owner? |
| `ConsumeReady` | RemoteEvent | Is readiness/consumption observable outside the event payload? |
| `grab` | RemoteEvent | What normal input and preparation state correspond to this action? |
| `Evolve` | BindableEvent | Which local persistent effect consumes this event? |
| `StartGrabHitbox` | RemoteEvent | Can a controllable/contact phase be observed independently? |
| `GrabHitResult` | RemoteEvent | Is its effect visible in a target-bound persistent result? |
| `CancelGrabHitbox` | RemoteEvent | Which visible/state transition cancels the attempt? |
| `GrabResult` | RemoteEvent | Can success, rejection and unknown be distinguished without event subscription? |

Every listed node had `attributes.status=no_attribute_component`. Polling the RemoteEvent's attributes therefore did not supply progress/readiness/result in that capture. The names narrow source/consumer discovery; they do not supply event direction, argument schemas, current activity or successful results.

The relevant Remotes enumeration reported 405 visited nodes, `truncated=false`, `depth_cuts=0`. The separate Killers-template scan was truncated at 800 nodes, so do not infer complete template/state absence from that branch. Inspect the named consumers/HUD effects next rather than inventing a Stalker gauge field.

## Detailed external method

### Deep research: separate Stalker attack assets from the stalking ability

The public Roblox metadata inspected on September 7, 2026 attributes [117042998468241](https://economy.roblox.com/v2/assets/117042998468241/details) to the exact asset name `Stalker lunge` (updated 2025-05-26 16:12:17.533 UTC), and [133963973694098](https://economy.roblox.com/v2/assets/133963973694098/details) to `Attack Stalker` (updated 2024-12-02 01:27:56.617 UTC). Both report `AssetTypeId=24`, creator group `VIOLENCE DISTRICT`, `CreatorTargetId=8818124` and a verified creator badge.

These are independently attributed attack/lunge candidates, not a stalking-progress animation or an Evil's Grasp activation/result mapping. Their presence in FLNS's attack table must not satisfy `StalkerEvidence` merely because their names contain Stalker. Apply the exact asset/owner/playback provenance method from the [Hidden candidate observer](output.hidden.md#external-observation-method-now-supported-by-these-leads), while leaving the actual Stalker phase/resource fields unresolved.

The additional pinned [SystemY0u source](https://github.com/SystemY0u/system/blob/2caf654bac3a2e86a4677df2c92f238f70a716fc/finalvdv2.lua#L1830-L1845) is another sender-only `StartStalking` block. It does not supply a persistent progress consumer or accepted effect. Repeated publication of the sender does not independently verify a server contract. The next useful source remains the owned controller/HUD consumer of `UpdateStalking`, `EvolveStage`, `ConsumeReady` or the grab-result path, rather than another generic attack table.

For a concrete existing fixture showing why nonzero target IDs do not prove an active carry/grab, read the [character-state evidence and regression cases](output.hidden.md#historical-character-state-fixture-and-attribution-limits). Keep Stalker's focused target and grab-result association separate from generic chase/carry fields. That fixture is not a Stalker activation trial.

### 1. What the implementation must actually deliver

While the local player is the current Stalker, the user holds the request key and a supported controllable Stalker phase is observed, choose an eligible target and apply the accepted camera guidance through the existing native input owner. Show the observed progress/resource state without converting an estimate into readiness. Stop immediately when the required conditions disappear.

This requires a producer, selector, controller and presentation path. Returning a `Target` from a unit test or displaying `Killer identified` is not the complete assist. A separate automatic grab is not implied by the existing request-key UI; if another accepted requirement covers it, it still needs its own verified eligibility, input and outcome contract.

### 2. Existing reuse points and gaps

| File / symbol | Reuse | Missing work |
| --- | --- | --- |
| `__mechanic_observer::Snapshot` | Current DataModel/character and killer identity | Actual ability phase, target attribution, progress/resource provenance |
| `__killer_assists::StalkerEvidence` | Activation, progress/resource and view input shape | A real observer must populate it; nonzero addresses alone are not evidence |
| `__killer_assists::StalkerController::update` | Stateful exact-subtype and target-bound selection, called by runtime | Supply independently established game observations |
| `__external_features::Features` / `__external_killers.rs` | Own current result, request episode, cancellation and status | Bind the actual game producer |
| `__external_render::killer_target` | Target marker through shared projection | Gate on current observation before calling; the helper has no timestamp parameter |
| `__runtime.rs` / existing input arbitration | Native camera/input ownership | Route requested guidance through the current owner, preserving other features |
| `__runtime_render.rs` | Visible output at current display cadence | Present accepted target/progress without a second projection pipeline |

All abbreviated files are in `src-tauri/src/games/violence_district/`. Settings already have `stalker_assist` and `stalker_key`; do not add a duplicate toggle.

The controller now checks exact Stalker subtype and separate evidence freshness. Finite progress/resource values still do not establish units or success; explicit source-bound availability is required separately. The missing game producer must establish those semantics.

The current music-based identity observer is not a resolved discriminator: the retained Stalker and Cure template roots share `Chasemusic` with two other killer roots. Follow the [identity collision evidence and implementation method](output.external_contract.md#identity-blocker-shared-music-is-not-an-exact-killer-discriminator) before treating `Killer identified` as an exact subtype observation.

### 3. Observation table to fill before controller activation

| Meaning | Candidate observation route | Required evidence | Current status |
| --- | --- | --- | --- |
| Exact local killer | Current mechanic identity plus local role/character | Same current character, no template-only activation claim | Candidate reader exists; authoritative subtype producer unresolved |
| Active/controllable phase | Current ability HUD/state or verified animation transition | Distinguish preparing, active, stopped, interrupted and recovery | Unresolved |
| Current ability target | Explicit attributable state, or a separately established acquisition rule | Target PlayerKey and character generation during the action | Unresolved |
| Progress | A readable numeric value or measured HUD fill/text | Raw units, minimum/maximum, direction and reset semantics | Unresolved |
| Resource/readiness | A separate readable resource/ready state | Consumption/replenishment and relationship to activation | Unresolved |
| Effective origin/view | Current camera/body/ability origin under verified semantics | Which view actually controls accumulation/target selection | Unresolved |
| Range/cone/visibility rule | Readable mechanic value or controlled calibration | Boundary behavior and obstruction handling for this build/mode | Unresolved |

The `StartStalking` remote name narrows discovery but supplies none of these persistent values. Do not invent `StalkMeter`, `StalkTarget`, `GrabReady`, a 150-stud range, or a health threshold from the competitor heuristic.

### 4. Bounded discovery sequence

1. Observe the current local character and visible Stalker HUD at idle. Record exact source paths, typed values, visibility ancestry and animation samples.
2. Let the user activate the skill normally while targeting one identifiable Survivor. Record the start transition, target identity, aim direction and any progress/resource changes.
3. Repeat with the target obscured, outside the candidate angle/range, and with the user releasing the skill. Identify which values stop, persist, decrease or reset.
4. Repeat with a different Survivor and after a new character/round. Determine whether progress is global, per target, per character, or otherwise scoped. Do not assume it resets on target change.
5. Separate saturation/readiness from successful action. A gauge reaching its maximum does not prove a later grab or effect was accepted.

Record raw observations first. If only HUD geometry is available, derive a normalized fill only after confirming its track endpoints, anchoring and visibility. Text percentages may be rounded; do not recover a precise threshold from rounded text alone.

### 5. Selection geometry

Let `o` be the verified ability origin, `f` the normalized controlling forward direction, and `p` a target point whose visibility was actually established:

```text
d = p - o
distance = length(d)
alignment = dot(f, d / distance)
inside_view = distance <= verified_range
              and alignment >= cos(verified_half_angle)
```

Reject zero-length/non-finite vectors. Use the verified target region rather than assuming Head always controls the mechanic. Check line of sight to that same selected point from the ability origin. An unrelated visible limb or camera ray does not prove this point is usable.

Current `select` first accepts visibility on any tracked body part and then chooses the first available point from Head/torso/root. When wiring the full mechanic, keep visibility and chosen point consistent. Do not turn an unknown visibility result into clear.

For a new target, rank eligible candidates by view alignment, then distance and stable identity, as the existing selector does. During a target-bound active attempt, preserve the observed/accepted target. Do not silently switch to a nearer candidate while carrying progress or receipts belonging to the old target. A retarget transition must follow the established game rule.

### 6. Progress and resource semantics

Maintain raw samples with source and target identity. If a calibrated numeric range exists, a display fraction can be derived as `(raw - minimum)/(maximum - minimum)` with finite and range validation. Do not silently clamp invalid raw data into a valid-looking full bar.

Compute an optional observed rate only across comparable samples: same source generation, target scope, mode, units and uninterrupted observation. A positive rate is recent accumulation, not a promise of time-to-ready. Changes in aim, visibility, range or resource can invalidate that rate immediately.

If progress stops, retain the observation and distinguish the possible reasons instead of forcing a timeout-based success. If the resource field is unavailable, keep the assist unavailable where that field is required. A cooldown display can be labeled estimated only when its start and model are established; elapsed wall time alone is not readiness.

### 7. Controller state machine

Proposed states are application states, not asserted game fields:

| State | Entry | Output / transition |
| --- | --- | --- |
| Off | Toggle disabled | Clear target/result and owned guidance |
| Observing | Enabled but required evidence unavailable | Specific missing reason, no camera guidance |
| Eligible | Request held, exact current Stalker, phase and inputs valid | Select or validate the current target |
| Guiding | Controllable phase and input ownership valid | Apply permitted native camera correction from newest target motion |
| Awaiting observation | New phase/result not yet established | No guessed activation/retry; preserve the attempt identity |
| Interrupted | Focus/request/owner/identity/critical evidence lost | Stop guidance on the next eligible control frame |

Use an attempt identity containing local character generation, ability generation and target generation. An unreadable sample suspends guidance; it does not mint a new attempt or reset success history. Resume only if continuity can be established.

Native mouse counts are not universally equal to projected pixels. Reuse the existing calibrated camera/input path and current sensitivity/FOV behavior. Do not create another fixed-gain mouse loop or make memory writes to imitate the Lua call.

### 8. Integration steps for Sol

1. Extend the existing bounded mechanic observation with an optional Stalker observation whose fields retain exact provenance. Keep unsupported data absent.
2. Add recorded-observation fixtures for idle/start/active/stop/target-change and unknown transitions.
3. Feed exact Stalker identity and independently aged evidence to `StalkerController::update`; keep local and roster motion from the same accepted frame instead of comparing target positions across independent snapshots.
4. Add per-attempt target continuity and connect valid results to `Features`.
5. Call `killer_target` only after a current-result gate, using fresh player projection.
6. Wire requested guidance into the existing input owner, with all cancellation cases from the shared contract.
7. Verify actual target acquisition/progress response in game. Keep a grab/result claim separate from input or gauge observations.

### 9. Regression and live cases

| Case | Required behavior |
| --- | --- |
| Generic Killer identity but not Stalker | No Stalker guidance |
| Request held at idle with no observed activation | No skill activation or camera guidance |
| Valid phase, unknown resource/progress | Specific unavailable state |
| Visible torso but selected Head occluded | Do not authorize Head guidance from torso visibility |
| Target switches or respawns | No transfer of target-bound progress/receipt |
| Fresh motion with stale ability state | Reject ability use without renewing its timestamp |
| Gauge resets or changes units | New comparable baseline; no fabricated completion |
| Input owner lost / focus lost / request released | Immediate cancellation of owned guidance |
| Boundary angle/range and wall occlusion | Matches calibrated mechanic behavior |
| Gauge reaches maximum | Observed progress only until separate effect evidence exists |

Live acceptance needs a controlled Stalker action showing that the selected external guidance corresponds to the actual target/phase and observed progress, plus the full cadence receipt. This document supplies no verified range, angle, charge duration, resource threshold or grab binding.
