# Violence District: premium feature research

Research date: 2026-09-02. Decision scope: useful feature expansion for the existing external Windows application. Evidence: public seller catalogs, pinned readable source, official platform documentation, and the current dirty checkout. This is a research and product-design report, not a build or live-game acceptance report.

## Executive summary

The strongest product opportunity is reliable, role-aware action automation, not a larger collection of ESP labels. Public evidence supports four commercial or monetized vendor identities: Project X, CHAINIX, RBXScriptz, and Rak Hub. Azure and Fluorine provide supplementary feature discovery, but their paid status was not established. Seller claims do not establish current functionality or external compatibility. [2][3][4][5][6][7][8][9][10]

The proposed catalog contains 22 gameplay rows: 14 upgrades or completions of existing controls, and eight new VD behavior candidates, including two full-match orchestration modes. Six shared foundations are listed separately and are not advertised as six additional gameplay features. Flashlight targeting, projectile lead, ability-phase aiming, and objective-pressure automation are the most interesting new directions. Several require substantial mechanic validation.

Current source exposes important unfinished work: Auto Generator and Auto Skill Check share one QTE path, Auto Parry lacks calibrated contact timing, and Auto Attack submits clicks without actual weapon-readiness or hit confirmation. Full navigation is absent. [22][24][25][26][27]

Both proposed presets are fully automatic once enabled. Conservative mode preserves resources and accepts narrower validated opportunities. Competitive mode takes broader validated opportunities and uses calibrated prediction. Neither disables identity, readiness, focus, freshness, or manual-takeover checks. Auto Wiggle is excluded until an input-dependent benefit is demonstrated. No enforcement-safety claim is made.

## 1. The decision and evidence standard

The user wants an external application that feels meaningfully more capable in Violence District, with automatic behavior and a choice between conservative and aggressive play. The target is not a shopping recommendation, a clone of a seller's menu, or another visual redesign. A premium-quality feature should remove a real recurring task, make a better contextual decision, or complete a useful sequence without conflicting with other enabled actions.

Two kinds of autonomy must be distinguished. Action autonomy can time a check, aim, attack, or hold an interaction while the player is already in the right place. Match autonomy additionally chooses goals, travels to them, handles obstacles, confirms arrival, reacts to opponents, and replans. Both can be automatic. Only the second justifies a claim that the application plays an objective loop end to end. Turning on every existing switch does not create that system.

This report uses five evidence labels. Official means a publisher documents a narrow game or platform fact. Advertised means a seller or attributable listing names a feature. Source-observed means readable code attempts a particular mechanism. Current-source means the local checkout contains a corresponding path. Proposed means an original product design or inference. None of the last four labels is a substitute for current live acceptance.

Commercial status is also separate from feature exclusivity. A product can sell keys while offering the same features through a free advertising-funded key. A control labelled PRO or Premium can be marketing rather than evidence of a paid-only capability. Public shop links, seller identity cross-links, and actual plan pages were therefore checked separately from feature lists.

The official experience description establishes the broad asymmetric format and explicitly describes pallets as limited resources. It also identifies the experience as alpha. It does not document exact parry windows, dagger cooldowns, flashlight geometry, wiggle input, or a complete interaction protocol. Those missing facts cannot be filled in with assumptions from another game. [1]

The architecture boundary in this report is observation plus owned normal input for gameplay actions. Existing local visual and camera modifiers remain a separate category. An external process does not gain in-engine Luau APIs merely because it can observe some client data. Internal result substitution, hidden projectile-direction replacement, and ordinary mouse or keyboard actions are different mechanisms with different possible outcomes.

## 2. What the premium market actually supports

### 2.1 Commercial evidence, without treating advertisements as demonstrations

| Vendor | Commercial evidence | Useful advertised direction | Important qualification |
| --- | --- | --- | --- |
| Project X | First-party pricing and linked game catalog | ESP and broad automation | VD detail is broad, not a per-action specification. [2][3] |
| CHAINIX | Product site links a matching branded paid shop | Defensive automation, target selection and attacks, visual configuration | The VD section is dated March 2026; a working badge is a seller statement. [4][5] |
| RBXScriptz | Official VD page describes paid access and free ad-funded keys | Separate role tools and objective helpers | Paid-exclusive functionality is not established. [6] |
| Rak Hub | Shop sells keys; VD product appears in shop history; listing shares its Discord identity | Generator-state distinctions and survivor/killer actions | Ownership correlation is stronger than a random repost, but current efficacy is untested. [7][8] |
| Azure | First-party control catalog; linked shop unavailable during retrieval | Conditional item use, interactions, targeting controls | Supplementary catalog only. Payment was not verified. [9] |
| Fluorine | Detailed owner-named marketplace listing | Flashlight aim and attack/ability-specific automation | Supplementary discovery. Independent ownership and payment verification remain incomplete. [10] |

Project X has explicit paid plans, but its public VD descriptions do not reveal the timing, targeting, or failure handling of individual actions. CHAINIX supplies a more detailed VD list, including automated combat and player/item visual controls. Neither source establishes that the advertised behavior can be reproduced externally with ordinary input. Pricing was checked only to distinguish a commercial offering from an unattributed script list, not to recommend a purchase. [2][3][4][5]

RBXScriptz names repair, healing, and gate helpers, role-separated tabs, configurable visual proximity, and match-result logging. Its payment distinction includes avoiding advertising steps. The word helper does not prove autonomous travel, interaction ownership, or successful completion. Rak's especially useful advertised distinction is generator activity state: working, unattended, regressing, or complete. That is a more meaningful information upgrade than another generator icon. [6][8]

Azure's published VD catalog counts 185 controls, including settings and appearance controls. It is not evidence of 185 separate gameplay capabilities. The useful families include conditional healing, flashlight targeting, traversal and object interactions, carrying/hooking, and objective destruction. Fluorine's description is unusually specific about basic versus special-attack defense, spear leading, and ability-phase targeting. Those details are research leads, not verified mechanics. [9][10]

### 2.2 Why copying the menu is the wrong unit of work

The same phrase can describe radically different products. An automatic repair feature might merely press Space during a visible QTE, might start and hold a nearby interaction, or might select an objective and travel across the map. A target feature might draw a circle without enforcing it, move the camera, or replace a value inside a game call. Counting these under one identical label hides the actual implementation gap.

The proposed unit is therefore a behavioral contract: observable trigger, eligible target, owned output, cancellation conditions, and independently observed outcome. Range, color, interval, theme, and keybind controls configure a contract. They are not separate gameplay wins. Shared infrastructure is valuable, but it should not inflate the advertised feature count either.

Public lists also favor dramatic labels whose prerequisites are invisible. Infinite reach, removed cooldowns, instant results, and immunity may depend on local changes, particular server weaknesses, or mechanisms completely outside the external normal-input path. This research does not establish their current operation. They are excluded from the proposed ordinary-input feature set rather than translated into reassuring names.

### 2.3 Source inspection changes the interpretation

Pinned generator and healing modules from sadboy-dev submit an internal success result and hide the local check. They do not establish an end-to-end normal-input workflow. Another inspected source, Yutzzx, instead observes needle/goal rotation and simulates a Space press. That is a timing-assistance lead, but its hardcoded offsets are not current game calibration. [11][12][14]

The inspected spear implementation contains ballistic calculation and motion lead, but its output replaces an outgoing direction through interception. Its target loop also does not enforce the displayed FOV radius, and its velocity sampling can decay the estimate when calls arrive too frequently. These are source-level observations, not measured gameplay failures. The useful idea is trajectory-aware targeting, not copying that implementation or claiming its accuracy. [13]

Auto Wiggle is an especially clear naming problem. One source calls a self-unhook operation under that label. Another defines a wiggle routine that is never called from its operating loop. Neither establishes an input-dependent carried-meter benefit. The correct conclusion is unknown and excluded, not a new claim that the meter is definitely passive. [14][15]

## 3. What the current application already contains

The local audit covered 40 grouped controls and capabilities: 20 with active source paths, eight exposed but unavailable, nine setting-only, two absent, and one mixed group. Active-source means that a consumer exists, not that the feature passed a native test. The checkout was already dirty, including untracked active VD modules, and concurrent changes were preserved. Source references were refreshed after the attack-selector refactor observed during this audit.

The baseline is HEAD ad40385ef6464bead738c7c55c6b221d5d8f40f4 plus the working tree on 2026-09-02. A prior description of VD as disconnected or frontend-only is stale for this snapshot. The current registry, persisted settings, runtime, and overlay paths are connected. The important remaining question is what each path actually does. [22][23][24]

| Existing capability | Current-source finding | Consequence for the roadmap |
| --- | --- | --- |
| Auto Attack | Killer-only normal click submission with target filters and freshness checks | Upgrade readiness and outcome checks, do not present it as a new feature. [25] |
| Auto Parry | The sole known attack profile has no contact time; the runtime returns without firing | Finish calibration before promising automatic defense. [24][26] |
| Auto Generator / Auto Skill Check | Both enable the same QTE engine | Separate QTE assistance from real repair start/hold/resume. [27] |
| Heal, rescue, pallet, vault, gate | Settings or disabled controls exist without complete action consumers | These are unfinished controls, not newly discovered ideas. [22][23] |
| Lunge, carry, hook | Disabled UI-only controls | Add real contracts before enabling the switches. [22][23] |
| Targeting and player/world ESP | Existing role filters, projections, geometry, progress, and pallet states | Reuse these sources and presentation paths. [24][28] |
| Universal aim and prediction | Reusable engines exist, but VD does not enable Universal tools by default | A VD adapter and shared ownership are still required. [24][29] |
| Auto Sprint | Shares a local walkspeed-modification path | This is not yet a stamina-aware normal sprint controller. [22][24] |
| Full-match navigation and role presets | No active implementation found in the searched source | Both are substantial additions, not preset values. [22][23][24] |

Auto Attack currently accepts unknown visibility while rejecting an explicitly occluded target. It checks a configured submission interval rather than actual weapon cooldown, and records a submitted click rather than a hit. The range setting is a trigger threshold, not an extension of reach. These distinctions matter because lowering an interval or increasing range cannot manufacture an eligible attack. [25]

The QTE engine already has useful foundations such as generation identity and a one-shot submission latch. Its generator-range predicate, however, checks for some cached generator in range rather than a proven association between the check and a repair interaction. A generic skill-check GUI name alone does not establish whether the player is repairing, healing, or doing another activity. The proposed repair and healing modes should share timing machinery while keeping action identity separate. [24][27]

Parry currently treats an equipped name containing dagger or parry as a readiness hint. That does not prove a usable charge or cooldown completion. The attack-profile contact time is deliberately unknown. Replacing that unknown with an invented value would make the UI look active while recreating the user's earlier complaint about premature actions. The correct next step is measurement and explicit support coverage. [24][26]

The world snapshot has useful positions, geometry, optional generator progress, and pallet state. It does not yet provide a complete interaction graph, gate phase, hook occupancy, carried-victim association, or item-readiness contract. Player snapshots and canonical role/state readers should remain the single source for player identity. New features should enrich these shared records rather than introduce competing detections. [24][28]

## 4. The proposed gameplay catalog

This is a proposed product catalog, not a claim that any candidate is implemented. F means finish or upgrade an existing control or behavior. N means new VD behavior or integration in the audited active source. A new integration can reuse Universal components. Three N entries are orchestration, including two full-match routines, rather than independent primitive actions. Experimental candidates stay unavailable until their specific mechanic is observed.

### 4.1 Survivor candidates

| ID | Candidate | Status | Automatic behavior worth building |
| --- | --- | --- | --- |
| S01 | Attack-specific Auto Parry | F | React to a validated incoming attack when the correct defense is actually ready. |
| S02 | Repair / Heal QTE | F | Complete a real, context-bound check once, with separate normal/perfect policy. |
| S03 | Auto Repair with Resume | F | Start, hold, interrupt, and resume a nearby valid repair interaction. |
| S04 | Conditional Self Heal / Bandage | F | Use an available self-heal option only when health, item, and danger conditions permit. |
| S05 | Teammate Healing Triage | F | Choose an eligible teammate and complete the appropriate nearby interaction. |
| S06 | Auto Rescue | F | Execute a verified teammate-release interaction with threat and target checks. |
| S07 | Threat-Aware Pallet Drop | F | Spend a usable pallet on a real escape or stun opportunity, not mere proximity. |
| S08 | Directional Auto Vault | F | Take an available traversal in the intended direction without immediate repeat. |
| S09 | Auto Gate Interaction | F | Hold a valid powered-gate interaction and stop on completion or interruption. |
| S10 | Flashlight Aim / Save | N, experimental | Track a verified vulnerable aim region during a valid item or rescue opportunity. |
| S11 | Context-Aware Auto Sprint | F, experimental behavior | Use normal sprint input for danger and travel; stamina policy requires a verified useful signal. |
| S12 | Full-Auto Survivor Routine | N, orchestration | Select objectives, travel, interact, defend, rescue, and replan after observed outcomes. |

S01 should be a supported-attack registry, not a radius spammer. Its trigger needs attack identity, phase, plausible contact, local eligibility, and defense readiness. Cancel when an interrupted wind-up is observed before defensive input is committed. A later attack cancellation can still waste a committed defense. Unknown attacks should produce an unavailable reason rather than inherit an unrelated timing profile. Separate coverage indicators for basic attacks and individual specials make support understandable without pretending every animation has the same response window.

S02 should solve the specific problem the user repeatedly reported: input before the needle actually reaches the valid zone. Observe effective GUI state, rotation direction, the current target interval, and the identity of the active interaction. Reuse the existing QTE generation and latch. Reset on replacement or cancellation. The perfect preference should be conditional on a measured perfect zone, not a fixed angle offset. A result observer should separate input submission from a successful check.

S03 turns the current repair label into the expected behavior. It should bind the chosen generator and interaction point, start the real interaction, retain the hold only while valid, service checks, and release on danger or cancellation. Resume requires reacquiring the interaction rather than reusing an old pointer. If another actor completes the objective, stop immediately. Nearby repair is a complete useful milestone, but it must not be described as walking to generators automatically.

S04 and S05 share much of the same interaction infrastructure but make different decisions. Self-heal depends on a real available item or offered ability. Teammate healing needs a valid target, ownership of the relevant interaction, and an observed health/state transition. The triage policy should weigh benefit against interruption risk and travel cost. Neither should repeatedly consume an item because a health number remains below a threshold during a delayed update.

S06 should choose an actually releasable teammate and bind the exact prompt to that target. It should not assume that every hook marker is occupied or that every low-health player is rescuable. Emergency rescue preferences can change risk tolerance, but they cannot skip eligibility. Self-unhook is deliberately not bundled into this entry: its availability and costs need separate proof, and it is not equivalent to carried-state wiggle.

S07 is resource policy as much as reaction timing. It needs the correct pallet, side, drop availability, killer approach, and a plausible benefit. A completed drop should invalidate the action for that pallet generation. An escape-oriented policy can preserve scarce resources when a valid vault or continued movement is better. A rescue-oriented policy additionally needs evidence of a real rescue window. No universal stun radius or timing is asserted here.

S08 must know which traversal is being offered and where it ends. The closest window in Euclidean distance can be on the wrong floor, wrong wall side, or wrong approach. A vault should not trigger during repair because both actions happen to share a key. Crossing confirmation and a per-traversal latch prevent bounce-back behavior. Any claim about special vault speed or repeated-window blocking remains outside this report unless measured in the current game.

S09 should become an actual endgame interaction, not a gate-marker reaction. A marker's existence does not establish that power is on, the gate is usable, or opening has completed. Once bound, opening can be fully automatic and can yield to a validated emergency. Choosing which exit to approach belongs to the route layer. Hatch presence, availability, and arrival should remain distinct observations rather than shortcuts inferred from survivor count.

S10 is a strong new product experiment because it uses a real held item and a time-sensitive opportunity. First establish whether aiming is the relevant action, what region matters, whether the killer is vulnerable, what resource is consumed, and what observable result confirms it. Only then implement automatic tracking and activation. Separate ordinary item use from a carry-save policy. Advertising alone does not establish blind duration, immunity, range, or a reliable save window. [9][10]

S11 should replace an ambiguous promise with a precise one. The proposed feature presses the game's ordinary sprint control when the observed state and travel policy permit it. It should release during incompatible actions and preserve a configurable reserve only if that reserve is actually readable. If the mechanic has no independently useful stamina control, the candidate should be removed rather than inventing a meter. This is not a renamed walkspeed override.

S12 composes the previous actions with navigation and goal choice. It should be able to explain its current goal, alternative, and blocking condition in one compact status line. A selected generator becoming complete, a new threat, or a teammate needing rescue should lead to deliberate replanning. It should not oscillate between goals on every snapshot. Character replacement and role changes invalidate pending work. This is the highest-dependency survivor milestone, not the first feature to advertise.

### 4.2 Killer candidates

| ID | Candidate | Status | Automatic behavior worth building |
| --- | --- | --- | --- |
| K01 | Weapon-Aware Auto Attack | F | Submit a normal attack only during a verified contact and readiness opportunity. |
| K02 | Sticky-Target Auto Aim | N, Universal reuse | Track one eligible survivor automatically with stable selection and input ownership. |
| K03 | Calibrated Lunge Assist | F | Initiate and steer a supported lunge using measured activation and commitment rules. |
| K04 | Auto Carry | F | Pick up an eligible downed target and confirm the carried-victim association. |
| K05 | Auto Hook | F | Use an available hook for the confirmed carried target, then observe completion. |
| K06 | Auto Break Objectives | N, conditional | Perform a real offered generator/pallet destruction interaction when strategically useful. |
| K07 | Projectile Lead Aim | N, experimental | Aim a supported projectile using measured trajectory, release delay, and target motion. |
| K08 | Ability-Phase Aim and Activation | N, experimental | Apply a supported skill's target/aim policy only during its valid activation phase. |
| K09 | Objective-Pressure Patrol | N, orchestration | Rank known pressure opportunities and travel between them using valid routes. |
| K10 | Full-Auto Killer Routine | N, orchestration | Chain goal selection, pursuit, attacks, pickup, carrying, hooking, and replanning. |

K01 should finish the existing attack path instead of racing its click interval. The decision needs actual readiness, a supported contact envelope, a valid opposing target, and sufficiently current geometry. Target state can change between selection and output, so generation checks belong at dispatch too. A confirmed down should end the attack sequence and make pickup eligible. A missing acknowledgement should not be reported as a hit or solved with unbounded click retries.

K02 should reuse Universal's targeting, aim output, motion history, and ownership. It needs a VD policy adapter rather than another aim engine. Sticky selection should retain a good current target through small ranking changes, release on invalid state, and reacquire deliberately. Both presets can operate automatically without a hold key. Conservative policy can use a narrower permitted acquisition region and preserve the player's current direction; competitive policy can acquire more assertively within verified capabilities.

K03 is not an arbitrary long attack. Determine the real activation gesture, wind-up, commitment period, steering behavior, and contact range for each supported weapon. If a target crosses behind a wall or leaves the measured opportunity before commitment, cancel when cancellation is actually supported. After commitment, the controller must know whether another action can interrupt it. The current UI placeholder should remain unavailable until those differences are represented rather than hidden in a generic distance slider.

K04 and K05 are a useful two-step interaction chain. Pickup should bind a downed target, verify eligibility, issue the real nearby interaction, and wait for carried-victim confirmation. Hooking must then associate that victim with a reachable available hook. Proximity to a hook is not occupancy evidence. A failed or cancelled pickup must not send the hooking step. Travel while carrying is a separate navigation capability with different movement constraints and threat consequences.

K06 comes from catalogued object-interaction automation, but the current game's exact eligible actions still need observation. The product should recognize the offered action rather than assume every generator can always be damaged. It should distinguish breaking a dropped obstruction from wasting time on an irrelevant object. Strategy can decide whether a validated interaction is worthwhile. Ordinary input cannot imply instant destruction, a removed animation, or a forced progress change. [9]

K07 is one of the clearest genuinely new integrations. A generic projectile solver is only a starting point. The current ability's launch speed, gravity behavior, origin, wind-up, release gesture, and target-motion uncertainty must be measured. A camera/input-based implementation should make the visible aim agree with the actual launch. Unsupported skills remain unavailable. Do not silently substitute an internal projectile-redirection mechanism for external aiming or advertise a guaranteed hit.

K08 handles skills whose useful aiming period differs from ordinary attacks. Examples in supplementary advertising include targeting around a leap or marked ability phase. That is a hypothesis to validate, not a license to trigger every recognized animation. A profile needs exact ability identity, readiness, target eligibility, activation sequence, and cancellation. If the source only proves aim during an already activated skill, automatic activation must remain a separate unproven part of the proposal. [10]

K09 upgrades information into a goal policy. It can initially rank known generators by observed progress trend, distance, current opponents, and freshness without pretending to know every unseen event. Travelling between them requires the route layer. Blood-trail evidence, when observed, can become a decaying clue with location and age, not an always-current target position. A stale clue must not override a fresh visible opportunity. Exact repairer identity requires its own observation.

K10 composes chase and interactions into a full loop. It needs commitment rules, target retention, movement, obstacle handling, weapon readiness, carried-victim identity, and result-driven transitions. The controller must distinguish losing a target from losing data. After a hook result, it should reevaluate goals rather than repeat the last input. Automatic role selection is useful only when the current game and role are actually confirmed. An unknown session should pause the routine rather than inherit an old killer plan.

## 5. Six foundations that make these features coherent

These are proposed shared systems, not extra gameplay items in the 22-row count. They are also the reason a large menu can be less useful than a smaller, correctly integrated feature set.

| ID | Foundation | First useful result | Main dependency |
| --- | --- | --- | --- |
| X01 | Objective state and history | Progress trend, observed activity, regression evidence, confidence and age | Stable object identity and fresh progress observations |
| X02 | Endgame and interaction state | Gate phase, hook occupancy, victim association, explicit target/prompt binding | New externally observable state contracts |
| X03 | Item and action readiness | Usable item, remaining resource, supported attack/ability, real availability | Current per-mechanic evidence, not name matching |
| X04 | Action ownership and outcome ledger | One deliberate action owner, cancellation, manual takeover, truthful receipts | Existing input leases extended with semantic intent |
| X05 | Full-auto role presets | One configuration choice with retained overrides and rollback | Capability-aware persisted settings composition |
| X06 | Navigation and motion control | Reach a selected interaction by a verified route and recover from obstruction | Traversability, dynamic obstacles, arrival and stuck detection |

X01 should distinguish direct state from inference. A progress decrease can support an observed regression label. Flat progress alone does not prove abandonment, and rising progress alone does not identify who is repairing. Sampling gaps and resets should break the trend rather than fabricate an event. A useful panel can say that progress has been unchanged since a particular observation without claiming hidden knowledge.

X02 is necessary for the existing gate, rescue, carry, and hook labels to become useful. Every interaction needs a current target and action identity. Hook location, occupancy, and current carried victim are separate records. Gate location, power, opening progress, and traversable exit are separate states. The source should preserve unknown values instead of replacing them with default false or a visually plausible guess.

X03 should publish readiness with a reason and evidence age. Equipped is not the same as usable. Animation observed is not the same as contact imminent. A timer can be a prediction but must not be presented as authoritative cooldown state without calibration. When the current item or ability is unsupported, the module should explain that precisely and leave unrelated supported actions available.

X04 is the coordination layer missing from a collection of independent loops. A proposed action records its role, target generation, required controls, preconditions, expected result, and cancellation policy. The arbiter picks one compatible owner and permits subordinate actions such as a QTE during repair when the combination is verified. Priority should include user takeover and validated emergencies, but not discard a nearly finished rescue merely because a lower-value nearby prompt appeared.

The current input layer already supplies useful mutual-exclusion and release behavior. Its boolean submission result is not a semantic gameplay receipt. Microsoft documents SendInput as inserting input events, with integrity-level restrictions and possible interference from existing key state. The proposed ledger should therefore distinguish requested, suppressed, submitted, observed, rejected, and unknown/timeout. A timeout means the outcome was not established, not that the server rejected it. [16][30]

Manual takeover should remain immediate in both automatic presets. Physical key/button state needs deliberate handling, including existing held inputs and release of only the controls owned by the application. Microsoft documents that GetAsyncKeyState's current-down indication is distinct from its unreliable recently-pressed bit. A background or invalid-focus situation should not become permission to keep driving the desktop. [17]

X05 should apply a role-appropriate bundle atomically, show unsupported modules, preserve explicit user overrides, and support rollback. A setting labelled aggressive should not silently change geometry accuracy, remove identity checks, or force unknown item readiness. State changes should appear on the next eligible presentation frame. Switching preset during a held interaction requires a deliberate transition, not abruptly sending a different action with the same key.

X06 is the largest missing subsystem. World geometry is not already a walkable route graph. A route needs floor connectivity, valid openings, traversal links, current blockers, appropriate local movement, and confirmed arrival. Euclidean proximity is insufficient in multi-floor or walled spaces. Stuck recovery should revise the route after bounded failure, not alternate keys forever or teleport. Until this exists, advertise automatic nearby actions, not full-map farming.

## 6. Conservative and competitive, both fully automatic

The proposed user-facing presets are Conservative and Competitive. The user's familiar legit/compe labels can map to them, but the product should define the behavior rather than imply enforcement safety. Full Auto is the activation model for both: enable the routine once, then it chooses and executes its supported actions. A hold key is optional manual control, not a requirement disguised as automation.

| Decision dimension | Conservative full auto | Competitive full auto | Invariant in both |
| --- | --- | --- | --- |
| Target acquisition | Narrower permitted opportunities and stronger retention | Broader validated acquisition and quicker reprioritization | Valid role, target state, generation, and known action eligibility |
| Defensive reactions | Smaller supported attack set and stronger confidence margin | Wider individually calibrated attack coverage | Real readiness and plausible contact |
| QTE preference | Validated normal-success interval | Validated perfect interval when feasible | Real active check, one submission per generation, result tracking |
| Pallet spending | Preserve resources unless escape/stun benefit is clear | Accept more validated pressure or save opportunities | Correct object, side, availability, and repeat suppression |
| Healing and rescue | Prefer lower-interruption opportunities | Accept higher-risk opportunities within a defined policy | Exact target, valid prompt, current resource and state |
| Aim and abilities | Less intrusive target correction within allowed scope | More assertive tracking and supported prediction | Visible output, actual range/readiness, no hidden direction substitution |
| Goal switching | Greater commitment to a still-useful goal | Faster switching when a better verified opportunity appears | Route validity, cancellation, no stale queued input |
| User intervention | Immediate takeover | Immediate takeover | Only release application-owned controls |

Aggressiveness belongs in decision policy, not dishonest mechanics. It can change how much validated risk the routine accepts, how readily it switches goals, or whether it attempts a supported perfect check. It cannot make an unavailable skill ready, create a passage through a wall, or convert an uncertain target into a known one. It should not add random delay merely to look human, and this research makes no anti-detection claim.

Some numerical settings should deliberately be withheld until calibration. A universal parry delay, arbitrary flashlight range, or guessed stamina reserve would turn an evidence gap into a slider. First establish the supported domain, then expose only values with interpretable effects. Displaying an unavailable reason is better product behavior than letting the user tune a parameter that has no functioning runtime consumer.

A compact control surface can expose routine mode, role strategy, allowed actions, resource policy, and supported-ability coverage. Detailed timing and targeting controls belong under the relevant action, not one global latency knob. A small current-action status should show what the routine is doing, why it is waiting, and whether its last action was observed to succeed. This addresses uncertainty without returning to the visual clutter the user disliked.

## 7. External feasibility, evidence gaps, and excluded claims

The decision pipeline proposed here is observation, validation, selection, owned normal input, outcome observation, then replanning. It is intentionally a single latest-state flow. A failed prerequisite stops that action and provides a reason. It does not silently fall back to a server-side shortcut or a guessed interaction.

Roblox's client/server security documentation describes server validation of client requests, including contextual checks and rate limits. That establishes a general architecture distinction, not proof of the exact validation implemented by Violence District. Sending an input or changing a local value cannot by itself establish an accepted gameplay effect. Existing local-health readback must not be relabelled as guaranteed server damage prevention. [18][24]

The standard ProximityPrompt API documents properties such as enabled state, binding, hold duration, distance, and line-of-sight requirements. A custom GUI named like a prompt is not thereby a ProximityPrompt, and its in-engine methods are not external Windows functions. The correct observation contract must match the actual interaction presented by this game. [19]

Likewise, Animator documentation can describe engine animation observations without proving a particular asset's damage frame. A visible GUI property concerns rendering rather than successful gameplay completion. For QTEs, effective visibility should include ancestor state and the active action context, not just a stale child's flag. These are reasons to validate the actual observable signal, not to copy an API method into an external process. [20][21]

| Claim or candidate | Decision | What would change the decision |
| --- | --- | --- |
| Auto Wiggle | Exclude from recommended feature count | Controlled evidence that ordinary input improves the real carried-state outcome |
| Universal self-unhook / instant recovery | Not established | An actually offered, eligible interaction and observed normal-input result |
| Silent projectile redirection | Not part of normal-input external parity | A different explicitly authorized architecture, not a renamed aim feature |
| Infinite range / multi-hit / removed cooldown / kill all | Do not promise | Current authoritative capability evidence, absent from this research |
| Instant generator or healing success | Reject as a normal-input equivalence claim | Real action completion using the intended input contract |
| Always-safe rescue or escape route | Do not promise | Traversal plus dynamic-threat evidence with explicit uncertainty |
| Flashlight saves and newer skill profiles | Keep as experiments | Current item/ability observations, valid windows, and repeatable outcomes |
| 185 advertised controls | Do not report as 185 gameplay features | A deduplicated set of independently meaningful behavioral contracts |

The absence of proof is not proof that every advertised feature is impossible. It means the roadmap should not rely on it yet. Some ideas may become feasible after observing an available local signal. Others may remain incompatible with the intended output mechanism. The report deliberately avoids pretending those two cases are already resolved.

The main evidence gaps are exact attack contact windows, defensive-item readiness, flashlight vulnerability and geometry, per-ability launch/activation details, real interaction bindings, gate and hook state, and traversability. Wiggle and passive recovery remain unresolved mechanic questions. Public sales pages and third-party source cannot replace those observations.

## 8. Acceptance plan and performance requirements

### 8.1 Evaluate outcomes, not toggles

Every candidate should first have a small scenario matrix: valid opportunity, invalid target, unavailable item, interrupted action, replaced character, stale observation, lost focus, conflicting manual input, and unknown result. A source-level test can establish selection and cancellation logic. It cannot establish that the live game accepted the action. Capture the actual scenario and expected postcondition before evaluating the implementation.

For QTEs, record the active action and target, check generation, observed needle/zone state, dispatch time, and resulting game state. A hidden check is not automatically a successful check. For repair, record start, continued progress, interruption, resume, and completion against the same objective generation. For healing and rescue, correlate the changed state to the exact target instead of a nearby player's unrelated update.

For combat, record supported attack/ability identity, target state, readiness evidence, predicted opportunity, input, and observed result. Separate misses caused by invalid prediction from unknown outcomes caused by missing observation. Parry tests must include cancelled attacks, attacks directed elsewhere, unsupported attacks, and item unavailable cases. Projectile tests should compare stationary and moving targets and stop promising support when trajectory parameters are unknown.

For navigation, measure completed arrivals, blocked-route handling, floor mistakes, unintended traversal, user takeovers, and bounded recovery from no progress. Arrival is not simply being close to the target's center. The routine must reach a position from which the intended interaction is actually available. Repeated failure should produce a paused or replanning state with a reason, not an endless stream of inputs.

Suggested product metrics are unwanted activations per valid opportunity, missed valid opportunities, observed completion rate, ambiguous-outcome rate, unnecessary resource spending, target-switch churn, manual-takeover latency, and route completion. These are proposed measurements, not measured results from this session. Compare policies on matched scenarios and report the sample sizes instead of presenting a single success as a reliable feature.

### 8.2 Preserve the existing native-refresh contract

New automation must not repeat the earlier mistake of tying visible smoothness to slow source work. Keep process reads, model discovery, parsing, and route computation off presentation and control hot paths. Publish the latest complete state and replace stale pending work rather than queueing old decisions. Re-present the latest valid snapshot at display cadence even when an observation is not yet refreshed.

Reuse the shared player snapshot, projection, exact-scene geometry, motion history, and presentation path. Do not create a second player list for flashlight aim or a separate renderer for an ability indicator. Different action freshness requirements can coexist with one snapshot contract. A world-information panel can tolerate a different age from a near-contact reaction, but the action must reject data outside its own supported validity window.

The repository's live cadence gate requires a focused, attached active profile for at least ten seconds on the highest detected relevant refresh rate. Record refresh_hz, present_fps, present p50/p95, render p95, control p95, maintenance p95, snapshot age, and dropped-frame delta. A configured target rate or successful build is not smoothness evidence. No such live gate was performed in this research session.

The gate remains red if rounded presentation FPS is below rounded display Hz, present p50 exceeds the frame budget by more than one microsecond, present p95 exceeds 1.10 times budget, a hot-path p95 exceeds budget, or dropped frames increase. These are repository acceptance requirements, not vendor measurements. No lower-rate exception is proposed.

## 9. Recommended delivery order

### Wave 0: make automatic actions coherent

Start with X04 ownership and outcome receipts, X03 readiness contracts, and capability-aware X05 presets. Keep the current source paths intact while identifying exactly what each action can claim. Add missing target and prompt associations where required. This work is not glamorous, but it enables multiple automatic features to coexist without sending mutually incompatible input or misreporting completion.

The first visible result should be a truthful current-action state and consistent cancellation behavior. The user should be able to tell whether the routine is waiting for an attack, a usable item, a valid prompt, or fresh data. Unsupported modules should remain explicitly unavailable. Do not present a decorative enabled switch as progress toward full autonomy.

### Wave 1: finish high-frequency, nearby actions

Prioritize S02 context-bound checks and S03 real repair start/hold/resume. Then S04/S05 healing and S06 nearby rescue can reuse the interaction contract. In parallel with that product sequence, collect the evidence required for S01 calibrated defense and K01 weapon-aware attack. This is a sequencing recommendation, not authorization to implement or run experiments during this research task.

These actions address repeated user frustration and have clear success conditions. A repair routine that actually starts and survives interruption is more valuable than five new ESP categories. A defense feature that correctly declines unsupported attacks is a better foundation than one that fires at every nearby killer. The product should demonstrate each complete interaction before combining them into longer routines.

### Wave 2: add distinctive capabilities

Add K02 automatic sticky aim through the existing Universal engine, then validate K03 lunge and the K04/K05 nearby carry/hook chain. Complete S07/S08 traversal decisions with resource preservation and repeat suppression. X01 objective history can support K09 pressure ranking before autonomous travel exists, provided ranking is labelled information rather than a completed patrol feature.

Run bounded mechanic-validation experiments for S10 flashlight use, K07 projectile aim, K08 ability-phase behavior, K06 objective destruction, and S11 normal sprint management. Promote only the supported subsets. An experiment that proves a advertised feature has no useful ordinary-input equivalent is a successful research outcome, not a reason to add another nonfunctional control.

### Wave 3: full-map autonomy

Build X06 navigation together with X02 interaction and endgame state, then assemble S12 and K10. Add K09 travel only after routes and arrival are reliable. The first autonomy trial should use a restricted, known set of traversals and stop on unsupported topology. Expand coverage from evidence rather than claiming every map or killer on the basis of one successful run.

Both conservative and competitive modes can then select complete routines. Their difference is how they value supported opportunities and spend resources, not whether they function automatically. Recovery after a round transition should require a fresh confirmed role, character, map, and capability set. Never continue the prior routine merely because the application is still attached to a process with the same name.

## 10. Synthesis and final recommendation

The most useful premium direction is a small set of dependable behavioral engines with role-specific policies: context-bound QTEs, real interactions, readiness-aware combat, item/ability targeting, and navigation-driven objective loops. These can support a much larger practical feature set without duplicating timing, input, target detection, or rendering systems.

The eight new VD behavior candidates are S10, S12, K02, K06, K07, K08, K09, and K10. They include integrations, experiments, and orchestration, not eight independently verified mechanics. The other 14 gameplay rows complete or upgrade controls already present. The six X foundations are explicitly not added to the gameplay count. This is the defensible expansion story: more completed tasks, not more sliders.

The immediate recommendation is to complete repair/QTE ownership and weapon/defense readiness before widening the menu. The strongest novelty experiments are flashlight targeting and projectile/ability-aware aim. Full survivor and killer routines are valuable long-term goals, but navigation and result confirmation are real prerequisites. Auto Wiggle stays out until it demonstrates a benefit over doing nothing.

No source, setting, executable, running game, or application process was modified by this research. No script was executed, no key was generated, no product was purchased, and no gameplay input was sent. Current-source findings and proposed acceptance tests must not be reported as tested native functionality.

## 11. Methodology and limitations

The investigation used three bounded research tracks: seller provenance and catalogs, readable mechanic/source analysis, and the current repository gap audit. Search angles included paid VD products, detailed role controls, changelogs, timing mechanics, objective interactions, external-input constraints, and current implementation gaps. Follow-up retrieval traced seller/store identities and inspected pinned source for misleading feature names or different execution mechanisms.

The main report uses 21 public source entries plus nine grouped local-source references. Multiple pages from one vendor were used for different questions, not counted as independent confirmation of functionality. Official documentation was used for platform semantics, not as proof of this game's exact server behavior. Seller lists were discovery material. Readable source established attempted mechanisms, not successful execution.

Primary retrieval limitations were recorded rather than hidden. CHAINIX's oversized page required text-only public HTML inspection. Azure's shop was unreachable, while its public catalog data was readable. Fluorine's detailed listing was recovered from indexed content after a direct retrieval timeout. No private Discord, paid dashboard, authenticated vendor session, obfuscated payload, or live gameplay recording was used as acceptance evidence.

The deep-research skill's referenced template and validation scripts were absent from its installed directory. The fallback was a purpose-built citation/structure check and artifact rendering, plus human-readable source ledgers. Repository artifacts remain in English. The research notes are retained under work/vd_premium_research, and the HTML/PDF are generated from this Markdown report. There were no application builds or runtime tests in this task.

The evidence is dated, not timeless. The game is described as alpha, vendor pages can change, and this checkout is under concurrent modification. Pinned third-party files preserve exactly what was inspected but may already be incompatible with the current game. Any implementation request should refresh the relevant source and observe the actual target before selecting bindings or timing constants.

## Bibliography

All public sources were accessed on 2026-09-02. A source's inclusion is not an endorsement of its software, claims, or terms of use.

[1] VIOLENCE DISTRICT. [Official experience description](https://www.roblox.com/games/93978595733734/Violence-District). Official game page. Supports broad objectives, limited pallets, and alpha status only.

[2] Project X. [Pricing](https://useprojectx.net/pricing). First-party commercial evidence. No checkout or key purchase was performed.

[3] Project X. [Supported games](https://useprojectx.net/games). First-party VD support and broad feature advertising.

[4] CHAINIX. [Product and VD catalog](https://chainixscripts.com/). First-party public HTML. VD section labelled V28 / March 2026. Oversized page inspected as text.

[5] CHAINIX. [Branded storefront](https://chainix.sell.app/). Commercial evidence with product-site identity cross-link.

[6] RBXScriptz. [Violence District product page](https://rbxscriptz.fun/scripts/violence-district). Publisher update 2026-08-26. Role tools, helper claims, and free/paid access distinction.

[7] Rak Hub. [Seller shop](https://rak-hub.mysellauth.com/). Paid-key evidence and named VD product in dated shop history. Current VD price was not established.

[8] RakHubOfficial. [Rak Hub VD listing](https://scriptblox.com/script/CURE-Violence-District-Rak-Hub-or-Auto-Parry-and-Advanced-ESP-225192). Owner-correlated marketplace advertisement through a matching shop Discord identity.

[9] Azure. [First-party hub and VD control catalog](https://hub.azure.cx/). Public website catalog data, not an executed loader. Includes 185 controls, not 185 independent gameplay features. Linked shop unavailable.

[10] FluorineHub. [Detailed VD feature listing](https://scriptblox.com/script/CURE-Violence-District-Fluorine-Hub-Auto-kill-all-escape-auto-generator-Auto-Parry-223512). Owner-named marketplace advertisement recovered from indexed content. Ownership and payment not independently established.

[11] sadboy-dev. [Generator source](https://github.com/sadboy-dev/ViolenceDistrict/blob/fe1486429304de3f227a286b38d5ba682d02a8ca/modules/autoGene.lua). Pinned revision fe1486429304de3f227a286b38d5ba682d02a8ca. Read as text only.

[12] sadboy-dev. [Healing source](https://github.com/sadboy-dev/ViolenceDistrict/blob/ed3c20f9e42ad3ccb8d8f1b3ceb4651099bff834/modules/autoHeal.lua). Pinned revision ed3c20f9e42ad3ccb8d8f1b3ceb4651099bff834. Read as text only.

[13] ibraandria. [Spear targeting source](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua). Pinned 2026-08-18 commit 547275e8fc61c33820e572fa667687a8a7a20c18. Relevant lines 635-763 and 846-864.

[14] Yutzzx. [VD functions in yutzz.lua](https://github.com/Yutzzx/yutzz/blob/e7a3cd2cb3516348938056808c3a74a963b87943/yutzz.lua). Pinned 2026-04-27 commit e7a3cd2cb3516348938056808c3a74a963b87943. Relevant lines 1872-2064. Source claims are not official mechanics.

[15] FajarFnyaFerrary. [ViolenceDistrictHub.lua](https://github.com/FajarFnyaFerrary/district/blob/c651f0241f314889ace20e11908d328dbf8255a2/src/scripts/ViolenceDistrictHub.lua). Pinned 2026-06-18 commit c651f0241f314889ace20e11908d328dbf8255a2. Header credits .ftgs. Wiggle definition and absent loop call inspected.

[16] Microsoft. [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput). Official Windows input insertion, return-value, key-state, and integrity-level semantics.

[17] Microsoft. [GetAsyncKeyState](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getasynckeystate). Official current-down and recently-pressed-bit semantics.

[18] Roblox. [Client-server security boundary](https://create.roblox.com/docs/scripting/security/client-server-boundary). General server-validation guidance, not a VD-specific validation audit.

[19] Roblox. [ProximityPrompt](https://create.roblox.com/docs/reference/engine/classes/ProximityPrompt). Standard engine prompt semantics, not proof that a named custom VD GUI uses this class.

[20] Roblox. [Animator](https://create.roblox.com/docs/reference/engine/classes/Animator). Engine animation API semantics, not attack contact-time documentation.

[21] Roblox. [GuiObject](https://create.roblox.com/docs/reference/engine/classes/GuiObject). GUI visibility and rendering semantics, not gameplay outcome acknowledgement.

[22] Current checkout. [VD control panel](../../apps/frontend/src/landing/__violence_district.tsx). Relevant rows around 541-570, 647-706, and 729-764. Lines may move under concurrent edits.

[23] Current checkout. [VD settings types](../../apps/desktop/src/settings/violence_district_types.rs) and [settings application](../../apps/desktop/src/settings/violence_district_apply.rs). Persisted fields and setting-only versus UI-only boundaries.

[24] Current checkout. [VD runtime](../../apps/desktop/src/games/violence_district.rs), [registry](../../apps/desktop/src/games/registry.rs), and [gameplay integration](../../apps/desktop/src/runtime/gameplay.rs). Relevant runtime ranges 230-349, 403-419, 454-485, 535-561, and 677-754.

[25] Current checkout. [Auto Attack](../../apps/desktop/src/games/violence_district/__attack.rs). Submission at 57-60, target predicate at 73-103, sampled-age guard at 106-107.

[26] Current checkout. [Parry observer](../../apps/desktop/src/games/violence_district/__parry_observer.rs). Sole attack profile at 18-22 lacks contact time. Runtime guard is in source [24] at 301-303.

[27] Current checkout. [QTE runtime](../../apps/desktop/src/games/violence_district/__generator_skill_check_runtime.rs), [observer](../../apps/desktop/src/games/violence_district/__generator_skill_check_observer.rs), and [timing logic](../../apps/desktop/src/games/violence_district/__generator_skill_check.rs). Shared activation at runtime line 31 and submission at 72-74.

[28] Current checkout. [World contract](../../apps/desktop/src/services/world/world_entity.rs), [world observer](../../apps/desktop/src/games/violence_district/world_observer.rs), [player role](../../apps/desktop/src/games/violence_district/player_role.rs), and [player state](../../apps/desktop/src/games/violence_district/player_state.rs). Shared identity, state, geometry, and current data gaps.

[29] Current checkout. [Universal combat evaluation](../../apps/desktop/src/games/universal/engine/combat/evaluate.rs), [prediction](../../apps/desktop/src/games/universal/engine/combat/prediction.rs), and [target validation](../../apps/desktop/src/games/universal/engine/combat/targeting.rs). Reuse opportunities, not automatically enabled VD functionality.

[30] Current checkout. [Input implementation](../../apps/desktop/src/platform/input/output/mod.rs), [input types](../../apps/desktop/src/platform/input/output/types.rs), [pulse release](../../apps/desktop/src/platform/input/output/pulse.rs), and [runtime input adapter](../../apps/desktop/src/runtime/session.rs). Current ownership, submission receipts, and cleanup mechanisms.
