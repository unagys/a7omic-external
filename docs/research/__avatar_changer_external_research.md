# External avatar visuals research

Date: 2026-09-27

## Research verdict

External local cosmetics are a credible development direction. Public C++ source contains Headless and Korblox routines that use process-memory writes, so neither feature should be dismissed merely because A7OMIC runs outside Roblox. That source does not establish current-client compatibility or successful rendering. Headless is the smallest useful proof. Exact Korblox needs a working mesh refresh. A complete Avatar Changer needs substantially more than copying a few appearance fields.

There is no verified working implementation of these three features in this checkout. A preview is feasible with the existing local renderer, but preview acceptance must remain separate from replacing the avatar inside the Roblox viewport. Source inspection and documentation research were performed. No gameplay validation was performed.

## Scope and evidence

This section covers official Roblox documentation and public catalog metadata. It does not establish that a particular external memory write changes the current Roblox client's rendered appearance. No process attachment, memory writes, runtime tests, source implementation, or account changes were performed for this documentation research.

## Official engine appearance system

`HumanoidDescription` describes R6 and R15 appearance. `Head` and `RightLeg` hold body-part asset IDs. It also describes body colors, classic clothing, accessories, scales, animations, and emotes. Rigid accessories can be managed with the accessory properties or `GetAccessories`/`SetAccessories`. Layered accessory data includes asset ID, type, order, and puffiness. [HumanoidDescription](https://create.roblox.com/docs/reference/engine/classes/HumanoidDescription)

Roblox's documented workflow is to obtain a description from the current humanoid, user ID, or outfit ID, modify it, then apply it. Description scaling does not affect R6. Layered clothing additionally depends on wrapping components and compatible cages, so a clothing asset ID alone does not describe the complete rendered result. [Character appearance](https://create.roblox.com/docs/characters/appearance)

`Humanoid:ApplyDescriptionAsync()` is a yielding Engine API that applies and caches a description. It assumes appearance changes occur through that system. `ApplyDescriptionResetAsync()` reconciles the character even after other appearance edits. `GetAppliedDescription()` returns the cached description. These are methods on Roblox engine instances, not documented desktop executable functions. [Humanoid](https://create.roblox.com/docs/reference/engine/classes/Humanoid)

R6 body appearance uses `CharacterMesh`. Its mesh and texture properties have no effect on R15. R15 therefore needs a separate path from R6. [CharacterMesh](https://create.roblox.com/docs/reference/engine/classes/CharacterMesh)

## Local visibility and geometry limits

`BasePart.LocalTransparencyModifier` changes part visibility only for the local client and does not replicate to the server. `Transparency` controls opacity, with a fully transparent part not rendered. This establishes local hide semantics in the engine. It does not establish which external memory representation feeds the renderer, whether a raw write triggers an update, or whether camera/appearance code overwrites it. [BasePart](https://create.roblox.com/docs/reference/engine/classes/BasePart)

`MeshPart.MeshId` and `MeshContent` cannot be directly changed by scripts. The documented replacements are to create a mesh part or use `ApplyMesh`, which also transfers texture and collision geometry. Texture content can change at runtime. A body-part catalog asset ID and a render mesh content ID are distinct inputs. Assigning an asset number to an arbitrary memory field is not equivalent to the engine's asset-loading and mesh-application workflow. [MeshPart](https://create.roblox.com/docs/reference/engine/classes/MeshPart)

`AssetService:CreateMeshPartAsync()` creates a mesh part from content and fidelity options and can fail. Editing existing mesh assets through `CreateEditableMeshAsync()` has additional ownership/sharing rules and published-experience enablement requirements. These limits concern documented engine APIs. They do not prove a raw external write cannot alter an already loaded client visual. [AssetService](https://create.roblox.com/docs/reference/engine/classes/AssetService), [EditableMesh permissions](https://create.roblox.com/docs/reference/engine/classes/EditableMesh/RaycastLocal)

## Replication and account appearance

Most instance properties are server authoritative and must be changed on the server to become visible to every client. Local cosmetic modification is not evidence of a server appearance change. Physics network ownership must not be treated as blanket authority over avatar appearance. [Access control and replication](https://create.roblox.com/docs/scripting/security/access-control)

Saving a platform avatar is a separate operation. `AvatarEditorService:PromptSaveAvatar()` asks the local player to confirm a description and rig type. Saving does not grant catalog items the user does not own. An in-experience appearance edit, an external overlay, and a platform avatar save have different effects. [Avatar Editor Service guide](https://create.roblox.com/docs/players/avatar-editor), [AvatarEditorService](https://create.roblox.com/docs/reference/engine/classes/AvatarEditorService)

Roblox exposes cloud resources through REST APIs. The inspected engine and cloud documentation does not document an external desktop ABI or IPC method for calling `ApplyDescriptionAsync()` on an arbitrary running player's character. An external application can use documented web APIs for their stated resources, but this is not a native call into that client's humanoid. This is a documentation-based inference, not a proof that every possible external visual write is impossible. [Cloud API reference](https://create.roblox.com/docs/cloud)

## Current official catalog identities

The official Headless Horseman bundle is bundle `201`, created by Roblox. Its bundle metadata currently includes the dynamic `Headless Head` asset `15093053680` and `Anime - Mood` asset `11573370910`. The classic head page `134082579` exists by title, but the fetched bundle metadata does not list that classic head. Do not silently assume a historical asset ID represents the current bundle. This research did not load either head into an R6 or R15 rig. [Headless Horseman](https://www.roblox.com/bundles/201/Headless-Horseman), [official bundle metadata](https://catalog.roblox.com/v1/bundles/201/details), [classic head page](https://www.roblox.com/catalog/134082579/Headless-Head)

The official Korblox Deathspeaker bundle is bundle `192`, created by Roblox. Its metadata lists `Korblox Deathspeaker Right Leg` asset `139607718`. That verifies the catalog identity, not the underlying mesh content, rig compatibility, or an external swap mechanism. [Korblox Deathspeaker](https://www.roblox.com/bundles/192/Korblox-Deathspeaker), [official bundle metadata](https://catalog.roblox.com/v1/bundles/192/details), [right leg page](https://www.roblox.com/catalog/139607718/Korblox-Deathspeaker-Right-Leg)

## Feasibility distinctions

The following conclusions are engineering inferences from the documented semantics, not live acceptance results.

| Approach | Headless | Korblox | Avatar Changer |
| --- | --- | --- | --- |
| Owned experience using engine APIs | A description can select the head asset. A local hide is a separate visual effect. | A description can select the right-leg asset. | The description system supports body parts, clothing, and accessories, subject to rig and asset requirements. |
| External overlay or local preview | Its own renderer can omit the head. | Its own renderer can draw a replacement leg if geometry is available. | Its own renderer can draw selected assets. It does not replace the character already rendered by Roblox. |
| External memory property writes | A local hide is plausible if a renderer-consumed visibility field can be changed. Current behavior is unverified. | Hiding leg pieces is not an exact Korblox mesh replacement. An exact swap needs a verified geometry/content path. | Simple local properties and a complete asset-loading/reassembly workflow have different complexity. Neither is proven by documentation alone. |
| Platform/server appearance | Requires the corresponding documented avatar or experience operation. | Requires the corresponding documented avatar or experience operation. | Requires the corresponding documented avatar or experience operation. A raw local change does not establish ownership or persistence. |

## Remaining evidence gaps

- Current-client renderer behavior after property writes, including dirty-state updates and automatic overrides.
- R6, R15, dynamic head, face/decal, accessory, and layered-clothing compatibility for each intended preset.
- Exact underlying body mesh assets and whether replacement content is available, loaded, and compatible.
- Reversible restoration across respawn, description reapplication, reparenting, and session changes.
- Exact appearance comparison for a hidden limb versus an authentic Korblox leg.
- Required live visual and cadence validation if implementation changes rendering or the control-to-presentation path.

## Public external source inspected

The following are project-authored source implementations inspected on the research date, with links pinned to the inspected commits. They establish what those routines attempt. They are not Roblox documentation, current compatibility guarantees, or live success receipts. The inspection does not certify every feature in those repositories as external.

| Source | Observed mechanism | What it does not establish |
| --- | --- | --- |
| Charm `fakeheadless` and `HeadSize` | The feature locates the local character's head and calls a setter that writes its primitive size to zero. The inspected setter contains hardcoded layout assumptions. | This is a hidden-head approximation, not equipping the official Headless asset. Changing primitive size may affect physics or collision and must not be accepted as cosmetic-only without evidence. No current-client render or restoration proof was found in these routines. |
| Ardvark `fake_headless` and `BasePart::SetTransparency` | The feature retains original transparency, hides the head, and has a reset path. Its setter writes transparency and then toggles a primitive invalidation field using memory writes. | The extra invalidation attempt distinguishes it from a plain transparency write, but source code alone does not prove the flag layout, renderer consumption, or safe restoration on object replacement. |
| Charm, Ardvark, and PRISSET Korblox routines | The R15 paths hide the right foot and lower leg, then replace an upper-leg mesh content string. Ardvark also handles a `SpecialMesh`/`FileMesh` child and stores original fields. | These routines do not demonstrate that Roblox loads and applies the replacement mesh, that textures and joints match, or that every rig works. They are not full `HumanoidDescription` application. Hiding the entire leg is not an authentic Korblox replacement. |
| Charm `char_feature` | It selects an existing player by name/display name, matches character children by name, and copies mesh/texture and other fields. Accessories are only considered when the local character already has an accessory with the same name and a `Handle`. Clothing also requires an existing matching local child. | It skips missing objects. It does not load an arbitrary user's complete avatar, create missing accessories, rebuild attachments, or apply layered clothing and a new rig. The string-writing code also assumes existing storage without establishing capacity for a larger replacement. It is an incomplete copy routine, not proof of a universal Avatar Changer. |

Source links:

- [Charm Headless and Korblox routines](https://github.com/charmwtf/charm/blob/1ac5482f711977fd495c053c611ab013c4879315/charm/src/features/movement/movement.cpp#L3286).
- [Charm appearance setters](https://github.com/charmwtf/charm/blob/1ac5482f711977fd495c053c611ab013c4879315/charm/src/game_engine/instance.cpp#L1483).
- [Ardvark character cosmetics](https://github.com/gooneralert/Ardvark/blob/14b7285233dc47625793e0847bcd23ee1d84fd82/src/src/features/local/CharMods.cpp#L150).
- [Ardvark transparency and invalidation](https://github.com/gooneralert/Ardvark/blob/14b7285233dc47625793e0847bcd23ee1d84fd82/src/src/core/roblox/classes/BasePart.cpp#L211).
- [PRISSET Korblox routine](https://github.com/PRISSET/Roblox/blob/e34ccb30fd0e45bd86ab26e3a1bb20da4ec38b0e/tc/src/features/exploits/korblox.cpp#L15).
- [Charm partial avatar copying](https://github.com/charmwtf/charm/blob/1ac5482f711977fd495c053c611ab013c4879315/charm/src/features/aimbot/aimbot.cpp#L1885).

Another search result named `headlessxkorblox.py` only downloads and extracts an archive. The inspected file provides no runtime avatar-changing mechanism. Feature names and download buttons are insufficient evidence. [Inspected Python source](https://github.com/TejasPlayzYT/night-multitool-for-roblox/blob/d5a985b3a1702333e744d5696dcd5655f2e53d29/headlessxkorblox.py).

### Asset substitution before loading

Fleasion documents a separate-process proxy that substitutes meshes and other assets before delivery to Roblox. Its current README requires cache clearing or restarting Roblox after replacement changes. This is a credible external content-loading route, but it does not demonstrate an immediate swap of already rendered assets. Asset-ID replacement may affect every local object using that ID, rather than only the local character. The final point is an inference from its asset-keyed replacement design. No proxy was installed or run. [Fleasion README](https://github.com/fleasion/Fleasion/blob/main/README.md).

## A7OMIC repository evidence

The inspected checkout was on `codex/bladeball` at commit `966226fb`, with substantial pre-existing changes. Those changes were retained. These observations describe the inspected source, not a running application.

- [Process writes](../../apps/desktop/src/platform/process/memory/mod.rs) already exist behind target-identity and `MemoryWrite` authorization checks. A7OMIC is therefore not restricted to read-only observation by its implementation. Microsoft's byte-copy contract does not include Roblox engine setters, resource loading, notifications, or replication. [WriteProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-writeprocessmemory).
- [Local avatar preview](../../apps/frontend/src/lib/__avatar_preview_scene.ts) supports mesh visibility, UVs, textures, and material maps. The [model documentation](../../apps/frontend/src/assets/models/README.md) identifies frozen bundled scenes. This is useful for a cosmetic preview, but it is not a live native avatar replacement.
- [Native mesh data](../../apps/desktop/src/shared/frame.rs) contains vertices, joints, weights, bones, and a uniform occluded color. That `SkinnedMesh` contract does not carry avatar textures or UVs. The [native exact renderer](../../apps/desktop/src/platform/overlay/exact/mod.rs) currently draws an occluded-avatar pass after an overlay-owned depth pass. It is not already a textured cosmetic substitution pipeline.
- Source search across active Rust and frontend files found no named Headless, Korblox, or Avatar Changer implementation.
- The existing [Blade Ball experiment log](../plans/__bladeball_skin_changer.md) records transparency-byte readback with the sword still visible, including a window-refresh attempt. Its [research note](./__bladeball_external_skin_research.md#native-renderer-refresh-trial) also records CPU mesh changes without a visible sword change. Those are prior documented sword trials, not new head/leg tests. They demonstrate why byte readback cannot be used as visual acceptance, but do not rule out a different head visibility or invalidation path.

An overlay can draw replacement geometry, but omitting a head from the overlay does not erase the head Roblox already drew. Native hiding must work first, or a replacement compositor must recover the obscured background. Overlay-only Headless must not be advertised as a working in-game Headless feature.

## Suggested development scope and acceptance

| Stage | Target | Required proof before calling it working |
| --- | --- | --- |
| 1 | Local Headless appearance | The native viewport visibly hides the intended head and face while retaining the expected accessories. The change restores correctly when disabled. R6/R15 and dynamic heads are separate compatibility cases. A size-based route must additionally establish that physics and collision behavior remain unchanged. |
| 2 | Exact local Korblox appearance | The right leg matches the selected official asset's shape and textures, retains the correct attachment/animation behavior, and restores correctly. A missing lower leg alone does not pass. |
| 3 | Limited Avatar Changer | Declare the supported fields and rigs. Start with a bounded set of compatible, available assets only after content loading and renderer refresh are proven. Missing accessories must be reported rather than silently skipped. |
| 4 | Complete Avatar Changer | Prove arbitrary supported selections include body meshes, clothing, accessories, scales, attachments, and layered deformation as applicable. A same-name field-copy feature cannot satisfy this gate. |

Any runtime design must reuse the shared player/session snapshot, separate bounded discovery and asset work from presentation, and invalidate cached ownership on respawn, reparenting, address reuse, and target/session change. Retain original state only for the exact object generation and never restore to a stale address. The fixed polling loops in the public examples do not satisfy this repository's control-to-presentation cadence contract.

Live acceptance requires a focused, attached, active profile for at least 10 seconds against the highest detected display refresh. Record `refresh_hz`, `present_fps`, present p50/p95, render/control/maintenance p95, snapshot age, and dropped-frame delta, applying the gates in [AGENTS.md](../../AGENTS.md). Verify the actual pixels, transitions, disable/restore behavior, respawn, and another client's view when claiming local-only behavior. Memory readback, source inspection, a preview, and a passing build are separate evidence levels.

The recommended next implementation milestone is one reversible Headless proof in the native viewport. Korblox and full avatar selection should follow only after a working renderer-consumed appearance path is established. No process writes, account edits, cache cleanup, proxy installation, or runtime implementation were performed in this research.
