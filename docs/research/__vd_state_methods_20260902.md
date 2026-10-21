# Violence District state and item-readiness research

Date: 2026-09-02

## Decision

The bounded source search did not find first-party Violence District client or server code that defines a complete externally readable survivor life-state contract, a carrier ownership relationship, or a dagger-ready/cooldown indicator. The public game page exposes only the game description and roles. The available Luau files are third-party automation or visual scripts; they are useful evidence for names and object paths, but their local flags, waits, remote calls, and aliases are not game-owned state receipts.

Implementable now:

- Treat Character.Knocked == true as a positive downed-state candidate.
- Treat Character.HookProgressDepleting == true as a positive hook/interaction exclusion candidate.
- Treat HumanoidRootPart.CanGetHealed == true as a positive heal-eligibility candidate.
- Treat an exact Tool named Parrying Dagger under Character as an equipped/possessed candidate. Treat the same Tool under Backpack as possession only.
- Preserve all other observations as tri-state or typed Unknown unless the game supplies a complete, current, typed value.

Not established by sources:

- IsHooked == false or IsCarried == false as valid negative contracts.
- Any canonical Carried, Grabbed, Carrying, or IsCarrying alias.
- A player id, object reference, or receipt proving who carries a victim.
- A game-owned Ready, Cooldown, RemainingCooldown, charge, or last-use field for Parrying Dagger.
- A reliable Alive or Uncarried result from health, attribute absence, a remote call, or a local timer.

## Current implementation boundary

The current reader is [status_reader.rs](../../apps/desktop/src/games/violence_district/status_reader.rs#L9-L32), and its classifier is [player_state.rs](../../apps/desktop/src/games/violence_district/player_state.rs#L1-L90). They still name Character.Knocked, Character.IsHooked, Character.IsCarried, and root CanGetHealed. The historical capture and ABI cautions are recorded in [__vd_interaction_methods.md](./__vd_interaction_methods.md#L133-L184). A failed or missing attribute read must stay Unknown; it must not be converted to false by this reader or by a caller.

The current schema evidence is stronger for positive candidates than for absence: a Survivor capture contained Knocked, HookProgressDepleting, RemainingCarryTime, HookedProgress, HealingPaused, HealProgress, and IsBeingHealed, but not IsHooked or IsCarried. That capture does not prove that the two missing names are semantically invalid, permanently absent, or safely false across rounds or versions.

## Pinned source findings

| Source and pinned lines | What it establishes | What it does not establish |
| --- | --- | --- |
| [Veil main.lua, commit 547275e8fc61c33820e572fa667687a8a7a20c18, lines 604-608](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua#L604-L608) and [lines 694-707](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua#L694-L707) | A public script uses Character.Knocked == true or Character.HookProgressDepleting == true as its positive skip predicate when selecting survivors. | It is not first-party game code and supplies no false contract, carry owner, transition receipt, or dagger readiness. |
| [Notties GUI, commit 141029f353e80c2bc58555dbb1964b5313b3790c, lines 90-130](https://github.com/Notties/roblox-script/blob/141029f353e80c2bc58555dbb1964b5313b3790c/violence-district/GUI/gui.lua#L90-L130) | A visual script reads plr.Character.Knocked, plr.Character.IsHooked, and plr.EquippedItem; the apparent owners are Character for life flags and Player for EquippedItem. | The color label is a presentation heuristic. Reading IsHooked without a game-owned lifecycle contract does not make missing or false values authoritative. |
| [Fishka AutoCarry, commit aecbf65e83a0e9ea2539acefa3e319531f9bcba0, lines 6-42](https://github.com/Fishka132312/Violence-District/blob/aecbf65e83a0e9ea2539acefa3e319531f9bcba0/Things/Killer/AutoCarry.lua#L6-L42) and [lines 51-65](https://github.com/Fishka132312/Violence-District/blob/aecbf65e83a0e9ea2539acefa3e319531f9bcba0/Things/Killer/AutoCarry.lua#L51-L65) | It identifies the CarrySurvivorEvent path and sends a selected targetPlayer.Character. It reads the local killer Character.IsCarrying == true before sending. | FireServer is request intent, not a successful carry receipt. The local IsCarrying check says nothing about the victim's state or the carrier's identity after the request. |
| [Fishka AutoAttack, same commit, lines 18-30](https://github.com/Fishka132312/Violence-District/blob/aecbf65e83a0e9ea2539acefa3e319531f9bcba0/Things/Killer/AutoAttack.lua#L18-L30) and [lines 42-78](https://github.com/Fishka132312/Violence-District/blob/aecbf65e83a0e9ea2539acefa3e319531f9bcba0/Things/Killer/AutoAttack.lua#L42-L78) | It treats Knocked == true as a target exclusion and checks IsCarrying == true on the local killer, then chooses by health and distance. | Health, distance, a one-second local wait, and old aliases are not a canonical life state or ownership relationship. |
| [CURE script, commit 6eb1c5760525feac491331ac69bc9ec3c1e8c727, lines 50-67](https://github.com/hadiprasetiyo/violence-district-script/blob/6eb1c5760525feac491331ac69bc9ec3c1e8c727/cure_violence_district_script.lua#L50-L67) | It shows the exact Remotes.Items.Parrying Dagger.parry path and that parryResult is looked up. The result event is not consumed elsewhere in that file. | Looking up or firing a RemoteEvent does not expose ready state, cooldown, or server acceptance. |
| [CURE script, same commit, lines 346-374](https://github.com/hadiprasetiyo/violence-district-script/blob/6eb1c5760525feac491331ac69bc9ec3c1e8c727/cure_violence_district_script.lua#L346-L374) | It searches Character and Backpack for the exact Parrying Dagger Tool, equips it locally, fires parry, and resets a local parryCD using a configured one-second delay. | Character presence is only an equipped/possession candidate. parryCD and the one-second value are script-local, not a game-owned cooldown indicator. |
| [DinoIjoNPC GetGameValue, commit 9881895841e3f76a8a497af5309570353e385087, lines 72-79](https://github.com/DinoIjoNPC/Open-Source-ViolenceDistrict-Script/blob/9881895841e3f76a8a497af5309570353e385087/ViolenceDistrict#L72-L79) | It prefers GetAttribute and then falls back to a child ValueBase. | The fallback and source aliases are a third-party compatibility heuristic. It cannot be used to infer that a missing attribute is false, and it is not a first-party schema declaration. |
| [DinoIjoNPC parry lookup, same commit, lines 545-560](https://github.com/DinoIjoNPC/Open-Source-ViolenceDistrict-Script/blob/9881895841e3f76a8a497af5309570353e385087/ViolenceDistrict#L545-L560) and [lines 578-588](https://github.com/DinoIjoNPC/Open-Source-ViolenceDistrict-Script/blob/9881895841e3f76a8a497af5309570353e385087/ViolenceDistrict#L578-L588) | It confirms the exact dagger remote path in one script and a local 0.04-second trigger throttle. | Descendant scanning for any remote named parry, arbitrary Tool fallback, and a local throttle are exploit/automation behavior, not readiness or cooldown evidence. |
| [Bac0nHck script, commit 487472fa8015e4786ec1f5f81e7345f80f6d9453, lines 242-255](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L242-L255) | It reads old interaction attributes and a RagdollTrigger ValueBase fallback for a local blocked predicate. | It is script-local decision logic and includes unverified aliases. It is not a negative or lifecycle contract. |
| [Bac0nHck script, same commit, lines 1243-1297](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1243-L1297) and [lines 1313-1317](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1313-L1317) | It uses root CanGetHealed as one teammate eligibility check, then writes local isHealing/isUnhooking flags while firing heal or unhook remotes. | A local flag, timer, or remote call is not a server receipt. CanGetHealed true is useful as eligibility evidence only. |
| [Fishka SelfHeal, same commit, lines 7-15](https://github.com/Fishka132312/Violence-District/blob/aecbf65e83a0e9ea2539acefa3e319531f9bcba0/Things/Survivors/SelfHeal.lua#L7-L15) | It fires a heal remote based only on Humanoid health below 95 percent. | Native health is not sufficient to distinguish hooked, carried, injured, or merely damaged. |

## Decision table

The reader should carry the observation kind as well as the value. A typed Bool(false) is a real negative only when that exact field was read from the current object and the game schema for that field is trusted. Omitted, unreadable, wrong-type, stale-character, and ABI-ambiguous outcomes are Unknown.

| Observation | Positive | Explicit negative | Absent, failed, stale, or wrong type |
| --- | --- | --- | --- |
| Character.Knocked | Downed candidate | Not downed by this field | Unknown |
| Character.HookProgressDepleting | Hook-progress/deactivation exclusion candidate | No positive hook-progress signal from this field | Unknown |
| Character.IsHooked | None established from public source | None established | Unknown; do not infer false |
| Character.IsCarried | None established from public source | None established | Unknown; do not infer false |
| Character.Carried or Grabbed | None established; aliases are untrusted | None established | Unknown |
| Character.IsCarrying | Local-killer condition used by scripts only | None established for victim ownership | Unknown |
| HumanoidRootPart.CanGetHealed | Heal-eligibility candidate | Explicit false may block only when current and typed | Unknown |
| HookedProgress, RemainingCarryTime, HealProgress, HealingPaused, IsBeingHealed | Progress or activity telemetry candidate when typed and current | Zero/false is not a lifecycle negative without a game contract | Unknown |
| Humanoid.Health and MaxHealth | Damaged/injured heuristic only | Full health rules out damage only | Unknown for hook/carry/alive lifecycle |
| Player.EquippedItem | Item-name candidate if typed | A different value is not dagger readiness | Unknown |
| exact Tool Parrying Dagger in Character | Possessed/equipped candidate | No Tool is not a readiness negative unless complete enumeration is proven | Unknown |
| exact Tool Parrying Dagger in Backpack | Possession candidate, not equipped | No Backpack Tool is not a readiness negative | Unknown |
| parry or parryResult RemoteEvent | Remote path/request or possible result channel | No remote is not a cooldown result | Unknown |
| local parryCD, wait, throttle, or configured cooldown | Script-local suppression only | Timer expiry is not server-ready | Unknown |
| action tag doing action | Busy/action hint only | Missing tag is not idle | Unknown |

Do not synthesize Alive, Uncarried, Unhooked, or Ready from the negative column unless the source is a complete, current, typed enumeration or a verified game-owned field. A composite state may be positive only when its required positive predicates are present; otherwise it remains Unknown.

## Identity and carry ownership

Every sample should be attached to the current Player identity and Character instance or generation. A safe carry snapshot needs, at minimum, the victim Player identity, victim Character identity/generation, carrier Player identity if the game exposes one, and a current positive victim carry signal. The Fishka script supplies only the request-side tuple targetPlayer.Character and the sender's local IsCarrying check. It never supplies a post-request victim receipt or carrier id.

For transition reasoning, keep carry and hook as separate fields. A future live or first-party receipt would need to show a same-character sequence such as downed, carried by carrier A, then hooked or released, with carrier A cleared or changed. Do not infer that relation from proximity, target selection, a HookPoint, a remote argument, or a local timer. If the Character changes, discard the prior relation rather than carrying it forward.

## Dagger readiness

The exact Tool location is the only externally readable candidate found: Character means currently equipped/held, Backpack means owned but not equipped. Neither location proves that the server will accept a parry. No public source reads a game-owned ready flag, remaining cooldown, charge, last-use timestamp, or authoritative parry result. CURE's Parrying Dagger path and one-second parryCD are local automation; Dino's 0.04-second throttle is also local. Wiki cooldown numbers conflict and are not an implementation source.

Keep separate fields for possessed, equipped, ready, and cooldown. Set ready and cooldown to Unknown until a typed, game-owned source or a verified response contract is found. Do not treat a remote existing, a successful-looking local animation, a FireServer call, or expiry of a script wait as readiness.

## False versus absent

The pinned [Roblox Instance API documentation, creator-docs commit 8bf03d9c88da9e90f187c1f34250f3a2d91c00e6, GetAttribute lines 1260-1301](https://github.com/Roblox/creator-docs/blob/8bf03d9c88da9e90f187c1f34250f3a2d91c00e6/content/en-us/reference/engine/classes/Instance.yaml#L1260-L1301) says GetAttribute returns the assigned value and nil when no attribute is assigned. [GetAttributes lines 1349-1385](https://github.com/Roblox/creator-docs/blob/8bf03d9c88da9e90f187c1f34250f3a2d91c00e6/content/en-us/reference/engine/classes/Instance.yaml#L1349-L1385) describes a dictionary of non-nil attributes, while [HasTag lines 1627-1651](https://github.com/Roblox/creator-docs/blob/8bf03d9c88da9e90f187c1f34250f3a2d91c00e6/content/en-us/reference/engine/classes/Instance.yaml#L1627-L1651) defines a boolean tag query. Thus a typed false value and an omitted key are different Luau observations. The API docs do not say that Violence District omits or writes false for IsHooked or IsCarried in every lifecycle state.

An implementation-facing observation can be represented as:

~~~text
true | false | absent | unreadable | wrong_type | stale_identity | abi_unknown
~~~

Only true or false from a trusted, current, typed field should enter a positive or negative predicate. The remaining variants map to Unknown. This is the required behavior for the missing IsHooked and IsCarried fields.

## Native ABI warning

The local native reader documents [roblox.rs attribute_bool and value reads](../../apps/desktop/src/platform/roblox/mod.rs#L154-L177) and [attribute enumeration](../../apps/desktop/src/platform/roblox/mod.rs#L223-L265). The coordinator's two-mode capture recorded a candidate attribute list stride of 0x58 and a metadata chain that reached a type-name string, but it is an observation rather than a validated, versioned ABI contract.

The pinned [nw8g offset dumper, commit 290e2caf192c61fe4984b73b7b82210366083cb6, lines 732-744](https://github.com/nw8g/roblox-offset-dumper/blob/290e2caf192c61fe4984b73b7b82210366083cb6/src/main.cpp#L732-L744) lists AttributeList, AttributeList2, AttributeToNext at 0x58, and AttributeToValue at 0x18. This is cheat-oriented offset-dumper code, not a Roblox ABI specification or lifetime guarantee. Do not hardcode descriptor pointers, selector modes, strides, or type layouts from it. A truncated list, failed pointer, or unsupported mode cannot prove that an attribute is absent.

For absence to become a negative, the native reader would need a version-supported, bounds-checked, complete enumeration of the current object's attributes and a validated typed representation. Until then, missing IsHooked or IsCarried remains Unknown, including when a historical capture did not list the name.

## Actionable integration guidance

1. Keep exact owner paths separate: Character.Knocked, Character.HookProgressDepleting, HumanoidRootPart.CanGetHealed, Player.EquippedItem, and exact Tool locations. Do not OR aliases such as Carried, Grabbed, IsCarried, or IsHooked without a source/version contract.
2. Propagate typed observation kind through the bounded native reader and shared snapshot. Use positive true gates for exclusions; withhold actions when a required state is Unknown.
3. Key carry context to victim Player identity plus Character generation. Record carrier identity only from a game-owned readable relationship; do not use a remote argument or proximity as a receipt.
4. Expose dagger possessed and equipped separately. Keep ready and cooldown Unknown rather than guessing from Tool presence, animation, local waits, or remote existence.
5. Keep remote paths and third-party scripts as discovery evidence only. Do not implement around FireServer success, script-written flags, exploit hooks, or local timers.
6. Later acceptance must capture natural downed, hook, carry, heal, and dagger-use transitions on the current game version. This research pass did not operate gameplay or submit input.

No production code was changed. No downloaded scripts were executed. No builds, tests, live probes, gameplay input, or process-memory writes were performed.
