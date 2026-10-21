# Violence District normal-input interaction methods

Research date: 2026-09-02.

Scope: bounded public-source research plus the existing repository evidence for
normal-input interaction methods in Violence District. The requested actions
are repair, teammate heal, self-heal, teammate rescue, self-rescue, carried
wiggle, pallet drop, pallet slide, window vault, exit-gate operation, Killer
carry, and Killer hook. The shared SkillCheckPromptGui QTE is covered
separately.

The sources below were read as text and were not executed. This pass did not
operate gameplay, submit input, change focus, build, test, download a script,
write to a Roblox process, or change production code. The only repository
artifact created by this pass is this report.

## Executive result

No readable public source recovered the current original Violence District
client handler for the custom pcprompts Frames. Consequently, no custom action
below has a source-backed current key, click-versus-hold setting, or
game-owned completion receipt.

There are useful but bounded candidates:

* Space is the strongest normal-input candidate for the shared skill check.
  Yutzzx isolates Space down/up, while Bac0nHck and Cunzaki independently use
  Space for the same QTE shape. This supports a shared QTE responder, not a
  repair-only or heal-only detector.
* Cunzaki uses one Space down/up attempt for an upright nearby pallet, repeated
  Space attempts while picking up a downed survivor, and repeated Space
  attempts at a HookPoint while carrying. These are source-level attempts,
  not proof that the game accepted the input. The routines do not observe a
  game-owned acknowledgment and do not expose a custom prompt binding.
* The source-selected QTE windows are script tuning. The readable sources
  disagree: Yutzzx uses Goal+104..114, CURE uses Goal+101..115, Bac0nHck uses
  Goal+102..116 for its Great branch, and Cunzaki uses Goal+102..116 for its
  Great branch. No source supplies the original UI geometry, a current
  perfect/normal/fail result contract, or a justified universal 40 ms delay.
* A left-mouse icon was present in the earlier native FreeYourself capture,
  but click versus sustained hold was not tested. It must remain an
  unverified candidate.
* Cunzaki's A/D moonwalk loop is movement/cosmetic code, not evidence for
  carried wiggle. Yutzzx's AutoWiggle calls an internal SelfUnHookEvent and is
  not a wiggle input method.
* Cunzaki's exit routine teleports to a map object named Fininshline. That is
  not normal exit-gate input. CURE and Bac0nHck use internal gate remotes.

For implementation, the safe boundary is a prompt-bound single-owner
press/hold transaction with explicit Unknown results. Treat a submit edge as
an attempt to start an action, never as completion. Acquire the exact current
prompt, target, character generation, binding, and mode before submitting.
Release on completion, cancellation, focus loss, identity replacement, or
disable. Do not retry indefinitely after an unknown result.

Confidence labels in this report mean:

* High: the pinned source clearly contains the stated code. This is confidence
  in the source behavior, not in current game correctness.
* Medium: the source and the existing native observations agree on a name or
  target shape, but the binding or ownership is incomplete.
* Low: a source sends a normal key near a plausible target, but has no
  acceptance receipt or uses heuristics.
* None: no attributable binding or completion contract was recovered.

## Prompt hierarchy and visibility

The existing native evidence identifies the custom action candidates below the
same hierarchy:

    PlayerGui
      pcprompts (ScreenGui)
        Frame
          GeneratorRepair
          PlayerHeal
          FreePlayer
          FreeYourself
          PalletDropPromptGui
          PalletSlidePromptGui
          VaultPromptGui
          Exit
          Carry
          Hook

The names are useful action labels only. A template being present does not
mean that it is offered. Effective visibility requires the PlayerGui
ancestor, pcprompts.Enabled, Frame.Visible, the prompt Frame.Visible, and the
visible state of every relevant GUI ancestor. The earlier bounded native
inspection found the requested prompt Frames hidden at capture time. Their
repair, heal, and self-free ImageLabel.Image fields were empty, with no
validated Content indirection. Text descendants included action words such as
REPAIR, HEAL, HELP, DROP PALLET, VAULT, OPEN EXIT, PICK UP, PUT DOWN, CRUSH,
CARRY, HOOK, and DESTROY, but did not expose a key glyph. The only explicit
Q text belonged to an unrelated hidden cureinject INFECT template.

There is no source-backed priority order between two visible custom Frames.
Do not select by frame order, nearest object, old prompt text, or the first
candidate returned by a traversal. If more than one candidate is effectively
visible and the target or action identity is ambiguous, submit nothing.

The shared QTE is a different hierarchy:

    PlayerGui
      SkillCheckPromptGui (ScreenGui)
        Check
          Line
          Goal

Yutzzx and CURE use this path directly. Bac0nHck scans for a GuiObject named
Check with direct Line and Goal children. A shared QTE does not reveal whether
the underlying action is repair or healing.

## Source evidence

| Source and pinned revision | Lines read | What it establishes | What it does not establish |
| --- | --- | --- | --- |
| [Cunzaki/violencedistrict, 90159e429076efe2c36c564a0df09957814a0795](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau) | [2757-2839](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L2757-L2839) | Scans Map generators, RepairProgress, exact Palletwrong.PrimaryPartPallet, PalletModel, and Window.VaultTrigger. | Current map schema, prompt ownership, or interaction success. |
| [Cunzaki/violencedistrict, QTE](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L3197-L3290) | 3197-3290 | Reads Line/Goal rotation through a script memory offset, uses Goal+102..116 for Great and a wider fallback through Goal+159, then sends Space down for 20 ms. | A current UI geometry contract, source-independent perfect zone, or external memory offset. |
| [Cunzaki/violencedistrict, drop and exit](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L3987-L4163) | 3987-4163 | Checks an upright nearby pallet and sends Space down for 50 ms/up. Finds Gate/ExitLever geometry and a typo-named Fininshline pad for teleport. | That Space was accepted, a normal gate binding, or an exit-gate completion receipt. |
| [Cunzaki/violencedistrict, pickup and hook](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L4589-L4741) | 4589-4741 | Selects downed survivors, repeats Space for pickup, then checks Carried/Carrying candidates and repeats Space at Map.Hooks child HookPoint. | Carrier ownership, successful carry/hook transitions, or a custom prompt key. |
| [Cunzaki/violencedistrict, movement and settings](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L3891-L3985) | 3891-3985 | A/D state transitions implement a configurable 90 ms default moonwalk cadence. | Carried wiggle, an action prompt mode, or an escape-progress signal. |
| [Cunzaki/violencedistrict, QTE settings](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L2287-L2342) and [UI](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L4784-L4855) | 2287-2342, 4784-4855 | Its own UI exposes Perfect/Grey timing, a script lead delay, and a drop range. | Game settings. These are this script's controls, not VD's keybind or hold settings. |
| [Bac0nHck/Scripts, 487472fa8015e4786ec1f5f81e7345f80f6d9453](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua) | [345-369](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L345-L369) | pressAction can signal a mobile action button and sends Space down/up with a 30 ms script delay. | Which path worked. Its mixed path cannot attribute success to Space. |
| Bac0nHck, [QTE discovery and rotation](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1073-L1194) | 1073-1194 | Finds Check/Line/Goal, uses Goal+102..116 for Great/success and Goal+118..157 for Good/neutral, with predictive crossing. | Original zone geometry or current game feedback. |
| Bac0nHck, [QTE event names](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1195-L1227) | 1195-1227 | Listens to Generator/SkillCheckEvent, Healing/SkillCheckEvent, and Skillcheckvalidated names, incrementing only a local validation counter. | A native external event stream, a fail event, or a grade payload. |
| Bac0nHck, [repair/heal/rescue/gate](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L947-L968) and [actions](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1228-L1421) | 947-968, 1228-1421 | Names candidate flags, tags, world points, and internal events for repair, heal, rescue, gate, pallet, slide, and vault. | The flags are game-owned acknowledgments. This script writes several of them itself and uses remote calls. |
| Bac0nHck, [carry/hook](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1506-L1545) | 1506-1545 | Tries Space through killerCommit, then uses CarrySurvivorEvent or HookEvent after a local verification callback. | Space acceptance. The internal remote fallback invalidates attribution. |
| [Yutzzx/yutzz, e7a3cd2cb3516348938056808c3a74a963b87943](https://github.com/Yutzzx/yutzz/blob/e7a3cd2cb3516348938056808c3a74a963b87943/yutzz.lua) | [1872-1891](https://github.com/Yutzzx/yutzz/blob/e7a3cd2cb3516348938056808c3a74a963b87943/yutzz.lua#L1872-L1891), [1892-1984](https://github.com/Yutzzx/yutzz/blob/e7a3cd2cb3516348938056808c3a74a963b87943/yutzz.lua#L1892-L1984) | AutoWiggle calls Carry/SelfUnHookEvent. QTE path uses SkillCheckPromptGui.Check.Line/Goal, Space down, deferred Space up, and Goal+104..114. | Normal wiggle, original perfect window, or QTE result feedback. VirtualInputManager is an in-engine service, not a native external API. |
| [ErrorNoName/Xeno-Hubs CURE, e479aa421e2c99a1a044d115514c88e0b5c90dff](https://github.com/ErrorNoName/Xeno-Hubs/blob/e479aa421e2c99a1a044d115514c88e0b5c90dff/ViolenceDistrict_CureHub.lua) | [0-10](https://github.com/ErrorNoName/Xeno-Hubs/blob/e479aa421e2c99a1a044d115514c88e0b5c90dff/ViolenceDistrict_CureHub.lua#L0-L10), [307-381](https://github.com/ErrorNoName/Xeno-Hubs/blob/e479aa421e2c99a1a044d115514c88e0b5c90dff/ViolenceDistrict_CureHub.lua#L307-L381), [442-567](https://github.com/ErrorNoName/Xeno-Hubs/blob/e479aa421e2c99a1a044d115514c88e0b5c90dff/ViolenceDistrict_CureHub.lua#L442-L567) | The header identifies a synthesis. Generator/gate sections use internal remotes. QTE fallback tries mobile touch, Space 40 ms, and mouse click, with Goal+101..115. | Any one input's success. The mixed fallback and remote calls are not normal-binding evidence. |
| [sadboy-dev generator module, fe1486429304de3f227a286b38d5ba682d02a8ca](https://github.com/sadboy-dev/ViolenceDistrict/blob/fe1486429304de3f227a286b38d5ba682d02a8ca/modules/autoGene.lua#L5-L77) | 5-77 | Selects GeneratorPoint1..4 and fires a generator skill-check remote when the shared QTE is visible. | Normal repair start, hold mode, local participation, or success attribution. |
| [sadboy-dev healing module, ed3c20f9e42ad3ccb8d8f1b3ceb4651099bff834](https://github.com/sadboy-dev/ViolenceDistrict/blob/ed3c20f9e42ad3ccb8d8f1b3ceb4651099bff834/modules/autoHeal.lua#L7-L75) | 7-75 | Selects the nearest same-team player at or below 50 health and fires a healing skill-check remote. | Normal heal start/hold, partner ownership, or authoritative success. |
| [ibraandria/ViolenceDistrict Veil, 547275e8fc61c33820e572fa667687a8a7a20c18](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua#L608-L706) | 608-706 | Uses Knocked and HookProgressDepleting attributes in target filtering. | A complete current status schema, normal bindings, or a wiggle protocol. |

The Cunzaki file is the newly inspected attributable source in this pass. Its
normal Space calls are useful candidates because they are not immediately
followed by the same action's remote in those three loops. They still have no
receipt, and they use executor functions such as keypress/keyrelease inside
Luau. Do not turn the absence of a same-loop remote into proof of success.

## Action method table

The “input evidence” column distinguishes a source attempt from a verified
binding. “Observable result” is the minimum same-action state that would be
needed to classify a native attempt. A change in shared progress, a prompt
disappearing, or a locally script-written flag is not enough.

| Action | Exact prompt and direct target references | Input and mode evidence | Observable progress or completion | Confidence and unknowns |
| --- | --- | --- | --- | --- |
| Repair | Prompt candidate: PlayerGui.pcprompts.Frame.GeneratorRepair. Target candidates: Map generator model, RootPart/first BasePart, GeneratorPoint1..4, and numeric RepairProgress. | No readable normal repair binding or hold setting. Bac0nHck starts internal Generator/RepairEvent and writes isRepairing at lines 947-968. Shared QTE Space is separate. | Acquire one offered generator and local action start; then correlate a fresh local repair signal and that generator's progress/completion. Shared RepairProgress alone does not prove local participation. | Target shape medium. Key/mode/completion none. Do not use nearest generator plus a QTE as proof of repair. |
| Teammate heal | Prompt candidate: PlayerGui.pcprompts.Frame.PlayerHeal. Target candidates: teammate Character/HumanoidRootPart and root CanGetHealed candidate; sadboy selects nearest same-team health <=50. | No normal key or click/hold mode. Bac0nHck uses internal Healing/HealEvent and writes isHealing at lines 1237-1241. | Fresh local heal start tied to the selected teammate, followed by that teammate's health/heal-progress result. A low-health teammate is not sufficient target identity. | Target shape low-medium. Key/mode/ownership none. Shared QTE must stay action-ambiguous. |
| Self-heal | No exact self-heal custom Frame was recovered in the read sources. Bac0nHck selects the local root when local Humanoid health <=50, but starts healing through an internal event. | No normal binding, mode, or item/action setting recovered. | Local healing start and a correlated local health/progress increase, with action generation preserved. | None. Health threshold is a script policy, not a game setting or input contract. |
| Rescue teammate | Prompt candidate: PlayerGui.pcprompts.Frame.FreePlayer. Direct target candidates: the selected hooked survivor and a nearby CollectionService UnhookPoint/HookPoint. | No normal key or mode. Bac0nHck sends internal Carry/UnHookEvent at lines 1298-1319 and resets its own isUnhooking flag after 2.2 seconds. The timer is not a game duration. | The same selected hooked survivor becomes free, correlated with this local rescue start. | World-point shape medium. Binding, hold duration, and target ownership none. |
| Self-rescue | Prompt candidate: PlayerGui.pcprompts.Frame.FreeYourself. Earlier native capture showed a left-mouse icon; no controlled click-versus-hold observation exists. | Bac0nHck and Yutzzx use internal Carry/SelfUnHookEvent. No isolated normal LMB or keyboard handler was found. | Local character leaves the hook or produces explicit success/failure for the same attempt. The displayed 4% chance is not a guaranteed completion. | LMB is an unverified candidate only. Mode, chance/result event, and repeat policy unknown. |
| Carried wiggle | No verified input-bearing wiggle Frame or key. FreeYourself is self-rescue, not carried wiggle. | Yutzzx AutoWiggle fires internal Carry/SelfUnHookEvent. Cunzaki A/D moonwalk uses a 90 ms default cadence but is movement code, not a carried-state loop. | A controlled carried-state progress or escape transition that changes with the exact submitted input and preserves victim generation. Time-based carry countdown alone is not input benefit. | None. No normal wiggle key, mode, progress field, or completion receipt. |
| Pallet drop | Prompt candidate: PlayerGui.pcprompts.Frame.PalletDropPromptGui. Direct target candidates from Cunzaki: Map model Palletwrong.PrimaryPartPallet or top-level PalletModel MeshPart. The source requires an upright anchor and a nearby Killer. | Best normal candidate: Space down, 50 ms, Space up at lines 3987-4039, after checking CheckInterractable is not vaulting/sliding, Killer distance <=16, and pallet distance < dropRange. No prompt binding or target argument is used. Bac0nHck's separate loop uses internal Pallet/PalletDropEvent. | The exact pallet changes from upright to dropped, with one completion latch for that availability generation. | Target medium, key candidate low, mode unknown. The source does not report acceptance or distinguish a missed Space attempt. |
| Pallet slide | Prompt candidate: PlayerGui.pcprompts.Frame.PalletSlidePromptGui. Direct target candidate: a dropped pallet and source tag PalletPointSlide. | No normal slide key or mode. Bac0nHck sends internal Pallet/PalletSlideEvent and Pallet/Slidebindable, passing a script-read sprint flag at lines 1395-1407. Cunzaki's normal Space loop is for drop, not slide. | A traversal of the same dropped pallet starts and completes. Do not treat a pallet drop orientation change as slide completion. | None for binding. Target tag is a discovery candidate only. |
| Window vault | Prompt candidate: PlayerGui.pcprompts.Frame.VaultPromptGui. Direct target candidates: Cunzaki exact Window.VaultTrigger; Bac0nHck source tag VaultPoint. | No normal survivor vault binding or hold mode. Bac0nHck uses internal Window/VaultEvent and Window/Vaultbindable at lines 1409-1421. Its Killer Space attempt is mixed with killerCommit and an internal fallback. | Local vault start and completion across the selected window, including direction/side and character generation. | Target low-medium, key/mode none. A visible Window/VaultTrigger does not expose the custom key. |
| Exit gate operation | Prompt candidate: PlayerGui.pcprompts.Frame.Exit. Cunzaki geometry references Map.Gate and Gate.ExitLever.Main or Gate.Box. Bac0nHck uses tagged ExitPoint. | No normal gate binding or hold setting. Cunzaki's later Fininshline movement is teleport, not gate input. Bac0nHck uses internal Exit/LeverEvent; CURE uses internal Remotes.Gate.Escape. | First correlate local lever action and the same gate opening/powered transition; only afterward treat crossing the escape boundary as a separate escape action. | None. Gate powered state is not proof that this player operated the lever. |
| Killer carry/pickup | Prompt candidate: PlayerGui.pcprompts.Frame.Carry. Direct target: one Survivor Character/HumanoidRootPart that is downed and not carried/hooked. Bac0nHck excludes IsCarried and IsHooked; Cunzaki checks low health/Downed candidates. | Cunzaki repeats Space down 30 ms/up while repositioning behind a downed target for up to 1.2 s at lines 4589-4679. Bac0nHck tries Space in killerCommit then may fire internal Carry/CarrySurvivorEvent. | The selected victim becomes carried by this local Killer, not merely by another carrier. Preserve both victim identity and local carrier ownership. | Target medium, normal Space candidate low, mode unknown. Cunzaki does not read a Carry prompt or a success receipt. |
| Killer hook | Prompt candidate: PlayerGui.pcprompts.Frame.Hook. Direct target: the same carried victim plus nearest Map.Hooks child HookPoint. Cunzaki checks Carried/Carrying candidates. | Cunzaki positions at HookPoint then repeats Space down 40 ms/up 40 ms for 0.8 s at lines 4681-4741. Bac0nHck uses internal Carry/HookEvent after a Space attempt. | The same victim becomes hooked at the selected HookPoint and local carry ownership clears. A nearby hook alone is not enough. | Target medium, normal Space candidate low, mode unknown. No accepted/rejected hook signal was recovered. |
| Shared repair/heal skill check | PlayerGui.SkillCheckPromptGui.Check with direct Line and Goal children. | Space is corroborated by Yutzzx's isolated down/deferred-up path at lines 1899-1905 and by Bac0nHck/Cunzaki. Yutzzx uses target+104..114. Bac0nHck uses Great target+102..116 and Good target+118..157. Cunzaki uses Great target+102..116 and fallback through +159, with 20 ms release. CURE uses mixed touch, Space 40 ms, and mouse fallback with +101..115. | Require one fresh QTE generation, sane moving Line/Goal geometry, one response, and a game-owned normal/perfect/fail feedback signal correlated to the action generation. Prompt disappearance or a key edge is only an attempt. | Space candidate high for this prompt shape. Exact zone low, release delay low, repair/heal attribution and result feedback unknown. |

## QTE geometry and feedback finding

The readable handler evidence is consistent about the object names and partly
consistent about the input, but not about the success-sector constants:

| Source | Geometry logic | Input | Feedback |
| --- | --- | --- | --- |
| Yutzzx, [1892-1984](https://github.com/Yutzzx/yutzz/blob/e7a3cd2cb3516348938056808c3a74a963b87943/yutzz.lua#L1892-L1984) | Normalize Line and Goal rotation to 0..360; accept Goal+104..114 with wrap handling. | Space down, deferred Space up. | Stops monitoring after submit. No normal/perfect/fail listener. |
| Bac0nHck, [1073-1194](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1073-L1194) | Finds Check/Line/Goal; Great/success Goal+102..116; Good/neutral Goal+118..157; adds a script offset and predicts a crossing. | pressAction, which can signal mobile UI and send Space down/up. | [1195-1227](https://github.com/Bac0nHck/Scripts/blob/487472fa8015e4786ec1f5f81e7345f80f6d9453/violence-district.lua#L1195-L1227) names SkillCheckEvent and Skillcheckvalidated, but only increments a local counter. No fail or grade payload. |
| Cunzaki, [3197-3290](https://github.com/Cunzaki/violencedistrict/blob/90159e429076efe2c36c564a0df09957814a0795/violence.luau#L3197-L3290) | Reads a script-specific float at Line/Goal+0xE8; stable Goal; Great Goal+102..116; a wider Good fallback through Goal+159; optional prediction. | Space down/up with a source-specific 20 ms release and configurable lead. | No game-owned result listener. Branch labels GREAT and GOOD-FB are local labels. |
| CURE, [484-567](https://github.com/ErrorNoName/Xeno-Hubs/blob/e479aa421e2c99a1a044d115514c88e0b5c90dff/ViolenceDistrict_CureHub.lua#L484-L567) | Goal+101..115. | Touch center if a mobile action button exists, otherwise Space for 40 ms and then mouse button 0. | No isolated result attribution. |

No source provides a readable original handler that constructs the ring,
gradient, or success sector. A source-specific field such as Cunzaki's
Line/Goal+0xE8 is not an external Roblox layout contract. The branch names
GREAT, GOOD, and GOOD-FB are script decisions, not observed server feedback.
The existing native assumptions of Goal+102..116, Goal+104..114, and a 40 ms
delay must therefore remain calibration settings or Unknown, not be described
as game constants.

Bac0nHck's Skillcheckvalidated names are useful future observation candidates
inside an in-engine environment, but a native external process cannot subscribe
to a Luau RemoteEvent or BindableEvent through the Roblox object model. Even in
the source, the listener only bumps a local counter and does not identify
normal versus perfect versus fail. A native implementation must observe an
independent, game-owned visible/state transition and preserve the QTE
generation. A rotated GUI image, prompt disappearance, or a local injected key
does not supply that result.

## Image-only key and mode decoding

The official Roblox ImageLabel contract explains why the current empty Image
read does not reveal a key by itself:

* ImageLabel.Image is a ContentId that reads and writes the ImageContent
  property. [ImageLabel.yaml lines 964-1011](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/ImageLabel.yaml#L964-L1011)
* ImageRectOffset selects a pixel offset from the top-left of an image and
  ImageRectSize selects the displayed pixel area. Together they support sprite
  sheets. [ImageLabel.yaml lines 1114-1186](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/ImageLabel.yaml#L1114-L1186)
* UIGradient changes appearance using Color, Transparency, Offset, and
  Rotation. It does not define a key binding or a semantic success sector.
  [UIGradient.yaml lines 7-18](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/UIGradient.yaml#L7-L18)

The earlier bounded native inspection saw empty Image strings and no validated
Content pointer for the requested prompt ImageLabels. It did not recover an
asset ID, a sprite sheet, or a rendered-image-to-key map. Do not invent a
Content offset, infer a key from arbitrary texture bytes, or treat a local
icon name as a binding. A real visible key label, a validated asset mapping,
or a separately correlated live input observation is required.

If a prompt is actually a Roblox ProximityPrompt rather than one of the custom
Frames, its public properties provide a different route:

* KeyboardKeyCode identifies the keyboard key and defaults to E;
  HoldDuration is the seconds required before the prompt triggers;
  Enabled controls whether it is shown; and MaxActivationDistance and
  RequiresLineOfSight constrain offering. [ProximityPrompt.yaml lines
  41-58](https://raw.githubusercontent.com/Roblox/creator-docs/main/content/en-us/reference/engine/classes/ProximityPrompt.yaml#L41-L58),
  [201-251](https://raw.githubusercontent.com/Roblox/creator-docs/main/content/en-us/reference/engine/classes/ProximityPrompt.yaml#L201-L251),
  [320-331](https://raw.githubusercontent.com/Roblox/creator-docs/main/content/en-us/reference/engine/classes/ProximityPrompt.yaml#L320-L331)
* Triggered occurs on a key press or after HoldDuration; TriggerEnded is the
  release signal for longer interactions such as healing. The official
  contract therefore distinguishes press, hold-until-trigger, and
  hold-through-action. [ProximityPrompt.yaml lines
  588-630](https://raw.githubusercontent.com/Roblox/creator-docs/main/content/en-us/reference/engine/classes/ProximityPrompt.yaml#L588-L630)
* InputHoldBegin and InputHoldEnd are in-engine methods intended for a
  developer's custom prompt UI. They are not callable external APIs.
  [ProximityPrompt.yaml lines 428-467](https://raw.githubusercontent.com/Roblox/creator-docs/main/content/en-us/reference/engine/classes/ProximityPrompt.yaml#L428-L467)

The custom pcprompts Frames do not expose a recovered ProximityPrompt object
or its properties in the inspected evidence. Do not copy the ProximityPrompt
default E or HoldDuration semantics onto those Frames.

## External transaction method

The source evidence supports a finite transaction design even where it does
not support an action-specific binding:

1. Acquire exactly one effectively visible action Frame or one QTE. Recheck
   the current local Player, character generation, role, prompt parent chain,
   prompt visibility, and focused input eligibility.
2. Resolve one canonical target from the same current context. For a
   teammate action, retain the exact character/root identity. For a world
   action, retain the exact generator, pallet, window, gate, or HookPoint
   identity. A nearby object is only a candidate.
3. Resolve a binding and mode. Use only a key label, a validated image mapping,
   a real ProximityPrompt.KeyboardKeyCode/HoldDuration, or a live
   action-specific correlation. If the key or mode is Unknown, do not submit.
4. Give one input owner exclusive ownership of the chosen key/button. For a
   press, send one matched down/up. For a continuous hold, send DOWN once and
   retain it while the exact offer and target remain valid. Never emit a fresh
   mouse-down or key-down every tick for a hold.
5. Observe two phases. First require a fresh action-start change. Then require
   the action-specific result from the table. Shared progress, prompt hiding,
   a source-written attribute, and a successful call to a local input API are
   not completion receipts.
6. Release on result, cancellation, prompt hide, target replacement, character
   replacement, role change, focus loss, or disable. On timeout, classify
   Unknown and release. Reacquire before any new attempt.

Windows key-state sampling is only an observation aid. The high bit of
GetAsyncKeyState reports the current physical state; the low recent-press bit
is not reliable for attribution. A sampled edge can be missed, and a physical
state is not a Roblox handler receipt. [Microsoft GetAsyncKeyState](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getasynckeystate)

For the same reason, CURE's touch/Space/mouse fallback and Bac0nHck's mobile
signal plus Space cannot be used to infer which preceding input worked. A
remote call or local flag after that mixed path cannot prove that the normal
input succeeded.

## Implementation boundary

The following can be implemented externally without inventing a VD mechanic:

* exact prompt hierarchy discovery with full effective-visibility checks;
* latest-only prompt generations and stale-parent/character rejection;
* tri-state action eligibility and Unknown propagation;
* one-owner press, hold-until-trigger, and hold-through-action transactions;
* explicit release/cancel paths and target-generation latches;
* shared QTE Space response when the feature is explicitly shared, with
  geometry treated as a configurable calibration and result kept separate;
* guarded, disabled-by-default source candidates for Cunzaki's pallet-drop,
  pickup, and hook Space attempts until each is correlated in a user-approved
  live calibration.

The following remain unsupported by this research alone and must not be
silently enabled as verified methods:

* repair, teammate heal, self-heal, rescue, self-rescue, pallet slide, vault,
  and exit-gate custom bindings or hold modes;
* carried wiggle or any claim that A/D movement improves escape;
* normal/perfect/fail QTE result decoding;
* target ownership inferred solely from health, distance, prompt text, or a
  source-local attribute;
* gate escape inferred from gate powered state or a teleport to Fininshline.

The bounded public-source search is exhausted for this pass, not globally
proven impossible. The decisive next evidence is one user-coordinated,
automation-off interaction at a time: capture an effectively visible prompt,
physical down/up edge, local start, target identity, and action-specific
completion/cancel state. Do not consume a scarce pallet or the 4% self-rescue
chance without choosing that exact calibration.

## Local evidence consulted

The prior maintained research was read first to avoid repeating its exhausted
searches:

* [docs/research/__vd_interaction_methods.md](./__vd_interaction_methods.md) records
  the existing prompt hierarchy, input-owner transaction, QTE conflict, and
  native ImageLabel observation.
* [docs/research/__vd_action_research.md](./__vd_action_research.md) records the
  existing action observer, shared QTE limitations, target/status evidence,
  and earlier source scans.

No production source, probe, log, or other document was changed.
