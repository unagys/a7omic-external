# Violence District: Stalker and Hidden Lua source findings

Research date: 2026-09-07. This report follows the user's requested source lane: public VD Lua, read as inert text. It does not depend on owning either killer. No Lua was executed and no native input, build, application source edit, or gameplay validation was performed.

## Result

The inspected scripts provide **real discovery identifiers but no complete Stalker or Hidden decision contract**. FIKO contains an incoming ability-notification path for Stalker and Hidden. BOLONG contains manual Hidden remote buttons and a broad local scheduler-hook attempt. None of these snippets implements verified external Stalker gauge/grab automation, marked-target tracking, or collision-aware Leap assistance.

The useful next step is narrow: investigate the named ability objects and their observable UI/state effects, retaining explicit unknowns. Do not treat event-object existence as event activity or copy the scripts' lack of gating into the external worker.

## Pinned sources

| Source | Exact artifact | Local inert text |
| --- | --- | --- |
| FIKO | [DVXsys/FIKO-HUB.lua, commit 61549f8a7b22fea8432da65e0720cbe3da29608a, VIOLENCE DISTRICT](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT) | `work/vd_fiko_pinned_sep7.lua` |
| BOLONG | [pozzi300-droid/BOLONG-HUB, commit eb10a53b4cf892244b536d607e204e94ee6da263, scripts/ViolenceDistrict.lua](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua) | `work/vd_bolong_pinned_sep7.lua` |
| VdLigit | [mm3xwqi/s, commit ccb978f9c34c6e68212a5148cd5129d93dfa34ce, VdLigit.lua](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua) | `work/vd_ligit_pinned_sep7.lua` |

These source pins come from the existing repository research registry. The retained files were read in this pass; they were not executed or re-downloaded. Literal searches for `stalk`, `hidden`, `grasp`, `leap`, and `myers` found relevant ability code in FIKO/BOLONG, and no matches in the retained VdLigit file. That is a bounded text-search result, not proof about every version or indirect alias.

## FIKO: ability discovery and notifications

### Concrete paths and direction

The allowlist contains `Hidden.M2` and `Stalker.StartStalking`, mapped to notification labels M2 and Stalk. The surrounding traversal restricts killer handling to objects whose full name contains `ReplicatedStorage.Remotes.Killers`. It accepts RemoteEvent and BindableEvent instances, attaching to `OnClientEvent` or `Event` respectively. Thus the discovered paths are:

- `ReplicatedStorage.Remotes.Killers.Hidden.M2`
- `ReplicatedStorage.Remotes.Killers.Stalker.StartStalking`

These are **incoming event-listener candidates**, not a Stalker activation call, a held input, a charge reader, or an external ABI. [Allowlist and listener transport, lines 853-881](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT#L853-L881).

### Actual gating and state

For objects under a known killer folder, the callback calls `setKillerType(kn)`, derives the allowlist key from the folder and event name, and optionally emits a four-second notification. The callback accepts but does not inspect its variadic payload. The only notification gate is a label match plus `abilityNotifyEnabled`; there is no target eligibility, local killer role, cooldown, resource, active-action, or confirmation gate in this callback. [Callbacks, lines 883-909](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT#L883-L909).

`knownKillers` begins with explicit names including Stalker and Hidden, then adds every Folder directly under `Remotes.Killers`. `killerTypeName` is one mutable global label. Its setter updates ESP labels for players identified as killers; it is not bound to the event sender or a target identity. [Identity setup and setter, lines 113-161](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT#L113-L161).

It enumerates all existing ReplicatedStorage descendants and subscribes to future additions. A weak-key table suppresses repeated connections. No Stalker stop/expiry handler, Hidden mark-target field, same-character generation check, or ability reset handler is established in this path. Four seconds is the toast lifetime, not an ability duration. [Registration, lines 976-977](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT#L976-L977).

### Useful external implication

Use the exact paths as a bounded object-discovery list. If an external snapshot finds them, record instance identity and class without claiming the ability fired. FIKO supplies no event payload schema and polling a RemoteEvent instance is not equivalent to subscribing to `OnClientEvent`. A usable external signal must be a demonstrated persistent state/HUD/animation effect correlated with that action. Do not copy the global last-event killer label as authoritative player identity.

## BOLONG: Hidden buttons, not an aim controller

The Killer No Cooldown section contains two manual UI buttons:

| Button | Literal source evidence | What is missing |
| --- | --- | --- |
| Fire Leap (Hidden) | Line 6921 ends with `:FireServer(true)`. Its preceding property token is malformed as `LeapN0pxXlzxOQ`, joined to the local variable identifier. The surrounding path references `ReplicatedStorage.Remotes.Killers.Hidden`. | A syntactically intact `Hidden.Leap` call, target or look vector, role/readiness checks, accepted motion, landing or cooldown receipt. |
| Fire M2 (Hidden) | Lines 6928-6930 contain `Hidden.M2` followed by the local variable's `FireServer` call with an empty table and `false`. | Meaning of either argument, a target selector, mark-state observation, eligibility, accepted damage/mark, cooldown or reset. |

[Buttons and exact malformed text, lines 6918-6932](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L6918-L6932).

The callbacks are wrapped in `pcall`, and their error/result values are discarded. The Leap path is an **intended-path inference** from the button label and joined identifier, not verified source syntax. Do not silently repair the artifact and present the repaired call as observed. Even the clearer M2 text does not establish a working server contract. The no-cooldown toggle is separate from these buttons; the button callbacks do not test its value.

External implication: these snippets supply research names and attempted transports. They do not provide native input bindings. Neither demonstrates aiming, predicting a leap, following a marked player, or knowing when an activation is accepted. Reimplementing the calls from another process would not be the project's pure external observation/native-input method.

## BOLONG: what the cooldown feature really attempts

A table matches numeric delay values `25`, `17`, `30`, and `67.8`. The hook body attempts to intercept `task.delay` and replace matching delays with zero while enabled. Disable attempts `restorefunction(task.delay)`. The retained artifact splits `hookfunction` into `hook` and `function`, another integrity problem. [Hook body, lines 153-184](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L153-L184). [Toggle, lines 6900-6906](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L6900-L6906).

This is a broad scheduler mutation, not an ability cooldown observer. The hook does not discriminate caller, killer, target or ability. Its number table therefore does not prove which cooldown belongs to Hidden, when a timer begins, or server readiness. It supplies no externally readable charge attribute. Do not implement these numbers as readiness timers or advertise no cooldown from this text.

## Reject the misleading mobile alias

`Hidden-mob` appears beside `Slasher-mob`, `Masked-mob` and `Killer-mob` in mobile control matching. The surrounding code handles an `attack` GuiButton and Touch input under Controls/Control ancestry. It is not a Hidden NPC, clone, marked survivor, or hazard class. [Mobile controls, lines 3095-3120](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L3095-L3120).

## Implementation packet

| Capability | Useful concrete lead from Lua | Still required before active behavior |
| --- | --- | --- |
| Stalker observation | Exact `Stalker.StartStalking` event name and incoming notification usage. | Observable start/stop transitions, gauge type/units, mode/readiness, target attribution and freshness. |
| Stalker grab | No relevant grasp/grab implementation established in these inspected matches. | Actual input, eligibility, charge consumption, hit/miss/stun handling and resulting state. No guessed Grab or EvilGrasp field. |
| Hidden Mark | FIKO incoming `Hidden.M2`; BOLONG attempts outgoing M2 separately. | Payload-independent observable mark identity/lifetime, native binding, readiness, interruption and result. Opposite transport directions do not imply identical payloads. |
| Hidden Leap | Manual Leap-labeled button with damaged path syntax. | Intact current identity, native binding, accepted movement, trajectory/clearance/landing and cooldown lifecycle. |

The first implementation-worthy artifact should be an observation receipt containing exact instance path/class, owning character generation, raw typed value or readable HUD presentation, and before/after action correlation. Retain unknown when no persistent observation exists. Candidate event names can reduce discovery cost now; they cannot legitimately switch existing waiting controls into working status.

Only this document was created/rewritten for this subtask. Existing `work/vd_*_pinned_sep7.lua` files were retained unchanged. Earlier wiki/video exploration did not contribute gameplay constants to this Lua-focused report.
