# A7OMIC — repository structure proposal

Historical proposal: the later 2026-09-28 layout moved the active applications to `apps/desktop/` and `apps/frontend/`. See [the current structure record](../architecture/repository_structure.md).

Repository: `bimoraa/a7omic-external`  
Reviewed snapshot: `main` at `de4e07b0f6ee54f216db905d8a7c729b98454268`  
Date: 2026-09-27  
Draft PR: https://github.com/bimoraa/a7omic-external/pull/5  
Proposal branch: `docs/repository_structure_proposal_2026_09_27`

## Status and scope

This is a proposed ownership map and migration plan, not an implemented source refactor. The GitHub change adds only `docs/plans/repository_structure_proposal.md`. No source code, repository policy, dependencies, generated offsets, credentials, runtime behavior, or main-branch files were changed by this work. No native build or test result is claimed.

The review inspected repository trees, policy, manifests, selected source implementations, and module declarations. It did not establish complete conditional build reachability or inspect every function.

This downloadable version expands selected preserved native owners for convenient reading. The reviewable repository proposal is in the draft PR above.

`[keep]` means retain the entire existing subtree, including descendants not printed here. `[audit]` means verify its consumers and inclusion paths before moving, merging, or archiving anything. New directories in these trees are proposed destinations, not requests to create empty implementations. Unlisted tracked files remain unchanged until classified individually.

## Recommendation

Keep the existing application architecture and root directories. Improve locality within each owner instead of adding a new workspace, renaming packages, or rewriting the runtime. Start with the platform subtree, then app/runtime, then settings and frontend. Resolve alternate game implementations separately.

For migrated multi-file owners, this proposal uses `owner/mod.rs`; leaf modules stay `owner.rs`. The alternative `owner.rs` plus `owner/` is valid Rust and is not duplicate implementation. Avoid changing untouched modules just to enforce one visual layout. Do not leave both default entry files competing for the same module.

## Findings that affect migration

- `AGENTS.md` currently prescribes `__` prefixes and `.services.rs` feature owners. A Rust-specific amendment must precede contrary naming changes. Keep the frontend's existing convention initially.
- `docs/architecture/__rust_structure.md` describes a different physical layout from the inspected snapshot. Its historical file counts and validation receipts are not current results.
- Several physical platform files are not directly declared by `platform/mod.rs`. This alone does not prove they are unused: inspect descendant declarations, `#[path]`, textual `include!`, conditional compilation, generated code, and alternate targets.
- `games/runtime.rs` already exists next to `game_runtime.services.rs`. Feature folders and `.services.rs` alternatives also coexist. Do not use a blanket suffix-removal script.
- `platform/process_session.rs` contains Roblox-specific resolved addresses. Its proposed owner is the Roblox adapter rather than a generic process module.
- `platform/offsets.rs` includes generated Rust from `OUT_DIR`. Preserve generation and snapshot inputs when relocating the wrapper.
- `lib.rs` supplies compatibility aliases such as `crate::sdk`, `crate::process`, and `crate::offsets`. Retain useful aliases during staged migration.

## 1. Repository roots

```text
a7omic-external/
├── .github/
│   ├── CODEOWNERS
│   └── workflows/
│       ├── a7mc_auth_check.yml
│       ├── a7mc_update_release.yml
│       └── roblox_offset_update.yml
├── .gitattributes
├── .gitignore
├── AGENTS.md
├── MEMORY_MANAGEMENT.md
├── ORCHESTRATOR.md
├── README-FOR-AGENTS.md
├── README.md
├── rust-toolchain.toml
├── package.json
├── bun.lock
├── a7mc.cmd
├── src-tauri/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── build.rs
│   ├── build/                         [keep]
│   ├── tauri.conf.json
│   ├── capabilities/                  [keep]
│   ├── assets/                        [keep]
│   ├── icons/                         [keep]
│   ├── icons_v2/                      [audit before consolidation]
│   ├── offsets/                       [keep generation inputs]
│   ├── a7mc-core/                     [keep artifact boundary]
│   └── src/                           [section 2]
├── v2_ui_beta/                         [section 4]
├── crates/
│   ├── a7mc_client/                   [keep]
│   ├── a7omic_luau_decompiler/         [keep; audit consumers]
│   ├── wgpu/                          [keep; audit provenance]
│   └── wgpu_core/                     [keep; audit provenance]
├── bootstrapper/                      [keep]
├── contracts/                         [keep]
├── tools/
│   ├── a7mc_pack/                     [keep]
│   ├── a7omic_intro/                  [keep]
│   ├── bladeball_recorder/            [keep]
│   ├── roblox_model_capture/          [keep]
│   ├── __bladeball_recorder.py        [keep entry point initially]
│   └── __bladeball_recording_audit.py [keep entry point initially]
├── scripts/                           [keep entry points initially]
├── docs/
│   ├── repository_structure_proposal.md
│   ├── architecture/                 [proposed destination]
│   ├── operations/                   [proposed destination]
│   ├── research/                     [proposed destination]
│   ├── qa/                           [proposed destination]
│   └── plans/                        [proposed destination]
├── plan/                              [retain until references migrate]
├── logic/                             [audit ownership]
├── outputs/                           [classify tracked/generated]
└── archive/                           [keep retired references]
```

Keep `src-tauri`, `v2_ui_beta`, package `fatomic`, and library `fatomic_lib` unchanged in this pass. Root frontend scripts currently route to `v2_ui_beta`. Moving these roots affects configurations, scripts, dependencies, CI, and release tooling.

Do not introduce a root Cargo workspace solely for appearance. Do not move the local WGPU-related directories to a vendor folder until their manifests, consumers, patches, licenses, and provenance have been checked.

Documentation categories are destinations for reviewed moves, not an immediate bulk operation. Preserve root agent entry points. Classify `orc.md`, `orc-v2.md`, design QA documents, `String(e))`, and `x.connection)` individually; an unusual filename is not evidence that it is disposable.

## 2. Native ownership map

```text
src-tauri/src/
├── main.rs
├── lib.rs
├── architecture_contract.rs           [keep test wiring initially]
├── security_contract.rs               [keep test wiring initially]
├── app/
│   ├── mod.rs
│   ├── bootstrap.rs
│   ├── bootstrap/
│   │   └── health.rs
│   ├── single_instance.rs
│   ├── profile.rs
│   ├── shortcut_capture.rs
│   ├── state/
│   │   ├── mod.rs
│   │   └── app_state.rs               [do not blindly merge state owners]
│   ├── commands/
│   │   ├── mod.rs
│   │   ├── runtime.rs
│   │   ├── fflags.rs
│   │   └── services.rs                [audit alternative source]
│   ├── windows/
│   │   ├── mod.rs
│   │   ├── native.rs
│   │   ├── state.rs
│   │   ├── services.rs                [audit alternative source]
│   │   └── state/
│   │       └── tests/
│   │           ├── behavior.rs
│   │           └── geometry.rs
│   ├── notifications/
│   │   ├── mod.rs
│   │   ├── game.rs
│   │   └── transaction.rs
│   ├── radar/                         [audit current entry points]
│   │   ├── mod.rs
│   │   ├── commands.rs
│   │   ├── bridge.rs
│   │   └── window.rs
│   ├── home/
│   │   ├── mod.rs
│   │   ├── custom_teams.rs
│   │   ├── overlay_data.rs
│   │   ├── roblox.rs
│   │   └── tests.rs
│   └── bridge/
│       ├── mod.rs
│       ├── http.rs
│       ├── explorer.rs
│       ├── observer.rs
│       ├── services.rs                [audit alternative source]
│       └── tests.rs
├── platform/                          [section 3]
├── runtime/
│   ├── mod.rs                         [current runtime.rs entry]
│   ├── attachment.rs
│   ├── alerts.rs
│   ├── ball_events.rs
│   ├── gameplay.rs
│   ├── gates.rs
│   ├── keys.rs
│   ├── modifiers.rs
│   ├── window.rs
│   ├── worker_panic.rs
│   ├── shutdown.rs
│   ├── run/
│   │   ├── mod.rs
│   │   └── prepare.rs
│   ├── control/
│   │   ├── mod.rs
│   │   └── requests.rs
│   ├── requests/
│   │   ├── mod.rs
│   │   ├── cleanup.rs
│   │   ├── observer.rs
│   │   └── tests.rs
│   ├── presentation/
│   │   ├── mod.rs
│   │   ├── worker.rs
│   │   ├── cadence.rs
│   │   ├── tests.rs
│   │   └── worker/
│   │       └── tests.rs
│   ├── metrics/
│   │   ├── mod.rs
│   │   ├── types.rs
│   │   ├── publish.rs
│   │   ├── system_telemetry.rs
│   │   └── tests.rs
│   ├── trace/
│   │   ├── mod.rs
│   │   ├── context.rs
│   │   └── tests.rs
│   ├── session/                       [keep existing descendants]
│   └── tests/                         [preserve private test ancestry]
├── games/
│   ├── mod.rs
│   ├── registry.rs
│   ├── runtime.rs
│   ├── esp_geometry.rs
│   ├── universal/
│   │   ├── mod.rs
│   │   └── engine/                    [keep declared engine tree]
│   ├── bladeball/
│   │   ├── mod.rs
│   │   ├── parry_visualizer.rs
│   │   ├── target.rs
│   │   ├── target_outline.rs
│   │   ├── target_outline/
│   │   │   └── tests.rs
│   │   ├── ability_esp/               [keep]
│   │   ├── auto_parry/                [keep]
│   │   ├── ball/                      [keep]
│   │   ├── combat/                    [keep]
│   │   ├── esp/                       [keep]
│   │   ├── ranked_tracker/            [keep]
│   │   └── recorder/                  [keep]
│   ├── violence_district/             [keep current declared owners]
│   └── hypershoot/                    [keep exact profile identity]
├── settings/
│   ├── mod.rs
│   ├── apply.rs
│   ├── patches.rs
│   ├── validate.rs
│   ├── profile_types.rs
│   ├── types/                         [keep current owner and children]
│   ├── application/
│   │   ├── mod.rs
│   │   ├── types.rs
│   │   ├── validation.rs
│   │   ├── keybinds.rs                 [audit inclusion]
│   │   └── tests.rs
│   ├── universal/
│   │   ├── mod.rs
│   │   ├── types.rs
│   │   ├── patches.rs
│   │   ├── apply.rs
│   │   ├── runtime.rs
│   │   ├── visuals.rs
│   │   └── legacy/
│   │       ├── mod.rs
│   │       ├── apply.rs
│   │       └── types.rs
│   ├── bladeball/                     [audit nested ownership]
│   └── violence_district/             [audit nested ownership]
├── configs/
│   ├── mod.rs
│   └── store.rs                       [keep existing descendants]
├── services/
│   ├── mod.rs
│   ├── fastflags/                     [keep current owner and children]
│   ├── hub/                           [keep current owner and children]
│   ├── player_mods/                   [keep current owner and children]
│   ├── players/                       [keep current owner and children]
│   └── signal/                        [keep current owner and children]
├── security/                          [keep entire current graph]
│   ├── mod.rs
│   ├── auth.rs
│   ├── auth_clock.rs
│   ├── auth_envelope.rs
│   ├── auth_service.rs
│   ├── auth_services.rs
│   ├── auth_transport.rs
│   ├── core_crypto.rs
│   ├── core_runtime.rs
│   ├── device.rs
│   ├── protocol.rs
│   ├── protocol_body.rs
│   └── saved_license.rs
├── diagnostics/
│   ├── mod.rs
│   ├── explorer.rs                    [keep descendants]
│   └── scan.rs                        [keep descendants]
└── shared/
    ├── mod.rs
    ├── atomic_file.rs
    ├── avatar_cache.rs
    ├── ball_pos_heartbeat.rs
    ├── esp_preview_scene.rs
    ├── frame.rs
    ├── math.rs
    ├── time.rs
    ├── timer.rs
    └── timing.rs
```

Preserved module entries may have sibling source files as well as directories. `[keep]` retains both; module declarations alone do not establish a new physical representation.

`app` owns Tauri composition, commands, application state, windows, and WebView bridges. Commands should delegate to existing owners rather than duplicate runtime behavior.

`runtime` owns attachment, lifecycle, sampling, scheduling, requests, and shutdown. Group presentation code without merging workers, changing cadence, or adding queues. Keep runtime requests separate from control requests until their actual contracts justify a change.

`games/runtime.rs` and `registry.rs` remain the profile interface. Preserve existing feature descendants; do not reconstruct them from stale documentation or turn each function into its own module. Resolve `.services.rs` alternatives only after verifying consumers.

`settings` owns schemas, validation, and apply behavior; `configs` owns stored presets. Currently declared legacy settings remain supported. A legacy folder is not permission to disable its content.

Keep security out of the first migration. Both `auth_service` and `auth_services` are currently declared; similar names do not prove duplication. Likewise, do not merge `time`, `timer`, and `timing` solely on their names.

The physical external-Lua-VM and decompiler sources remain in place until reachability is known. This tree does not newly enable or delete them. A dedicated scripting owner is justified only by verified consumers.

## 3. Detailed platform target

```text
src-tauri/src/platform/
├── mod.rs
├── dll_search.rs
├── shell.rs                           [audit reachability]
├── streamproof.rs
├── process/
│   ├── mod.rs
│   ├── discovery.rs
│   ├── identity.rs
│   ├── selection.rs
│   ├── account.rs
│   ├── account/
│   │   └── tests.rs
│   └── memory/
│       ├── mod.rs
│       ├── io.rs
│       ├── reader.rs
│       ├── debug.rs
│       ├── pages.rs
│       ├── pages/
│       │   └── tests.rs
│       └── tests.rs
├── roblox/
│   ├── mod.rs
│   ├── session.rs
│   ├── offsets.rs
│   ├── attributes.rs
│   ├── children.rs
│   ├── children/
│   │   └── tests.rs
│   ├── string.rs
│   └── tests.rs
├── input/                             [audit inclusion paths]
│   ├── mod.rs
│   ├── raw/
│   │   ├── mod.rs
│   │   ├── aim.rs
│   │   └── observe.rs
│   └── output/
│       ├── mod.rs
│       ├── hold.rs
│       ├── worker.rs
│       ├── worker/
│       │   └── tests.rs
│       ├── mouse.rs
│       ├── mouse_release.rs
│       ├── primary.rs
│       ├── replay.rs
│       ├── state.rs
│       ├── cursor.rs
│       ├── keyboard.rs
│       ├── pulse.rs
│       ├── release.rs
│       ├── types.rs
│       └── tests.rs
├── glass/
│   ├── mod.rs
│   ├── bitmap.rs
│   └── services.rs                    [audit alternative source]
└── overlay/
    ├── mod.rs
    ├── composition.rs
    ├── images.rs
    ├── paint.rs
    ├── depth_view.rs                  [audit common consumers]
    ├── exact/
    │   ├── mod.rs
    │   ├── renderer.rs
    │   ├── pipeline.rs
    │   ├── bundles.rs
    │   ├── uploads.rs
    │   ├── cache.rs
    │   ├── cache/
    │   │   └── tests.rs
    │   ├── shader.wgsl
    │   └── tests.rs
    ├── world/                         [audit inclusion paths]
    │   ├── mod.rs
    │   ├── bundles.rs
    │   ├── clip.rs
    │   ├── pipeline.rs
    │   ├── upload.rs
    │   ├── shader.wgsl
    │   └── tests.rs
    └── tests/
        ├── depth_reuse.rs
        ├── errors.rs
        ├── icons.rs
        └── text.rs
```

Test folders here describe physical destinations. Preserve logical test ancestry and access to private seams. `#[path]` is acceptable where needed during migration; do not expand production visibility to compensate for a wrong test move.

Keep `depth_view` at the common overlay owner until its consumers establish a narrower location. The depth-reuse tests refer to both exact and world renderers. Keep shaders next to their owning renderer.

### Platform move map

All paths are relative to `src-tauri/src/platform/`.

| Current | Proposed | Constraint |
| --- | --- | --- |
| `overlay.rs` | `overlay/mod.rs` | Preserve implementation and imports |
| `overlay/__composition.rs` | `overlay/composition.rs` | Preserve native resource ownership |
| `overlay/__images.rs` | `overlay/images.rs` | Preserve logical helper scope |
| `overlay/paint.rs` | unchanged | Do not split per drawing function |
| `exact_overlay.rs` | `overlay/exact/mod.rs` | Update parent paths |
| `exact_overlay_pipeline.rs` | `overlay/exact/pipeline.rs` | No pipeline behavior change |
| `exact_overlay/__renderer.rs` | `overlay/exact/renderer.rs` | Inspect module versus textual inclusion |
| `exact_overlay/__bundles.rs` | `overlay/exact/bundles.rs` | Preserve ownership |
| `exact_overlay/__uploads.rs` | `overlay/exact/uploads.rs` | Preserve behavior |
| `__exact_overlay_cache.rs` | `overlay/exact/cache.rs` | Verify consumers |
| `exact_overlay.wgsl` | `overlay/exact/shader.wgsl` | Update exact shader include |
| `__world_overlay.rs` | `overlay/world/mod.rs` | Preserve inclusion status |
| `__world_overlay/__bundles.rs` | `overlay/world/bundles.rs` | Preserve inclusion status |
| `__world_overlay/__clip.rs` | `overlay/world/clip.rs` | Preserve inclusion status |
| `__world_overlay/__pipeline.rs` | `overlay/world/pipeline.rs` | Preserve inclusion status |
| `__world_overlay/__upload.rs` | `overlay/world/upload.rs` | Preserve inclusion status |
| `__world_overlay.wgsl` | `overlay/world/shader.wgsl` | Update exact shader include |
| `__depth_view.rs` | `overlay/depth_view.rs` | Confirm shared consumers |
| `__depth_reuse_tests.rs` | `overlay/tests/depth_reuse.rs` | Preserve cross-renderer test scope |
| `exact_overlay_tests.rs` | `overlay/exact/tests.rs` | Preserve unit-test access |
| `__exact_overlay_cache_tests.rs` | `overlay/exact/cache/tests.rs` | Preserve cache test ancestry |
| `__world_overlay_tests.rs` | `overlay/world/tests.rs` | Do not activate unused production code |
| `overlay/__error_tests.rs` | `overlay/tests/errors.rs` | Preserve logical parent |
| `overlay/__icon_tests.rs` | `overlay/tests/icons.rs` | Preserve logical parent |
| `overlay/__text_tests.rs` | `overlay/tests/text.rs` | Preserve logical parent |
| `glass.rs` | `glass/mod.rs` | Preserve interface |
| `glass_bitmap.rs` | `glass/bitmap.rs` | Move with real consumers |
| `glass.services.rs` | `glass/services.rs` if consumed | Separate archive decision otherwise |
| `roblox.rs` | `roblox/mod.rs` | Preserve `crate::sdk` compatibility |
| `roblox/__attributes.rs` | `roblox/attributes.rs` | Keep target-specific behavior |
| `roblox/__children.rs` | `roblox/children.rs` | Preserve behavior |
| `roblox/__string.rs` | `roblox/string.rs` | Preserve encoding behavior |
| `roblox_tests.rs` | `roblox/tests.rs` | Preserve unit-test access |
| `roblox/__children_tests.rs` | `roblox/children/tests.rs` | Preserve child test ancestry |
| `process_session.rs` | `roblox/session.rs` | Target-specific resolved addresses |
| `offsets.rs` | `roblox/offsets.rs` | Preserve `OUT_DIR`, inputs, aliases |
| `process/memory.rs` | `process/memory/mod.rs` | Preserve API |
| `process/__account.rs` | `process/account.rs` | Preserve identity behavior |
| `process/__account_tests.rs` | `process/account/tests.rs` | Preserve test ancestry |
| `process/memory/__debug.rs` | `process/memory/debug.rs` | Preserve conditional compilation |
| `process/memory/__pages.rs` | `process/memory/pages.rs` | Preserve behavior |
| `process/memory/__pages_tests.rs` | `process/memory/pages/tests.rs` | Preserve test ancestry |
| `process/memory_tests.rs` | `process/memory/tests.rs` | Verify current logical parent |
| `__raw_input.rs` and `__raw_input/` | `input/raw/mod.rs` and `input/raw/` | Audit entry points first |
| `platform_input.rs` and `platform_input/` | `input/output/mod.rs` and `input/output/` | Verify ownership and inclusion status |
| `__shell.rs` | `shell.rs` | URI-opening adapter |
| `streamproof/mod.rs` | `streamproof.rs` | Single-file owner; preserve behavior |
| `dll_search.rs` | unchanged | Preserve bootstrap hardening order |

## 4. Frontend target

```text
v2_ui_beta/
├── package.json
├── bun.lock
├── index.html
├── tsconfig.json
├── vite.config.ts
├── public/                            [keep]
├── qa/                                [keep]
└── src/
    ├── main.tsx
    ├── styles.css
    ├── vite-env.d.ts
    ├── __test_setup.ts
    ├── __theme_tokens.test.ts
    ├── assets/                        [keep]
    ├── components/                    [keep reusable UI independent]
    ├── lib/                           [keep; audit imports before regrouping]
    └── landing/
        ├── __entry.tsx
        ├── __entry.test.tsx
        ├── __root.tsx
        ├── __root.test.tsx
        ├── __app.tsx
        ├── __app.test.tsx
        ├── __session.tsx
        ├── auth/
        │   └── __login.tsx
        ├── bladeball/
        │   ├── __profile.tsx
        │   ├── __profile.test.tsx
        │   ├── __combat.tsx
        │   ├── __combat.test.tsx
        │   ├── __ball_stats.tsx
        │   ├── __configs.tsx
        │   ├── __controls.tsx
        │   ├── __spam.tsx
        │   ├── __swords.tsx
        │   ├── __swords.test.tsx
        │   ├── __trigger.tsx
        │   ├── __visuals.tsx
        │   ├── __parry_trace.tsx
        │   └── __parry_trace.test.tsx
        ├── settings/
        │   ├── __settings.tsx
        │   ├── __settings.test.tsx
        │   ├── __settings_backend.test.tsx
        │   ├── __settings_config.test.tsx
        │   └── __settings_pages.tsx
        ├── explorer/
        │   ├── __explorer.tsx
        │   ├── __explorer.test.tsx
        │   └── __script.tsx
        ├── previews/
        │   ├── __esp_preview.tsx
        │   ├── __esp_preview.test.tsx
        │   ├── __game_preview_switcher.tsx
        │   ├── __generator_esp.ts
        │   └── __generator_esp.test.ts
        ├── notifications/
        │   └── __notification_page.tsx
        └── scripting/
            ├── __lua_workspace.tsx
            ├── __luavm_controls.tsx
            └── __luavm_controls.test.tsx
```

Other current landing modules and tests remain until their imports are inspected. Omission is not a deletion instruction. Keep reusable controls in their actual shared owner rather than copying them across profile folders.

Move tests beside their source files. For example, move `landing/__bladeball_combat.tsx` and its test into `landing/bladeball/__combat.tsx` and the adjacent test. Preserve exported component names, wire/IPC names, animation behavior, and styles. Do not redesign the UI during a location-only change.

## 5. Rust policy amendment to review

This document does not replace `AGENTS.md`.

1. Use conventional Rust naming: snake_case modules/functions, UpperCamelCase types/traits/variants, and SCREAMING_SNAKE_CASE free constants/statics. Preserve external and serialized identifiers.
2. Stop requiring new Rust `__` prefixes and `.services.rs` suffixes. Existing names change only within their owning migration; no global replacement.
3. Use rustfmt for Rust formatting rather than hand alignment and mandatory internal blank lines. Scope frontend conventions separately.
4. Keep cohesive features together without forcing unrelated responsibilities into one giant file. Do not split each helper into a file or use an arbitrary file-count target.
5. Prefer ordinary module declarations. Use `#[path]` where justified for generated data, compatibility, or preserving test scopes. Do not silently convert textual `include!` into a module.
6. Keep visibility narrow. Avoid public internal fields and broad re-exports as workarounds for an incorrect relocation.
7. Preserve Windows FFI safety invariants. Do not impose a blanket unsafe-code prohibition on this existing native application.
8. Keep private unit tests with their owner. Integration tests may use `src-tauri/tests/` when a suitable public API exists; do not expose internals merely to move tests there.

No new policy requires touching every existing constant, function, or comment in a layout-only change.

## 6. Migration sequence

### Phase 0 — establish the baseline

Record the exact commit and complete tracked-file inventory. Inspect supported targets, module declarations, conditional features, `#[path]`, `include!`, build scripts, generated includes, resources, and frontend entry points. Compare the current code with older documentation.

Build an explicit per-file manifest: current path, target path, logical module, consumers, keep/move/archive-candidate status, and required verification. The platform mapping is a starting plan, not a completed module graph. Do not delete or newly wire in unresolved files.

Record check and test outcomes for the baseline. Historical receipts do not replace current results, and pre-existing failures are not passing checks.

### Phase 1 — align policy and documentation

Approve the Rust-specific policy amendment. Update the maintained source map to the verified baseline. Keep this separate from mass formatting. Preserve security, authorization, release, storage-management, and rendering contracts.

### Phase 2 — platform locality

Move one owner per reviewable commit. Start with exact overlay and its shader/tests, then common overlay helpers, glass, and the Roblox adapter. Handle world/input only after their current inclusion status is understood. Preserve implementation and compiled reachability; retain useful crate aliases.

### Phase 3 — application and runtime locality

Group windows, notifications, home, bridge, and command families. Group presentation, metrics, and requests without changing worker count, scheduling, synchronization, state ownership, or shutdown behavior. Inspect `super` paths and impl-fragment inclusion carefully.

### Phase 4 — settings and frontend locality

Preserve serialized keys, defaults, validation, legacy compatibility, IPC, and component exports. Move files with their tests. Update imports/configuration but do not combine with visual changes or runtime logic changes.

### Phase 5 — alternative sources and repository material

Resolve `.services.rs` alternatives against the actual module graph. Archive only sources proven unused across supported targets. Reclassify research, plans, QA records, and generated output. Update references before removing old paths. Keep root/package relocation, dependency upgrades, crate extraction, and authentication redesign separate.

## 7. Verification requirements

For every move inspect module declarations, imports, `super`/`self`, restricted visibility, compatibility aliases, test ancestry, and source-inspection contract tests. Check `#[path]`, `include!`, `include_str!`, `include_bytes!`, embedded fonts, and shader paths. Preserve build generation and `OUT_DIR` behavior.

Check script working directories, Tauri/Vite configuration, capability files, Cargo path dependencies, package commands, CI path filters, CODEOWNERS, release tooling, documentation links, and case-sensitive path behavior.

Run on the supported Windows toolchain after following `MEMORY_MANAGEMENT.md`, using matching features and targets before and after:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
bun run test
bun run typecheck
bun run build
```

These are proposed implementation checks, not commands run during this review. Validate additional touched packages using their own manifests and requirements. Do not blanket-enable all features, execute ignored live tests automatically, disable tests, weaken assertions, expand visibility, or alter authorization checks to obtain a green result.

An unexpected reduction in discovered tests or compiled modules is a blocker. Native window, resource-loading, renderer initialization, input, and shutdown changes need appropriate Windows smoke checks. Rendering/sampling/scheduling changes or smoothness claims require the repository's documented live cadence gate in an authorized environment; documentation-only work does not require gameplay validation.

## 8. Non-goals

No changes to process-access semantics, target identity, online authorization leases, credential handling, capture-affinity behavior, signing, release encryption, settings formats, IPC names, profile identities, algorithms, thread timing, or generated offsets. No performance improvement is claimed from changing directories. No automatic merge into main.

## References

Repository sources below are pinned to the reviewed snapshot:

- [Repository policy](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/AGENTS.md)
- [Native manifest](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/Cargo.toml)
- [Command routing](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/package.json)
- [Native entry and aliases](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/lib.rs)
- [Platform declarations](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/platform/mod.rs)
- [Target-specific session](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/platform/process_session.rs)
- [Generated-offset wrapper](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/platform/offsets.rs)
- [Game declarations](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/games/mod.rs)
- [Settings declarations](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/settings/mod.rs)
- [Services declarations](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/src-tauri/src/services/mod.rs)
- [Earlier source map](https://github.com/bimoraa/a7omic-external/blob/de4e07b0f6ee54f216db905d8a7c729b98454268/docs/__rust_structure.md)
- [Rust Reference: modules](https://doc.rust-lang.org/reference/items/modules.html)
- [Rust Reference: visibility](https://doc.rust-lang.org/reference/visibility-and-privacy.html)
- [Rust API Guidelines: naming](https://rust-lang.github.io/api-guidelines/naming.html)
- [Cargo Book: targets and tests](https://doc.rust-lang.org/cargo/reference/cargo-targets.html)
