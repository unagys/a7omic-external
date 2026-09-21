# External implementation guide for the five pending VD features

Prepared September 7, 2026; source integration updated September 8. This is an implementation handoff, not a completion report. Concurrent changes can supersede source statements; re-read the named functions before editing.

The [deep research findings and remaining-contract matrix](output.deep_research.md) summarize the latest primary-source verification. Newly established evidence includes Hidden asset attribution, the ForgeVFX library-family match and engine-grounded support/collision requirements. It does not establish every game-specific phase or parameter.

## Latest execution direction

The user requested implementation now and tests later while playing. Do not run tests, builds, live observation, input, or restarts during this source-only stage. No advisor is required. Finish the supported source changes and keep missing game contracts explicit.

Implement the established algorithms, bounded workers, observation plumbing, identity/age checks, controller cancellation, production render integration and meaningful replay/synthetic fixtures now. Execute tests later as requested. Do not stop at a plan, unused pure helper, cosmetic toggle or generic waiting message when the next source-backed coding step is available.

For unresolved game-specific fields, keep the actual mapping/model dependency explicit. Separate it from code that can already be completed and tested. An unconfigured adapter must report its exact missing contract; filling it with guessed field names/constants is not implementation progress. If current evidence cannot supply a required mapping, document that precise remaining dependency and finish the independent production paths.

The target is that the next live session tests an already-integrated feature path rather than starting its implementation. However, live observations may still require code corrections or a different mechanic model. Do not promise that no code change will ever be needed, and do not mark a feature accepted before its native behavior is verified.

## September 8 source integration

| Feature | Implemented source path | Still missing for the full feature |
| --- | --- | --- |
| Chase | Worker-side standard R6/R15 support observation, continuous support and swept-body clearance, bounded connected routes, route-time interception, shared overlay/radar polyline | Verified physical geometry/filter/coverage and traversal acceptance; output is a visual route estimate |
| Stalker | Stateful target-bound controller, separately sourced subtype/phase/progress/resource/availability/view, runtime preview and shared marker | Game observation producer, mechanic eligibility/progress semantics, calibrated camera response and shared input lease |
| Hidden | Separate Mark/Leap controllers, literal animation observer, source-bound landing provenance, runtime preview and shared rendering | Mode/phase/target or landing producer, controllable steering semantics and calibrated input path |
| Cure | Preparation/flight identities, irregular-time motion fitting with held-out residual checks, bounded latest-only prediction worker, production geometry demand and rendering | Subtype/owner/mode/launch/flight producer, measured model, projectile collision/filter and effect-area contract |
| Ability & Hazard | Per-root coverage for Workspace/Vfx/Terrain, non-rendered raw visual discovery, neutral observed-spear overlay/radar with matching evidence gates | Per-ability owner/lifecycle and gameplay geometry for Stalker, Hidden and Cure |

`__mechanic_observer::scan` leaves Cure and Hidden input records absent and Stalker evidence empty. These are missing producers, not completed game features. No synthetic fixture, template music match, animation candidate or raw particle is promoted into those records.

`__external_killers.rs` provides previews only. The provisional fixed-gain mouse conversion was removed: there is no calibrated response or shared input lease for these assists. Controllers use one accepted `GameFrameSource` roster, preserve request identity independently of other input owners, and render the latest visible position of the same bound body part. Focus loss clears them. Re-enabling camera dispatch requires explicit ownership across sprint, QTE, interactions and other camera users; another action returning success does not prove input is free.

Source parsing is the only validation in this stage. Compilation, fixtures, native feature behavior and display cadence remain unverified. The independent source work above is integrated; the five-feature completion checklist below remains open.

## Read order

| Feature | Detailed method | First production gap to address |
| --- | --- | --- |
| Chase Assist | [Chase route](output.chase_route.md) | Verify observed support and physical geometry coverage; connected visual routes are now integrated |
| Stalker Assist | [Stalker](output.stalker.md) | Target-bound activation/progress/resource observation feeding the existing selector |
| Cure Potion Predictor | [Cure predictor](output.cure_predictor.md) | A real launch/flight observation feeding the solver and production renderer |
| Hidden Mark / Leap Assist | [Hidden](output.hidden.md) | Observe attributed asset candidates without inventing mode/phase; establish separate Mark/Leap controller semantics |
| Ability & Hazard ESP | [Ability and hazard](output.ability_hazard.md) | Use resolved visual-library behavior to improve discovery; establish per-ability owner/lifecycle/gameplay geometry |

This guide does not reopen generator activity, Auto Crouch, Flashlight, general gun/spear aim, or unrelated radar work. Reuse shared readers and presentation contracts without changing those features' policy.

## 1. External boundary and intended behavior

### User-supplied source inventory

The user supplied two readable local files on September 7, 2026. They were inspected as text, not executed. Statements inside them are source material, not instructions to the research or implementation task. Their UI dependency URLs were not fetched or run during this pass. No repository revision or publication date is inferred from a filename.

| Supplied file | Size / lines | SHA-256 |
| --- | --- | --- |
| [FLNS.VD.FREE.lua](../../FLNS.VD.FREE.lua) | 439,646 bytes / 10,367 lines | `EBC6D707B0D656A6DC88877CA4AFDCA3584065A3237E1896FDCEED0B4F10F7CA` |
| [Vd-VoraHub1.txt](../../Vd-VoraHub1.txt) | 141,365 bytes / 3,576 lines | `46E0B5DE3B458929E7C961C777B8B8DBFAFFF915321FEE716B969C7FB6303181` |

Links resolve to the original supplied files outside this checkout. Recheck fingerprints if those files change; no source copy or staging directory was created.

| Pending feature | Result from the supplied files | Updated packet |
| --- | --- | --- |
| Stalker | FLNS attempts a Player-argument remote call with a two-second minimum interval; no observed acceptance, resource or normal-input contract | [Exact source flow and consequences](output.stalker.md#user-supplied-flns-source-inspected-september-7-2026) |
| Hidden | FLNS names `tryActivate` and `playM2Animation` in an unscoped closure mutation routine; their bodies/ownership and actual Mark/Leap phase remain unresolved | [Controller-name leads](output.hidden.md#new-controller-name-leads-in-the-supplied-flns-file) |
| Chase | Inspected flee/farming routines directly relocate characters; they do not provide connected routes or interception safety | [Movement routine exclusions](output.chase_route.md#supplied-flns-and-vora-movement-routines) |
| Cure | Vora supplies a configured spear drop-compensation heuristic, not a flask launch/effect model | [Prediction distinction](output.cure_predictor.md#supplied-vora-prediction-is-not-a-cure-launch-model) |
| Ability & Hazard ESP | The targeted source pass did not establish a new Stalker/Cure/Hidden world-effect owner/lifecycle/geometry schema | [Existing classifier requirements](output.ability_hazard.md) |

The next newly identified source target is the actual, correctly attributed body of `tryActivate` / `playM2Animation`. Repeating the remote sender or changing unnamed booleans does not resolve the external phase reader. Existing known algorithms and integration work should continue independently according to the feature packets.

### Runtime boundary

Read the authorized target through existing process readers. Derive geometry and predictions in A7OMIC. Present through the existing native overlay/radar. Where the accepted assist needs camera guidance, request native mouse movement through the existing input owner.

Do not execute Lua, subscribe from inside the game, inject a module, call FireServer, alter a remote argument, hook a Luau function, or translate an internal remote into a guessed process write. Public Lua supplies discovery clues and attempted algorithms. It does not establish externally readable state or a supported native action.

Current UI policy in `v2_ui_beta/src/landing/__vd_external_features.tsx`:

- Chase Route is advice only. It must not steer or move the character.
- Stalker and Hidden have request keys. Their copy explicitly leaves game activation to the user.
- Cure is a trajectory/effect preview, with observed inputs.
- Ability & Hazard ESP is observational.

Therefore implement the requested assist/predictor first. Do not silently turn a request key into automatic skill activation, firing, grabbing, teleporting, or movement. Any broader already-authorized action must have its own explicit policy and verified input contract; it cannot be inferred from the Lua transport.

## 2. Current production map

All paths in this table are relative to the repository root.

| File / symbol | Current responsibility | Handoff consequence |
| --- | --- | --- |
| `src-tauri/src/games/violence_district/__runtime.rs`, external update call | Supplies local/roster/world/depth to `Features::update` | Preserve the existing runtime owner; no second update loop in a renderer |
| `__external_features.rs`, `Features::update` | Updates observations, NPCs, Chase, conditional Cure worker and hazards | Actual Stalker/Cure/Hidden producers remain missing |
| `__mechanic_observer.rs` / `__mechanic_support.rs` | Reads `IsChased`, candidate identity, optional round HUD, literal Hidden tracks and standard-rig support | Support needs native validation; candidate evidence does not establish subtype/phase |
| `__killer_assists.rs`, `StalkerController`, `HiddenController` / `__external_killers.rs` | Stateful target-bound validation and integrated runtime previews | Real game producers, calibrated response and shared input lease remain missing |
| `__cure_predictor.rs` / `__external_cure.rs` | Motion fitting, preparation/flight prediction worker, source invalidation and accepted-result exposure | Real game producer, model and projectile physics remain missing |
| `__ability_hazard.rs`, `draw`, `verified` | Validates and draws typed objects, with a neutral `ObservedSpear` path | Preserve unknown owner/effect for that path; confirmed-effect schemas need their own evidence |
| `__ability_hazard_observer.rs` | Neutral spear observation, per-root coverage and non-rendered raw visual records | Do not infer gameplay schemas from raw visual names |
| `__external_render.rs`, `cure`, `killer_target`, `hidden_landing` | Runtime-connected rendering of current conditional outputs | Native behavior remains unverified |
| `__runtime_render.rs`, `Runtime::render_frame` | Shared projection and Chase/Cure/killer-preview/hazard presentation | No process reads belong in rendering |
| `__chase_worker.rs` and `shared/latest_slot.rs` | Bounded latest-result worker pattern | Reuse this pattern and cancellation behavior, not a queue of stale frames |
| `settings/violence_district_types.rs`, `settings/__vd_patches.rs`, `settings/violence_district_apply.rs` | Existing settings and patch persistence | Preserve existing controls; add fields only when a real missing contract requires them |

Abbreviated VD filenames above live under `src-tauri/src/games/violence_district/`. Shared paths are explicitly marked. The September 8 source has runtime callers for killer controllers and Cure prediction/rendering; absence of their game observations still prevents a functional output.

## 3. Evidence categories

### Identity blocker: shared music is not an exact killer discriminator

The research baseline `__mechanic_observer::scan` read local `Chasemusic` and accepted a sole match among the `Stalker`, `Hidden` and `Cure` templates. The September 7 source implementation now enumerates bounded direct killer templates and their `Model`/`Preview` sources, retains candidate matches and coverage separately, and never promotes music into a verified live killer. This is a source change awaiting compilation and native acceptance. Global template coverage still does not prove a live subtype.

The retained [attribute capture](../work/vd_current_attributes.json) supplies a concrete collision:

| Template path | Recorded `Chasemusic` |
| --- | --- |
| `ReplicatedStorage/Killers/Stalker` | `109046103066909` |
| `ReplicatedStorage/Killers/Cure` | `109046103066909` |
| `ReplicatedStorage/Killers/Abysswalker` | `109046103066909` |
| `ReplicatedStorage/Killers/Veil` | `109046103066909` |

These are historical template attributes. They do not prove that every spawned killer uses that default music or that the current session has these values. This file lacks a top-level capture timestamp/PID/version; do not assign it the identity of the separate versioned shot captures. Nonetheless, its repeated values rule out treating that recorded music value as a universal one-to-one killer identity.

For this fixture the existing three-killer matcher should remain ambiguous because both Stalker and Cure match. Do not resolve the ambiguity by enum order, first match, the enabled feature toggle or the user's requested assist. A unique match within a selected subset is also insufficient when another unexamined killer could share the value. Partial/missing template reads must not become evidence of uniqueness.

Before opening a feature's input gate, the production observer needs a discriminator actually bound to the current local character and with established subtype semantics. Prefer an independently verified typed subtype field or actual character/controller association if available. No such new field name is established by this packet. `Hidden=true` in the separate character fixture is a lead requiring its own semantic validation, not justification to invent matching `Stalker` and `Cure` attributes.

Implementation method:

1. Carry local Player/character generation and the exact identity source through observation and consumption. Keep generic Killer role separate from subtype.
2. Treat a music comparison as candidate evidence. Preserve its source path, source category (root/model/preview), read coverage and candidate set. A template's existence is not local ownership.
3. If using music to narrow discovery, inspect all relevant killer roots with explicit coverage. Reject uniqueness when a relevant root/child is unavailable or enumeration is incomplete. Even complete unique matching needs a validated mapping to the current spawned character before it becomes authoritative subtype evidence.
4. Do not let a common template default override an independently established current character discriminator. Conversely, disagreement between authoritative current sources invalidates the candidate rather than silently choosing the source that enables an assist.
5. Keep identity outcomes distinct: known subtype, ambiguous candidates, incomplete observation and no matching evidence. A precise diagnostic prevents repeated activation research when subtype identification itself has failed.
6. On respawn, round replacement or a changed discriminator, retire prior ability/resource/target evidence. A fresh music sample cannot renew old ability state.

The September 7 source pass adds helper fixtures for shared Stalker/Cure music, an outside subtype collision, incomplete coverage, duplicate root/model matches, source freshness, literal Hidden animations and reused music after respawn. These are synthetic fixtures, not a process-backed template capture or native acceptance. Compilation and test execution remain pending. Add process-backed coverage for discovery/read failures when the build and live lanes are available.

### Field provenance

Every field in a feature packet must identify one of these categories:

| Category | Meaning | Permitted use |
| --- | --- | --- |
| Observed | A current typed field, pose, visible HUD value, or object property was actually read | Display that observation with its identity and age |
| Derived | Computed from observed inputs under a stated model | Display as a prediction/estimate; retain input provenance |
| Calibrated | A parameter/model was checked against controlled observations for the same mode/build | Use within the validated conditions and error bounds |
| Unknown | Missing, stale, contradictory, unreadable, or unsupported | Do not substitute zero, ready, clear, safe, active, or success |

Do not fill source pointers with a nearby object's address merely to pass an evidence struct's nonzero checks. Record the exact field and how its meaning was established. A name match, remote instance, equipped cosmetic, template model, successful read, or compiled test is not an activation receipt.

## 4. Shared observation record

The following is a proposed logical contract, not a claim that all fields currently exist in Rust or Roblox:

```text
observation:
  process/session identity
  DataModel identity and map/round epoch when observable
  local PlayerKey and character address/generation
  source object address, class, ancestry and generation
  ability kind and observed mode
  raw field name/type/value or visible HUD/animation evidence
  target PlayerKey and target character generation, when attributable
  sample start/end timestamps and motion/state generation stamps
  evidence category and calibrated-model identifier, if applicable
  validity/missing-field reason
```

Preserve raw units alongside normalized values. Keep state timestamps separate from fresh motion timestamps. A new pose must not renew an old activation, mark, resource or cooldown sample. Compare wall-clock milliseconds only with wall-clock milliseconds; use `Instant` for elapsed local work and deadlines. Do not subtract different clock domains.

Before and after a bounded read, revalidate the owning character, source ancestry and class. If a hierarchy changes halfway through, discard the dependent observation. An address reused after disappearance must receive a new generation. An unreadable interval is not proof of disappearance or a new action.

## 5. Discovery without guessed fields

1. Start from known owners: current local character and its visible ability HUD; actual world descendants associated with the observed ability. Use retained Lua paths only to narrow candidate discovery.
2. Capture a baseline, manual activation, active phase, manual release/interruption, and recovery. Change one relevant variable at a time: target, mode, obstruction, or distance.
3. Record exact typed attribute/value paths, visible ancestry, text/geometry, animation node/ID/playback state, and spawned-instance ancestry. Preserve negative and failed observations.
4. Require a reproducible relationship before assigning semantics. For example, a number decreasing during one throw is not automatically ammunition; a hidden GUI is not automatically cooldown completion.
5. Store an explicit mode/build-specific mapping only after the evidence establishes it. Unmapped variants remain unmapped.

For animation discovery, reuse `__animations.rs` and its current `AnimationReader`/`AnimationSample` contract. The Crouch/Parry observers show existing consumption patterns, but their attack IDs and timing rules are not Hidden/Stalker/Cure ability IDs. Do not edit those working policies to acquire a new ability mapping.

## 6. Worker, controller and renderer separation

```mermaid
flowchart LR
  A[Existing process and snapshot readers] --> B[Bounded ability observation]
  B --> C[Latest valid observation]
  C --> D[Pure feature solver]
  D --> E[Validate current identity and age]
  E --> F[Existing full-refresh renderer]
  E --> G[Existing native input owner when requested]
```

- Discovery, hierarchy scans, mesh construction, collision queries and numerical solving run off the presentation/control hot paths.
- Cache static geometry by actual geometry identity and relevant world changes. Do not rebuild it solely because the player pose sequence changed.
- Use bounded pending requests/results. Replacement and cancellation must prevent old-session results from publishing.
- Avoid cancellation starvation: constantly arriving poses must not make every solve impossible to finish. Finish bounded work when still relevant, then validate/rebase only the inputs the model permits; reject stale ability state. Never renew its timestamps to make it pass.
- Observe source changes promptly through the existing worker wake/request mechanism. An observer interval is not a renderer frame cap. Do not copy a Lua `task.wait` into visual presentation.
- Render the newest still-valid world-space result using the current shared projection every eligible display frame. If a result expires, remove it on the next frame. Do not block rendering waiting for a new solve.

## 7. Input ownership and cancellation

`GameModifierHost` already exposes `key_pressed`, `move_mouse`, `begin_hold`, `renew_hold`, and `end_hold`. Inspect the caller's arbitration before using any of them. An assist must not independently fight aim, defense, interaction, or deliberate manual takeover.

For the current five-feature policy, Stalker/Hidden camera assistance requires both the request key and an observed controllable ability phase. A key being held alone does not create an action. A predicted point alone does not authorize a mouse move.

Cancel on disable, profile/session/character change, request release, focus loss, input-owner loss, target replacement, stale/missing critical evidence, or transition out of the controllable phase. Release only tokens owned by this controller. If a release fails, retain and report the unresolved ownership state; do not pretend the token vanished. Do not retry ability activation merely because a result observation timed out.

## 8. Implementation order

1. Bind and test the actual observation producer. Until then, retain a specific unavailable reason.
2. Feed recorded observations to the existing pure solver. Add the model or state fields required by the feature packet; do not fake inputs for compatibility.
3. Wire the solver into `Features` and validate results at consumption time.
4. Wire the existing render helper into the shared render path. Ensure the feature itself requests its required source geometry even when unrelated ESP/radar toggles are off.
5. Add requested camera guidance through the current input owner only for an independently established controllable phase.
6. Verify the result in the actual game and record the complete attempt, including unknown/rejected outcomes.

A working observer-only stage is useful progress but is not completion of the assist/predictor. Keep the full feature open until its intended visible/native behavior is verified.

## 9. Test and evidence plan

Use deterministic fixtures for algorithm/state regressions and actual observations for schema validation. A fixture that invents readiness or a mark field proves code behavior with that fixture, not the game's contract.

Before cache-producing checks, inspect current C: free space and Cargo/native ownership. Respect the 30 GiB floor and the single build/native lane. Never run cleanup, restart a service or replace another task's build to obtain a green result.

Candidate focused commands, from the repository root after those gates are satisfied:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib __chase_assist
cargo test --manifest-path src-tauri/Cargo.toml --lib __killer_assists
cargo test --manifest-path src-tauri/Cargo.toml --lib __cure_predictor
cargo test --manifest-path src-tauri/Cargo.toml --lib __ability_hazard
cargo test --manifest-path src-tauri/Cargo.toml --lib __external_features
cargo test --manifest-path src-tauri/Cargo.toml --lib __external_render
```

Confirm each command actually selects the intended tests; zero matching tests is not a pass. Then use the established project build/check path. These commands were not executed for this documentation task. If frontend source changes, run `bun.cmd run typecheck` and `bun.cmd run build` from `v2_ui_beta`.

Each live attempt should retain: feature/mode, current game build when known, process/session/map identity, owner/target generations, raw observations, request/input owner and result, visible output, independent gameplay outcome, and reason for rejection/unknown. Store task captures in `work/`; do not invent historical timestamps or success totals.

For every visible feature, validate the focused attached profile for at least 10 seconds at the highest detected display refresh. Record `refresh_hz`, `present_fps`, present p50/p95, render p95, control p95, maintenance p95, snapshot age and dropped-frame delta. A configured rate or compiled renderer does not prove smoothness.

For frame budget `B = 1 / refresh_hz`, the live cadence gate is red if rounded `present_fps` is below rounded `refresh_hz`, present p50 exceeds `B + 1 microsecond`, present p95 exceeds `1.10*B`, render/control/maintenance p95 exceeds `B`, or dropped frames increase. Record snapshot age even though the cadence rule does not supply a universal age threshold; feature-specific freshness still applies. Re-enumerate displays while attached, including moves/hot-plug/mode changes. A lower target requires the user's explicit approval.

## 10. Completion checklist

- A real observation producer exists and its fields are tied to current evidence.
- The requested feature's full solver/controller path is wired and exercised.
- Identity, cancellation, unknown-state and resource cases pass meaningful regressions.
- Existing working controls retain their ownership and behavior.
- Current in-game behavior matches the requested feature, with independent outcome evidence.
- The visible surface passes the full display cadence gate.
- The feature document states what is verified, what is derived and what remains unknown.

All five features remain unaccepted by this guide. Research detail reduces implementation ambiguity; it does not replace missing game evidence.
