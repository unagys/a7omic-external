# Ability & Hazard ESP: reject generic effect classification

Requirement: pending Ability & Hazard ESP. Research September 7; source integration September 8, 2026. Tests and live validation are deferred at the user's request.

The observer now records per-root coverage for Workspace, Vfx and Terrain, with `Missing`, `Complete` and `Unavailable` kept distinct. Raw visual records retain node generation, ancestry, class/name and optional position in a non-rendered collection. No raw visual automatically becomes a Stalker, Cure or Hidden effect.

Observed spear rendering remains neutral. Overlay and radar require the same observed schema, workspace lifecycle source, exact case-insensitive name, raw-observed evidence and visual-only geometry. Gameplay effect kinds require their own owner/lifecycle/schema evidence; no new Stalker/Cure/Hidden classifier was established. These source changes have not been run against the current game.

Read the [shared external contract](external_contract.md) first. This packet covers real ability/effect observation on existing ESP/radar surfaces; it does not introduce a generic particle ESP or another dashboard.

## Current implementation update

A concurrent source handoff added `__ability_hazard_observer.rs`, `Kind::ObservedSpear`, `Features::update_hazards`, and radar handling. These files were re-read after the handoff. The observer discovers an exact-name, case-insensitive `SpearProjectile` Model under the current Workspace and publishes current visible part geometry through a latest-slot worker. Its status explicitly leaves owner and effect unknown.

Preserve this neutral observation path. It is an explicit exception to the confirmed-effect schema requirements below: it may show an observed spear without asserting ownership, allegiance, damage, readiness or a hazard radius. Do not relabel it as a confirmed hazard or hide it solely because its unknown owner is not populated. The pending Stalker/Cure/Hidden effect schemas still require their own evidence.

The sender reported rustfmt parse-only checks, not Cargo/test execution. This research pass did not run those checks. A current storage read showed C: 24.15 GiB free, below the 30 GiB build floor, so compile/test acceptance remains pending. Do not use this historical free-space value instead of checking again before a future build.

## Historical native effect coverage and exact observation leads

These are retained observations from September 6, 2026, PID `64588`, build `version-e7d81637d42c4b23`. They are not a current session, a controlled Cure/Hidden/Stalker activation, or gameplay acceptance.

### Captured roots and their limits

The initial [capture](../../../work/vd_shot_fields_1788665858278.json) did not traverse `Workspace/Vfx`. Its `Workspace/Weapons` branch visited only the root. That does not establish absence of effects in other branches. Its complete `PlayerScripts` and `ReplicatedStorage/Modules` branches establish the consumer names below, while `ReplicatedStorage/Killers` was truncated at 800 nodes and `ReplicatedStorage/Items` had four depth cuts.

Ten subsequent `work/vd_shot_fields_*.json` captures did traverse `Workspace/Vfx`, from [1788665922642](../../../work/vd_shot_fields_1788665922642.json) through [1788669350204](../../../work/vd_shot_fields_1788669350204.json). Each recorded six nodes, `truncated: false`, zero depth cuts and no capture errors. The recorded address sequences were identical. This establishes repeated snapshots of those identities, not uninterrupted observation between snapshots or the absence of transient effects between them.

| Exact relative path under `Workspace/Vfx` | Class/count | Recorded attribute names |
| --- | --- | --- |
| Root | Folder, one | No attribute component reported |
| `ScreenEffect` | Part, one | `Enabled`, `OffsetPosition`, `OffsetRotation`, `PartDistance`, `PartScale` |
| `ScreenEffect/fireRealistic` | ParticleEmitter, two distinct addresses | `EmitCount`, `EmitDelay`, `EmitDuration`, `TimeScale_Duration`, `TimeScale_End`, `TimeScale_Start` |
| `ScreenEffect/Realistic Flame Candle` | ParticleEmitter, two distinct addresses | Same six emitter attribute names |

The final capture records the Part as anchored, at approximately `(-93.1594, 1.0, 46.6275)`, with zero linear velocity. This is a historical pose, not a spawn location to hardcode. Neither the flame names nor an anchored Part proves decorative or harmful behavior. Keep this fixture unclassified until its role is established.

Two sibling instances share each emitter path string. A path-keyed map would silently collapse four emitters into two. Preserve instance address plus session/generation identity and parent identity; treat names and paths as nonunique metadata. The same address across sparse snapshots does not rule out reuse.

### Why `matches: []` does not mean missing effect state

The retained [capture script](../../../work/vd_shot_fields.py) lists all attribute names but saves values only when its shot-oriented `terms` regex matches the name. That filter contains terms such as `shot`, `projectile`, `target`, `velocity` and `origin`; it does not match the effect names in the table. Consequently, these snapshots contain names with empty `matches` arrays, not observed false/zero values. The script decodes selected `bool` and `double` payloads and preserves other selected payloads as undecoded bytes. Do not infer a Vector3 or duration unit from an attribute name.

For the later observation pass, make requested attribute coverage explicit and include the exact names above. Keep separate outcomes for absent, present but filtered, unsupported type, read failure and successfully decoded value. Record the reported type and acquisition time with every value. Custom `Enabled` and `EmitDuration` attributes are not automatically native emitter properties, gameplay activation or remaining lifetime. Their consumers must establish their meaning first. Do not change or run the historical script as part of this research packet.

### Exact consumers to resolve before defining a classifier

The initial capture contains these instances, but no source text or invocation payload:

| Observed script path | Next evidence needed |
| --- | --- |
| `PlayerScripts/Mechanics/Cure/Flaskhandler` | Actual flight/impact object construction, parent, mode/owner association and retirement |
| `PlayerScripts/Mechanics/Abyss/ProjectileHandler` | Whether it creates the relevant ability effect and how projectile/area phases differ |
| `PlayerScripts/Mechanics/Veil/ProjectileHandler` | Relationship to the independently observed spear, without inventing its owner/effect |
| `PlayerScripts/Mechanics/holywater/visualizer` | Distinguishing this other visualizer's objects from Cure objects |
| `ReplicatedStorage/Modules/EmitModule`, `EffectUtility`, `ForgeVFX` | Actual callers and interpretation of emission/transform attributes, if readable source becomes available |

These names are source-discovery leads, not proof of call relationships. Do not classify all objects made through a shared effect module as one ability. If its source remains unavailable, retain the missing mapping explicitly and use controlled before/activation/flight/impact/retirement observations later. Include another player's effect and these repeated `ScreenEffect` instances as classification controls. Require an attributable transition before upgrading a candidate to any of the five requested effect kinds.

### Implementation consequences already supported by this evidence

1. Preserve duplicate sibling names in the discovery snapshot and deduplicate only by verified instance generation.
2. Publish scan completeness per root. An unvisited root, a complete empty root and a root containing unclassified objects are different states.
3. Preserve attribute coverage independently of attribute values. A shot-filtered capture cannot answer an effect-activation question.
4. Keep effect property units and custom-attribute semantics unresolved until the consuming logic or controlled observation establishes them.
5. Keep the neutral observed-spear path operational while the additional effect schemas remain unresolved.

Useful regression fixtures are the duplicate-name emitters, the present-but-filtered `Enabled` attribute, a missing `Vfx` root scan and a complete six-node scan containing no classified hazard. None should create an owner, damage radius, expiry or confirmed gameplay effect.

## Lua evidence

### Deep research: original ForgeVFX consumers found

The original [ForgeVFX repository](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/README.md) identifies itself as the emit module for zilibobi's VFX Forge plugin. The inspected revision is `f3faf4f42ce4e87d9748c3ac4763e2cc039a0512`, committed July 26, 2026. This is a behavior reference, not a proposed application dependency or code transplant.

The retained VD `ReplicatedStorage/Modules/ForgeVFX` subtree contains 34 descendant ModuleScripts. A comparison with this revision's `src` tree matched 32 relative module paths exactly, including `effects/screen`, `effects/particle`, `mod/attributes` and `emitters`. The two remaining observed paths are `pkg/Promise` and `pkg/Shake`; they are dependency paths not present as source files in that `src` listing. Together with all eleven matching screen/emitter attribute names, this is strong evidence of the library family. It does not identify the exact loaded VD revision or prove a particular gameplay caller used it.

| Primary source | What its code establishes | External interpretation |
| --- | --- | --- |
| [screen.luau, lines 9-43](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/effects/screen.luau#L9-L43) | Reads custom `Enabled`, `PartScale`, `PartDistance`, `OffsetPosition`, `OffsetRotation`; sizes/positions the Part from camera FOV, viewport and camera pose | Candidate screen-relative effect container, not a measured world danger volume |
| [screen cleanup/render subscription, lines 19-55](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/effects/screen.luau#L19-L55) | Retains original pose/size/group, changes the collision group while used, restores them on cleanup and updates on render steps | A stationary retained pose could be an inactive/restored container; camera-following geometry needs its own visual interpretation |
| [particle.luau, lines 13-69](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/effects/particle.luau#L13-L69) | Applies emission delay/count/duration and time-scale parameters; emission and remaining particle lifetime are handled separately | Emission duration is not a gameplay area lifetime; stopped emission does not alone mean all particles or gameplay effects ended |
| [attributes.luau, lines 34-65](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/mod/attributes.luau#L34-L65) | An explicit cache function can remove instance attributes into an internal table and leave a `U` cache ID | Missing attributes may have another explanation if this function/version is actually in use; `U` is not an owner, ability or lifetime ID |
| [emitters.luau, lines 60-88](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/emitters.luau#L60-L88) | For a particle template outside Workspace, clones its ancestry, parents it under `Workspace.Terrain`, and retires the shared ancestor after its scoped uses finish; already-world instances follow another path | Include Terrain descendants in bounded discovery when tracing this library; scanning only `Vfx` or `Weapons` is incomplete |

The library separates custom attributes from native properties. In particular, the screen Part's custom `Enabled` attribute selects screen-effect behavior. The ParticleEmitter's native `Enabled` property controls emission. Neither has established VD damage/ability semantics. Store source kind explicitly, for example attribute versus native property, rather than merging equally named fields into one active flag.

The [author's screen documentation](https://docs.zilibobi.dev/vfx-forge/effects/screen_effect/) describes a camera-front container but labels `PartScale` as `Vector2`; the pinned code uses a three-component scale in the size multiplication. The [particle documentation](https://docs.zilibobi.dev/vfx-forge/effects/particle/) describes `EmitDuration` as a delay, while the source uses it for an emitting interval. Resolve these differences from the exact deployed revision and observed runtime types. Do not guess a decoder from the documentation label.

#### External method from the newly resolved library behavior

1. Record the library-family fingerprint separately from the game build and the observed effect's identity. Structural similarity permits a targeted hypothesis, not an automatic `CureArea` classification.
2. Discover relevant descendants of both the known effect branch and `Workspace.Terrain`, plus the exact caller's established parent when obtained. Preserve per-root completeness and duplicate-name identities. Do not classify all Terrain children as effects.
3. For a screen-container candidate, compare its current transform/size with the camera-relative construction using observed typed parameters. Keep the result as screen-relative visual evidence. Do not project its camera-sized rectangle onto the map as a danger radius.
4. For an emitter, keep configuration, actual emission state, remaining visual particles, instance lifetime and gameplay-effect lifetime as separate fields. The source's visual stages can guide observation, but the game caller must establish which, if any, is gameplay-active.
5. If a supported consumer caches attributes, retain a specific configuration-unavailable reason. Do not inspect the Lua cache, mutate `U`, or use an arbitrary cache ID as provenance. The inspected Vfx snapshots did not themselves establish cache use.
6. Preserve template-to-clone association only when observed or established by the matching caller. Matching names, temporal proximity or sharing the same Terrain ancestor is not enough to infer owner or ability.
7. Upgrade to a requested hazard kind only after the existing schema gates also establish owner/ability, active lifecycle and relevant geometry. The source found here still has no Cure damage radius, Stalker focused target, Hidden marked target or Leap landing result.

Add source-derived regression fixtures for a camera-sized ScreenEffect, native `Enabled=false` with a visual tail, a configuration cache with unavailable values, two emissions sharing an ancestor, a Terrain-parented clone, and a restored inactive container. These fixtures verify the observer's interpretation and coverage; they do not prove current VD gameplay effects.

The retained FIKO Lua has a broad no-fog filter: `nfIsCandidate` and `nfHandle` accept every ParticleEmitter, alongside atmosphere/cloud and postprocessing classes. See [the pinned artifact](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT#L574-L604).

That code removes visual objects. It is not a hazard classifier and establishes no damage, owner, shape, active interval or effect radius. Its broad descendant subscriptions must not become a rule that labels every particle as a live hazard.

The same source's `Abysswalker.corrupt` allowlist entry belongs to an incoming notification listener. It supplies an ability-name lead, not the identity or geometry of a resulting world object. An ability notification and a nearby effect appearing are insufficient on their own to prove causation.

## Pending implementation contract

Current `__ability_hazard.rs` can render typed observations with identity, owner, schema, active state and geometry; `__external_features.rs` still reports that a verified lifecycle schema is needed. This is rendering scaffolding, not an established world classifier.

The next useful source must identify a concrete spawned object and how its owner, activation and expiry are represented. Preserve the association from ability attempt to spawned instance generation. Separate visible effect bounds from gameplay effect bounds, and distinguish projectile flight, impact and persistent area phases.

Accept a classifier only after it distinguishes the real effect from map decoration, another player's effect, template/preview instances, inactive remnants and reused addresses. Keep unrelated visual effects unclassified. Missing geometry must not create a guessed danger radius.

No supported hazard object schema was established in this pass. No runtime code, particle state or game input was changed.

## Detailed external classifier and lifecycle method

### 1. Feature contract

Show only an established live ability/effect with current identity, ownership, lifecycle and geometry. Preserve the difference between an observed effect and its inferred gameplay danger. A visible object can be real while its damage radius, allegiance or expiration is unknown.

The current user-facing control requires a schema-verified object with stable owner/lifecycle/geometry. Under that policy, unsupported objects remain absent from the gameplay overlay. Keep their raw candidate evidence in diagnostic captures rather than inventing a label/radius to make the toggle appear productive.

### 2. Existing types and their limits

`__ability_hazard.rs` currently defines:

| Type/field | Current use | What it does not prove |
| --- | --- | --- |
| `Kind::{StalkerFocus,CureFlask,CureArea,HiddenMark,HiddenLeapLanding}` | Label/color categories | That any current game object matches one of them |
| `Object.address/generation` | Instance identity | Continuous lifetime across streaming loss or address reuse |
| `schema: u64` | Nonzero schema identifier gate | Correctness of a schema assigned arbitrarily |
| `observed_name/observed_class` | Recorded source metadata | Gameplay meaning from a name/class alone |
| Owner fields | Player/character association | Attribution from nearest-player distance |
| `lifecycle_source`, `active` | Current active-state gate | Exact creation time or damage-active interval |
| `geometry` | World-space part bounds for drawing | Exact gameplay effect shape |
| `Snapshot.unavailable` | Whole-snapshot availability | Per-kind coverage when only some kinds are supported |

`draw` renders screen-space bounds after `verified` checks the supplied metadata. `Features::set_hazards` accepts a supplied snapshot; it is not itself a world observer. `__runtime_render.rs` and radar sources already have consumers. The newly added neutral spear producer is described above. The remaining production work for the five target effect kinds is their own trustworthy producer/schema, not another rectangle renderer.

### 3. Schema record to establish for each supported kind

Use a small explicit registry only after a real mapping is established. This is a proposed application record, not a list of existing game fields:

```text
schema:
  stable schema identifier and applicable game/mode version
  allowed source root/ancestry and instance class
  required distinguishing properties and raw types
  owner association rule with source evidence
  identity/generation rule
  activation/deactivation and disappearance semantics
  geometry source, shape, units and coordinate transform
  gameplay meaning supported by evidence
  unsupported/missing cases
  calibration/capture references
```

A schema should explain why the object is this effect and why a visually similar object is not. Do not use fuzzy names such as `contains("poison")`, color alone, every ParticleEmitter, or every model near a killer as the classifier.

The current struct requires an attribute source. If a real verified effect expresses identity/lifecycle through another source, represent that provenance explicitly when extending the type. Do not insert an unrelated nonzero attribute address merely to satisfy `verified`. Preserve strict meaning while supporting actual evidence shapes.

### 4. Discovery and association procedure

1. Record a complete baseline of the bounded relevant world branch before a controlled manual ability. Include scope boundaries and whether enumeration completed.
2. Observe spawned/reparented/changed candidates during activation, flight, impact and recovery. Record exact path/class, parent generation, transforms, attributes/value types, visible state and owner references where available.
3. Compare a no-ability/control interval, the same ability from another owner, another mode and a decorative lookalike. These controls prevent proximity/color coincidence from becoming a false schema.
4. Establish a repeatable owner relationship. Prefer an explicit stable owner reference or a verified owner-bound ancestry/creation rule. Temporal proximity alone is a candidate correlation, not a supported owner.
5. Track each effect through deactivation, expiry/destruction and a new attempt. Identify whether the game reuses an instance, pools it, reparents it or creates a new one.
6. Validate actual effect geometry and gameplay meaning independently. A visible cloud or trail is not automatically its hit/damage volume.

FIKO's incoming `Abysswalker.corrupt` name can narrow an observation trial, but it supplies no spawned object class, owner field or volume. Add a new Corrupt kind only after that distinct schema exists; do not force it into CureArea or label arbitrary darkness as a hazard.

### 5. Bounded external observer

Reuse the current process/instance reader and latest-slot worker patterns. Maintain an index keyed by current instance identity and generation for established source roots. Broad initial discovery is bounded and off the render path; steady-state observation should track the relevant active objects rather than rescanning every descendant every frame.

For every observation, preserve:

```text
source session/DataModel/map epoch
owner PlayerKey and character generation
effect source address, class, parent and generation
schema/mode
raw activation/lifecycle values
first_seen, last_seen and current sample timestamp
whether the observation scope was complete
current transform and actual geometry source
evidence level and specific missing reason
```

Before publishing, verify owner/source continuity and reject torn observations. If a scan is truncated or fails, absence in that scan is unknown, not removal. If the complete relevant scope no longer contains an object, retire its current observation according to the established streaming/lifecycle contract. A later reused address must not revive the previous effect's age, owner or state.

Moving hazard geometry must be sampled as one current generation of tracked motion. Do not round-robin moving effects and divide each object's update rate by object count. Static geometry may be cached separately; its pose and lifetime must remain current.

### 6. Lifecycle states and time semantics

| Application state | Evidence | Overlay behavior |
| --- | --- | --- |
| Candidate | Discovered but schema/owner/meaning incomplete | Diagnostic only under current policy |
| Active observed | Full schema and fresh active state | Render established label/geometry |
| Inactive observed | Actual schema says inactive | Remove active marker on next eligible frame |
| Missing/unknown | Failed, partial or stale observation | Hide expired marker; preserve unknown cause |
| Retired | Established end/removal or identity replacement | Drop active record and dependent associations |

`first_seen` is an observation time. It is not exact creation time. If a complete prior sample proved absence, creation can be bounded between the two samples; an incomplete prior scan supplies no such bound. Do not show exact remaining lifetime by subtracting first-seen age from a guessed duration.

Only show expiry/countdown when the source or a validated lifecycle model establishes it. Preserve the difference between an observed inactive field, a destroyed instance, leaving replication range, and the observer losing access. None should silently become a confirmed hit or kill.

### 7. Cross-feature relationships

| Relationship | Required association | Invalid shortcut |
| --- | --- | --- |
| Cure flight -> Cure area | Same verified throw/owner/mode and attributable impact/effect transition | Any green cloud near the predicted landing |
| Hidden attempt -> Hidden mark | Exact owner and marked target generations | The currently selected target is assumed marked |
| Hidden landing preview -> actual landing | Current mode/attempt and observed travel result | A predicted point is emitted as a live world object |
| Stalker target/progress -> focus marker | Established target-bound active observation | Nearest Survivor while Stalker toggle is enabled |

Predicted landing areas belong to their prediction result, with derived provenance. Observed world hazards belong to the hazard snapshot. Keep these categories distinct even when they share a visual style. Reuse the same association record where appropriate; do not duplicate contradictory owner/lifecycle state in two workers.

### 8. Geometry and floor handling

1. Transform source geometry into world coordinates using the current instance pose. Distinguish local-space mesh bounds, world-space part size and actual effect parameters.
2. Use the established shape: volume, surface footprint, trail, projectile or target marker. A screen rectangle is a label enclosure, not the hazard's physical boundary.
3. For radar, project actual world geometry onto the correct floor/support relation. Do not flatten an upstairs effect into a downstairs danger region merely because XZ overlaps.
4. If a gameplay area is blocked/clipped by walls or follows a surface, model those rules only after they are established. Do not imply wall penetration from a circular visual outline.
5. If only a visible effect boundary is known, label that meaning without claiming damage reach. Under the current strict schema policy, unsupported gameplay geometry remains unavailable.

Avoid generating world obstacles from hazard visuals automatically. Whether an effect blocks movement, hurts, slows, blinds or is decorative is a separate established property. Chase/interception must not treat every visible effect as solid geometry.

### 9. Production wiring

| File | Work to perform |
| --- | --- |
| Existing mechanic observer or a narrowly scoped VD effect observer | Read established schemas off the hot path; publish bounded latest results |
| `__ability_hazard.rs` | Keep typed object validation; extend provenance/shape/lifecycle only for actual supported schemas |
| `__external_features.rs` | Own the producer and current snapshot, clear per session/disable, expose useful coverage/missing reasons |
| `__runtime.rs` | Ensure required world data is supplied when Ability & Hazard ESP is enabled independently |
| `__runtime_render.rs` | Continue consuming current accepted snapshots without memory reads |
| Existing radar worker/source | Render correct footprint/floor/identity with the shared player/world projection |

Do not set a global unavailable flag that accidentally suppresses all verified kinds because one optional kind remains unknown. Preserve per-kind coverage and per-object validity if multiple kinds are supported. Conversely, do not report the whole feature fully supported after implementing only one kind; list its verified coverage.

Use a specific status such as `Cure area schema unavailable` when that is the blocker. Generic `waiting` text should not conceal which producer/field is missing from Sol's implementation work.

### 10. Regression matrix

| Case | Expected result |
| --- | --- |
| Decorative ParticleEmitter with matching color/name | Unclassified |
| Template/preview under ReplicatedStorage | Not a live world hazard |
| Two owners produce nearby effects | No nearest-owner attribution |
| Object address reused after retirement | New generation, no old lifetime |
| Failed or truncated scan omits an object | Unknown, not confirmed destruction |
| Pooled object deactivates then reactivates | Correct new/continued lifecycle according to established schema |
| Fresh transform with stale activation | No renewed active timestamp |
| One supported kind and one unsupported kind | Verified objects may render; coverage remains partial |
| Predicted Cure impact with no observed area | Prediction remains separate; no fabricated area object |
| Same XZ on two floors | Correct floor relationship |
| Owner respawn/map replacement | Old effects/associations retired or revalidated by real schema |
| Scene has many moving effects | Latest generation sampled without per-object round-robin lag |
| Real instance disappears through streaming | No false expiry or gameplay-success claim |

### 11. Live acceptance

For each claimed kind, retain at least one positive lifecycle and meaningful negative controls: decorative lookalike, wrong owner, inactive remnant, pooled/reused instance and different floor where applicable. Record actual active boundaries, owner/mode, identity transitions, first/last observed timestamps and exact source fields.

Acceptance is per schema/kind. A rectangle around a model, a nonzero schema ID or a successful draw test does not establish a functioning hazard classifier. Verify the actual overlay and radar presentation while the control menu is closed and run the complete cadence gate with the feature independently enabled.
