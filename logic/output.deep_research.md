# Violence District: deep research findings and implementation dependencies

Research date: September 7, 2026. Source integration update: September 8. Audience: implementation and validation in the current A7OMIC checkout.

## September 8 integration status

The independent source paths are now integrated: connected visual Chase routes with worker-read standard-rig support, stateful Stalker/Hidden preview controllers, preparation/flight Cure prediction with a bounded worker, and per-root hazard discovery with neutral observed-spear rendering. The [shared contract matrix](output.external_contract.md#september-8-source-integration) identifies each implemented path and remaining producer.

All 26 selected Rust feature/integration files were accepted by parser-only `rustfmt --emit stdout --config skip_children=true`; this neither writes formatting nor checks Rust types. No Cargo, rustc, tests, build, live process observation, gameplay input or cadence validation ran in this source stage, following the user's instruction to test later while playing.

The full five-feature request remains incomplete. Stalker and Hidden have no authoritative ability-state producer; Cure has no real preparation/flight request producer. Chase uses visual geometry without complete physical collision/filter/coverage evidence. Hazard discovery has not established Stalker/Cure/Hidden gameplay schemas. The provisional mouse gain was removed, and production killer controllers remain preview-only pending calibrated input and shared ownership. These are source/mechanic gaps, not merely tests left to run.

The sections below retain the September 7 research evidence. Statements about that baseline are historical; the integration status above and updated feature packets describe the September 8 source.

## Direct result

The research found stronger primary evidence for Hidden animation candidates, the original visual-effect library used as a strong family match, and Roblox support/collision semantics that materially affect the route and prediction methods. It did **not** recover all of the game's ability controllers or establish all live parameter values. In particular, Stalker resource/acceptance, Hidden Mark-versus-Leap phase/steering rules, and Cure launch/impact/area contracts remain incomplete. No native behavior, build or gameplay test was executed by this research pass.

Read the [shared implementation contract](output.external_contract.md), then the relevant feature packet. Known algorithms and independent production plumbing can proceed now; unresolved game mappings must retain their exact missing reason rather than guessed constants.

## What changed and what Sol can use

| Feature | Newly established evidence | Concrete external method | Remaining game contract |
| --- | --- | --- | --- |
| [Chase Assist](output.chase_route.md) | Current source already contains initial-floor anchoring and direct-segment interception. Roblox distinguishes root clearance from root dimensions and physical collision from visual mesh geometry. | Observe rig-correct support separately from body clearance; qualify corridor geometry and filters; use connected routes and route-time interception. Preserve the two repairs already present. | Current VD rig/body/support values, physical geometry coverage, valid traversal edges/timing and native route acceptance |
| [Stalker Assist](output.stalker.md) | Supplied sender attempts `StartStalking(Player)` with a nominal two-second minimum interval. Two attributed Stalker assets are named attack/lunge, not stalk/grab. | Keep current owner/subtype validation, target-bound attempts and independent phase/progress/resource observations. Do not promote attack animation or send success into acceptance. | Actual normal input, phase and target acquisition, progress/stage/resource consumer, range/LOS rules and accepted grab/result |
| [Hidden Mark/Leap](output.hidden.md) | Roblox metadata attributes `98163597193511` to `Hiddenm2`, distinct from `Hiddenlungehold` and `HiddenAttack`. A readable third-party consumer listens for that M2 asset. | Reuse the version-gated external animation reader and track an owner-bound playback episode under the literal asset identity. Keep requested guidance closed until mode/controllable phase is established. | Whether the candidate is current Mark, the separate Leap mapping, direction lock/cancel rules, target-bound mark and travel/landing model |
| [Cure Potion Predictor](output.cure_predictor.md) | Existing readable Cure code changes direction on an issued throw; supplied Vora code is a spear heuristic. ForgeVFX explains visual emission, not flask physics. | Separate preparation and observed flight identities; fit/validate a mode-specific launch model; sweep the physical projectile against qualified collision geometry; associate impact with a real area observation. | Actual origin, velocity/acceleration, release/cancel state, projectile identity/owner, collision/filter and damaging-area shape/lifetime |
| [Ability & Hazard ESP](output.ability_hazard.md) | Eleven captured attribute names and 32 source-module paths match original ForgeVFX consumers. Visual clones can be parented under Terrain. | Preserve per-root coverage, duplicate identities, attribute/property distinctions and visual versus gameplay lifetimes. Treat camera-front screen geometry separately from world effects. | Exact per-kind owner/ability/lifecycle/gameplay geometry; the library alone does not identify a Cure cloud, Stalker focus or Hidden mark |

## Strongest evidence

### Hidden asset identity is now independently attributable

The [Roblox metadata for 98163597193511](https://economy.roblox.com/v2/assets/98163597193511/details) names the asset `Hiddenm2` and attributes it to the verified `VIOLENCE DISTRICT` group, `CreatorTargetId=8818124`. [113255068724446](https://economy.roblox.com/v2/assets/113255068724446/details) is `Hiddenlungehold`; [74968262036854](https://economy.roblox.com/v2/assets/74968262036854/details) is `HiddenAttack`. Metadata was independently retrieved on the research date. The detailed packet preserves creation/update dates.

The [pinned Neko consumer](https://github.com/nyatoru/sdfkjsdjfghsdfhsdjfgsdjkfskfjskdfhkjdsfhkdjsfhksdhfkisd/blob/e0c4d3e6294b62da58681b6232809159b231acc4/Neko_HubGui/LogicFunction.lua#L279-L323) observes the M2 asset for a parry heuristic. Its timing and angle values are not the game's controller parameters. Asset identity is therefore a useful observation lead, with a deliberately separate unresolved gameplay mapping.

### The visual-library source now explains the captured attributes

The [original ForgeVFX screen consumer](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/effects/screen.luau#L9-L43) uses the five captured screen attributes to position/size a Part relative to the camera. The [particle consumer](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/effects/particle.luau#L13-L69) uses the six captured emission/time-scale attributes. A library-family match is strongly supported by the retained module tree; the exact deployed revision and gameplay caller remain unverified.

The [emitter dispatcher](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/emitters.luau#L60-L88) adds a specific discovery lead: some visual clones are parented under `Workspace.Terrain`. The [attribute cache](https://github.com/zilibobi/forge-vfx/blob/f3faf4f42ce4e87d9748c3ac4763e2cc039a0512/src/mod/attributes.luau#L34-L65) also demonstrates why some configurations may not remain directly visible as instance attributes when that function is used. Neither behavior supplies hazard ownership or damage semantics.

### Chase needs physical support, not an assumed root bottom

The September 7 baseline passed `HumanoidRootPart` dimensions into route support/clearance. [Roblox's rig-dependent HipHeight formulas](https://github.com/Roblox/creator-docs/blob/d6c42cac06f61535fc5316e1287dbdacc8f2e403/content/en-us/reference/engine/classes/Humanoid.yaml#L543-L568) show why a root's bottom can remain above the floor. The September 8 observer now separates rig-correct root clearance from a conservative visual-body envelope; actual offset/rig behavior remains unverified live.

[Roblox collision documentation](https://github.com/Roblox/creator-docs/blob/d6c42cac06f61535fc5316e1287dbdacc8f2e403/content/en-us/workspace/collisions.md#L345-L356) also distinguishes visual and physical mesh bounds. Current render-depth types do not carry the entire physics/coverage contract, and the upstream builder can skip unavailable mesh assets. These gaps affect Chase, Cure impact and Leap landing independently of whether their math is correct.

## Resolved ambiguities

- `Hiddenm2` is an attributed asset name. It is not yet a verified current `Mark active` or `Leap ready` signal.
- Stalker's two-second sender interval is script throttling, not an observed cooldown or progress rate.
- The screen Part's custom `Enabled` attribute and an emitter's native `Enabled` property are distinct sources. Neither is a generic gameplay-active bit.
- `EmitDuration`, particle lifetime, debuff duration and hazard lifetime cannot be merged. A remaining visual tail or a removed configuration attribute does not establish the gameplay outcome.
- A template music match is a subtype candidate, not sufficient exact identity; retained templates share the same music asset.
- The old Chase highest-floor and endpoint-only findings were superseded by current source changes. They remain regression intent, not current bug claims.

## Research coverage and stopping boundary

The pass used two independent multi-step source lanes plus coordinator verification. It followed exact supplied-file symbols, readable pinned repositories and revisions, original dependency consumers, public creator/asset metadata, official engine documentation and retained native object captures. Core claims above were checked directly by the coordinator. Source texts were never executed, their embedded instructions were not adopted, and no internal game functions/events were called.

Further copies of the same remote sender or unscoped `getgc` routine did not expose the controller bodies. The bounded supplied attack table did not contain a separately named Leap asset. Public gameplay/wiki material did not provide a consistent, current, primary parameter contract, so its numbers were not imported. These are limitations of retrieved evidence, not proof that the missing mechanics cannot be obtained.

The next evidence that would change the implementation is specific: the correctly attributed `tryActivate`/`playM2Animation` bodies; the Stalker progress/resource consumer; the Cure `Flaskhandler` preparation/flight/impact consumer; or controlled current observations of their persistent outputs. Research detail does not make those missing fields known. The full five-feature goal remains unaccepted until integration and the actual native tests establish the requested behavior.

## Verification performed

Verified the supplied file identities/fingerprints, primary asset metadata, pinned consumer behavior, module-path/attribute-name comparison and current source statements used here. Checked the support arithmetic, local Markdown links, section references and code-fence structure. No Cargo/build result, live gameplay outcome or display-cadence result is claimed. Supporting research records remain under `work/vd_deep_research/`.

## September 7 implementation follow-up

The user authorized execution after this research pass. The source work is deliberately narrower than full five-feature acceptance:

- The mechanic observer now preserves template-music matches as candidates with coverage, including collisions outside the three selected subtypes. It does not assign verified killer identity from that evidence. Discovery runs only when Stalker, Cure or Hidden is enabled; Chase/round-only requests skip that traversal. Demand changes also reject results from the previous request configuration.
- When Hidden Assist is enabled, the existing version-gated animation reader observes the three literal Hidden assets on the local character through the mechanic worker. Status remains explicit about missing Mark/Leap phase and subtype evidence. Disabling the feature or changing the character/DataModel clears the previous observation.
- The Cure mathematical helper now solves point-trajectory intersections analytically and separates impact calculation from AOE radius and display-path sampling. This does not supply a Cure launch model, a swept flask body, physical geometry, or production predictor wiring.

Compilation, Rust test execution and native acceptance remain pending. The execution preflight found about 23.6 GiB free on C:, below the user's 30 GiB build floor, with an existing Cargo dev session. No new build, cleanup, restart or game input was requested by this pass. Chase support/body geometry, Stalker phase/resource observations, Hidden phase/guidance, Cure launch/impact/effect contracts and per-kind hazard semantics remain unresolved dependencies. The full feature goal is not complete.

Parent verification: parsed all six changed Rust files with `rustfmt --edition 2024 --emit stdout --config skip_children=true` (exit 0), inspected the complete task diffs and verified the mechanic patch against the resulting files. The mechanic and Cure test files contain 11 and 12 synthetic cases respectively; none was executed. The four updated research documents have paired fences and 31 valid local file links. Small review records remain in `work/vd_execute/`: the mechanic patch and the two Cure starting-source snapshots. These records are not build outputs or native receipts.

Independent review initially required gating the expanded template scan so Chase/round-only requests do not pay for it. The parent added the demand flag through submission, worker execution and result filtering, then reran the six-file parser check. A new independent review returned `ship` with no remaining findings for this source-stage delta. That verdict does not cover compilation, executed regressions, native behavior or full feature acceptance.
