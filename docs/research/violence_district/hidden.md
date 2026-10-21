# Hidden Mark / Leap: source coverage

Requirements: K08 and K09. Both remain pending. Research September 7; source integration September 8, 2026. Compilation, tests and native validation remain deferred at the user's request.

`HiddenController` now separates Mark target selection from Leap landing preview, preserves independent identity/phase/view/landing provenance and binds attempts to exact sources. `__external_killers.rs` owns controller state and feeds validated previews into the shared runtime renderer. Mark uses the exact visible body part; Leap retains its own observation time and distinguishes an observed landing from a derived estimate.

The literal animation observer remains a candidate producer. `__mechanic_observer::scan` does not yet populate `HiddenEvidence`; no Mark/Leap phase or landing is fabricated from those assets. Production camera dispatch is absent pending calibrated input and shared ownership. Leap also lacks established steering semantics, so a landing point cannot authorize guidance.

Read the [shared external contract](external_contract.md) first. Current Hidden request-key copy leaves Mark/Leap activation to the user. The implementation below is requested guidance and preview, not remote dispatch or automatic skill activation.

## Retrieval result

- Refetched [BOLONG's current default-branch section](https://github.com/pozzi300-droid/BOLONG-HUB/blob/main/scripts/ViolenceDistrict.lua#L6910-L6938). Returned file blob SHA: `03062f04202d987595c8ffc2f46a07755a22c55d` (a blob identifier, not a commit). The Leap property is still joined to a variable identifier. The M2 button still attempts an empty table plus `false`. This refresh supplies no repaired Leap syntax or mark-target schema.
- [Fluorine's publisher listing](https://scriptblox.com/script/CURE-Violence-District-Fluorine-Hub-Auto-kill-all-escape-auto-generator-Auto-Parry-223512) specifically advertises aim assistance triggered by selected Mark/Leap animations. That is an advertisement, not observed Lua behavior.
- Its [raw entry](https://rawscripts.net/raw/CURE-Violence-District-Fluorine-Hub-Auto-kill-all-escape-auto-generator-Auto-Parry-223512) points to `https://root.s3ren1ty.xyz/v2/files/srn/Loader.lua`. The web reader rejected opening that URL. No payload, animation IDs, or targeting implementation was retrieved or executed.
- A repository-scoped search for Hidden/Leap in `amyyzing/violence-district` returned no results. Broader searches did not produce another usable Hidden Lua implementation in this pass. These are bounded search results, not proof that none exists.

## Decision for the pending work

The useful unresolved lead is the animation-triggered aim method. It must distinguish Mark from Leap and identify the actual controllable phase. An animation starting does not establish that steering remains effective throughout the action.

For Mark, the missing evidence is the activation identity, steering window, target eligibility, and resulting target-bound mark. For Leap, it is the activation identity, steering window, actual travel model, collision and supported landing. Do not reuse one guessed trajectory for both.

The initial source search did not establish an ability phase schema. Later asset attribution supplied the three literal candidates described below. The September 7 source implementation now reads those local tracks through the existing version-gated animation reader when Hidden Assist is enabled. The mechanic snapshot retains character, track/node/animation identity, playback position/speed and observation time. Status explicitly keeps Mark/Leap phase and killer identity unverified; disabling the feature or changing the source clears prior observations. This observation path does not call the requested-guidance helpers or enable game input. Next source work still needs a readable controller or controlled phase evidence; repeating loader and manual-button sources will not resolve that mapping.

## Additional repository check

### New controller-name leads in the supplied FLNS file

The supplied [FLNS.VD.FREE.lua](../../../../FLNS.VD.FREE.lua), SHA-256 `EBC6D707B0D656A6DC88877CA4AFDCA3584065A3237E1896FDCEED0B4F10F7CA`, contains `Fn.StartLeapBypass` at lines 3047-3079. It scans `getgc(true)` for Lua closures whose debug names equal `tryActivate` and `playM2Animation`, caches them as Leap/M2 functions, and periodically changes every true boolean upvalue in those closures to false. It does not contain those functions' bodies in this block.

These are new exact consumer-name leads, not verified function ownership or a cooldown schema. The scan does not constrain script path, environment, character, prototype identity or caller. A generic `tryActivate` in another controller could match. It also starts discovery only when both caches are absent; one cached result does not cause the missing function to be rediscovered. A cached closure is not tied here to the current character/controller generation.

The block does not identify which boolean is cooldown, readiness, an active attempt, cancellation, or another guard. Resetting all true booleans cannot establish the original state machine or correct activation semantics. Its `task.wait(0.1)` is a mutation-loop delay, not evidence of a steering window. The associated `Bypass Cooldown(Hidden)` toggle at lines 8018-8023 explicitly has `Disabled = true`; presence in the file does not demonstrate working behavior.

Next source work should resolve the actual bodies and ownership of `tryActivate` and `playM2Animation`, then trace their normal input callers, preparation/animation transitions, cancellation/endlag and observable outputs. Connect them to the independently captured `preparem2`/`endlag` instances only if the actual source establishes that relationship. The file supplies neither animation IDs nor the Mark/Leap launch, target or landing contract.

For this external application, do not scan or mutate Lua closures/upvalues, invoke these functions, or infer readiness from a boolean's position. Use the controller source, if obtained, to identify externally observable state and retain the independent Mark/Leap phase methods below. Useful source-review controls are same-name closures in unrelated scripts, a controller replaced on respawn, only one discovered function, and several true booleans with different meanings. These controls expose ambiguity; they are not a bypass implementation plan.

The separate `pozzi300-droid/violence-script` repository contains a file explicitly named `ViolenceDistrict_clean.lua`. Its [pinned Hidden section](https://github.com/pozzi300-droid/violence-script/blob/3b5811395c85814e64a032376033d9ddc3ce7813/scripts/ViolenceDistrict_clean.lua#L5708-L5720) still references the joined property `LeapN0pxXlzxOQ`; renaming the local variable did not restore the intended remote name. The M2 branch still supplies an empty table and `false`. The filename is not evidence of a repaired ability implementation. The complete 6,109-line text yielded no additional Stalker/flask/potion/hazard implementation matches in this pass.

Other newly inspected source candidates supplied no usable Hidden controller:

- [mikeymousee entry](https://github.com/mikeymousee/ViolenceDistrict/blob/52ff7bb683a13fe16b1961d08653e9094da908ed/coxkdkissks.lua): fetched text is an obfuscated payload, not readable ability logic.
- [Dhammmm11 entry](https://github.com/Dhammmm11/violence-district/blob/a1854135bf0d015c6075b0684af03a46be31f9b3/main.lua): fetched text is also obfuscated.
- [ibraandria entry](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua): readable Veil spear code; no matches for the five pending feature families searched. No spear work was started.
- `Pandu-Hub12/PanduHub` tree at `1ef7f234899ad41066d1c17e5b8998a1712ef259` contains only a README and UI library. `sadboy-dev/ViolenceDistrict` tree at `c69de580b0c09a4d4e774d093aa06a3cb935c769` lists general aim/heal/generator/ESP modules; no named Hidden module was present. Tree listings alone do not prove absence of indirect behavior.

No payload was executed or deobfuscated. These findings remove specific source candidates from immediate follow-up; they do not establish functioning Mark or Leap assistance.

## Retained native discovery evidence

### Deep research: independently attributed animation candidates

On September 7, 2026, the public Roblox asset metadata was retrieved independently of the script's labels. All three entries below report `AssetTypeId=24`, creator group `VIOLENCE DISTRICT`, `CreatorTargetId=8818124`, and a verified creator badge.

| Asset ID / primary metadata | Exact asset name | Created UTC | Updated UTC |
| --- | --- | --- | --- |
| [98163597193511](https://economy.roblox.com/v2/assets/98163597193511/details) | `Hiddenm2` | 2025-04-25 20:56:06.533 | 2025-04-26 14:41:37.557 |
| [113255068724446](https://economy.roblox.com/v2/assets/113255068724446/details) | `Hiddenlungehold` | 2025-04-22 21:22:58.260 | 2025-05-26 16:17:55.057 |
| [74968262036854](https://economy.roblox.com/v2/assets/74968262036854/details) | `HiddenAttack` | 2025-04-22 21:25:18.373 | 2025-04-26 14:41:46.693 |

This establishes asset attribution and distinguishes M2 from a named basic attack/lunge. It does not establish which assets the current build plays, whether M2 is the accepted Mark action, or that any of them is a separate Leap. No separate Leap-named asset was found within the supplied FLNS 23-entry animation table; that bounded table is not the game's complete animation inventory.

There is also an actual readable third-party animation consumer: [Neko `LogicFunction.lua`, pinned revision](https://github.com/nyatoru/sdfkjsdjfghsdfhsdjfgsdjkfskfjskdfhkjdsfhkdjsfhksdhfkisd/blob/e0c4d3e6294b62da58681b6232809159b231acc4/Neko_HubGui/LogicFunction.lua#L279-L323) identifies `98163597193511` as a dash-windup candidate and schedules a parry. Its [Animator subscriptions](https://github.com/nyatoru/sdfkjsdjfghsdfhsdjfgsdjkfskfjskdfhkjdsfhkdjsfhksdhfkisd/blob/e0c4d3e6294b62da58681b6232809159b231acc4/Neko_HubGui/LogicFunction.lua#L129-L149) pass the playing asset ID and Player to callbacks. This is observer logic, not the game controller's source.

The consumer's `0.775`-second delay, 10-degree facing heuristic and 1.4-second retrigger guard are its own parry policy. They do not establish a Mark windup, steering lock, Leap cooldown or valid hit cone. Its LOS helper uses the global nearest killer, while a delayed callback carries a particular Player; do not copy that mismatch into the target-bound ability observer. Existing working parry behavior is outside this research change.

#### External observation method now supported by these leads

1. Reuse `__animations::AnimationReader` on its supported client layout. Its current source gates the ring layout to `version-e7d81637d42c4b23`; a new client layout needs its own validation. Do not call `Animator.AnimationPlayed` from inside Roblox.
2. Compare the numeric `AnimationSample.id` exactly. Record the literal observed asset identity first, such as `Hiddenm2 observed`; do not rename it `Mark active`, `Leap ready` or `steering allowed` until that mapping is established.
3. Bind each sample to the current Player/character/Animator and `(address, node, animation, id)` identity. Preserve `playing`, `looped`, `time_position`, `speed`, acquisition interval and observation quality. An asset name alone must not override failed owner validation.
4. Maintain an observed playback episode separate from the asset ID. A new node, restart or reused address must not inherit the last target or receipt. If the observer missed the real onset, record first-observed time instead of inventing an exact activation timestamp.
5. Keep the M2 candidate, basic-attack and lunge samples separate. The reader's generic `named_attack` flag is not a complete ability-mode classifier and must not be the sole admission rule for an exact M2 candidate.
6. Correlate independently observed normal input, mode/resource state, motion and attributable target effect with repeated candidate playbacks later. Only that evidence can promote the neutral observation into the actual Mark/Leap state machine below. A pause, speed change, cancellation or animation blend is not equivalent to fixed wall-clock progress.

This is enough to specify a concrete candidate observer and its provenance without guessing a field name or activation delay. It is not enough to enable requested camera guidance yet. Deterministic cases should cover the three distinct asset IDs, identical IDs on another owner, paused/restarted tracks, an unsupported client layout, missed onset, and no new acceptance from a repeated ring sample.

The [retained field capture](../../../work/vd_shot_fields_1788665858278.json) was taken at 2026-09-06 03:37:38.278 UTC (`captured_at_ms=1788665858278`, PID 64588, client `version-e7d81637d42c4b23`). It establishes historical instance paths/classes, not a current session or action outcome.

Under `ReplicatedStorage/Remotes/Killers/Hidden/` it contains:

| Child | Observed class | Targeted next question |
| --- | --- | --- |
| `M2` | RemoteEvent | Which normal Mark phase/input and persistent effect use this route? |
| `highlight` | RemoteEvent | Is there an attributable target highlight/mark consumer? |
| `endlag` | BindableEvent | Which persistent recovery state follows it? |
| `preparem2` | BindableEvent | Is there an earlier readable preparation signal before direction locks? |
| `Leap` | RemoteEvent | Which current launch/animation/landing state corresponds to normal Leap? |
| `m2HitVM` | RemoteEvent | Does a separate viewmodel/effect transition correlate with contact? |

These question labels are hypotheses from the names, not verified behavior. All listed nodes report `no_attribute_component`; the capture supplies no event payloads or active-state values. The intact `Leap` instance path is independently observed here, even though the competitor Lua property remains malformed. This does not repair or validate that Lua call.

The Remotes enumeration was complete within its stated scope (`visited=405`, no truncation/depth cuts). Do not reuse captured addresses, call the events, or label `highlight` as a confirmed mark. Start source/HUD/animation-consumer discovery from `preparem2` and `endlag` when resolving the controllable phase.

## Historical character-state fixture and attribution limits

The separate [attribute capture](../../../work/vd_current_attributes.json), `objects` entry `Actor/2`, records the following values together in one serialized record:

| Attribute | Recorded value | What this record does not establish |
| --- | --- | --- |
| `Hidden` | `true` | Mark preparation, Leap availability or the controllable phase |
| `IsChasing` | `true` | An active ability attempt or accepted mark |
| `ChaseTargetUserId` | Nonzero numeric ID | That the chased player is the marked target |
| `IsCarrying` | `false` | Why a related target ID remains populated |
| `CarriedSurvivorId` | A different nonzero numeric ID | A currently active carry, successful grab or current ability target |
| `isMoving`, `isvaulting`, `Immobile` | All `true` | A single coherent, currently controllable motion phase |
| `IsStunned` | `false` | General permission to steer or use either skill |

This file does not contain a capture timestamp, PID/version field or durable player mapping at its top level. The retained [probe source](../../../work/vd_logic_probe.py) constructs `Actor/<index>` from a bounded Players enumeration; that index is not a UserId and cannot be reused across captures as player identity. Do not attach this record to the explicitly versioned shot-capture session without separate provenance. It is a historical observation fixture, not a controlled ability trial.

The record demonstrates why a nonzero association ID alone is insufficient for an active-state decision. It does not establish whether the ID was retained intentionally, temporarily stale, or sampled across a transition. Likewise, the three motion flags do not prove a game bug: individual external reads are not an atomic game snapshot, and the flags' exact consumer semantics remain unresolved.

### Producer rules justified by this fixture

1. Resolve the current Player and character generation before reading ability state. Never use `Actor/2` or another enumeration index as the application identity.
2. Keep chase target, carried target and marked target as separate typed associations. `ChaseTargetUserId` and `CarriedSurvivorId` must not populate Hidden's mark association or Stalker's focused target merely because they are nonzero.
3. Require the established active phase as well as the matching association. In a fresh record with `IsCarrying=false`, a nonzero `CarriedSurvivorId` must not by itself emit `grab accepted` or `carrying`. Do not clear or overwrite the game attribute to reconcile it.
4. Preserve each field's observation interval, read status and character identity. Revalidate identity at publication. If required phase fields change during acquisition, discard that candidate or publish the phase as unresolved under a bounded retry policy.
5. A second equal read is a consistency check, not proof of atomicity. Use an actual verified game generation counter if one exists; do not invent one or stamp independent old fields with the camera's current timestamp.
6. Until a mode-specific controllable phase is established, these generic flags must not open the Mark or Leap guidance gate. `Hidden=true` plus `IsStunned=false` is insufficient. Inconsistent or unresolved required phase evidence cancels current guidance and releases only this feature's owned input through the shared controller.

### Regression cases to derive from the retained record

| Case | Expected result |
| --- | --- |
| `IsCarrying=false`, carried ID nonzero | No accepted-grab/current-carry claim from the ID |
| Chase target and carried target differ | No merging or nearest-target replacement of their associations |
| `Hidden=true`, no verified Mark/Leap phase | Identity may be observed; ability guidance stays unavailable |
| `isMoving=true`, `isvaulting=true`, `Immobile=true` with no resolved phase | No guessed free-steering phase |
| Same `Actor/2` label in two independently enumerated captures | No asserted player continuity |
| Character generation changes while fields are read | Candidate discarded; prior target/phase not carried forward |
| Fresh view paired with the old record | No renewal of phase or association freshness |

These are implementation and test inputs, not tests executed by this research pass. No actual Hidden Mark/Leap activation or successful Stalker grab is established by this fixture.

## Detailed external implementation

### 1. Keep two independent ability contracts

Mark and Leap must not share one guessed activation flag, timing profile or trajectory. They may reuse observation/geometry utilities, but each needs its own mode, controllable phase, eligibility and outcome evidence.

| Requirement | Mark | Leap |
| --- | --- | --- |
| Activation | Exact current mode/phase | Exact current mode/phase |
| Guidance target | Eligible attributable Survivor when the mechanic supports targeting | Current intended landing/direction under the established mechanic |
| Geometry | Chosen target region, obstruction and any movement corridor | Full travel envelope, collision and supported landing |
| Result | Attributable mark/effect on the intended target | Actual movement and supported landing, separate from any impact effect |
| Cancellation | Request/focus/target/phase/resource loss | Request/focus/phase/source/landing validity loss |

An animation label alone cannot fill all of these fields. A predicted landing is derived evidence; it is not a native ready signal or proof the skill is available.

### 2. Existing file and data map

| Existing source | Reuse | Remaining work |
| --- | --- | --- |
| `__mechanic_observer.rs` | Current character/DataModel and killer identity | Add actual Hidden phase/mode observations with provenance |
| `__animations.rs`, `AnimationReader::read` | Reads animation node/ID/playback metadata externally | Establish exact Hidden mappings and phase semantics for the current supported layout |
| `__killer_assists::HiddenEvidence` | Activation/mode/view/landing input shape | Populate it from real producers; track independent evidence ages |
| `__killer_assists::HiddenController::update` | Stateful exact-subtype Mark/Leap validation, called by runtime | Supply real mode/phase/view/landing observations |
| `__external_features.rs` / `__external_killers.rs` | Own latest Hidden result, attempt and cancellation state | Bind the actual game producer |
| `__external_render::killer_target`, `hidden_landing` | Integrated shared runtime rendering with freshness checks | Validate native output against the real mechanic |
| `__runtime.rs`, current native input owner | Requested camera guidance | Add only phase-valid guidance without fighting existing features |

Abbreviated paths are under `src-tauri/src/games/violence_district/`. `hidden_assist` and `hidden_key` already exist in settings/UI.

The controller now enforces exact Hidden subtype and independently aged source records. Landing output retains the landing's own observation/derivation age; refreshing the view does not renew it. The actual mode/phase and landing producers remain absent.

### 3. Establish animation identity without guessed IDs

Capture, for each manual Mark and Leap trial:

```text
local PlayerKey and character generation
ability mode observation and its source
AnimationSample: address, node, animation, id, playing,
                 looped, time_position, speed
visible ability HUD state, with ancestry and raw values
position/velocity, controlling view, input timing
target identity or intended landing where applicable
```

The current animation reader is explicitly version-gated to its supported client ring layout. Reuse that guard; do not force an unsupported layout to return plausible tracks. Preserve `None`/unavailable when reading fails.

Identify a new action by a verified start/restart transition of the same observed track/phase, not merely by seeing an animation ID again. Reused node addresses, paused tracks, looped tracks, time reversals and unreadable gaps need explicit handling. A read gap must not rearm a repeated action automatically.

Compare idle/basic-attack/Mark/Leap/recovery samples. Require a mode-specific mapping that survives repeated observations and changed targets. Competitor attack tables and animation-name substrings are not enough to label a new Hidden ability.

### 4. Determine the controllable phase

Do not assume guidance is effective during the entire animation. For each ability, establish whether direction is sampled at activation, after preparation, continuously, or in another observable phase.

Use controlled normal input with a recorded view change at distinguishable phases. Compare actual movement/target effect. Retain uncertainty in input and observation timing; do not infer a one-frame boundary from a slow capture.

Once established, express phase limits using observed animation/state progression. Playback speed changes mean animation time and wall-clock time differ. A mapping based on time position must account for current speed and pauses. Prefer an actual state transition when available.

If the skill locks direction before the external observer can reliably identify the phase, record that limitation. Do not call post-lock camera movement functional assistance. The next useful observation is an earlier persistent preparation signal, not a more aggressive arbitrary mouse gain.

### 5. Mark target method

1. Require current Hidden identity, valid character/action state, request key, verified Mark phase, and any established resource/eligibility conditions.
2. Select current eligible Survivors from the shared roster. Keep exact player and character generations. Reject downed/dead/carried states according to the verified Mark contract; do not copy a numeric health threshold from a hub.
3. Choose a target point inside the actual accepted region. Confirm visibility/obstruction to that same point from the controlling origin. Do not accept Head based only on a visible unrelated limb.
4. Apply verified range/cone rules in world space. If travel occurs, compute reach/contact from the established motion model and actual movement corridor. Screen distance alone cannot establish a valid hit.
5. Bind the target to the attempt. If the mechanic allows retargeting, apply only its observed transition; otherwise cancel guidance rather than changing an active attempt's target silently.
6. During the controllable phase, request guidance through the existing native owner using current target motion and the calibrated camera path. After direction lock, stop corrective guidance that cannot affect the action.

For a model with known windup `w` and travel time `t`, a constant-velocity target estimate is `q=q0+u*(w+t)`. Both `w` and `t` must come from the observed mode/model. This equation is a prediction assumption, not an established Hidden mechanic. Revalidate collision and target continuity over the relevant interval.

### 6. Mark observation and result

Track the mark as its own observed relationship:

```text
mark identity = owner character generation
                + target character generation
                + source/mark generation
```

The selected target, a submitted camera correction, a changed animation or a health decrease alone does not prove a mark. Require the established mark state/effect and its owner/target association. Another actor's effect must not confirm this attempt.

Retain the actual mark lifecycle: observed active, observed removed/expired, or unknown because observation was lost. Do not hardcode the community's duration or treat first observation as exact creation time. Unknown mark state must not authorize a follow-up action requiring a mark.

### 7. Leap travel and landing method

There are two valid evidence routes; keep their provenance explicit:

- **Observed preview:** the game exposes a current landing marker with established meaning. Read its identity, transform, mode and timestamp, then independently validate relevant support/collision. A cosmetic cursor is not automatically a real landing offer.
- **Derived preview:** a mode-specific launch/kinematic model has been established. Compute the trajectory from current origin, view and motion against current geometry. Do not fabricate `landing_source` as though the computed point came from a game instance.

If neither route exists, landing remains unavailable. The pure helper's input requirements should be represented honestly, including a derived-model identity when that is the supported route.

For derived travel:

1. Establish whether the path is ballistic, constant-speed, phase-driven or otherwise scripted. Fit/validate the actual model; do not transplant Cure/Veil gravity or speed.
2. Determine the real collision envelope and whether direction can change during flight. A point ray along the view cannot prove the full body clears an obstacle.
3. Sweep the body along the supported trajectory, including sides and overhead clearance. Check the first collision in time.
4. Resolve a supported landing surface on the correct floor. Require enough footprint support and body/headroom clearance, not just one center point touching a triangle.
5. Distinguish traversable landing, wall impact, ceiling hit, unsupported edge, void and unknown coverage. Do not label each collision as a successful landing.
6. Include actual surface motion when the mechanic can land on moving geometry, or explicitly mark that case unsupported until its model exists.

Terrain, walls and character interaction must follow the actual collision contract. If their behavior is unknown, do not infer penetration from an internal script's label or an old change log.

### 8. State and cancellation

| Application state | Evidence | Permitted output |
| --- | --- | --- |
| Observing | Identity present, ability contract incomplete | Specific missing observation; no guidance |
| Preparing | Current mode and a verified preparatory phase | Supported target/landing preview |
| Guiding | Request held, controllable phase, current inputs and input ownership | Native camera assistance only |
| Locked / traveling | Direction control ended or flight phase observed | Updated observational preview when supported; no ineffective steering |
| Result observed | Attributable mark or landing state | Corresponding observed result |
| Interrupted / unknown | Critical evidence lost or attempt changed | Clear stale guidance/result; retain honest unknown outcome |

A release/disable/focus loss must stop owned guidance even if an animation continues. Do not restore a historical camera direction over the user's newer manual movement. A rejected/unknown outcome does not authorize another Mark or Leap activation.

### 9. Integration order

1. Acquire real mode/animation/phase evidence and encode exact mappings with fixtures.
2. Add separate Mark and Leap optional observations to the existing bounded observer/result flow.
3. Validate exact Hidden identity and independent state ages before the pure helper.
4. Make selected-point visibility consistent. Add target-bound attempt state for Mark and source/model-bound landing state for Leap.
5. For a derived landing, extend the evidence type to preserve actual derivation provenance and timestamps. Do not fill an observed-source field with an arbitrary nonzero address.
6. Store valid results in `Features`; clear them on every relevant identity/phase change.
7. Route target/landing render helpers through `__runtime_render.rs` using current projection.
8. Add phase-valid requested guidance through the current input owner, then verify the actual Mark/Leap behavior.

### 10. Regression matrix

| Fixture | Expected behavior |
| --- | --- |
| Basic attack animation near a Mark ID/name | No ability classification without mapping |
| Mark track pauses, resumes or speeds up | Correct phase, no wall-clock-only assumption |
| Same node reused for another ability | New identity/mode, no stale target/landing |
| Unreadable track interval | No fabricated restart or repeated activation |
| Request held before manual skill activation | No automatic Mark/Leap activation |
| Valid Mark target loses line of sight | Follow established cancellation rule; no clear-by-default |
| Mark target respawns or changes role | Reject old attempt association |
| Fresh view with stale landing | Landing rejected without refreshed timestamp |
| Clear center ray but body hits ceiling | Leap rejected by swept volume |
| Landing on a narrow edge or wrong floor | Unsupported landing, not success |
| Mode switches during pending solve | Old result discarded |
| Input owner lost during guidance | Owned guidance stops without fighting another feature |
| Predicted mark/landing without observed result | Remains prediction, not confirmed effect |

### 11. Native acceptance

Record Mark and Leap independently. For Mark, show the actual phase, selected target, effective guidance window and attributable mark result. For Leap, show actual travel, first collision and supported landing versus prediction. Include misses, wall/ceiling contacts, target/mode changes, manual cancellation and focus changes.

The animation-candidate section now establishes exact asset IDs and creator attribution. It still does not establish the current Mark-versus-Leap mapping, control-lock times, range, speed, resource cost, cooldown, mark duration or native activation binding. Those cells remain explicit research dependencies, not TODOs to fill with guesses. Run the shared full-refresh cadence gate after the producer/controller/render path works.
