# Violence District: competitor research and execution priorities

Research date: 2026-09-07 (Asia/Bangkok). Scope: four pinned public source trees inspected as text, additional publisher/loader comparisons, and targeted reads of the current A7OMIC checkout. These are source observations and research conclusions, not official game contracts or live acceptance. The original two-source findings are retained below; the deeper signal registry, corrected local baseline, execution packets, and acceptance cases follow. No gameplay implementation or build was performed in this research.

## Findings

September 7 Lua follow-up: [Stalker/Hidden source review](__vd_killer_public_research.md) traces FIKO's incoming ability listeners and BOLONG's manual buttons, including damaged source tokens and missing readiness/target payloads. [Cure/NPC/anti-blind review](__vd_lua_mechanic_followup.md) maps the exact dispatch, target-selection weaknesses and post-effect GUI path to current modules. Retrieved VdLigit main matches its existing pinned revision. Research now proceeds independently of the user's owned killers; public script behavior remains distinct from a verified native outcome.

1. **Survivor weapon routing exists, but gun variants remain unresolved.** VdLigit gates on a character child named `Twist of Fate` and replaces the second argument of matching `FireServer` calls. BOLONG targets the item's exact remote and attempts the third vector argument, then the second. Neither inspected file provides explicit pistol/sniper skin routing. This disagreement prevents treating either argument shape as a canonical contract. [VdLigit, lines 3104–3130](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L3104-L3130), [BOLONG, lines 5446–5489](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L5446-L5489).

   Product implication: prioritize survivor gun aim, with independently verified equipped-weapon identity, origin, target eligibility, and native camera/input behavior. Remote argument interception is internal and is not evidence that external silent aim is available. Pistol/sniper equivalence, skins, projectile behavior, reload, and ammunition remain unknown.

2. **Parry distinguishes attacks from skills.** VdLigit excludes listed skill animations, scores candidate attacks, and triggers right-click. Its separate animation-to-item mapping includes Katana, Feedbacker, Shield, Fin, Sakuya, and Default. [Attack classification and input, lines 797–836](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L797-L836), [item mapping, lines 159–178](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L159-L178).

   Product implication: item-aware readiness and readable attack-state detection are stronger competitive requirements than proximity alone. Candidate external automation needs verified observations and current native-input acceptance.

3. **Cooldown presentation is estimated.** VdLigit starts a fixed-duration item timer after a matching animation and renders readiness percentages. This does not establish server-confirmed cooldown availability. [Timer, lines 1076–1094](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L1076-L1094), [presentation, lines 1513–1526](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L1513-L1526).

   Product implication: distinguish observed, estimated, and unknown readiness. Do not inherit competitor timing constants as official facts.

4. **Special skill checks have a separate signal.** BOLONG listens to `KingScourgeStart`/`KingScourgeEnd`, searches two skill-check GUI names, and changes input cadence when that state is active. Its instant mode edits needle rotation. VdLigit instead reads line/goal rotation and presses Space. [BOLONG, lines 2690–2818](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L2690-L2818), [VdLigit, lines 723–759](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L723-L759).

   Product implication: separate normal and special QTE acceptance. Observable GUI state plus native input is a candidate external path. Event subscriptions and GUI mutation are different mechanisms and supply no external-completion proof.

5. **Equipped-item ESP is more precise than generic model names.** BOLONG checks character then player attributes `EquippedItem`/`Equippedltem`, then selects an icon. VdLigit lists every immediate character Model. [BOLONG, lines 2952–2988](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L2952-L2988), [VdLigit, lines 1506–1512](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L1506-L1512).

   Product implication: verify attribute presence and semantics before displaying an item. Avoid false equipment labels from cosmetic or unrelated character models.

6. **Objective information extends beyond location.** BOLONG references generator progress/completion, repairing-player count, kick count, and numbered labels; map discovery also handles hooks, gates, and pallets. [Generator data, lines 1374–1418](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L1374-L1418), [map classification, lines 1515–1576](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L1515-L1576).

   Product implication: objective state and teammate workload are useful differentiation candidates. Missing attributes must remain unknown, rather than silently becoming zero progress or zero players.

7. **Map radar is not demonstrated by these sources.** Searches for radar/minimap identifiers returned no matches in either complete pinned file. The inspected map code establishes object categories, not a top-down coordinate transform or calibrated map surface. The bounded conclusion is no demonstrated radar, not proof that either hub has never offered one. [Inspected map representation](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L1515-L1576).

   Product implication: an objective radar remains a potential original advantage, subject to verified map bounds, floor separation, orientation, and readable world state.

8. **BOLONG's pinned artifact has integrity problems.** It contains malformed field syntax and split identifiers, including within its QTE input routine. This review did not parse or repair it. Treat extracted mechanisms as research leads, with particularly low confidence in runnability. [Field syntax, lines 2690–2692](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L2690-L2692), [split input identifiers, lines 2778–2784](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L2778-L2784).

## Recommended competitive order

Survivor gun aim with verified weapon routing; reliable normal/special QTE handling; item-aware threat and readiness information; objective progress and team workload; optional map radar. This is a research priority order, not an assessment that the current A7OMIC implementation is missing or already supports these capabilities. Every external candidate still needs readable-state evidence and live behavior validation.

## Broader competitor comparison

Research date: 2026-09-07 (Asia/Bangkok). This section combines publisher listings, loader inspection, and a narrow read-only A7OMIC source check. None of these hubs was executed or tested in a live match. Advertised support is not measured reliability, current game compatibility, or a demonstrated external implementation.

| Competitor | Evidence inspected | Relevant advertised coverage | Interpretation |
| --- | --- | --- | --- |
| Fluorine | [Publisher listing](https://scriptblox.com/script/CURE-Violence-District-Fluorine-Hub-Auto-kill-all-escape-auto-generator-Auto-Parry-223512), linked loader | Survivor gun skins, SCP target choice, separate basic/special parry, flashlight, several killer abilities. | Strong breadth benchmark; implementation payload was not inspected. |
| Axon | [Publisher page](https://axon.getxenith.cc/script/axon-hub-or-violence-district-auto-repair-esp-and-killer-VhxA) | Repair/heal/rescue/gate automation, carry/hook, generator kick, pallet break, loadout controls. | Useful interaction benchmark. Optional teleport is a distinct claimed transport, not equivalent to nearby input automation. |
| Rak | [Publisher listing](https://scriptblox.com/script/CURE-Violence-District-Rak-Hub-or-Auto-Parry-and-Advanced-ESP-225192) | Generator activity categories, zombie and blood-effect ESP, combat and traversal helpers. | Useful observation leads. Linked payload could not be opened by the browser tool; no alternative route was attempted. |
| Bizmuth | [Publisher listing](https://scriptblox.com/script/CURE-Violence-District-Bi%2Ah-Script-242263), linked Luarmor loader | King Scourge support, recovery, defense, ESP, saved configurations. | Specialized skill-check coverage deserves investigation. Loader does not establish its method. |
| 6locc | [Publisher listing](https://scriptblox.com/script/CURE-Violence-District-6locc-Script-234994), [public loader](https://github.com/lixxWW/ViolenceDistrict/blob/main/ViolenceDistrict.lua), target text | Parry, moonwalk, farming, healing, configurable ESP and keybinds/profiles. | Actual VD payload is obfuscated, so mechanics and success claims remain unverified. |
| BOLONG and VdLigit | Immutable source review above | See the source-backed findings. | Code-level clues with explicit transport and reliability limits. |

A [Pandu listing mirror](https://bypass.tools/scripts/rscripts/6a17bedf3880074d453f8d19) also advertises specialized checks, pistol/spear targeting, wiggle, SCP ESP and a streamer mode. The original publisher page and implementation were not established here. Do not use the mirror to prove behavior or equate its streamer label with Windows capture exclusion.

### Local baseline and corrections

The checkout contains active concurrent changes. Findings below are a point-in-time source reading, not build, regression, ownership, or live acceptance results. No application source was edited in this research.

- [Gun recognition](../../apps/desktop/src/games/violence_district/__aim_weapon.rs): exact accepted equipped names are currently `Twist of Fate` and `AWP`. The source explicitly labels its 200 stud/s lead and camera origin provisional, and sets `camera_origin_verified: false`. Therefore survivor gun aim is a calibration/coverage task, not a missing feature to create again.
- [Aim UI](../../apps/frontend/src/landing/__vd_aim.tsx): Camera Aim, style, activation and prediction controls already exist. The copy still directs the user to release shots normally.
- [VD UI](../../apps/frontend/src/landing/__violence_district.tsx): Auto Wiggle and self-heal/recovery controls exist. Do not count them as new gaps. Verify their supported interactions and observed outcomes.
- [External feature UI](../../apps/frontend/src/landing/__vd_external_features.tsx): Chase Route is explicitly advice only, not steering. Stalker, Cure, Hidden and hazard controls describe evidence requirements; the presence of these controls is not proof of active support.
- A targeted search of VD gameplay/settings and landing files did not establish Emperor/SCP-3108 aliases, King Scourge-specific handling, blood ESP, or a map radar implementation. This is a discovery gap within the inspected paths, not proof of repository-wide absence or proof that a generic reader cannot already handle a variant.

### Proposed competitive scope

These are product conclusions from the evidence, not features claimed to exist in competing implementations.

| Priority | VD capability | Concrete next investigation or implementation contract |
| --- | --- | --- |
| P0 | Repair existing Auto Crouch and Auto Pallet | The user reports both existing UI features are buggy/not working. Reproduce and repair their current paths before treating them as supported. Audit the other existing auto controls individually; UI presence is not working behavior. |
| P0 | Survivor gun coverage | Bind actual equipped gun identity and skin variants. Measure shot behavior rather than treating every skin as a different weapon or importing projectile constants. Offer Assist/Aimbot with optional activation and independent firing policy. |
| P0 | Attack-specific defense | Validate basic attacks and specials separately, associate the real equipped defense and readiness, and arbitrate crouch/parry/pallet decisions for the same threat. Report supported attack coverage. |
| P0 | Skill checks under VD modifiers | Establish whether King Scourge changes the observed check, then test the actual zone, needle direction/speed, interaction identity and completion result. No named preset until the variant is identified. |
| P1 | SCP/zombie integration | First prove actor identity, allegiance, life cycle and valid interactions. Add separate targeting and visual filters where relevant; do not treat every NPC/model as an opposing player. |
| P1 | Rich objective ESP | Show observed progress and trend directly. Only label an objective actively worked, abandoned, or damaged when the corresponding state is observed. Place compact status in world ESP and radar, not a separate advisor panel. |
| P1 | Equipped-item ESP | Integrate the verified equipped item into the existing player label. Add readiness/resource data only when independently observable. |
| P1 | Real map radar | Dedicated UI-rendered panel with simplified walls/floors/openings, shared player snapshots, directional markers or optional simplified characters, and VD objective layers. Floor filtering and incomplete geometry must be represented honestly. |
| P1 | Interaction completion | Improve existing repair/heal/unhook/wiggle/carry/hook flows before creating duplicate controls. Add generator kick or pallet break only after the actual offered action and result are observed. |
| P2 | Killer-specific aim and saves | Continue the already scoped flashlight and Stalker/Cure/Hidden work. Keep ordinary camera guidance, automatic activation and confirmed gameplay effect separate. |
| P2 | Blood evidence | Investigate object identity and lifetime before adding an optional trace layer. It is historical evidence, not a guaranteed current player location. |
| Deferred | Moonwalk, perk/loadout shortcuts, full-match farming | Require a demonstrated VD benefit and clear external method before displacing the priorities above. They are not automatically useful because a competitor lists them. |

### UX decisions from the user

1. Automatic behavior can still be Legit. Auto is an activation policy, not a synonym for Blatant.
2. Use Off/Assist/Auto only when those behaviors actually differ. Reactive defenses can simply use Off/Auto with optional activation.
3. Keep one shared weapon system across Survivor and Killer. Determine supported targets and aim behavior from actual equipped weapon and role.
4. Put ESP and radar under Visuals. Do not duplicate them into Legit/Blatant modes.
5. Keep radar visible when the control menu closes. Provide an explicit layout-edit mode; a locked gameplay panel must not steal input.
6. Radar should make VD decisions easier: recognize walls and openings, distinguish floors, emphasize pallets/windows during chase, and show generator and rescue state.
7. Keep item information, generator trends and historical traces inside existing ESP/radar surfaces rather than multiplying dashboards.
8. Streaming is a separate capture configuration. A hidden panel does not hide gameplay camera/movement changes. Verify the actual capture path before claiming streamproof coverage.
9. One input owner must arbitrate aim, defense and interaction. Preserve deliberate manual takeover and release held inputs after role, focus, character or target changes.

### Benchmark and evidence limits

A fair comparison should use the same VD build, weapon/skin, killer attack, interaction state and test scene. Measure valid opportunities, successes, false activations, wasted resources, interruptions, and latency. For radar, check geometric alignment, floor selection, stale/missing map regions and player motion. For the existing project cadence contract, run the prescribed focused active-profile window and record all required metrics rather than claiming smoothness from configured refresh.

No current matcha radar reference was successfully verified. Treat the proposed radar as the user's requested design, not a claimed reproduction or a proven feature absent from every competitor. No claim that A7OMIC already exceeds these hubs is supported by this research.

## Deeper source review

The four readable source trees are BOLONG, VdLigit, [dprmz/Roblox-Scripts](https://github.com/dprmz/Roblox-Scripts/tree/6decc470bd91f6a1cbd3ac09d43bb8d845fc7497), and [sempatpanick's VD module](https://github.com/sempatpanick/roblox-script-experimental/blob/f4689c4d3e5e8767cd9eb2740adf6bc5ed569f9e/games/rayfield/violence_district.lua). Loader modules are not counted as separate hubs. Readable source establishes what the text attempts, not whether it runs successfully against today's game.

| Additional source observation | What it establishes | What it does not establish |
| --- | --- | --- |
| [VdLigit SCP discovery, 1986–2070](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L1986-L2070) matches numbered SCP names, resolves a part, and manages highlights. | A concrete NPC-discovery lead beyond an advertised toggle. | The pattern's numeric range is not an official population limit. Names do not prove hostility, health, owner, or valid aim targets. |
| [VdLigit weapon hooks, 3104–3176](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L3104-L3176) contains gun, spear, and Cure flask branches. | Distinct weapon dispatch and throw-direction logic exist in this artifact. | Hooked calls do not establish an external write/input equivalent. Cure's branch does not demonstrate a calibrated ballistic or area-impact solver. |
| [VdLigit checks, 723–769](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L723-L769) increments its hit counter after submitting Space. | The counter records an attempted input. | It is not a confirmed-success counter. A7OMIC must not adopt that acceptance standard. |
| [ADI Survivor, 9–27](https://github.com/dprmz/Roblox-Scripts/blob/6decc470bd91f6a1cbd3ac09d43bb8d845fc7497/Modules/Survivor.lua#L9-L27) treats the killer team or a held tool with a handle as killer evidence. | A simple competitor heuristic. | Tool possession alone is insufficient role identity when survivors also carry weapons. |
| [ADI Survivor, 57–114](https://github.com/dprmz/Roblox-Scripts/blob/6decc470bd91f6a1cbd3ac09d43bb8d845fc7497/Modules/Survivor.lua#L57-L114) uses animation-name heuristics for parry; its aim branch rotates the local root horizontally. | Source behavior can be much narrower than an Auto Aim label. | Body rotation is not proof of camera alignment, shot trajectory, or hit success. Input submission is not parry success. |
| [ADI Fast Vault, 116–145](https://github.com/dprmz/Roblox-Scripts/blob/6decc470bd91f6a1cbd3ac09d43bb8d845fc7497/Modules/Survivor.lua#L116-L145) changes walking speed around a named animation. | A movement modification attempt. | No measured vault-duration improvement is established. |
| [sempat map lookup, 498–548](https://github.com/sempatpanick/roblox-script-experimental/blob/f4689c4d3e5e8767cd9eb2740adf6bc5ed569f9e/games/rayfield/violence_district.lua#L498-L548) switches generator folders by role; [598–710](https://github.com/sempatpanick/roblox-script-experimental/blob/f4689c4d3e5e8767cd9eb2740adf6bc5ed569f9e/games/rayfield/violence_district.lua#L598-L710) updates selection and teleports the character. | Role-dependent object discovery deserves a native-reader test. | Object selection and teleportation do not prove repair, interaction completion, or navigable routes. |

Additional [Project R](https://github.com/Xeismonium4/Project-R/blob/b186fe6999d908b38cb14cfefe7c72a2ae82d0cc/distrik-kerusuhan.lua) and [KAN](https://github.com/KAN-FISCH/tesss/blob/77e82d111ed4d6ec77c1856cc44735eb4aa830c7/gunung/vd.lua) payloads were obfuscated. They add discovery coverage, not verified mechanics. Other blocked payloads were not retrieved through alternate routes. No current Matcha radar implementation was verified, so that name remains a user reference rather than evidence of competitive parity.

## Signal registry and external translation

These are candidate observations for implementation investigation. An identifier copied from a hub must be verified in a current, authorized VD session before it becomes a supported schema. Missing, stale, or contradictory observations remain unknown.

| Capability | Concrete source lead | Native A7OMIC reuse | Required observation and outcome |
| --- | --- | --- | --- |
| Survivor gun aim | BOLONG exact item fire route and muzzle candidate at 5446–5490; VdLigit equipped-item gate at 3104–3130. | Existing weapon profile, target selection, camera aim and prediction UI. | Equipped identity including requested pistol/sniper variants; actual origin, shot behavior, resource availability, target validity and shot/hit result. Do not copy remote argument positions into the external implementation. |
| Cure flask | VdLigit `ThrowFlask`, 3158–3176, constructs a direction from an assumed origin. | Shared weapon solver and existing Cure observation scaffolding. | Readable ability-ready state, actual origin, travel/drop behavior, collision/area effect and confirmed intended effect. A directional hook is not a complete predictor. |
| Veil spear | VdLigit `Spearthrow`, 3132–3156. | Shared weapon profile and aim pipeline. | Current activation, windup/release, projectile origin and movement; avoid treating a thrown spear as a gun with renamed copy. |
| Special checks | BOLONG `KingScourgeStart`/`KingScourgeEnd` and the two GUI names at 2690–2820. | Existing GUI reader already supports both names. | Actual check variant, selected interaction, needle/goal state, generation, input opportunity and check outcome. Native reading does not require adopting a hub's event hook. |
| Equipped item | BOLONG character then player attributes at 2952–2988, including the alternate spelling. | Shared player snapshot already has equipped-tool data. | Determine authoritative identity and update behavior on equip, drop, swap and respawn. Cosmetics must not produce extra equipped items. |
| Generator state | BOLONG `RepairProgress`/`Progress`, completion aliases, `PlayersRepairingCount` and `kickcount`, 1365–1418. | Existing typed progress reader and world objects. | Verify existence, type, units and ownership for each field. No worker count from progress alone; no damage count from an unverified attribute. |
| SCP actors | VdLigit numbered-name discovery, 1986–2070. | Existing actor/projection machinery, extended only after identity is proven. | Instance generation, owner/allegiance, targetability, alive/despawn state and stale-data handling. Discovery pattern alone must not authorize aim. |
| Parry items | VdLigit animation/item tables and attack classification. | Existing native attack and crouch observers. | Attack versus skill classification, current item, readiness, contact window, input ownership and observed block. Competitor IDs can conflict with local non-attack IDs. |
| Item cooldown | VdLigit fixed animation-triggered timer. | Existing observed-state presentation. | Prefer a verified resource signal. If only an estimate exists, explicitly show estimated rather than ready. |
| Blood traces | Rak/Pandu publisher claims only. | World discovery and optional visual layer after schema verification. | Identity, timestamp/lifetime, ownership if available, disappearance and spatial meaning. Do not convert old blood into a live target location. |
| Anti-blind | BOLONG hooks a blindness report and modifies local UI. | A turn-away behavior would require its own native observation/input design. | This mechanism cannot be relabeled external immunity. Detect source, angle and timing before offering an observable turn response. |

Secondary discovery only: the [community item page](https://violencedistrict.fandom.com/wiki/Twist_of_Fate) describes gun skins and possible misfire/friendly-fire behavior. That is a reason to include resource cost and ally obstruction in tests, not an official weapon contract. Community flashlight duration descriptions conflict across pages and historical updates, so no such duration was adopted. The [official game page](https://www.roblox.com/games/93978595733734/Violence-District) identifies an alpha, five-survivor/one-killer game but supplies none of the weapon constants needed here.

## Corrected A7OMIC baseline

### User-reported failures: existing auto controls

User report, 2026-09-07: Auto Crouch and Auto Pallet already appear in the UI but are buggy/not working. Their status is **user-reported broken, reproduction and repair pending**, not merely an optional extension. This research has not independently reproduced either failure or established its cause.

The user also reports problems with other existing auto features without naming each one. Inventory and exercise the existing VD auto controls individually, recording working, failing, or unverified behavior. Do not assume every unnamed feature is broken, and do not accept any as working solely because its toggle, observer, or source file exists. Keep Auto Pallet's existing survivor behavior distinct from killer pallet breaking.

For both named failures, trace the existing UI setting through persistence/IPC, runtime activation, observed trigger, input arbitration, native input and gameplay outcome. Repair the current feature instead of adding a duplicate control. Keep the failure open until the original in-game symptom is reproduced and the repaired behavior passes live acceptance.

### Source observations

The earlier narrow search did not establish named King Scourge handling. A deeper read now confirms the generic reader already handles both GUI names found in BOLONG. The remaining question is special-check behavior and result validation, not whether another GUI reader should be created.

| Existing surface or code | Current source evidence | Consequence for implementation |
| --- | --- | --- |
| [Weapon profiles](../../apps/desktop/src/games/violence_district/__aim_weapon.rs) | `Twist of Fate` and `AWP` recognition; provisional 200 stud/s lead and unverified camera origin. | Calibrate and extend the current path. Do not create a second survivor aim system. |
| [QTE observer](../../apps/desktop/src/games/violence_district/__generator_skill_check_observer.rs) and [reader](../../apps/desktop/src/games/violence_district/__skill_check_reader.rs) | Both `SkillCheckPromptGui` and `SkillCheckPromptGui-con`; generation and freshness checks already exist. | Add variant-specific evidence and regression coverage only where the existing reader is insufficient. Test reverse/restarting needles before claiming a bug. |
| [Parry observer](../../apps/desktop/src/games/violence_district/__parry_observer.rs) | Thirteen attack entries have no calibrated contact time; some hub attack IDs occur in the local non-attack set. | Resolve version-matched classification and contact behavior. Blindly merging ID lists can create false activations. |
| [Crouch observer](../../apps/desktop/src/games/violence_district/__crouch_observer.rs) | Source contains one Abyss attack observation; the user reports Auto Crouch is not working. | P0 reproduction and repair. The observer's presence does not establish functioning automatic crouch or supported live coverage. |
| [Flashlight](../../apps/desktop/src/games/violence_district/__flashlight.rs) | Carry state participates in aiming and completion observation. A carry release can currently satisfy its observation logic. | Validate the victim's actual state and release cause. A hook or unrelated drop must not count as a confirmed flashlight save. |
| [Mechanic observer](../../apps/desktop/src/games/violence_district/__mechanic_observer.rs) and [feature dispatch](../../apps/desktop/src/games/violence_district/__external_features.rs) | Killer identity exists, but readiness/activation schema remains explicitly unverified; the update path does not establish active ability workers. | Existing Stalker/Hidden/Cure files and controls remain scaffolding until wired behavior and real outcomes are demonstrated. |
| [World values](../../apps/desktop/src/games/violence_district/__world_values.rs) and [world entities](../../apps/desktop/src/services/world/world_entity.rs) | Typed generator progress, six objective kinds and pallet state. | Reuse them. Worker count, damage count, NPC allegiance and blood identity require additional evidence. |
| [Chase assist](../../apps/desktop/src/games/violence_district/__chase_assist.rs) | Latest-state geometry worker produces route advice. | Advice is not automatic steering or path traversal. Preserve that distinction in UI and acceptance. |
| [VD preview](../../apps/frontend/src/landing/__violence_district_preview.tsx) | Three.js, OBJ loading and static object previews. | Reuse renderer experience and assets where suitable. This is not a live radar implementation. |
| [Universal depth](../../apps/desktop/src/games/universal/engine/__world_depth.rs) | A fresh full-depth candidate is already published from the shared scene path. | Investigate geometry reuse and coverage. The name `full_depth` does not prove the whole map is loaded or visible. |
| [Window capture policy](../../apps/desktop/src/app/windows.services.rs) | V2 dock deliberately does not receive the menu's streamproof request. | A radar embedded in that dock would inherit the wrong capture behavior for the requested protected radar. Use a separately managed window with its own verified policy. |

## VD feature coverage and UX contract

Status means the next engineering action, not runtime acceptance: **repair** addresses a reported failure in an existing feature; **extend** reuses an existing feature; **new** needs a new behavior/surface; **research** still lacks a usable signal or method. No row below is labeled complete.

| Feature | Status | User-facing behavior | Release requirement |
| --- | --- | --- | --- |
| Survivor pistol/sniper aim | Extend, P0 | Existing shared aim controls; actual weapon label and activation choice. | Verify every promised equipped variant, target and shot path. |
| Optional gun auto-fire | Research, after aim | Independent firing policy; manual fire remains the initial default. | Verified readiness, costs, ally obstruction and outcome. Aim cannot guarantee a random shot result. |
| Veil spear aim | Extend/research | Shared aim controls with the equipped weapon's behavior. | Windup, release and trajectory verified. |
| Cure flask aim | Extend/research | Aim assistance and optional activation are separate. | Readiness and impact effect verified. |
| Basic auto parry | Extend, P0 | Off/Auto and activation binding where useful. | Supported attacks, items, contact window and successful block. |
| Auto Crouch / special defense | Repair, P0; user-reported broken | Repair the existing control and show only verified special coverage; arbitrate with parry. | Reproduce the reported failure, then verify trigger, actual crouch, gameplay effect and release without false defense. |
| Auto Pallet | Repair, P0; user-reported broken | Repair the existing auto control; keep survivor pallet behavior separate from killer pallet breaking. | Reproduce the reported failure, then verify eligible pallet/threat, intended input, actual pallet outcome and no wasted or repeated activation. |
| Normal skill checks | Extend, P0 | Auto checks within an active supported interaction. | Result-based success and no duplicate input. |
| King Scourge/modified checks | Extend/research, P0 | Use the same control once the variant is identified. | Variant-specific timing, restart and success evidence. |
| Flashlight save | Extend | Assist/Auto only if both behaviors exist; preserve manual takeover. | Valid carrier/angle/resource and victim confirmed saved. |
| Anti-blind turn | Research | Optional reactive turn, with supported condition disclosed. | Readable impending blind and useful native response. No immunity claim. |
| Existing self-heal/recovery | Extend | Keep current controls; readiness explains inactive behavior. | Resource use and health/recovery result, with interruption handling. |
| Existing auto wiggle | Extend | Existing toggle tied to actual carried state. | Stop on release, character loss or invalid state. |
| Repair/heal/unhook/gate interaction | Extend | Existing nearby action policies with one selected action. | Offered action, correct target and completed outcome. |
| Carry/hook/kick/pallet break | Extend/research | Role-appropriate action policies, no duplicate generic toggle. | Actual prompt/action identity and target state change. |
| Stalker mechanic | Research | Auto behavior only after real activation/readiness is mapped. | Valid target, progress/resource and successful mechanic outcome. |
| Hidden mark/leap | Research | Mark selection and leap activation remain distinct. | Mark eligibility, availability, movement/impact and cancellation. |
| Hazard response | Research | One meaningful response per verified hazard. | Hazard identity, lifetime, collision area and actual response. |
| Equipped-item ESP | New data integration, P1 | One compact icon/label inside existing player ESP. | Correct item across swaps and respawns; unknown remains unknown. |
| Item readiness ESP | Research/extend | Observed resource or clearly marked estimate. | No estimated timer presented as server-confirmed readiness. |
| Generator progress/activity | Extend, P1 | Compact progress and verified activity in ESP/radar. | Correct progress units and observed workload/damage fields. |
| Hook/gate/endgame state | Extend/research | Victim/occupancy and gate phase when observed. | Correct association and lifecycle, not proximity inference. |
| SCP/zombie ESP and targeting | New/research, P1 | Separate visual and aim filters. | Role/allegiance, life state and targetability confirmed. |
| Blood trace ESP | Research, P2 | Optional fading trace with age, no live-player claim. | Verified object identity and lifetime. |
| Wall-and-character radar | New, P1 | Independent Visuals panel, floor view, objectives, optional simplified characters. | Geometry alignment, player freshness, floor clarity and capture/cadence gates. |
| Chase route | Extend | Existing route advice integrated with relevant world cues. | Traversable candidate geometry and stale/blocked route handling. Steering requires separate work. |
| Full automatic survivor/killer | Research, later integration | Role policy selects and completes meaningful actions. | Navigation, recovery, resource policy and all child actions verified first. |

Legit may use automatic input. Assist/Auto describes activation behavior; Legit/Blatant describes supported aim or movement style where that distinction is meaningful. ESP and radar have visual settings only. Avoid controls whose different labels trigger the same behavior.

## Radar implementation contract

The requested radar is a top-down view with recognizable walls, openings, characters and VD objectives. A dot panel on a blank grid does not meet that request. A full 3D orbit preview also does not meet it by itself.

1. **Reuse shared observations.** Take actors from the shared player generation and objectives from the current world snapshot. Consume the existing world-depth geometry if coverage and semantics pass inspection. Do not add a second process scanner or another player projection implementation.
2. **Separate geometry from movement.** Publish geometry with a generation/version and update it only when changed. Publish the latest actor/objective state independently. Avoid serializing the entire map into JSON on every frame. Any bridge choice must preserve latest-state replacement and expose measured snapshot age.
3. **Calibrate coordinates.** Define one world X/Z to panel transform with an explicit scale, origin and orientation. Default to a stable north-up view with a player-heading marker; offer follow/rotate only as a clear option. Use one coherent transform for walls, objectives and actors.
4. **Keep walls and openings legible.** Build a floor-aware slice or simplified occupancy surface from actual geometry. Do not use whole-building bounding boxes that close doors, erase windows or make corridors appear blocked. Roof suppression and vertical clipping must preserve obstacles relevant to the selected floor.
5. **Handle multiple floors.** Default to the player's floor with manual override. Mark above/below actors distinctly. Test stairs, ramps and balconies before relying on a single Y threshold.
6. **Show partial knowledge.** Treat geometry coverage and age as data. Mark unobserved/incomplete regions instead of inventing corridors. Roblox can load and unload client geometry under [instance streaming](https://create.roblox.com/docs/workspace/streaming); verify whether the current VD session actually enables it. An object disappearing from a streamed client is not automatically destroyed.
7. **Keep the panel independent.** Use a dedicated Tauri/WebView window with position, size and lock settings. It remains visible when the control menu closes. Layout-edit mode accepts drag/resize; locked gameplay mode must not steal focus or movement input.
8. **Protect the actual radar window.** Apply and observe the requested capture policy on that window. Do not silently change the existing V2 menu policy. Avoid presenting the protected radar before its requested policy is established. Windows capture exclusion has documented scope and limits in [SetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity); validate the actual capture paths rather than promise universal invisibility.
9. **Present at native cadence.** Browser animation frames and `motion/react` drive visible motion. Long geometry work belongs outside the presentation path. Re-present the latest valid state even when geometry updates slowly; do not introduce a 15/30/60 FPS poll or a timer cap.
10. **Prioritize VD information.** Walls stay subdued; local player, killer/threat and relevant objective state remain readable. During a chase, pallets/windows should be easy to identify. Optional simplified characters may reuse suitable preview assets, but stale poses or heavy model rendering must not degrade tracking. Provide compact markers as an explicit display option.

## Bounded execution packets

These are proposed ownership boundaries for the next implementation session. They are not dispatched tasks or a claim that existing owners accepted new work. Recheck current edits and ownership before touching these paths. Use the actual checkout and preserve concurrent changes.

| Packet | Work and likely files | Dependency and handoff |
| --- | --- | --- |
| A: weapon calibration | Current `__aim_weapon.rs`, existing aim solver/observer and `__vd_aim.tsx`. Verify requested survivor variants first, then weapon-specific spear/flask behavior as evidence allows. | One weapon owner. Publish supported identities, measured model, unresolved behavior and live receipts. Do not duplicate shared aim. |
| B: defense and checks | First reproduce and repair the existing Auto Crouch and Auto Pallet paths, including their UI-to-runtime wiring. Then resolve parry classification, special check behavior and result accounting in the current observers/readers. | One defense/QTE owner. Coordinate input arbitration with A and D. Audit other existing auto controls with D; do not infer working status from UI presence. No copied animation constants without current evidence. |
| C: visuals and radar | Current player/world snapshots, world-depth producer, VD visuals and window capture integration. Item/objective enrichment can precede full map rendering. | One visual owner. Shared settings/IPC/window changes go through the integrator. Geometry coverage is an early feasibility checkpoint. |
| D: interactions and killer mechanics | Current external feature dispatch, mechanic observers, flashlight and existing interaction modules. First establish exact input/readiness/outcome contracts. | Existing interaction/mechanic owner. Separate supported active behavior from research-only schemas. A UI toggle is not a completion receipt. |

Use one integrator for shared settings, IPC, action ownership and overlapping runtime files. Use one serialized native/live lane and one build owner. Rust backend work follows the established Sol ownership preference; this report does not spawn or reassign agents. Inspect active Cargo/process owners and disk space before builds; do not clean caches as an implicit step.

The next waking review should have a concrete status for each promised feature: **live passed**, **source/build passed but live pending**, **reported failure still open**, or **unsupported with a precise missing observation**. The initial acceptance target includes repairing the reported Auto Crouch and Auto Pallet failures, survivor weapon calibration, supported defense/QTE behavior, and item/objective visual integration. Radar wall fidelity and previously unmapped killer mechanics remain separate acceptance gates. Research does not justify a promise that all advertised hub features will be complete overnight.

## Acceptance scenarios

Use a current authorized game session, with the offered test accounts when available. Record the game version/date, role, weapon/skin, target type and exact initial state. Tests must observe gameplay outcomes rather than derive success from the feature's own input counter.

| ID | Scenario | Required evidence |
| --- | --- | --- |
| W01 | Equip each promised pistol/sniper variant, then swap/drop/respawn. | Correct supported identity, no stale profile and explicit unsupported state for unknown aliases. |
| W02 | Aim at stationary and moving valid targets at short/medium/long ranges. | Actual origin/trajectory model and observed shot results; preserve misses and uncertain results in the record. |
| W03 | An ally crosses the line of fire; an invalid/dead/despawned target is selected. | Correct eligibility/obstruction behavior and no unintended automatic shot. |
| W04 | Empty/reloading/cooling-down item, then manual aim takeover. | No wasted activation, no stuck input and immediate handback. |
| W05 | Spear windup and Cure flask travel/impact, separately. | Weapon-specific trajectory and effect, not a generic camera alignment screenshot. |
| D01 | Each supported basic attack with each promised defense item. | Valid opportunities, successful blocks, false activations and resource use. |
| D02 | Non-attack animation and conflicting source/local animation classifications. | No activation on the negative case; retain unresolved IDs as unsupported. |
| D03 | Supported crouch special overlaps a parry threat. | One correct input decision and actual avoided/blocked effect. |
| D04 | No item, unavailable item, distant threat and attacker facing away. | No false defense or readiness claim. |
| D05 | Reproduce the user's Auto Crouch failure with the existing UI control, then repeat after repair. | Trace setting to runtime trigger and native input; observe actual crouch, intended defensive effect and correct release. A toggle or observer match is insufficient. |
| D06 | Reproduce the user's Auto Pallet failure, then test eligible, distant, already-used and interrupted cases after repair. | Actual intended pallet action, correct target/state change, no wasted or duplicate activation, and clean cancellation. Do not substitute a killer pallet-break test. |
| Q01 | Normal check, narrow zone and changing needle speed. | Correct check generation, one input per opportunity and observed success/failure. |
| Q02 | Both GUI variants and confirmed special/perk-modified check. | Variant identification and actual outcome; GUI name alone is insufficient. |
| Q03 | Needle restart/reversal, cancelled interaction and rapid successive checks. | No stale target window, duplicate press or input after cancellation. |
| I01 | Flashlight carrier releases victim because of a save versus a hook/unrelated drop. | Victim state distinguishes confirmed save from ambiguous carry release. |
| I02 | Repair, heal, unhook and gate interactions each complete and each get interrupted. | Correct target, result and released inputs for every supported action. |
| I03 | Carry/hook, generator kick and pallet break where supported. | Actual offered action and resulting object/victim state. |
| I04 | Wiggle/self-heal/recovery through state and character transitions. | Action only in supported states, observed result and clean cancellation. |
| K01 | Stalker, Hidden and Cure each have available and unavailable resources. | Real readiness/activation/effect for each promised mechanic; otherwise explicit unsupported status. |
| E01 | Item ESP with cosmetics, skin changes and multiple character models. | Exactly the correct equipped item or unknown, without cosmetic false positives. |
| E02 | Generator progress with missing fields, multiple workers and damage. | Correct units and truthful unknowns; no invented count or activity. |
| E03 | Hook occupancy, victim association and endgame/gate transitions. | State follows the correct object and generation. |
| E04 | SCP actors spawn, change state and despawn. | Verified identity/allegiance and separate aim/visual filters; no stale targets. |
| E05 | Blood/hazard objects appear, age and disappear. | Correct ownership where observable, expiry and historical/live distinction. |
| R01 | Stand at known corners, doors and windows, then rotate/move. | Player, wall and objective alignment; usable openings and stable transform. |
| R02 | Move between floors, stairs, ramps and balconies. | Correct floor selection and unambiguous above/below markers. |
| R03 | Encounter unscanned/unloaded geometry and a map/round change. | Partial-map indication, cleared old generations and no invented geometry. |
| R04 | Close the menu, lock/edit/move/resize radar and switch focus. | Persistent radar, deliberate editing, no gameplay-input theft. |
| R05 | Test the requested OBS/capture modes with radar protection on/off. | Native view and capture receipts for the actual radar window; camera movement remains visible in gameplay capture. |
| X01 | Move the visible surface to another display/change refresh or topology. | Target cadence updates without restart and matches the highest applicable refresh. |
| X02 | Run at least 10 seconds focused, attached and active. | Record `refresh_hz`, `present_fps`, present p50/p95, render p95, control p95, maintenance p95, snapshot age and dropped-frame delta. Apply the repository's full cadence gate. |
| X03 | Aim, defense and interaction contend; then detach, lose focus or respawn. | One input owner, deliberate manual takeover, released holds and no stale action. |
| X04 | Inventory and exercise the remaining auto controls already exposed in the VD UI. | Per-control working/failing/unverified status and observed outcome; name newly reproduced failures without assuming all unnamed controls are broken. |

For X02, the gate is red if rounded presentation FPS is below rounded refresh, present p50 exceeds the frame budget by more than 1 microsecond, present p95 exceeds 1.10 times the budget, any hot-path p95 exceeds the budget, or dropped frames increase. A configured target or successful build is not a substitute.

Record a receipt with: feature/scenario ID, timestamp, source revision, current game/session identity, initial observations, submitted action, independent observed result, latency, false positives, wasted resources, cancellation behavior and evidence location. Keep `submitted`, `observed`, `rejected` and `unknown/timeout` distinct. Report numerator/denominator for repeated trials and retain failures rather than presenting a selected success clip.

## Handoff

The research artifact is complete for this pass. Feature implementation, repair of the user-reported Auto Crouch and Auto Pallet failures, and native acceptance remain outstanding. The report supplies concrete signals, existing-code reuse, unsupported boundaries, proposed ownership and 33 acceptance scenarios so the next session can execute without repeating broad competitor discovery. Other existing auto controls require an individual behavior audit.

Retained artifact: this Markdown note only. Remote Lua was read as inert text and never executed. No implementation tasks were dispatched, native lane acquired, builds started, credentials submitted, or gameplay modified.

## Source implementation follow-up, 2026-09-07

The pinned [FIKO source](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT#L310-L322) checks a pallet's `Destroyed` attribute, but also equates model/geometry absence with destruction. A7OMIC uses only the typed positive attribute for a same-generation transition receipt, retaining unknown for absence. This is a schema candidate, not a verified server outcome. The local read-only source is retained in `work/vd_fiko_pinned_sep7.lua`. No source script was executed.

Roblox's [postprocessing documentation](https://create.roblox.com/docs/environment/post-processing-effects) identifies both Lighting and Camera as effect parents. A7OMIC's source previously scanned only Lighting. Full Bright and No Blur now also cover matching current-Camera effects with identity checks and ownership-aware restoration. This establishes coverage of a documented parent, not resolution of the reported dark corridor.

The retained `work/vd_bolong_pinned_sep7.lua` names `Slasher-mob`, `Masked-mob`, `Hidden-mob` and `Killer-mob` around lines 3095-3120. Surrounding code matches an `attack` GuiButton under a Controls/Control ancestor and handles Touch input. These are mobile-control GUI names in this artifact, not evidence for NPC or zombie Model identities. They must not be added as zombie-discovery aliases on this evidence.
