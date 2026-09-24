# Blade Ball feature-gap deep research

## Research snapshot

- Date: 2026-09-15 (Asia/Bangkok)
- Audited checkout: `codex/bladeball`
- Audited commit: `9b39e275d0297d5f8c176059110a59aff0b0ea10`
- Research phase: one coordinating lane plus three delegated `gpt-5.6-luna` lanes at `max` reasoning, never more than four concurrent agents
- Implementation and final audit: solo after the user's instruction to stop using sub-agents
- Scope: current A7OMIC source, current public Blade Ball mechanics, and Allusive Private External as the primary public product baseline
- Excluded: running or uploading third-party executables, live account actions, server mutation, and claims based only on marketing names

This report uses four different evidence classes. They must not be collapsed:

1. **Source-present** means the current checkout contains a setting, reader, decision path, renderer, or command.
2. **UI-present** means a control is visible in the current V2 source. It does not mean the control reaches Rust.
3. **Advertised parity** means the current Allusive Private External documentation describes a feature. Secondary vendors are used only to corroborate taxonomy. Neither source proves implementation quality or safety claims.
4. **Native/live accepted** means the exact attached process, game state, input receipt, visual result, and cleanup were observed in a controlled run. Most Blade Ball features do not currently meet this bar.

### Product baseline correction

The requested reference product is **Allusive Private External**, not the regular Allusive External. The current Private External navigation and all ten feature/settings pages were reread on 2026-09-15. Every current Allusive parity claim and link in this revision points to `/allusive-private-external/`.

The regular External is not used as a substitute for Private External. It appears only where older evidence is needed to explain the lineage of `Kill Pre Click`. Current public Private External documentation does **not** list Kill Pre Click. Historical first-party Private External v4.0.2 and v4.1.0 announcements establish that the private product had the feature, that it used range and ball-speed conditions after a local kill, and that v4.1.0 separated it from Auto Parry and Triggerbot. They do not establish that the feature is still shipped or reveal its exact detector, units, comparators, retry policy, or input arbitration.

### Exact attached sample correction

The user supplied `D:\Downloads\Roblox_External (3).exe` for static analysis. It was not executed, injected, attached, or uploaded. Its SHA-256 is `AD13DBAFEFB921AC52F40C1667C722FF96468221EDB1470B2A361F44E2DEB839` and its size is `15,343,616` bytes. Both values exactly match the retained `Roblox_External_UNIQUEID_994.exe` and `roblox_external_uniqueid_217_dump` sample, so the prior Ghidra recovery applies to this exact build rather than merely a similarly named executable.

Static PE evidence identifies a 64-bit Windows GUI executable with the embedded PDB path `C:\Users\User\Downloads\bladeball\bin\Roblox_External.pdb`, the strings `Roblox External`, `Bladeball`, and `Allusive/1.0`, and no Authenticode signature or version resource. Browser history records a completed download from `https://pub-22b8a7f5346640f2a40431f53235d592.r2.dev/Roblox_External.exe` on 2026-09-07. This is download provenance, not a vendor checksum or authenticity proof.

The exact-hash recovery establishes these relevant runtime contracts:

- Singularity checks the local character's direct child named `SingularityCape`.
- Aerodynamic Slash checks the selected ball's direct `AeroDynamicSlashVFX`, reads `TornadoTime` from `Workspace/Runtime/Tornado`, applies the recovered `+0.314159` window, caps protection at `1,000,999,999 ns`, and uses a `2.5 s` global recovery.
- Anti Phantom scans the unique `Workspace/Runtime` for a direct child named exactly `maxTransmission` or `transmissionpart` that itself owns a direct `WeldConstraint`. Its two responses are a paired `Q` key pulse or a teleport to `ball + normalize(player - ball) * 1.5`.
- Pulse reads the direct `Pulsed` child from the nearest non-local character under `Workspace/Alive`; it is consumed by Auto Spam protection.
- Dribble and Bounty have settings/UI references but no recovered gameplay consumer. Telekinesis, Freeze, and Martyrdom are only OR inputs to one zero-speed curve branch, not independent ability detectors.

The same sample contains a separate product backend. Static call-path evidence recovers `https://api.allusive.shop`, `/api/version`, `/api/roblox-live-version`, and authenticated `/offsets/<...>` requests with `Authorization: Bearer`, `Allusive/1.0`, TLS verification, and bounded timeouts. The response field `token` reaches a global bearer-token consumer, and `username` plus `robloxUsername` have real JSON references. The exact login or refresh route was not recovered, and no user token was read or disclosed. A separate `groups.roblox.com` role lookup gates one hide-GUI entitlement; it is not the general product-license backend.

### Working-tree implementation update

The safe, source-backed implementation cut identified by this research is now wired in the current working tree:

- Blade Ball selects the dedicated `blade_ball` runtime profile instead of the previous Universal alias.
- V2 reads and writes the canonical top-level Rust settings contract. The removed nested `blade_ball` patch shape is rejected instead of silently succeeding.
- Auto Parry, Auto Curve, humanizer, supported protection gates, Triggerbot, Ability Triggerbot, Auto Spam, Manual Spam, Ball Stats, and Ability ESP now use persisted native settings.
- Player movement and camera controls now have persisted per-feature keybind, hold/toggle mode, and notification ownership. Runtime activation publishes a transient player-modifier snapshot without replacing the persisted hold intent.
- Continuous sliders and color inputs use the shared animation-frame settings queue and flush on page teardown instead of flooding native writes.
- Ranked Tracker, supported FastFlag presets, shared application/interface settings, and Blade Ball-scoped config create/load/delete/auto-load/import/export now call their existing native services.
- Singularity, nearest-player Pulse, Aerodynamic Slash, and Anti Phantom now use exact object-name, ownership, and timing contracts recovered from the attached exact-hash sample. Anti Phantom has one-shot `Teleport` and paired-`Q` responses behind the existing focus, target-identity, authorization, and input gates.
- Dribble, Bounty, Telekinesis, Freeze, and Martyrdom remain visibly unavailable and runtime-disabled. The attached exact build does not establish independent gameplay consumers for them. Shiny Ball and arbitrary Blade Ball FastFlag JSON remain excluded behind the vendor's own ban warning and A7OMIC's restore-ownership boundary.

Static verification completed for the earlier wiring cut: direct TypeScript checking with no emit or incremental cache, Rust formatting, whitespace validation, and 37 passing tests across four targeted V2 regression suites. After adding the exact-sample detector cut, direct TypeScript checking still passes and the focused Blade Ball combat suite passes all 5 tests. The changed Rust files parse and are rustfmt-clean. Cargo compilation and Rust test execution were withheld because C: and D: were both below the repository's 30 GiB cache-production floor while multiple Rust Analyzer and Vite processes were active. Native invoke/persistence receipts, controlled Blade Ball gameplay, and cadence acceptance remain separate required gates.

The already-running primary-checkout Vite preview was also inspected without restarting it. The dedicated Blade Ball tree rendered, Auto Parry controls became interactive from the canonical template state, evidence-blocked detectors stayed disabled with explicit reasons, a Walkspeed toggle produced visible template readback, the FastFlag warning rendered, Configs failed closed without a backend, and the browser console reported no warnings or errors. This is browser-template acceptance only, not native persistence or gameplay acceptance.

The inventory and parity matrix below preserve the pre-implementation audited state for traceability. This update supersedes those before-state descriptions only for the working-tree items listed above.

## Executive verdict

A7OMIC does not mainly suffer from a missing-feature count. It currently suffers from an integration split:

- The Rust branch already contains most of the serious Blade Ball feature families: target-aware Auto Parry, Triggerbot, Ability Triggerbot, Auto Spam, Manual Spam, Ball Stats, Ability ESP, player modifiers, FastFlag presets, ranked tracking, and a gameplay recorder.
- The newly synchronized V2 Blade Ball pages expect a nested `settings.blade_ball` schema.
- The Rust state and patch contract still exposes the Blade Ball settings as top-level fields such as `auto_parry`, `triggerbot`, `auto_spam`, `ball_stats`, and `esp`.
- Several other V2 pages are explicit local React previews with no settings-store or command path.

Therefore the current Blade Ball menu can look substantially more complete than the product actually is. The first deliverable is not another detector. It is one authoritative settings and runtime contract from UI to Rust and back.

The truthful meaning of "all missing Blade Ball features" should be:

- every supported control persists through the real backend contract;
- every visible feature has runtime status and action receipts;
- unsupported or unknown signals stay unavailable and fail closed;
- game modes with fake, phantom, event, or multiple balls cannot fall through to a generic nearest-ball path;
- every input-producing feature is bounded by exact target identity, active round, alive local character, verified focus, and cleanup guarantees;
- source completion remains separate from attached native/gameplay acceptance.

## P0 integration defect: V2 and Rust disagree on the Blade Ball schema

The current Rust `AppSettings` serializes the Blade Ball fields at the top level (`src-tauri/src/settings/patches.rs:5-20`). Its `SettingsPatch` accepts the same top-level fields (`src-tauri/src/settings/universal_patches.rs:369-385`). There is no Rust field or serde alias named `blade_ball` in the current settings or app modules.

The synchronized V2 code does the opposite:

- Auto Parry reads `snapshot.state?.settings.blade_ball` and sends `{ blade_ball: { auto_parry: ... } }` (`v2_ui_beta/src/landing/__bladeball_combat.tsx:181-227`).
- Triggerbot and Ability Triggerbot send nested `blade_ball` patches (`v2_ui_beta/src/landing/__bladeball_trigger.tsx:10-22`).
- Auto Spam and Manual Spam use the same nested view (`v2_ui_beta/src/lib/__bladeball.ts:43-119`).
- Ball Stats reads and patches nested per-stat objects (`v2_ui_beta/src/landing/__bladeball_ball_stats.tsx:49-82`).
- Ability ESP reads and patches the nested view (`v2_ui_beta/src/landing/__bladeball_visuals.tsx:33-67`).
- Frontend tests mock that invented nested shape rather than the native Rust response (`v2_ui_beta/src/landing/__bladeball_combat.test.tsx:58-67`, `v2_ui_beta/src/landing/__features.test.tsx:643-690`).

Serde ignores unknown fields unless told otherwise. A submitted `blade_ball` object can therefore deserialize without updating the actual top-level Blade Ball settings. Separately, the V2 readers receive no `settings.blade_ball` object from `get_app_state`, so the controls fall back to defaults or disabled state. This is a contract break, not a cosmetic gap.

A matching nested Rust implementation exists in other repository history, including `20419d5c` and the current `codex/integration-bladeball-20260830` lineage. It should be used as comparison evidence, not cherry-picked wholesale. Those commits also restructure large runtime and settings areas and can overwrite the newer modular predictor or unrelated active work.

### Required P0 fix

Choose one canonical contract and test it across the real native bridge:

1. Prefer a Rust-owned `BladeBallSettings`/`BladeBallPatch` boundary if the repository is continuing the newer profile-oriented architecture.
2. Add an explicit migration from the current top-level saved settings so existing user configuration is retained.
3. Map the existing modular runtime to the canonical structure without replacing its prediction, latch, or input-safety work.
4. Make unknown patch fields an error at the bridge boundary so a future schema mismatch cannot silently no-op.
5. Add a native-contract test that serializes the Rust state, consumes it with the frontend shape, submits one change per feature family, and verifies the Rust readback.

## Current A7OMIC inventory

### Source-present feature families

| Feature family | Current source evidence | Current product status |
| --- | --- | --- |
| Auto Parry core | Strict `real_ball` and local-target telemetry, trajectory estimation, prediction, pass generation, physical rearm, input receipts (`src-tauri/src/games/bladeball/auto_parry/types.rs:34-105`) | Source-present; prior focused tests exist; current attached gameplay acceptance is still required. |
| Auto Parry controls | Enable, keybind, hold/toggle, notification, keyboard/mouse input, game parry key, accuracy, dot protection, curve multiplier, cooldown protection, humanizer, Auto Curve, randomized multiplier, and special guards (`src-tauri/src/settings/types/core.rs:161-200`) | Rust-present; synchronized V2 shape is incompatible. |
| Triggerbot | Enable/bind/mode/notification, keyboard/mouse, reaction time, spawn-speed gate, Auto Parry ownership, random reaction, Singularity and Dribble guards (`src-tauri/src/settings/types/features.rs:3-18`) | Rust-present; V2 submits the wrong schema; native behavior needs action-specific proof. |
| Ability Triggerbot | Independent binding, reaction timing, spawn-speed gate, Singularity guard (`src-tauri/src/settings/types/features.rs:43-55`) | Rust-present; same schema break and live-proof gap. |
| Auto Spam | RPS, threshold, dynamic distance controls, keyboard/mouse, Singularity/Dribble/Pulse guards, tuning (`src-tauri/src/settings/types/features.rs:77-93`) | Rust-present; V2 submits the wrong schema; Dribble remains unsupported. |
| Manual Spam | Binding, target CPS, keyboard/mouse (`src-tauri/src/settings/types/features.rs:119-127`) | Rust-present; V2 submits the wrong schema; live lifecycle and release proof required. |
| Ball Stats | Targeting, speed, peak speed, distance, dot, curve check and colors (`src-tauri/src/settings/profile_types.rs:144-176`) plus overlay rendering (`src-tauri/src/games/bladeball/esp/render.rs:78-170`) | Source-present; V2 nested per-stat contract does not match the flat Rust contract. |
| Ability ESP | Equipped-ability/icon reader plus renderer; player roster integration | Source-present; current V2 exposes only an enable toggle and color, through the wrong schema. Cooldown readiness is not authoritative. |
| Player modifiers | Walkspeed, jump power, camera FOV, noclip, fly, and spinbot (`src-tauri/src/settings/types/features.rs:178-207`) | Runtime settings exist. The Blade Ball Movement/Camera pages are local preview state only. |
| FastFlags | Ten preset families and current apply/restore state (`src-tauri/src/settings/types/features.rs:212-226`, `src-tauri/src/services/fastflags/`) | Runtime source exists. The Blade Ball FastFlags page is local preview state only, and the vendor baseline itself warns of ban risk. |
| Ranked Tracker | Ranked lobby/match place classification, Elo transition state, bounded webhook worker (`src-tauri/src/games/bladeball/ranked_tracker/tracker.rs:10-57`) | Backend present. V2 toggle/webhook button only mutate local component state. |
| Gameplay recorder | Start/stop/state commands and telemetry-only recording (`src-tauri/src/app/commands/runtime.rs:223-242`, `src-tauri/src/games/bladeball/recorder/types.rs:19-60`) | Backend present but absent from Blade Ball navigation and V2 controls. It is diagnostic tooling, not a competitor cheat feature. |

### V2 pages that are still previews

`v2_ui_beta/src/landing/__bladeball_profile.tsx` keeps these values entirely in component-local state:

- Movement and Camera controls (`:57-99`, `:123-162`)
- FastFlags and preset values (`:92`, `:105-109`, `:168-192`)
- Ranked Tracker and webhook configuration (`:93-94`, `:196-209`)
- Menu/interface settings (`:95-98`, `:213-228`)
- Config buttons with no actions (`:232-247`)
- Application toggles (`:99-103`, `:251-263`)

These controls must either be connected to an authoritative store/command or visibly labeled unavailable. Leaving them interactive is false product feedback.

## Current Allusive Private External surface

This is the complete user-facing surface documented under the current **Allusive Private External** section. Operational FAQ text is not counted as a Blade Ball feature.

| Private External page | Current documented controls | A7OMIC gap summary |
| --- | --- | --- |
| Auto Parry | Hold/toggle bind, keyboard or mouse input, notify, Parry Accuracy Multiplier, Dot Protection, Cooldown Protection on `Q`, Auto Curve with sensitivity/modes/hotkeys/angles, randomized accuracy range, Singularity, Dribble, Bounty, Aerodynamic Slash, Telekinesis, Freeze, Martyrdom, and Anti Phantom with Teleport/Use Ability response | Most fields exist in Rust, but the V2 contract is broken. Accuracy semantics need an explicit mapping, and the ability-state detections are not authoritative enough to ship as working. |
| Auto Spam | Hold/toggle bind, notify, Spam Threshold, and Singularity/Dribble/Pulse detections | Source-present through the wrong V2 schema. Dribble still lacks a proven active-state producer. |
| Triggerbot | Hold/toggle bind, Keyboard/Mouse/Ability input, notify, fixed or randomized reaction time, No Double Click, No Click On Ball Spawn plus Minimum Speed, Auto Parry ownership, and Singularity/Dribble detections | Most settings exist. There is no `no_double_click` control in current A7OMIC settings; prove that the runtime latch is an always-on equivalent or add an explicit bounded option. The V2 schema and live receipts remain broken/unverified. |
| Manual Spam | Hold/toggle bind, notify, and Target CPS | Source-present through the wrong V2 schema. Focus-loss, menu, death, detach, and key-release behavior still need native proof. |
| Ball Stats | Targeting, speed, peak speed, distance, dot, and curve-check readouts | All six render paths exist, but the V2 nested per-stat contract does not match Rust and lacks provenance/snapshot-age feedback. |
| Ability ESP | Master bind, player-name layer, and equipped-ability layer | Reader/render source exists. Current V2 does not expose the documented per-layer switches through a valid backend contract, and cooldown readiness is not authoritative. |
| Player | Walkspeed `1..1000`, Jump Power `1..1000`, Camera FOV `30..120`, Spinbot `1..50`, Fly `1..1000`, No Clip, plus per-feature hold/toggle binds and notifications | Numeric runtime settings exist. The Blade Ball page is component-local, and current Rust lacks the documented per-feature bind/mode/notification surface. |
| FastFlags | Custom JSON, continuous apply, Display Roblox FPS, FPS Boost, Gray Sky, Force Region, Lag Ball, Shiny Ball plus value, Hide GUI, Ping Boost, and Low Quality | A7OMIC has a live preset/rollback engine and Universal JSON editing, while the Blade Ball page is local-only. `Shiny Ball` is absent. The vendor itself says FastFlags are not allowed in Blade Ball, warns about bans/recording, and requires Roblox restarts for disabled flags, so this is a risk-gated product decision rather than automatic parity. |
| Settings | Streamproof, Stealth Mode, Fast Loading, Uncap Roblox FPS, Auto Select Game, Menu Key, Force Rescan, Return To Game Select, Eject, app FPS/VSync, Ping/Lag Spikes, Staff Detector, Darken Background, Snowfall/color, and Explorer | A7OMIC has some application-level equivalents, but its Blade Ball application page is local-only and does not provide truthful readback for this complete surface. Capture-boundary claims must be validated per window and recorder. |
| Configs | Default auto-load, automatic saving, import, and export | A real config service exists elsewhere; the Blade Ball buttons currently do nothing. |
| Getting Started / FAQ | Loader/menu bind guidance and troubleshooting | Documentation and support scope, not gameplay parity. Keep operational claims separate from feature completion. |

Concrete deltas exposed by the corrected baseline include Triggerbot `No Double Click` control/equivalence, per-feature Player bind/mode/notify ownership, Ability ESP layer switches, `Shiny Ball` if FastFlags are deliberately accepted, and truthful Blade Ball wiring for the Settings and Configs pages. `Kill Pre Click` is tracked separately because it is historical Private External evidence, not a feature listed in the current public documentation.

## Allusive Private External parity matrix

The baseline column summarizes documented Allusive Private External semantics. Nova, Overhub, and Blaze only corroborate selected taxonomy. This is not an endorsement or proof of implementation quality.

| Capability | Private External baseline or labeled secondary context | A7OMIC at audited commit | Required action |
| --- | --- | --- | --- |
| Target-aware Auto Parry | Private External says Auto Parry reacts when the ball is targeting the local player. Nova and Overhub only corroborate this general pattern. | Strong modular source path with strict real-ball/local-target gates. | Preserve current predictor; repair settings contract; add live receipts and controlled gameplay acceptance. |
| Timing / accuracy | Private External documents an accuracy multiplier, randomized accuracy range, fixed/randomized Triggerbot reaction time, and humanizer controls. | Accuracy and humanizer exist in Rust but are absent from the synchronized V2 control set. | Expose backend fields with honest names and explicit units. Do not copy vendor numeric defaults. |
| Dot and curve protection | Direction/dot protection plus nonlinear trajectory handling. | Dot protection and curve timing exist. | Surface settings and verify against curved/returning trajectories. |
| Auto Curve | Bindable camera movement, sensitivity, backwards/random/accelerated variants, angle controls. | Rust contains enable/bind/mode/notify, sensitivity, mode, angles, hotkey mode. V2 has a different nested shape and omits parts of the Rust contract. | Align the exact enum/field semantics before enabling. |
| Cooldown Protection | Alternate protected input while the local block UI is cooling down. | Local UI-gradient proxy and Q path exist. | Describe it as local acknowledgement protection, never server-accepted cooldown truth. |
| Auto Spam | Repeated parries beginning after a configurable Spam Threshold, with Singularity, Dribble, and Pulse guards. | Full arbiter/source path exists. | Repair UI contract, expose receipt rates/drops, and validate ownership against Auto Parry. |
| Manual Spam | Hold/toggle continuous parry with target CPS. | Source-present. | Repair UI contract; prove release on focus loss, profile switch, menu open, death, and detach. |
| Triggerbot | Target-edge action with Keyboard/Mouse/Ability input, delay, randomized delay, No Double Click, spawn gate, minimum speed, and optional Auto Parry ownership. | Triggerbot and Ability Triggerbot source paths exist; current settings have no `no_double_click` field. | Repair the contract, determine whether the runtime latch is an always-on duplicate guard, and expose actual pending/fire receipts rather than only a toggle. |
| Kill Pre Click | Not listed in current public Private External docs. Historical Private External v4.0.2/v4.1.0 evidence supports: local kill -> range and ball-speed conditions -> spawn parry, independent of Auto Parry/Triggerbot in v4.1.0. | No current setting, state machine, kill reader, or UI. | Treat current availability as unknown. Keep implementation blocked until kill evidence, spawn epoch, range comparator, speed units, retry behavior, and input arbitration are established. Do not alias it to Triggerbot. |
| Dribble guard | Dribble can fake/bounce the ball and repeat two or three times depending on upgrade. | The exact attached build exposes config/UI references but no gameplay consumer. A7OMIC now leaves the setting runtime-disabled instead of using substring presence. | Keep unavailable. Recover an active-state producer and prove it across start/end/bounce/upgrade transitions. |
| Bounty-aware prediction | A marked player can receive altered parry behavior and the assignment can change. | The exact attached build exposes config/UI references but no gameplay consumer. A7OMIC now leaves the setting runtime-disabled instead of using substring presence. | Keep unavailable. Identify target-owned assignment and active effect state before modeling timing. |
| Singularity / Pulse guards | Special ball-control states suppress or alter normal spam/parry logic. | Source-wired to exact direct-child contracts: local `SingularityCape`, and nearest non-local `Workspace/Alive/*/Pulsed`. | Rust unit and controlled gameplay acceptance remain required; object drift must fail closed. |
| Anti Phantom | Private External documents Teleport and Use Ability reactions. | Source-wired to exact Runtime marker names plus direct `WeldConstraint`; one-shot Teleport and paired-Q consumers are implemented behind native gates. | Compile, unit-test, then validate both responses in a controlled session. Do not call source wiring gameplay acceptance. |
| Aerodynamic Slash | Extreme nonlinear rise/fall trajectory needs a dedicated hold/model. | Source-wired to exact `AeroDynamicSlashVFX`, `Runtime/Tornado/TornadoTime`, `+0.314159`, `1.000999999 s`, and `2.5 s` recovery semantics. | Compile, unit-test, then record activation/clear/re-entry against the current game version. |
| Ability ESP | Player name and equipped ability above the character. | Reader/render source exists; V2 only exposes ability and color. | Repair contract, restore required username/ability/readiness layout, and fail closed on unknown readiness. |
| Target cooldown icons | Not documented on the current Private External Ability ESP page; retained as secondary-product/A7OMIC design context. | No authoritative target cooldown source. Current reader defaults alive targets to ready when no matching attribute exists. | Do not count it as Private External parity. If retained, convert to tri-state and hide unknown/stale until an authoritative producer exists. |
| Ball Stats / Ball ESP | Target, speed, peak speed, distance, dot, curve state; some products also display TTI/prediction. | Six documented stats render from current telemetry. | Repair contract and add snapshot age/provenance. Consider TTI/prediction only as diagnostics. |
| Player ESP | Private External documents player names and equipped abilities. Distance and target/readiness indicators come from secondary or A7OMIC-specific design context. | Shared projection and Blade Ball ability labels exist; V2 surface is reduced. | Meet the documented name/ability layers first and expose optional signals only with honest readiness states. |
| Player/Camera modifiers | Private External documents Walkspeed, Jump Power, FOV, No Clip, Fly, and Spinbot with per-feature hold/toggle binding and notifications. | Backend numeric fields exist; Blade Ball pages are previews; per-feature binding/mode/notification ownership is absent. | Wire existing fields first, then add binding lifecycle only through the shared arbiter and cleanup contract. |
| Configs/profiles | Save/load/import/export/autoload and game-scoped profiles. | Backend config service exists elsewhere; Blade Ball page buttons do nothing. | Reuse the real config service with Blade Ball scope and exact readback. |
| Lifecycle/diagnostics | Private External documents rescan, game selection, eject, FPS/VSync, ping/lag spikes, staff detection, menu binding, Streamproof, Stealth Mode, and app cosmetics. | Several application-level facilities exist, but the Blade Ball application page is local-only and there is no dedicated combat-runtime state command. | Connect shared facilities with truthful readback, add a read-only Blade Ball runtime DTO, and validate Streamproof against the exact capture path. |
| Sword Preview | Not documented by current Private External; this is an A7OMIC-local recovery candidate. A prototype exists in commit `78f357d5` and the `sword-ui-direct` worktree. | Missing from the audited primary checkout. | Keep outside Private External parity. Selectively port only Sword Preview files after adapting them to the current modular runtime. Do not cherry-pick the mixed Universal-navigation commit. |
| FastFlags | Private External documents JSON/presets, including Shiny Ball, but explicitly warns that FastFlags are not allowed in Blade Ball and can cause bans. | A7OMIC has live-memory preset machinery and Universal JSON editing; the Blade Ball page is a preview and Shiny Ball is absent. | Do not make unsafe parity a default. Require explicit risk labeling, version locks, rollback receipts, and a product decision before exposing any missing preset. |
| Auto Farm / Auto Play / Auto Vote / rewards | Advertised by script aggregators, not by the strongest external baseline. | Not a supported A7OMIC Blade Ball core. | Exclude. These are gameplay/reward automation, not external-assistant parity. |
| Ball teleport / unlocks / immortality / network manipulation | Marketing-only bundle claims. | Not present and incompatible with the bounded external architecture. | Exclude. Do not treat exploit or server-state mutation as a missing feature. |

## Current game mechanics that change the engineering scope

The official game page still describes a deflectable homing ball that hunts players and increases speed, with Block on `F`/left click and Ability on `Q`/right click. Public community history adds mechanics that make a single generic ball model unsafe:

- Mystery Ball variants have included Fast, Curve, Fake, 2 Ball, Phantom, Bomb, and Geometry balls.
- Squad Royale has used two simultaneous balls, while historical 2-ball modes have appeared and disappeared.
- Dribble can bounce/fake the ball and has multiple uses when upgraded.
- Pull, Telekinesis, Singularity, Infinity, Time Hole, Dragon Spirit, Phase Bypass, Slashes of Fury, Bounty, Phantom, and Aerodynamic Slash can retarget, pause, capture, duplicate, accelerate, or sharply redirect the ball.
- Clash is a player/community description of rapid close-range repeated deflections, not a documented authoritative server state.
- Community update history currently trails the official game's modification date. Any object name, cooldown, threshold, or mode list is version-sensitive.

Consequences for A7OMIC:

1. Track stable per-ball IDs and a ball-set generation, not one nearest sphere.
2. Classify known real/fake/event ball types and fail closed on unknown types.
3. Include game mode, round phase, local alive state, exact target, source-container identity, and snapshot age in every input decision.
4. Keep trajectory sampling latest-only and per generation. Multiple balls must not divide the update rate through round-robin sampling.
5. Reset committed and pending state on respawn, round transition, ball-set replacement, profile switch, target detach, and unsupported mode.

## Missing implementation packages

### P0: restore one authoritative settings contract

- Reconcile nested V2 `blade_ball` with the current Rust top-level settings.
- Preserve old saved settings through explicit migration.
- Reject unknown patch fields.
- Add Rust serialization, web-bridge, native invoke, and frontend readback contract tests.
- Remove or disable every local-only interactive Blade Ball preview until wired.

Exit gate: changing one field in each family produces a persisted Rust readback, survives reload, and changes the intended runtime setting only.

### P1: complete source-present UI and observability

- Auto Parry: main binding, input type/key, accuracy, dot, humanizer, curve controls, cooldown protection, and supported guards.
- Triggerbot and Ability Triggerbot: all timing, spawn, ownership, and supported guard controls.
- Auto Spam and Manual Spam: binding, rates, thresholds, distances, input type, and supported guards.
- Ball Stats: all six items and colors through the real flat/nested canonical model.
- Ability ESP: username, ability, distance/layout if retained, exact keybind/mode/notification behavior, and honest readiness state.
- Player modifiers, Ranked Tracker, Configs, application settings, and supported FastFlag state through real services.
- A Blade Ball runtime DTO exposing active owner, armed state, pending timing, special-signal state, current ball generation/type, snapshot age, rates/drops, and last input receipt.

Exit gate: no interactive Blade Ball control is component-local unless it is explicitly a temporary draft input inside a functioning save workflow.

### P2: multi-ball and mode-safe tracking

- Replace any implicit single-ball assumption with a bounded ball set.
- Preserve the strict `realBall == true` and exact local-target gates for input.
- Add stable IDs, source-container identity, mode classification, per-ball generations, and unknown-type suppression.
- Record fake/phantom/event objects for diagnostics without permitting them to trigger input.

Exit gate: deterministic tests cover one ball, two real balls, a replaced ball, a fake/event ball, target flicker, respawn, and an unknown mode. No stale generation can dispatch.

### P3: exact-sample guards and remaining evidence blocks

- Dribble: active-state start/end, bounce count or generation behavior, upgraded multi-use behavior, and real/fake distinction.
- Bounty: assignment identity, active effect state, reassignment, and changed trajectory behavior.
- Phantom and Aerodynamic Slash: source implementation now follows the exact attached sample; native activation edges, current-game object stability, action outcomes, and cleanup still require controlled validation.
- Target cooldown: typed tri-state signal with freshness/revision, not raw name-matched bytes.
- Kill Pre Click: a separate one-shot state machine only after its inputs are proven.

Exit gate: every detector has an observed producer, a decision consumer, start/end/reset tests, stale-data tests, and a fail-closed unknown state.

### P4: selective feature recovery

- Adapt Sword Preview from the isolated historical implementation.
- Add gameplay-recorder controls and surface the output directory/state for controlled validation.
- Keep recorder data telemetry-only unless a separately approved capture path is implemented.

Exit gate: the selected pieces compile against the current architecture and do not import archived or unrelated Universal code.

### P5: native and gameplay acceptance

For every input-producing feature, capture a continuous controlled session with:

- verified username/UserId, PID, process start time, executable path/version, universe/place, and focused HWND;
- active Blade Ball profile and exact round/local-player state;
- fresh advancing telemetry and action receipt sequence;
- input source, requested/sent counts, partial/emergency release state, and independent visible/game outcome evidence;
- focus loss, menu open, death, respawn, profile switch, detach, and panic-stop cleanup;
- at least ten seconds of cadence evidence on the highest-refresh attached display: `refresh_hz`, `present_fps`, present p50/p95, render/control/maintenance p95, snapshot age, and dropped-frame delta.

A passing build, a `SendInput` receipt, or a visible toggle is not gameplay acceptance.

## Recommended product cut

### Ship after wiring and live acceptance

- Target-aware Auto Parry
- Auto Curve and humanizer controls already backed by current source
- Triggerbot and Ability Triggerbot
- Auto Spam and Manual Spam
- Ball Stats
- Ability ESP with unknown cooldown hidden
- Configs, keybinds, lifecycle, diagnostics, and recorder controls
- Existing player modifiers only where the runtime already owns the exact setting

### Keep visibly unavailable until evidence exists

- Dribble detection
- Bounty detection
- authoritative target parry/ability cooldown
- Anti Phantom native/gameplay acceptance
- Aerodynamic Slash native/gameplay acceptance
- Kill Pre Click
- unknown/multiple/event ball input handling

### Exclude from the parity definition

- Auto Farm, Auto Play, Auto Vote, reward automation
- Ball teleport, unlocks, immortality, desync/backtrack, moderation bypass
- claims of "undetected", "100% safe", "zero misses", or universal stream invisibility
- ban-risk FastFlags as an enabled-by-default Blade Ball feature

## Source register

### Primary and official sources

1. [Blade Ball on Roblox](https://www.roblox.com/games/13772394625/Blade-Ball), accessed 2026-09-14. Official high-level mechanics and controls.
2. [Roblox Games API for universe 4777817887](https://games.roblox.com/v1/games?universeIds=4777817887), accessed 2026-09-14. Universe metadata and current server capacity.
3. [Official Blade Ball Discord listing](https://discord.com/servers/1141515589924429869), accessed 2026-09-14. Official community/update channel locator only.
4. [Blade Ball Training Mode announcement](https://www.youtube.com/watch?v=CY1PRXsgEqM), published 2023-11-03. Official developer-channel announcement.
5. [Roblox cheating and exploiting guidance](https://en.help.roblox.com/hc/en-us/articles/203312450-Cheating-and-Exploiting), accessed 2026-09-14.
6. [Roblox automated action against modified clients](https://devforum.roblox.com/t/an-update-on-automated-action-against-modified-clients/3640609), published 2025-05-06 and updated 2025-05-30.
7. [Roblox lag guidance](https://en.help.roblox.com/hc/en-us/articles/203314150-How-to-Reduce-Lag-and-Speed-Up-Play), accessed 2026-09-14.
8. [Roblox Creator Third-Party App Policy](https://en.help.roblox.com/hc/en-us/articles/37924211313044-Creator-Third-Party-App-Policy), accessed 2026-09-14.

### Allusive Private External baseline

9. [Allusive Private External Getting Started](https://docs.allusive.shop/allusive-private-external/getting-started), accessed 2026-09-15.
10. [Allusive Private External FAQ](https://docs.allusive.shop/allusive-private-external/faq), accessed 2026-09-15.
11. [Allusive Private External Auto Parry](https://docs.allusive.shop/allusive-private-external/auto-parry), accessed 2026-09-15.
12. [Allusive Private External Auto Spam](https://docs.allusive.shop/allusive-private-external/auto-spam), accessed 2026-09-15.
13. [Allusive Private External Triggerbot](https://docs.allusive.shop/allusive-private-external/triggerbot), accessed 2026-09-15.
14. [Allusive Private External Manual Spam](https://docs.allusive.shop/allusive-private-external/manual-spam), accessed 2026-09-15.
15. [Allusive Private External Ball Stats](https://docs.allusive.shop/allusive-private-external/ball-stats), accessed 2026-09-15.
16. [Allusive Private External Ability ESP](https://docs.allusive.shop/allusive-private-external/ability-esp), accessed 2026-09-15.
17. [Allusive Private External Player](https://docs.allusive.shop/allusive-private-external/player), accessed 2026-09-15.
18. [Allusive Private External FastFlags](https://docs.allusive.shop/allusive-private-external/fastflags), accessed 2026-09-15. The page warns that FastFlags are not allowed in Blade Ball, can cause bans, and may require a Roblox restart.
19. [Allusive Private External Settings](https://docs.allusive.shop/allusive-private-external/settings), accessed 2026-09-15.
20. [Allusive Private External Configs](https://docs.allusive.shop/allusive-private-external/configs), accessed 2026-09-15.
21. Historical first-party Allusive Discord release notes for Private External v4.0.2 (`1536805645549043808`) and v4.1.0 (`1538246336019693662`), reviewed 2026-08-29. These establish historical Kill Pre Click availability and independence, while the current public Private External pages omit the feature.

### Secondary external-product corroboration

22. [Nova Blade Ball Auto Parry guide](https://externals.gg/help/blade-ball-auto-parry), reviewed 2026-08-16.
23. [Overhub Blade Ball feature page](https://overhub.dev/script/bladeball), current public page, version/date not independently verified.
24. [Blaze Triggerbot](https://blazetriggerbot.com/), current public page, latest release claim dated 2026-05-24.

Current Allusive Private External documentation is authoritative only for what that product publicly advertises. Historical announcements are labeled historical, and regular External behavior is never treated as proof of Private External internals. Claims about detection, safety, success rate, or internal implementation were not accepted as facts.

### Community mechanics references

25. [Blade Ball Wiki: Gameplay](https://bladeball.fandom.com/wiki/Gameplay), community-maintained.
26. [Blade Ball Wiki: Ball](https://bladeball.fandom.com/wiki/Ball), community-maintained.
27. [Blade Ball Wiki: Updates](https://bladeball.fandom.com/wiki/Updates), community-maintained; readable entries currently trail the official game's update date.
28. [Blade Ball Wiki: Gamemodes](https://bladeball.fandom.com/wiki/Gamemodes), community-maintained.
29. [Blade Ball Wiki: Abilities](https://bladeball.fandom.com/wiki/Abilities), community-maintained.
30. [Blade Ball Wiki: Dribble](https://bladeball.fandom.com/wiki/Dribble), community-maintained; lists a 13.5-second cooldown and describes multi-use fakeout behavior.
31. [Blade Ball Wiki: Clash](https://bladeball.fandom.com/wiki/Clash), community-maintained.
32. [Blade Ball Wiki: Tact](https://bladeball.fandom.com/wiki/Tact), community-maintained.
33. [Blade Ball Wiki: Rapture](https://bladeball.fandom.com/wiki/Rapture), community-maintained.
34. [Blade Ball Wiki: Phase Bypass](https://bladeball.fandom.com/wiki/Phase_Bypass), community-maintained.
35. [Bloxism: Bounty](https://bloxism.com/blade-ball/abilities/bounty), independent derivative database.
36. [Bloxism: Dribble](https://bloxism.com/blade-ball/abilities/dribble), independent derivative database.
37. [Bloxism: Dragon Spirit](https://bloxism.com/blade-ball/abilities/dragon-spirit), independent derivative database.
38. [Bloxism: Infinity](https://bloxism.com/blade-ball/abilities/infinity), independent derivative database.
39. [Bloxism: Pull](https://bloxism.com/blade-ball/abilities/pull), independent derivative database.
40. [Bloxism: Time Hole](https://bloxism.com/blade-ball/abilities/time-hole), independent derivative database.
41. [Blade Ball combat guide](https://bladeball-guide.wiki/combat/blade-ball-combat-guide), independent guide dated 2026-08-10.
42. [AllThings.how Blade Ball guide](https://allthings.how/roblox-blade-ball-how-to-play-full-guide/), independent guide published around 2026-09-09.
43. [BO3 Blade Ball curve guide](https://bo3.gg/games/articles/blade-ball-how-to-curve-the-ball), independent guide dated 2026-08-10.

Community and independent sources establish a plausible mechanic taxonomy. They do not establish current object names, offsets, active-state attributes, cooldown authority, or server acceptance.

## Final decision

Do not add more interactive Blade Ball controls on top of the split contract. First make the existing menu truthful and end-to-end. Then close the current Private External surface gaps that can be specified safely: Triggerbot duplicate-guard semantics, Ability ESP layer switches, Player bind/mode/notification ownership, Configs, and application readback. After that, close evidence-dependent mechanics in order: multi-ball identity, Dribble/Bounty/Phantom/Aerodynamic producers, target cooldown, and finally historical Kill Pre Click. This keeps the baseline tied to Allusive Private External without pretending that omitted current features, unsafe FastFlags, or unpublished internals are confirmed parity requirements.
