# Cure Potion Predictor: Lua method and missing launch contract

Requirement: pending Cure Potion Predictor / A06. Research September 7; source integration September 8, 2026. Compilation, tests and live validation are deferred at the user's request.

The source now distinguishes `Preparing` attempt identity from `Flight` projectile identity. Subtype, owner, mode, phase, state, origin, velocity, acceleration model, flight limit and optional effect each retain provenance. Motion fitting supports irregular sample times, held-out residual checks and unchanged calibration sample ages. Worker results and cached/rendered predictions require the complete current request and geometry provenance, including effect changes.

`__external_cure.rs` owns the bounded latest-only worker and current result. Runtime requests geometry when an actual fresh Cure request exists, even with other geometry consumers disabled. The shared renderer draws a visual trajectory/impact estimate and only draws an area when separate effect evidence exists, orienting it to the impact normal. No default area radius is supplied.

The game producer remains absent: `__mechanic_observer::scan` returns no Cure request. Launch/flight/owner/mode and effect semantics still need real evidence. Point-versus-visual-triangle intersection does not establish flask-body physics or collision filtering. This is integrated conditional prediction, not a functioning in-game potion predictor.

Read the [shared external contract](output.external_contract.md) first. This packet specifies the pending external predictor. It does not authorize automatic throwing or a second gun/spear aim system.

## Actual Lua method

The [pinned VdLigit Cure branch](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L3158-L3176) intercepts an already-issued throw request. With Cure mode enabled and a cached target still parented, it treats argument 2 as the origin and replaces argument 1 with the unit direction from that origin to the target. It does not initiate the throw or compute a ballistic intercept.

The [selector](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L372-L405) chooses an alive on-screen player part near the cursor; it does not check candidate role or line of sight. Its part setting is shared with spear targeting. The [cache loop](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L3072-L3091) refreshes periodically. The throw branch does not repeat those eligibility checks. No launch speed, gravity, projectile radius, effect radius, mode schema, or result observation is established by this branch.

## Concrete implication for the unfinished native predictor

### Deep research: distinguish flask physics from visual emission

The newly found [original ForgeVFX consumers](output.ability_hazard.md#deep-research-original-forgevfx-consumers-found) match the recorded screen/emitter attributes and most of the retained module subtree. They clarify visual emission and possible Terrain-parented clones. They do not provide `Flaskhandler`'s launch model or an attributable Cure projectile/area schema.

This changes the observation design in two concrete ways. First, a later effect capture must include the exact caller's parent and potentially Terrain descendants, rather than assuming every flask/cloud is under `Workspace/Vfx`. Second, `EmitDuration`, ParticleEmitter lifetime, a survivor's debuff countdown and actual damaging-area lifetime must remain separate. None can substitute for an observed Cure area expiry.

The collision solver also needs a physics-qualified geometry source. Current render depth does not itself carry collision fidelity, groups or missing-asset coverage; see the [Chase geometry analysis](output.chase_route.md#render-triangles-do-not-establish-the-physics-collision-surface). A geometric intersection with visible triangles is an estimate until the flask's actual collision volume/filter and relevant physical surfaces are established. Do not use a correct ballistic formula to hide a wrong collision representation.

The inspected newer VdLigit file revision retained the same direction-only Cure hook. No readable preparation/cancel consumer, measured launch speed/acceleration, flask owner association or impact-to-area transition was recovered. The pre-release/flight separation and calibration method below remain implementable architecture, with those game-specific mappings explicitly unresolved.

### Supplied Vora prediction is not a Cure launch model

The supplied [Vd-VoraHub1.txt](../../Vd-VoraHub1.txt), SHA-256 `46E0B5DE3B458929E7C961C777B8B8DBFAFFF915321FEE716B969C7FB6303181`, has `SpearAimbotCalc` at lines 2577-2588. It assumes an origin two studs above the character root, uses configured spear gravity/speed with fallbacks 50/100, estimates time as straight-line distance divided by speed, and raises the aim point by `0.5 * gravity * time^2`. `UpdateSpearAim`, lines 2590-2619, selects a nearby Survivor and points the camera at that result.

This is a spear aiming heuristic. It supplies no Cure projectile identity, preparation/release state, actual flask origin, measured velocity/acceleration, collision shape, mode, persistent effect or area radius. Its straight-line travel-time estimate is not a solved ballistic intercept. Do not copy the origin offset or numeric fallbacks into Cure, and do not treat camera pointing as observed projectile flight.

The supplied FLNS file's targeted Cure/flask/potion search also produced no launch implementation. This records the scope of this inspection, not proof that no relevant dependency could exist elsewhere. The established direction-hook lead above and the calibration/flight method below remain the applicable Cure packet. No normal throw or calibration trial was performed.

The September 8 source replaces the former projectile-only input with preparation and flight variants. A preparation attempt no longer needs a fictitious projectile, and effect area is optional. Both variants still require actual independently sourced launch or flight state before yielding an estimate.

Keep two observation phases distinct when wiring the actual feature:

- **Before release:** identify the current owner, ability mode, aiming origin and calibrated launch model. The identity must represent the current preparation/aiming attempt. Do not invent a spawned projectile address to satisfy the existing struct.
- **After release:** bind the actual projectile generation and observed motion. Compare its trajectory and impact against the preview; reject mismatched mode, owner or generation.

The Lua direction is a discovery lead for launch orientation, not launch velocity. A unit vector has no speed information. A moving-target solution still requires travel time, while an area preview additionally requires an independently established area shape and lifetime. Do not infer those from a cosmetic particle envelope.

Required evidence before activation: mode-specific launch parameters, real origin, release timing, collision behavior, effect boundary, and owner association. Required cases: stationary/moving target, obstructed throw, changed mode, canceled preparation, owner respawn, and actual impact versus preview.

The research pass changed no live state. The later source integration above is implemented but uncompiled. The remaining producer dependency is a readable launch/ability implementation or controlled observation, not another direction-only hook.

## Retained native discovery evidence

The [retained field capture](../work/vd_shot_fields_1788665858278.json) records 2026-09-06 03:37:38.278 UTC (`captured_at_ms=1788665858278`), PID 64588 and client `version-e7d81637d42c4b23`. It is historical object discovery, not an observed throw. Addresses in that file must never be reused in a new process.

An actual controller location is recorded: `PlayerScripts/Mechanics/Cure/Flaskhandler`, class `LocalScript`, beneath a `Cure` Folder. [The separate attribute capture](../work/vd_current_attributes.json) corroborates the path under `LocalPlayer/PlayerScripts/Mechanics/Cure/Flaskhandler`. Script-instance existence does not expose its source or executable behavior to the external observer.

Under `ReplicatedStorage/Remotes/Killers/Cure/`, the field capture records these RemoteEvent children:

| Child | Source-discovery purpose, not an asserted phase contract |
| --- | --- |
| `PrepareFlask` | Locate the preparation consumer and any persistent pre-release state |
| `VisualizeFlask` | Locate the visual projectile/preview consumer and externally observable objects |
| `ThrowFlask` | Corroborates the exact route name used in the inspected Lua hook |
| `CancelFlask` | Locate cancellation effects so a stale preview can be invalidated |
| `inject` | Separate ability route; do not conflate it with throwing |
| `corpse` | Separate effect/interaction lead; its semantics and owner relationship remain unknown |

The controller and listed events all report `attributes.status=no_attribute_component`. They do not provide launch speed, gravity, origin, radius or event payloads. The PlayerScripts scan reported 86 visited nodes and the Remotes scan 405, both without truncation or depth cuts; the Killers-template scan was truncated and cannot establish exhaustive absence.

The attribute capture also contains `LocalPlayer/PlayerGui/pcprompts/Frame/cureinject`, a TextLabel and a child named `Q` of class ImageLabel, plus the console prompt counterpart. No visibility/input semantics are established by those entries. Do not infer the throw key from that ImageLabel name or use an injection prompt as a flask-preparation signal.

Implementation research can now target the `Flaskhandler` consumer and the prepare/visualize/cancel observable effects rather than searching arbitrary projectile names. A public `Flaskhandler` search in this pass returned unrelated software; no game controller source was recovered.

## Detailed external implementation

### 1. Required output and phases

The complete feature must produce a useful current trajectory/impact preview from established launch data, then verify it against actual flight and impact. Preserve three distinct meanings:

| Phase | Identity | Truthful output |
| --- | --- | --- |
| Preparing / before release | Current owner, ability mode and preparation attempt | Predicted trajectory only if a launch model/origin is established before release |
| In flight | Actual projectile instance and generation, owner and mode | Observed position plus forward prediction from current flight state |
| Impact / persistent effect | Attributable impact/effect instance and lifecycle | Observed effect footprint/expiry if established, distinct from the earlier prediction |

Do not populate a pre-release preview with a fake projectile pointer. Do not retain a released projectile's original launch position while pairing it with a newer velocity and calling the pair a current flight state. A prediction must state its time origin.

### 2. File and type map

| Existing file / type | Current purpose | Required integration |
| --- | --- | --- |
| `__cure_predictor::Identity` / `Phase` | Preparation attempt versus projectile/generation, owner and mode | Bind actual preparation and flight producers |
| `__cure_predictor::Sample` / `PredictionRequest` | Independently sourced launch/flight state and optional effect | Populate from observations and validated model calibration |
| `__cure_predictor::predict` | Analytic point-trajectory/triangle intersection; bounded sampled display path | Add only the collision/model detail actually established |
| `__cure_predictor::Prediction` | Visual impact point/normal/time, path, optional effect and full request/geometry provenance | Establish actual projectile collision and effect meaning |
| `__external_features::Features` / `__external_cure.rs` | Own worker, current request/result, invalidation and status | Bind the actual game producer |
| `__external_render::cure` | Integrated trajectory, impact and optional normal-oriented area outline | Verify against actual flight and area observations |
| `__runtime.rs` / `__runtime_render.rs` | Conditional Cure geometry demand and shared presentation | Verify native behavior and cadence |

These filenames live under `src-tauri/src/games/violence_district/`. A current sourced Cure request now requests depth independently of Chase/general visuals. A dormant toggle with no request does not start heavy geometry work.

The renderer now accepts the honest preparation/flight identity and revalidates the full request and geometry at consumption. Production wiring exists; execution and game-source correctness remain unverified.

### 3. Observation and calibration ledger

| Needed quantity | External evidence to collect | Invalid substitute |
| --- | --- | --- |
| Owner/mode | Current character/mode state and projectile association | Nearest killer or potion color alone |
| Release origin | Actual spawned projectile position at release, or a validated attachment/pose transform | Camera position assumed equal to the hand |
| Launch direction | Observed initial trajectory and controlling pose/view | A remote name treated as a readable direction field |
| Initial speed | Time-stamped displacement or a verified velocity field | Veil speed or arbitrary 200 studs/s |
| Acceleration/model | Multi-sample trajectory and/or established physics/controller data | Global gravity assumed to apply to a scripted projectile |
| Inherited owner motion | Stationary and moving launch comparisons | Unconditionally adding local velocity |
| Collision body | Verified flask collision size/shape and behavior | AOE radius used as projectile radius |
| Effect area | Actual effect schema/geometry and controlled boundary observations | Particle spread used as damage radius |
| Lifetime/mode change | Real lifecycle and transition evidence | A fixed timer copied from an advertisement |

Retain raw positions, velocities, timestamps, source paths, mode and object generation. A field read must survive ownership/ancestry validation. Do not match a projectile to an owner solely because it appeared nearby when multiple actors can throw.

### 4. Fit the model before using it

Start by testing whether constant acceleration describes the observed flight. In world coordinates:

```text
p(t) = p0 + v0*t + 0.5*a*t*t
```

Fit each axis against time-stamped samples using the same time origin. With equal sample spacing `dt`, a diagnostic acceleration estimate is:

```text
a = (p2 - 2*p1 + p0) / (dt*dt)
```

For irregular intervals or noisy observations, fit the position polynomial over multiple samples rather than applying that equal-spacing formula. Keep residuals and sample timing uncertainty. Validate the fitted model on held-out trajectory samples and a separate throw, not only the points used for fitting.

Only reduce the model to `a=(0,-g,0)` after horizontal acceleration and residuals are consistent with that assumption. Speed changes, homing, bounce, scripted phase changes or significant drag require their actual model. Do not hide model mismatch by increasing an arbitrary prediction tolerance.

Calibrate separately by mode and relevant equipped/rig variant. Compare stationary and moving launches before deciding whether owner velocity is inherited. A model valid for one mode must not silently carry over after a mode switch.

### 5. Predict from a coherent current state

For a constant-gravity mode with a current position/velocity sample:

```text
p(t) = current_position + current_velocity*t + (0, -0.5*g*t*t, 0)
v(t) = current_velocity + (0, -g*t, 0)
```

Here `t=0` means the observation timestamp, not the original release. If extrapolating from observation time to presentation time, record that extrapolation and use a bounded, calibrated age. Do not extrapolate through a possible unobserved collision or expired projectile.

Before release, derive `p0` and `v0` from the established preparation state and mode-specific launch model. Recompute when aim, origin, owner motion or mode changes. If those inputs are not observable/calibrated, the pre-release preview is unavailable even if an in-flight predictor can work.

### 6. Collision method and numerical accuracy

1. Build/reuse the current transformed collision geometry off the render path. Keep static geometry cached and dynamic blockers attributable to their current generations.
2. Use a spatial broad phase to select triangles along the predicted travel region. Test the earliest time of contact, not the nearest triangle by distance from the origin.
3. Use the real collision volume. A centerline intersection is a point-projectile approximation; it can miss a grazing flask hit. Sweep the established sphere/capsule/shape when the game uses one.
4. Choose temporal subdivision from trajectory curvature and a geometric error bound, not effect radius. For constant acceleration, the maximum deviation between the parabola and one endpoint chord is `|a|*dt*dt/8`. Therefore require `dt <= sqrt(8*epsilon/|a|)` when acceleration is nonzero, together with collision-volume and obstacle-resolution constraints.
5. Refine a candidate collision interval until its positional/time uncertainty satisfies the measured acceptance bound. Near a tangent, a plain chord can miss contact; use conservative bounds followed by refinement.
6. Stop at the first supported collision or known lifetime limit. If the world coverage or work budget ends first, report the unverified remainder instead of declaring a landing.

The research baseline solver used `aoe_radius*0.25` to choose a distance step and intersected endpoint chords with triangles. The September 7 source implementation replaces impact decisions with analytic constant-acceleration point/triangle intersections and chooses the earliest positive supported contact. Display-path subdivision is separate from effect radius. Neither the point model nor the supplied visual triangles establish the actual flask collision body or physical collision filters. The 4,096-segment display bound is an implementation budget, not a game flight limit. This implementation has not been compiled or tested against live flight.

If the real flask can hit characters, include the relevant current character collision observations in the model. A world-only intersection must not claim the exact impact when a survivor can intercept it. If character collision semantics remain unknown, identify that limitation explicitly.

### 7. Impact and effect rendering

Retain impact point, time, surface normal and kind, plus the geometry/model generation used to derive them. An impact on a wall is not automatically a valid horizontal ground landing.

The current renderer draws a circle in XZ at the landing Y. Use that only when the actual effect is an established horizontal circular area. For a surface-aligned effect, use the support plane; for a constrained ground area, respect its actual shape and relevant walls/floors. Do not draw a danger disk through ceilings or infer penetration.

Keep the predicted area visually distinguishable from an observed spawned effect. After impact, transition to the hazard observer only when owner/mode/instance association is established. Disappearance of the projectile alone does not prove where it broke or that an area exists.

### 8. Optional targeting relationship

The predictor itself does not need to choose a Survivor. If the accepted Cure aim path later consumes it, a constant-velocity target has `q(t)=q0+u*t`; a ballistic intercept must use the same launch/flight model and collision checks. A unit direction toward the target's current position is not moving-target prediction.

Do not add automatic throwing while implementing this preview. Do not route Cure through Veil constants because both throw an object. Reuse mathematical utilities only when their assumptions match the established Cure mode.

### 9. Proposed observation-to-output sequence

```text
if disabled or wrong current owner/mode:
    clear prediction and attempt association
else:
    consume latest coherent ability/projectile observation
    if required inputs or collision coverage are missing:
        publish exact unavailable reason
    else:
        solve in bounded worker against matching geometry
        validate owner, mode, object generation and age at consumption
        publish world-space trajectory and stated uncertainty
        render with the current shared camera projection
```

Changing mode, character, map, launch identity or geometry invalidates dependent results. A newer pose does not renew an old mode/resource sample. Do not keep a trajectory visible because its old struct still passes a nonzero-pointer check.

### 10. Synthetic regression fixtures

The following numbers are mathematical test data, not Roblox/Cure constants:

```text
p0 = (0,3,0)
v0 = (6,4,0)
g = 10
ground = y=0

impact time = (4 + sqrt(76))/10 = approximately 1.271780 s
impact x = approximately 7.630679
```

At a wall `x=3`, contact occurs at `t=0.5`, with center Y=3.75 under the point model. That wall contact must precede the floor result when the wall covers that height.

| Case | Expected result |
| --- | --- |
| Synthetic unobstructed arc | Matches analytic ground intersection within declared numerical error |
| Wall before floor | Earliest wall impact returned |
| Grazing edge with finite flask radius | Swept volume detects contact missed by centerline |
| Same origin/velocity but changed mode | Old model/result rejected |
| Current velocity paired with original release origin | Rejected as incoherent time origin |
| Wrong owner / reused projectile address | No cross-attempt result |
| Missing speed/gravity/area data | Specific unavailable output, no borrowed defaults |
| Irregular sample times | Fit uses actual times |
| Non-ballistic recorded trajectory | Model validation fails instead of producing a confident arc |
| Pre-release with no actual projectile | Honest preparation identity or unavailable; no fake pointer |
| Unknown character collision / incomplete world coverage | No exact-impact claim |
| Impact on wall/ceiling/slope | Effect shape follows its established contract |

### 11. Live acceptance packet

Retain separate throws for calibration and validation. Record mode, owner and projectile identities, launch origin, time-stamped flight, predicted impact/time, actual first impact, effect boundary/lifetime and error. Include changed aim, moving owner, a moving target when relevant, wall/slope impacts and cancellation before release.

Agree numerical error bounds from the observed mechanic and intended display precision before claiming acceptance; do not pick an arbitrary permissive threshold afterward. A close-looking arc alone does not establish the area effect or ownership. Complete the full cadence gate with Cure enabled independently of unrelated visual toggles.
