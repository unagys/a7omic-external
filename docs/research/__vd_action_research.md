# Violence District action research

Checked: 2026-09-02. These are bounded, read-only research passes. Public scripts were read as text, never executed. No game input, process mutation, application build, application restart, credential disclosure, or anti-cheat bypass was performed by this research worker. Later authorized live checks use the existing local bridge and a `PROCESS_VM_READ`-only helper.

**Evidence correction, 2026-09-02:** the coordinator subsequently inspected the native Roblox screen and found `Disconnected`, idle for 20 minutes, `Error 278`, while the bridge still reported attached and identity-verified. All memory probes before the reported reconnect, including the 03:07-03:33 UTC animation/prompt/definition checks below, are therefore **client-memory/ABI observations only, not connected live-gameplay evidence**. Advancing animation time, a readable character, Team, and bridge attachment did not establish a live server session. Their memory-layout observations remain useful; they do not validate combat, bindings, server outcomes, or connected gameplay behavior. The coordinator performed the reconnect; this research worker did not send input. A coordinator-supplied native screenshot at approximately 03:40 UTC subsequently showed first-person Killer gameplay with an axe and round timer 14:23. New post-reconnect recordings must be identified separately and correlated with the coordinator's timestamped manual input rather than promoting changed asset IDs to confirmed attacks.

## Result

### Coordinator update: native wiring and remaining live gates

The configured development application has rebuilt and loaded the native Auto Attack/target/range-indicator path. Its settings have been verified through native update/read-back, and scoped values were restored with Universal still selected. The ground-projected range outline uses existing camera projection and canonical Killer detection; no separate renderer or role classifier was introduced. The local actor now participates in the existing latest-only motion worker rather than waiting for the 50 ms metadata scan. The regression for current pose, immutable published frames, and respawn identity first failed and then passed.

The latest full native suite reports 432 passed, seven ignored, and one architecture line-budget failure. The VD runtime subset reports 92 passed and four live probes ignored. Frontend typecheck/build and the 30 focused UI tests pass. These are implementation/test receipts, not gameplay acceptance.

The bounded 06:20:02 UTC probe resolved a current Survivor with 20/100 health but no validated native containers for `Knocked`, `IsHooked`, `IsCarried`, or `CanGetHealed`. Unsupported containers remain unknown rather than false. Auto Attack therefore has a real input path but can remain gated in the live game; no hit/readiness claim is made. Likewise, the 45-second focused GUI recording `work/vd_survivor_20260902_20260902_131356.csv` contained no active skill check or action input. Hidden progress text retained hook-related labels and must not be treated as an active repair/heal context. Manual action calibration is still required.

The connected native world pass reached 50 mesh instances, but its 12-second 480 Hz cadence check failed. The recording predates the local-motion fix and must be repeated during active gameplay before any smoothness claim. Current acceptance details and retained artifacts are tracked in `work/vd_e2e.md`; the original discovery notes below are historical where superseded.

### Coordinator update: first connected attack recording

At 2026-09-02 05:45:53-05:46:23 UTC, the native screen showed a connected first-person Killer round. `work/vd_local_attack_20260902_124655.jsonl` contains 1,824 bounded registry samples for the independently verified current Player/character/Animator. The coordinator submitted one ordinary left click in the gameplay area at 05:46:13.136-05:46:13.288 UTC; no survivor was visible. The recorder itself remained read-only.

- `lungehold`, asset `110355011987939`, appeared at 05:46:13.287 with time `0.020833336` and lasted through approximately 05:46:13.396.
- `attack`, asset `139369275981139`, appeared at 05:46:13.317 with time `0.020833336` and remained through approximately 05:46:15.315, ending at sampled time `1.7166667`.
- Idle asset `96355067685976` remained present and was itself non-looped. It and the hold phase must not become incoming-strike detections.
- One sample rejected a sentinel change instead of publishing a torn registry. The remaining 1,823 samples validated.

This identifies one attack asset in this client build, not every Killer/skin/attack variant, a server hit, a contact frame, dagger readiness, or a parry outcome. Production recognition now includes this observed asset with `contact_time: None`. Runtime dispatch requires a known per-attack contact time; the previous universal `0.42` assumption was removed. Historical statements below about an empty recognition list predate this recording. Auto Parry is still not live-accepted.

There is enough evidence to improve observation, action arbitration, and outcome reporting. There is not enough primary-source evidence to declare every gameplay action implemented or successful. The public game page describes an alpha with changing behavior, not a stable automation API. Most advertised full-feature scripts inspected here were loaders, obfuscated programs, or missing files. [Official game page](https://www.roblox.com/games/93978595733734/Violence-District)

The most important concrete finding is that a visible skill-check prompt is not sufficient to distinguish repairing from healing. Two readable, author-hosted modules use the same `SkillCheckPromptGui > Check` but different action destinations. Their local success messages and hidden prompts are not independent evidence that the server accepted anything. [Generator module](https://github.com/sadboy-dev/ViolenceDistrict/blob/fe1486429304de3f227a286b38d5ba682d02a8ca/modules/autoGene.lua), [Healing module](https://github.com/sadboy-dev/ViolenceDistrict/blob/ed3c20f9e42ad3ccb8d8f1b3ceb4651099bff834/modules/autoHeal.lua)

## Evidence and source dates

Dates below are source commit dates where available, otherwise the retrieval date. Repository-hosted code establishes what that script does; it does not establish official game semantics or current live compatibility.

| Source | Date | Confirmed observation | Confidence and limitation |
| --- | --- | --- | --- |
| [Official Violence District page](https://www.roblox.com/games/93978595733734/Violence-District) | Retrieved 2026-09-02 | Survivor/killer roles and scarce pallets are part of the game description. The game is identified as alpha. | High for the description; no bindings, hit windows, prompt paths, or success-receipt schema. |
| [sadboy-dev generator module](https://github.com/sadboy-dev/ViolenceDistrict/blob/fe1486429304de3f227a286b38d5ba682d02a8ca/modules/autoGene.lua) | 2026-04-18 | Searches `Map` for exact `Generator` names and `GeneratorPoint1` through `GeneratorPoint4`, watches `SkillCheckPromptGui.Check.Visible`, then invokes an internal generator remote and hides the prompt. | High for source behavior; low for current game correctness. Its distance threshold is a script heuristic, not an official interaction radius. |
| [sadboy-dev healing module](https://github.com/sadboy-dev/ViolenceDistrict/blob/ed3c20f9e42ad3ccb8d8f1b3ceb4651099bff834/modules/autoHeal.lua) | 2026-04-19 | Uses the same prompt, selects a low-health teammate, invokes an internal healing remote, and hides the prompt. It does not implement a normal-input healing start/hold workflow. | High for source behavior; no verified healing result, self-heal contract, native key, or calibrated QTE interval. |
| [ibraandria Veil module](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua) | 2026-08-18 | Filters survivors with `Knocked` and `HookProgressDepleting`, targets projected character positions, and changes the Veil spear remote through an internal namecall hook. | High for source behavior; attributes are discovery candidates only. Ballistic constants and the hook are not external implementation contracts. |
| [lixxWW loader](https://github.com/lixxWW/ViolenceDistrict/blob/8c649597b2a259641b1d79a72a992b04f9f24ca2/ViolenceDistrict.lua), [VD payload](https://github.com/lixxWW/ViolenceDistrict/blob/e2fd51f0356ac2d04c3a83d001a4e4da8f204f4e/violencedistrict.lua) | 2026-08-15 / 2026-08-29 | The readable file routes to a separate obfuscated payload. | No verified action logic or timings extracted. Do not treat a loader as an implementation. |
| [TexRBLX original](https://github.com/TexRBLX/Roblox-stuff/blob/f69235c23a29686f0230e54de77b5a2cac5c028f/violence-district/script.lua), [rewrite](https://github.com/TexRBLX/Roblox-stuff/blob/1c773afc2b30a08f68f3f0a3f04226d7f8695091/violence-district/vd_rewrite.lua) | 2025-09-13 / 2025-11-28 | Both available programs are obfuscated. | No verified bindings, attack allowlist, interaction rules, or acceptance logic extracted. |
| [PanduHub repository](https://github.com/Pandu-Hub12/PanduHub) | Retrieved 2026-09-02 | The advertised `Free.lua` URL returned HTTP 404; the current tree contained a library and README. | Advertisements do not establish an available implementation. |

Other search results, mirrored snippets, and community item guides were discovery leads only. No numeric cooldown, success interval, or key binding from those secondary pages is promoted to an authoritative rule here.

## External boundary

- `RemoteEvent:FireServer`, Roblox signal subscriptions, `Animator:GetPlayingAnimationTracks`, and `ProximityPrompt:InputHoldBegin/End` are Roblox-side APIs. A separate Windows process cannot obtain them merely by reproducing Luau call syntax. Reuse external readers and native input, not remote calls or executor hooks. [Remote communication](https://create.roblox.com/docs/scripting/events/remote), [Animator](https://create.roblox.com/docs/reference/engine/classes/Animator), [ProximityPrompt](https://create.roblox.com/docs/reference/engine/classes/ProximityPrompt)
- Read a prompt's actual `KeyboardKeyCode`, `HoldDuration`, `Enabled`, `MaxActivationDistance`, and `RequiresLineOfSight` when the current game exposes a real `ProximityPrompt`. Do not assume every interaction is a prompt, or that the default key is the user's binding. Roblox documents these fields and native hold events, but not VD's custom controls. [ProximityPrompt reference](https://create.roblox.com/docs/reference/engine/classes/ProximityPrompt)
- `SendInput` reports how many events entered the Windows input stream, not whether Roblox consumed them or whether a server accepted an action. It is subject to integrity-level restrictions. Foreground identity must be checked immediately before submission, and owned key/button releases must survive cancellation. [Microsoft SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)
- Server-side state, distance, timing, and permission validation can still reject a locally submitted action. Do not bypass those checks or equate a local property change with shared game state. [Roblox client/server boundary](https://create.roblox.com/docs/scripting/security/client-server-boundary)

## Source comparison at initial research (historical)

These observations describe this checkout at research time, not a live acceptance test.

1. Parry observation currently accepts early-start, non-looping animation tracks without an attack-ID allowlist. The runtime applies one `0.42` second contact time, inferred network lead, and a configurable elapsed-time cooldown. Equipped tool text containing `dagger` or `parry` is treated as readiness. That does not prove attack identity, item availability, parryability, or contact time. [Parry observer](../../apps/desktop/src/games/violence_district/__parry_observer.rs), [VD runtime](../../apps/desktop/src/games/violence_district.rs)
2. The QTE observer already selects exactly one enabled/visible standard or controller prompt, creates generations on candidate activation, and timestamps after reads. The engine requires observed movement, but its normal/perfect angular windows remain constants. No first-party current-build calibration was found in this research. GUI rotation rotates an image; it does not specify its baked-in success sector. [Observer](../../apps/desktop/src/games/violence_district/__generator_skill_check_observer.rs), [Engine](../../apps/desktop/src/games/violence_district/__generator_skill_check.rs), [GuiObject](https://create.roblox.com/docs/reference/engine/classes/GuiObject)
3. `auto_generator || auto_skill_check` currently selects the same runtime; it submits Space and consumes the generation after successful native dispatch. It does not start repair, hold repair input, or classify an authoritative QTE outcome. Its generator-range gate is not sufficient to rule out healing nearby. [QTE runtime](../../apps/desktop/src/games/violence_district/__generator_skill_check_runtime.rs)
4. Reuse existing role detection and survivor state. `status_reader.rs` reads `Knocked`, `IsHooked`, `IsCarried`, and root `CanGetHealed`; the public Veil script instead mentions `HookProgressDepleting`. This is a schema mismatch to inspect, not permission to add broad OR-based fallback detection. [Status reader](../../apps/desktop/src/games/violence_district/status_reader.rs), [Role detection](../../apps/desktop/src/games/violence_district/player_role.rs), [Veil source](https://github.com/ibraandria/ViolenceDistrict/blob/547275e8fc61c33820e572fa667687a8a7a20c18/main.lua)
5. Diagnostics already describe prompt action text, object text, hold duration, distance, key code, enabled state, and line-of-sight requirement. Reuse the generated-offset reader contract; do not invent additional offsets. The presence of property descriptions is not proof that every field is currently readable. [Prompt diagnostics](../../apps/desktop/src/diagnostics/explorer/properties/class_objects.rs)

## Per-action implementation and acceptance matrix

Everything in the next table is a proposed external contract. Unknowns are intentionally explicit. New gameplay controls should remain unavailable when their required observations cannot be established.

| Action | Observe before submitting normal input | Required independent result | Missing evidence / do not assume |
| --- | --- | --- | --- |
| Auto parry | Existing survivor role; identified equipped item with observed readiness; verified killer attack ID and generation; fresh facing/range; per-attack contact model. | Game-owned parry feedback correlated with the attack, then observed readiness/cooldown transition. | No first-party attack allowlist, per-attack contact times, current dagger binding, or result/cooldown schema found. Non-looping animation is not an attack. A stun alone may come from another source. |
| Generator skill check | Exactly one active QTE generation; confirmed local repair context and generator identity; calibrated line/goal image axes and normal/perfect sectors; fresh motion. | Explicit game-owned normal/perfect/fail feedback for that generation. If unavailable, remain `unknown`, not successful. | No public first-party success-sector specification. Prompt disappearance and shared generator progress can be cancellation or another player's work. |
| Auto generator | Eligible local survivor; exact generator and available interaction point; actual repair prompt/binding/hold mode; incomplete objective; no competing action. | Local repair-start acknowledgement, continuous local participation, and observed progress/completion while identity remains stable. | QTE assistance does not begin repair. Do not infer available interaction slots from four point names or bypass normal approach/range. |
| Self heal | Injury state plus a currently available self-heal item/ability and its real prompt, charges, and binding. | Local heal action followed by a correlated health-state result and item availability change. | No verified self-heal binding, eligibility schema, hold duration, or healing-item contract. Do not promise self healing without a supported item/ability. |
| Heal teammate | Same-team survivor, actual healability, visible interaction target, in-range prompt/binding, and local action availability. | Local healing participation and a correlated target health-state result. | Lowest health is not proof of the selected target. Shared prompt and target health changes alone do not attribute a heal to this action. |
| Healing QTE | Same QTE generation/motion machinery, but confirmed healing context and target instead of generator proximity. | Game-owned healing check result associated with the current action. | Public readable healing source bypasses normal evaluation internally; it does not define a native input timing contract. |
| Wiggle | Current local carried state, actual wiggle UI and requested key/button, current progress, no hook/death/round transition. | Explicit escape outcome plus loss of carried state and restored control. | No primary source for the current key sequence/rhythm was found. `IsCarried = false` may also mean drop, hook, death, or despawn. Do not blindly spam A/D or Space. |
| Unhook teammate | Selected hooked teammate, local interaction eligibility, range, exact rescue prompt/binding, stable target identity. | Rescue-specific game feedback with hooked-to-free state for that target. | No current prompt path, hold duration, interruption policy, or server receipt schema found. |
| Self unhook | Hooked state plus a game-offered self-rescue action and any required ability/state. | Game-owned self-rescue outcome, unhooked state, restored control. | The existence, availability rules, binding, and any chance/penalty are unverified. Never synthesize a guaranteed self-unhook from a toggle. |
| Auto pallet | Canonical available pallet from existing scanner; actual drop prompt and target; role/range/facing; one submitted attempt per availability generation. | That exact pallet transitions available-to-dropped, correlated with the action. | Dropped/destroyed/decorative pallets are not eligible. Vaulting a dropped pallet is a distinct action. Threat-to-drop timing still requires measured product semantics. |
| Auto vault | Identified vaultable object and side, current vault prompt/binding, unobstructed eligibility, no carried/hooked state. | A vault action starts and the local character completes the expected side transition. | Window proximity or animation speed changes do not prove a valid vault. Prompt path, binding, lockout, and completion schema are unknown. |
| Open exit gate | Confirmed powered/unlocked gate, exact lever interaction, range, actual hold binding, no competing action. | Local lever interaction, gate progress, then an open-state result on that gate. | Powered state is not equivalent to generator count inferred from visible objects. Never use instant teleport/finish-line mutation as normal gate opening. |
| Killer auto attack | Existing killer role, eligible survivor target, observed attack readiness, calibrated reach/facing and visibility, stable target selection. | Correlated attack start and game-owned hit/miss feedback; health alone is insufficient where attribution is ambiguous. | No current binding, per-killer recovery/hitbox contract, or accepted-hit schema found. Do not transplant remote invocation code. |
| Lunge assist | Verified lunge-capable attack and measured hold/release behavior; eligible target; player-directed intent and actual readiness. | Observed lunge start/end and independently correlated hit/miss result. | Do not infer one universal lunge from a longer click or use generic fixed timing. |
| Killer carry | Exact downed, uncarried survivor, valid pickup prompt/binding, eligible local killer, range. | Target is carried by this killer and local carry state matches the same identity. | Target `IsCarried` alone does not establish carrier ownership. Pickup duration and prompt schema are unknown. |
| Killer hook | Local carried-survivor identity, exact usable/unoccupied hook, real hook prompt/binding and range. | Same survivor transitions to hooked at that hook and local carry ownership clears. | Hook rendering or proximity is not hook eligibility. Occupancy and authoritative transition schema are missing. |
| Target modes / indicator | Shared roster, role/life state, world-to-screen projection, distance/facing, deterministic tie-break and selected target identity. | Overlay indicates the actual decision target; input selection uses the same snapshot generation. | Target FOV/range are product settings, not proof an attack will connect. Do not introduce a second role classifier. |
| Nearby / gate-powered alerts | Existing killer detection and measured distance; separately observed gate-power state. | One alert on a meaningful state transition; clear on exit/round change and rearm deliberately. | Do not derive power from missing generators, stale snapshots, or assume a radius without a setting/product contract. |

## Shared action lifecycle

Recommended lifecycle, not an asserted existing game API:

```text
unavailable -> observing -> eligible -> submitted -> observed | rejected | unknown
                    any stage -> cancelled on focus/session/role/target loss
```

- `submitted`: native key/button-down insertion succeeded. This must never be displayed as gameplay success.
- `observed`: a game-owned postcondition matches the same session, character, target, and action generation. Keep attribution confidence separate from the transition itself.
- `rejected`: explicit game rejection or independently observed failure.
- `unknown`: no conclusive receipt, timeout, or ambiguous transition. Do not turn a timeout into an endless retry loop.
- Use one action owner so repair/heal holds, QTE presses, wiggle, and parry do not issue contradictory inputs. Newer state replaces stale pending work. Release only inputs owned by the automation on disable, cancellation, focus loss, respawn, or detach.
- Keep expensive discovery away from presentation. Observe all required fields as one fresh generation and preserve the existing full-refresh overlay contract.

Suggested acceptance record:

```text
session_generation, character_generation, role, action, target_identity,
context_source, source_age_us, action_generation, active_prompt, binding,
decision, input_receipt, observed_result, result_source, result_age_us,
cancellation_reason
```

## What unblocks implementation

1. Capture normal manual interactions in an authorized test session with read-only diagnostics: one start, completion, rejection/interruption, and focus-loss case for each action.
2. Establish exact current prompt/attribute paths and normal bindings. Record explicit absence as unavailable; do not guess missing values from names.
3. For QTEs, capture normal, perfect, and failure feedback with image identity and angular samples; separately establish repair/heal context.
4. For parry, capture each supported attack ID, contact timing, item readiness, successful parry, and miss. Reject unknown attacks until measured.
5. Add state-machine replay tests for stale/reordered samples, role swap, target replacement, cancellation, and competing controls before native-input acceptance tests.
6. Do not mark the feature backlog complete until both ordinary outcomes and cancellation/restoration are observed live. Documentation, toggles, native dispatch counts, and unit tests are separate evidence levels.

## Follow-up: live discovery candidates

Source: the coordinating agent's read-only explorer observations from the current round, supplied on 2026-09-02. This research worker did not independently reproduce that live inspection. These are discovered objects, not verified action handlers or bindings.

| Reported live path | Reported children / value | What remains unproved |
| --- | --- | --- |
| `PlayerGui.pcprompts.Frame` | Exact Frames `GeneratorRepair`, `PlayerHeal`, `FreePlayer`, `FreeYourself`, `PalletDropPromptGui`, `PalletSlidePromptGui`, `VaultPromptGui`, `Exit`, `Carry`, `Hook`, `pickup`, `putdown` | Which prompt is effectively visible, the selected target, normal key/button binding, press/hold/release semantics, eligibility, and action result. |
| `PlayerGui.ProgressPromptGui.Frame.TextLabel` | Text included `RECOVERING` before ancestor visibility was validated. | Whether recovery was active. A retained/default text value is not a current action. |
| `PlayerGui.ProgressPromptGui` | `Frame` and `Help` were reported available. The exact `Help` descendant path and contents require capture. | Whether help displays a current key, instruction, cancellation hint, or static template. |
| Current local character `Skillcheck-gen` and `Skillcheck-player` LocalScripts | Each reportedly contains `Sound`, `Confirm`, and `Great` Sound children. | Whether either script is currently handling a QTE; whether those sounds mean start, ordinary success, perfect success, or failure; whether their playback precedes server validation. |

### Public source search result

Exact-string searches for these prompt names did not locate a readable primary normal-input handler in this bounded pass. The additional author-hosted [Massivendurchfall VD payload](https://github.com/Massivendurchfall/cuddly-enigma/blob/main/ViolenceDistrict) and [Bliqe VD payload](https://github.com/Bliqe/Upload/blob/main/Games/VD/19463269893.lua), retrieved 2026-09-02, were both obfuscated. They were not executed or decoded. A code-search index returned HTTP 429 and was not used as evidence. No key binding or hold duration was established by these searches.

### Observation rules supported by official source

`GuiObject.Visible` controls the object and its descendants. `ScreenGui` inherits `LayerCollector.Enabled`; when disabled, its contents do not render or process input. Therefore a child label's text or local `Visible` bit cannot establish an active prompt when a parent is hidden. Read the full relevant ancestor chain from the candidate through its containing layer, and fail closed on unreadable values. [Roblox GuiObject source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/GuiObject.yaml), [Roblox LayerCollector source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/LayerCollector.yaml), retrieved 2026-09-02.

`Sound.IsPlaying` indicates local playback and `Sound.TimePosition` indicates playback progress. Both are documented as `NotReplicated`. A sound object named `Great` existing, loading, or retaining a nonzero position does not prove a perfect check. If current offsets permit observation, capture a fresh playback/restart edge tied to the same character and QTE generation, then correlate it with manual normal/perfect/failure outcomes before assigning semantics. Even calibrated playback is client-result evidence, not inherently server acceptance. Do not call Roblox sound methods from an external process. [Roblox Sound source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/Sound.yaml), retrieved 2026-09-02.

### Concrete next capture

The following is a proposed observation contract, not confirmed VD behavior:

1. Keep `prompt_available` separate from `action_active`. A repair or heal prompt can offer an action before the user begins it; an effectively visible progress surface with a validated action label may provide the second signal.
2. Capture visible descendant text/image identity for each exact prompt while its full ancestry is active. Establish normal press/hold/release behavior from the game-owned displayed control and a manual transition. Do not substitute a guessed `E`, Space, click, or timer.
3. Join `GeneratorRepair`/`PlayerHeal` candidates with active progress context and target identity before classifying the shared QTE. If the two contexts conflict or remain indistinguishable, publish `Unknown` and do not submit input.
4. Do not map `FreeYourself` directly to self-unhook. First correlate it with current carried, hooked, downed, or other states and the displayed instruction. Likewise, `pickup`/`putdown` may concern an item rather than a survivor.
5. Capture `Sound`, `Confirm`, and `Great` playback edges from both local scripts around a manually observed check, including a cancelled check. Script presence and sound names do not identify the active action or result by themselves.
6. Invalidate every candidate on player/character replacement or lost ancestry. A visible prompt from a previous character and a fresh result sound from a new character must never form one action receipt.

## Animation discovery and image-reader investigation

### Existing source contracts

`src-tauri/src/games/violence_district/__parry_observer.rs:123` discovers tracks only by traversing the character's Instance descendants and retaining exact class `AnimationTrack`. `src-tauri/src/platform/roblox/mod.rs:58` implements the Instance children layout; `:200` walks that hierarchy. Neither implements Animator's active-track registry. An empty descendant result does not establish that no animation is playing. The observer also collapses traversal failures into an empty list and some field-read failures into false at `__parry_observer.rs:125` and `:193`.

The current dump, `src-tauri/offsets/__offsets.json:511`, already contains `AnimationTrack.Animator = 272 (0x110)` and `Animator.ActiveAnimations = 2896 (0xB50)`. Its version is `version-f5a60436d48947d3`, dumped 2026-08-27 19:36 GMT. The matching [publisher's versioned dump](https://offsets.imtheo.lol/version-f5a60436d48947d3/offsets.json) agrees. Published [types](https://offsets.imtheo.lol/types.json) and [structs](https://offsets.imtheo.lol/struct.hpp), retrieved 2026-09-02 and declaring the same version, identify ActiveAnimations only as an unsigned 64-bit/pointer field. They do not specify list element layout, sentinel semantics, or lifetime. `src-tauri/build/support.rs:557` generates per-track constants but not the Animator registry or track-to-Animator backlink. No second active-source track enumerator was found.

Roblox documents `Animator:GetPlayingAnimationTracks()` as the active registry, including fading tracks whose `IsPlaying` can be false. `LoadAnimation()` creates another track; it is not a read-only retrieval method. These are in-engine methods, not an external memory layout or callable external API. [Official Animator source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/Animator.yaml), retrieved 2026-09-02. No old client-source mirror or unrelated-version offset table was accepted as a current schema.

### Image diagnostics: unverified, not a confirmed Content-pointer bug

`src-tauri/src/diagnostics/explorer/properties/class_objects.rs:240` maps both ImageLabel and ImageButton Image to `GuiObject.Image`, `Direct`, `String`. `properties/value.rs:71` calls `read_string` at `instance + offset`. That SDK reader (`src-tauri/src/platform/roblox/mod.rs:320`) expects an MSVC-style string with length at the generated `StringLength` offset, inline bytes below length 16 and a heap pointer otherwise, with maximum length 255. Zero length returns a successful empty string. `read_asset_id` in `games/universal/engine/scene/assets/asset_cache.rs:166` uses the same reader, not a different Content decoder.

The matching publisher's types call `GuiObject.Image` a `string`, so this research does **not** establish that an added pointer indirection is correct. The current schema has no Content discriminator/URI/object layout and no ImageRectOffset/ImageRectSize. Roblox documents Image as a ContentId facade over ImageContent; ImageContent can hold an asset URI or EditableImage. Sprite-sheet icons can share one image ID and differ by ImageRectOffset/ImageRectSize. [Official ImageLabel source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/ImageLabel.yaml), [Content source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/datatypes/Content.yaml), retrieved 2026-09-02.

The coordinator's blank key-icon readings therefore remain inconclusive: a wrong field/layout, unreadable value, genuinely empty legacy string, non-URI content, or wrong descendant are not distinguished. Preserve `readable`, decoded length, and decode error separately. Check a known visible non-empty image and its exact instance class before changing the SDK. Do not guess a Content offset or infer a normal key from an image ID without any sprite-region distinction required by that image.

### Live registry evidence, 2026-09-02

Before and after the probe, the local bridge independently reported attached PID `77848`, verified identity, version `version-f5a60436d48947d3`, selected profile `universal`. No VD automation, focus change, or synthetic input was requested. The probe derives all generated offsets from the current repository and reads only the selected character hierarchy and bounded pointers from that character's Animator registry. It never scans process-wide memory.

At 03:07:52-03:07:53 UTC, current local character `0x1e96b5c5f00` had 200 descendants, one Animator `0x1e79cbd0080`, and **zero AnimationTrack descendants**. Nevertheless, registry-derived track `0x1e97b972480` had exact class `AnimationTrack`, matching Animator backlink, name `idleinjured`, an `Animation` object with asset ID `72208365305487`, and advancing time `6.224501 -> 6.245436 -> 6.265596`. This directly reproduces the missing-discovery path; it does not identify an attack.

The observed registry topology was:

| Observed relation | Read-only evidence |
| --- | --- |
| Sentinel | Pointer read at `Animator + ActiveAnimations`; observed `0x1e7bff52fc0`. |
| Next and previous | At node `+0` and `+8`; reciprocal links held and the last node returned to the same sentinel. |
| Value | Pointer at node `+16`; the supported value's exact class and `AnimationTrack.Animator` backlink both validated. |
| Mixed classes | A second ring value was `AnimationStreamTrack`, not `AnimationTrack`. Track offsets must not be applied to that class; exclude it from supported track output. |
| Bound | Maximum 64 nodes; reject invalid links, non-sentinel cycles, unreadable values, root changes, and changed character/Animator ancestry. |

At 03:11:48-03:11:59 UTC, all 24 snapshots completed the same two-node ring, validated every supported AnimationTrack, and retained the same root and character. `idleinjured` time advanced `8.136292 -> 9.233507` at read speed approximately `0.093096465`; the other value remained AnimationStreamTrack. This is repeatable **current-build observation**, not a publisher-specified container ABI. There was one membership variant, so insertion, removal, animation start, allocator reuse, and respawn safety were not demonstrated in that window. Do not promote an idle snapshot into parry acceptance or claim all lifetime cases tested.

### Current Killer check

The probe selected the sole current Player whose Team name, trimmed and compared case-insensitively, equals `Killer`, matching `src-tauri/src/games/violence_district/player_role.rs:18`. Selection was not based on the player's name, weapon appearance, or animation. At 03:15:38 UTC this resolved player `0x1e9830a4880`, character `0x1e980dde080` (`Akakrosee9`), and Animator `0x1e7bde62a80`. All 218 character descendants were inspected: zero AnimationTrack descendants and 14 Animation descendants.

The character-owned named assets included:

| Relative character path | Asset ID | Evidence limit |
| --- | --- | --- |
| `Animations.BreakPallet` | `112166042383605` | Named static object, not an observed pallet-breaking transition. |
| `Animations.StunAnimation` | `123047897844134` | A generic stun candidate is not uniquely a parry result. |
| `Animations.Vault` | `86868198964957` | Not an attack allowlist entry. |
| `Animations.WipeMachete` | `126626340093785` | Static name alone does not establish post-hit timing. |
| `Animations.Parried` | `72742711718023` | Potential reaction marker; no fresh parry event or acceptance was observed. |
| `Animations.WallHitStun` | `99472251587670` | Distinct static stun asset; no event observed. |
| `Animate.idle.Animation1` and `.Animation2` | `98833771436786` | Locomotion/idle definitions. |
| `Animate.walk.WalkAnim` | `71621077730103` | Matched the current active track by asset ID. |
| `Animate.run.RunAnim` | `96199016084581` | Static run definition. |

The remaining four definitions were jump, climb, tool-none, and sit. No Animation descendant was named attack, swing, or lunge. `Weapon.Right Arm.Handle.Handle.BasicAttack` was a **Script**, not an Animation or a changing BoolValue. No source/bytecode was read or executed, and its presence does not expose the normal input handler or an attack-active bit.

At 03:16:38-03:16:50 UTC, 24 more snapshots all completed the Killer's same reciprocal two-node ring with stable root and character. The supported track was class AnimationTrack, name `Animation`, asset `71621077730103`, exact Animator backlink, `IsPlaying=1`, `Looped=1`, speed about `0.13039798`; its position wrapped during locomotion. The other value was AnimationStreamTrack and was skipped. This independently repeats the registry topology on another Animator but still has one membership variant. A loop-position reset is not a new attack, and no attack, lunge, fresh parry reaction, insertion/removal, or allocator reuse was captured. The current evidence provides no verified attack allowlist or contact timing; these remain explicit blockers for dispatching parry from newly readable tracks.

For a future enumerator, the evidence-backed current-build candidate is sentinel pointer from the generated ActiveAnimations field, next pointer at node `+0`, previous pointer at `+8`, value pointer at `+16`, and termination only by returning to that same sentinel within 64 nodes. Require stable root, reciprocal links, no non-sentinel cycle, matching character generation/Animator ancestry, and exact AnimationTrack class plus Animator backlink before yielding each supported value. Skip known non-track AnimationStreamTrack values without interpreting track fields. Treat malformed/unreadable/changing traversals as unknown, not an empty verified registry, and acquire fresh pointers each sample. This observed ring schema is not evidence that attacks or native action acceptance work.

The task-scoped retained probe is `work/__vd_animation_schema.ps1`; it reuses the pre-existing `work/__vd_probe.cs` `PROCESS_VM_READ` helper and disposes the handle. It emits bounded JSON without bridge tokens, supports exact-Team Killer selection, and revalidates both local and selected characters during capture. It does not modify production source. No downloaded scripts were retained.

## Live pc-prompt key inspection

At 2026-09-02 03:22 UTC, a separate bounded probe independently reverified attached PID `77848`, the same generated-offset version, selected `universal` profile, current local Player, and current character for each sample. It inspected only the three requested ImageLabel fields and the current local `pcprompts.Frame` text descendants; no input, focus change, offset scan, or content rewrite occurred.

All three ImageLabels at generated `GuiObject.Image = 2440 (0x988)` returned readable 32-byte fields with first word zero, generated string length zero, and word at `+24` equal to `15`. Their direct strings were empty in repeated samples. There was **no first-pointer candidate to dereference**, so no Content indirection was established. This is positive evidence of an empty string at the supplied field, not proof that the offset represents every modern ImageContent source or that no separate rendered image exists. The generated schema still has no modern Content layout. Do not change the shared reader to an invented offset based on these empty values. [Official ImageLabel API](https://create.roblox.com/docs/reference/engine/classes/ImageLabel) distinguishes Image and ImageContent but does not publish native memory layout.

| Exact relative path | Read text / image result | Effective visibility |
| --- | --- | --- |
| `Frame.GeneratorRepair.TextLabel` / `.ImageLabel` | `REPAIR` / empty string | Hidden by GeneratorRepair Frame. |
| `Frame.PlayerHeal.TextLabel` / `.ImageLabel` | `HEAL` / empty string | Hidden by PlayerHeal Frame. |
| `Frame.FreeYourself.TextLabel` / `.ImageLabel` | `TAKE A CHANCE TO FREE YOURSELF (4%)` / empty string | Hidden by FreeYourself Frame. |
| `Frame.cureinject.Q.key` | `Q`; its sibling action label is `INFECT` | Hidden by cureinject Frame; unrelated to the three requested bindings. |

The containing `pcprompts` ScreenGui was enabled and its root Frame visible; each requested child Frame was false while its labels were locally visible. All 17 text descendants inspected were effectively hidden. Other action labels were `HELP`, `DROP PALLET`, `VAULT`, `OPEN EXIT`, `PICK UP`, `PUT DOWN`, `CRUSH`, `CARRY`, `HOOK`, and `DESTROY`; none supplied another key glyph. The FreeYourself chance template is not evidence of carried/wiggle state. The only explicit key text, `Q`, belongs to the separate hidden INFECT template and must not be reused as a repair/heal/self-free binding.

Outcome: no currently displayed key or validated asset ID was recovered. An effectively visible requested prompt with a demonstrated key, or a verified current Content field layout, is still needed. No public asset fetch was attempted without an asset ID. Retained task-scoped probe: `work/__vd_prompt_schema.ps1`, reusing the existing read-only helper without modifying earlier probes or production source.

## Bounded shared attack-definition search

At 2026-09-02 03:31-03:33 UTC the target, version, Universal profile, exact Team=Killer selection, and both current characters were reverified. The active Killer remained `Akakrosee9` at character `0x1e980dde080`; its 218 descendants still contained the same 14 static Animation definitions and no named attack/swing/lunge Animation. The related `BasicAttack` object remained a Script at `Weapon.Right Arm.Handle.Handle.BasicAttack`. No Script or ModuleScript source/bytecode was read or executed.

The initial traversal of `ReplicatedStorage.Killers` and `ReplicatedStorage.Animations` reached its explicit 2048-node bound and was **incomplete**; its empty result cannot establish global absence. A second, narrower traversal fully inspected all eight exact `Killers.<type>.Model` branches plus `ReplicatedStorage.Animations`: 1060 nodes, no truncation, and zero Animation, KeyframeSequence, Keyframe, or KeyframeMarker instances. The model branches were Stalker, Killer, Hidden, Abysswalker, Veil, Slasher, Masked, and Cure. Skin, preview, particle, perk, and unrelated GUI descendants were not exhaustively searched by this complete model-only pass.

| Related exposed path | Class | Asset / timing evidence |
| --- | --- | --- |
| `ReplicatedStorage.Animations.AnimationControl` | ModuleScript, no children | No exposed AnimationId or keyframe metadata; source was not read. |
| `ReplicatedStorage.Killers.Killer.Model.Weapon.Right Arm.Machete` | Model | Weapon geometry/container name, not an attack definition. |
| `ReplicatedStorage.Killers.Slasher.Model.Weapon.Right Arm.Machete` | Model | The same weapon name across types cannot establish the active archetype. |
| `ReplicatedStorage.Killers.Cure.Model.Weapon.TheCureStaff.BasicAttack` | Script | Metadata only; not evidence for the active Killer's attack, binding, or timing. |
| Active Killer `Animations.Parried`, `.Vault`, `.StunAnimation`, `.WallHitStun` | Animation | Static assets already recorded above; none establishes an incoming attack/contact window. |

No legitimate basic-attack/lunge asset allowlist, keyframe hit marker, contact timing, or fresh attack transition was recovered from these permitted exposed hierarchies. The active character's known locomotion and reaction assets must not be promoted to attacks simply because a track is non-looping or restarts. The remaining requirement is a genuine attack correlated with its validated active track and outcome, or a separately authorized game-owned definition source; empty hierarchy results do not justify guessed asset IDs or timings.

This pass reused only the research-owned `work/__vd_animation_schema.ps1`, adding bounded shared-definition inventory and model-only modes. It derives service roots from an unfiltered root-only explorer request; this avoids the unrelated whole-tree search budget hiding late services. Existing other probes and all production code were left untouched. No global memory scan, focus change, native input, application build, or downloaded-script execution occurred.

## Post-reconnect recorder preparation and failed preflight

The coordinator's approximately 03:40 UTC native screenshot showed connected first-person Killer gameplay with an axe and round timer 14:23. A fresh memory check at 03:40:05 UTC separately found new local Player `0x1e7bc789080`, character `0x1e964557b00`, Team `Killer`, and Animator `0x1e96e311c80`. The current idle-looking track was named `Animation1`, asset `96355067685976`, speed 1. This is not an attack identification.

Prepared `work/__vd_local_animation_recorder.ps1` for one user-coordinated 45-second read-only capture. It reuses the research-owned registry validation functions and existing `PROCESS_VM_READ` helper, writes latest registry node/asset/playing/looped/time/speed samples with UTC and monotonic timing, rechecks bridge PID/version/profile, validates local Player/character/Team/Animator ancestry during the capture, and aborts on replacement. It sends no input. Native server-session evidence remains the coordinator's separate responsibility; the recording metadata explicitly states bridge attachment is insufficient. Output uses a new filename and refuses overwrite.

The `ReadyOnly` preflight passed at 03:43:11 UTC. The single launch at approximately 03:43:37 UTC then failed its initial Team=Killer gate **before opening the recording artifact**. No recording window or attack capture started. At 03:44:29 UTC a new check confirmed Team `Spectator`, character `0x1e7b77bd600`, and Animator `0x1e799ce1c80`; the previous Killer character was replaced. The coordinator independently confirmed the native lobby and countdown 00:46, then explicitly instructed not to start the recorder. No retry was performed.

Retained diagnostic logs: `work/vd_local_animation_20260902_104337.stdout.log` (empty) and `.stderr.log` (preflight failure). There is no corresponding JSONL recording and no manual-input correlation to analyze. The recorder is prepared for a later explicitly coordinated local-Killer round; the failed preflight must not be reported as an actual recording or gameplay validation.

## Current survivor state evidence and attribute-reader blocker

The coordinator reported native Survivor gameplay with timer 13:55. The first state probe failed its Team gate before collecting state values. A fresh identity check at 03:53:56 UTC and two completed state samples at 03:54:23.404/03:54:23.691 UTC independently verified PID `77848`, version `version-f5a60436d48947d3`, Universal selection, local Player `0x1e7bc789080`, exact Team `Survivors`, and new character `0x1e980d81900` named `biixiann`. The HumanoidRootPart was `0x1e96b258200`. Player, character, role, and Humanoid/root ancestry were rechecked; both samples retained the same character. The failed preflight supplies no state evidence.

| Exact source path consumed by `status_reader.rs` | Expected evidence | Actual bounded read |
| --- | --- | --- |
| `Character.Knocked` attribute | Native boolean | Not validated; no usable attribute vector. No exact direct child named `Knocked`. |
| `Character.IsHooked` attribute | Native boolean | Not validated; no usable attribute vector. No exact direct child named `IsHooked`. |
| `Character.IsCarried` attribute | Native boolean | Not validated; no usable attribute vector. No exact direct child named `IsCarried`. |
| `Character.HumanoidRootPart.CanGetHealed` attribute | Native boolean | Not validated; no usable attribute vector. No exact direct child named `CanGetHealed`. |
| `Character.Humanoid.Health` / `.MaxHealth` | `Humanoid`, generated float32 fields | Readable `100 / 100` in both samples. |

All four names were also checked among direct children on both the `Model` character and `Part` HumanoidRootPart, with all child names readable and no exact matches. This establishes absence of those **direct children only**, not absence or falsity of their attributes. No BoolValue instance supplied an alternative typed value.

The existing SDK's component-map path (`Instance + 0x38`) was readable and stable: eight component entries on Character, two on HumanoidRootPart. None met its bounded attribute-vector rule (start/end span divisible by `0x58`, count 1-128). Therefore the research probe deliberately stopped at `unsupported_or_unreadable_attribute_layout`, with zero exact attribute matches. It did not run the SDK's four heuristic fallback lanes or use random decoded names as evidence. These results do not establish what an unrestricted fallback call might return.

Source contract: `status_reader.rs:21-32` consumes attributes only and collapses errors/missing values with `.ok().flatten()`. `platform/roblox.rs:154-163` interprets a matched entry's byte at `+0x18` as 0/1 without validating a native Variant type. Its collection logic at `roblox.rs:236` falls back from invalid vectors to scanning 128 entries in each of four pointer lanes. The generated offsets do not provide a verified native attribute type/list schema. Even a 0/1 byte from a heuristic match would need type and container validation before being trusted as a boolean.

`player_state.rs:24-29` requires all three Knocked/IsHooked/IsCarried booleans before classifying any state. The independently readable 100/100 health does not satisfy that contract. Missing flags must remain `Unknown`; treating them as false, or adding a child fallback with no observed child, would invent state. This blocks proven state-dependent wiggle/parry/healing behavior until an exact typed attribute layout or separately validated game-owned state signal is available. No downed, carried, hooked, or healing transition was induced or observed in this pass.

Retained task-owned probe: `work/__vd_survivor_state_probe.ps1`. It uses only the existing read-only process helper and research-owned identity helpers, checks exact names, records explicit unknown/absence distinctions, and revalidates character identity. No production edits, build, input, or focus change occurred.

## Hooked correlation and bounded native attribute layout result

At approximately 03:56 UTC the coordinator independently saw the local character hanging from a hook, the anti-camp bar, and `TAKE A CHANCE TO FREE YOURSELF (4%)` with a left-mouse icon in native Roblox window `3999488`. Read-only samples at **03:56:51.932 and 03:56:52.213 UTC** verified the same Survivor character `0x1e980d81900` and root `0x1e96b258200`, same PID/version, and Universal profile. `Humanoid.Health/MaxHealth` now read **60/100**, not 100/100. The four exact direct-child names were still absent, and the existing vector interpretation still validated zero attribute vectors. Character had eight component slots; the root's range grew from two to three slots, without establishing the meaning of that growth. The native screenshot is the hooked-state evidence; neither the slot count nor 60/100 alone proves Hooked. Defaulting unknown flags to false would misclassify this observed hooked character as Injured.

The later prefix capture failed its Survivor preflight before reading. A fresh identity check at 03:58:43 UTC found exact Team `Spectator` and new character `0x1e973141c80`. One explicitly labeled Spectator-only prefix sample at 03:59:27 UTC inspected only the existing SDK component slots (16 bytes each) and the first 32 bytes of their referenced components. It did not follow speculative attribute arrays or sweep strings. The coordinator independently confirmed the native lobby/countdown 00:40, so the character/role transition was real. The coordinator's separate 10-second focused recording beginning 10:57:33 local time contained no visible prompt, QTE, or input; it is **not** a hooked/escape or action-acceptance receipt.

The prefix sample supplied a small structural clue, not a usable schema: the second word in Character's component slots differed (`0x10000000f`, `0x100000001`, `0x100000017`, `0x100000005`, `0x100000008`, `0x100000014`, `0x10000001a`), while root slots had `0xf` and `0x15`. The existing SDK ignores this word and tries to decode every referenced component as an attribute container. No native meaning or type identifier was assigned to these observed numbers. Component prefixes were heterogeneous; none validated the SDK's start/end attribute-vector layout. A pointer-shaped word or a 0/1 byte is not sufficient evidence of an attribute container or boolean type.

Primary-source check, retrieved 2026-09-02:

- The [matching publisher types](https://offsets.imtheo.lol/types.json) explicitly identify version `version-f5a60436d48947d3`, dump time `19:36 27/08/2026`, and 388 fields. No Attribute, Variant, or Component field/type contract is present. The repository's matching offsets likewise supply none.
- [Roblox's attribute documentation](https://github.com/Roblox/creator-docs/blob/d025c96bdb1c81570221997092fbe0ad94b5337c/content/en-us/scripting/attributes.md) specifies the in-engine `GetAttribute` value and `GetAttributes` dictionary interfaces, and warns about replication ordering. It does not expose a native memory container, discriminator, or lifetime contract.
- The [author-owned rbx-dom attribute format](https://github.com/rojo-rbx/rbx-dom/blob/43d1f129f2eb1fd055512f039863ff35ae5a10f1/docs/attributes.md) specifies a serialized blob with name/type/value fields and Bool type `0x03`. That is an on-disk serialization contract, **not** a Roblox C++ Variant type tag. It must not be transplanted into the native reader.

Result: no verified current native component selector, attribute-array start/count/stride, Variant type tag, or attribute lifetime contract was established. The existing `roblox_tests.rs:64-205` attribute cases use synthetic fixtures that assume the fallback layout; they cannot certify this client ABI. All exact flag values remain Unknown. The permitted next requirement is a current validated native layout or a separately calibrated game-owned signal, not more heuristic lane scanning. Probing stopped after the coordinator requested the bounded pass to end. Research-owned scripts/logs remain in `work/`; no production changes, cleanup, build, input, or focus change occurred.
