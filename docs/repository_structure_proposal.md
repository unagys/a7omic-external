# Repository structure proposal

Status: proposal only. This document does not change source layout, repository policy, dependency versions, compiled behavior, or validation results.

Repository: `bimoraa/a7omic-external`  
Reviewed source: `main` at `de4e07b0f6ee54f216db905d8a7c729b98454268`  
Date: 2026-09-27

## Recommendation

Keep the existing application roots and improve locality within them. Start with `platform`, then group related `app`, runtime, settings, and frontend files. Do not combine this cleanup with crate extraction, package rebranding, authentication changes, or performance work.

These trees are proposed ownership maps, not an exhaustive inventory or an executable patch. `[keep]` retains existing descendants. `[audit]` requires checking current inclusion paths before moving. Unlisted tracked files must remain untouched until individually classified. Never create empty implementations to populate the proposed tree.

Use `owner/mod.rs` for migrated multi-file owners and `owner.rs` for leaf modules. The existing alternative `owner.rs` plus `owner/` is also valid; it is not evidence of duplication. Do not normalize untouched owners just for appearance, and do not leave competing `owner.rs` and `owner/mod.rs` files for the same default module.

## Snapshot findings

1. `AGENTS.md` explicitly requires `__` prefixes and consolidated `.services.rs` owners. Approve a scoped Rust-policy amendment before performing contrary source renames. Preserve the frontend convention in the initial migration.
2. The actual game entries use `games/<profile>/mod.rs`, including `hypershoot`. The earlier `docs/__rust_structure.md` describes a different physical layout. Its historical file counts and test receipts are not current validation evidence.
3. Physical files do not establish compiled reachability. `platform/mod.rs` does not directly declare every physical input/world-overlay source. `services/mod.rs` directly declares only `fastflags`, `hub`, `player_mods`, `players`, and `signal`. Check descendants, `#[path]`, textual `include!`, conditional compilation, build scripts, and other targets before labeling anything unused.
4. `games/runtime.rs` already exists next to `game_runtime.services.rs`. Feature directories also coexist with `.services.rs` sources. Removing a suffix is not a safe automatic rename rule.
5. `platform/process_session.rs` stores Roblox-specific resolved addresses, including workspace, players, and data model. Its proposed owner is the Roblox adapter, not a generic process directory.
6. `platform/offsets.rs` includes generated Rust from `OUT_DIR`. Preserve the snapshots, generation behavior, and generated identities when relocating the wrapper.
7. `lib.rs` already re-exports paths such as `crate::process`, `crate::sdk`, and `crate::offsets`. Preserve useful compatibility aliases during staged moves rather than rewriting all consumers in one commit.

This review inspected trees, policy, manifests, selected implementations, and module declarations. It did not compile the application, run Windows tests, or establish the complete conditional module graph.

## Repository roots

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
│   ├── offsets/                       [keep snapshot inputs]
│   ├── a7mc-core/                     [keep artifact boundary]
│   └── src/                           [detailed below]
├── v2_ui_beta/                         [detailed below]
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
├── plan/                              [retain until links migrate]
├── logic/                             [retain pending ownership audit]
├── outputs/                           [classify tracked/generated]
└── archive/                           [keep retired references]
```

Documentation categories are destinations for reviewed moves, not instructions to create empty folders or relocate every document immediately. Keep root agent entry points discoverable. Classify `orc.md`, `orc-v2.md`, design QA documents, `String(e))`, and `x.connection)` individually; unusual names do not establish that a file is disposable.

Do not rename `src-tauri`, `v2_ui_beta`, package `fatomic`, or library `fatomic_lib` in this pass. Root frontend commands currently route into `v2_ui_beta`. Root relocation would also affect configuration, script working directories, CI, release tooling, and documentation.

Do not add a root Cargo workspace merely for appearance. Do not move `wgpu` or `wgpu_core` into a new vendor directory until manifests, consumers, patches, licenses, and provenance are checked.

## Native ownership

```text
src-tauri/src/
├── main.rs
├── lib.rs
├── architecture_contract.rs           [keep current test wiring]
├── security_contract.rs               [keep current test wiring]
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
│   │   └── app_state.rs               [do not merge owners blindly]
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
│   ├── radar/                         [audit entry points]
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
├── platform/                          [detailed separately]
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
│   ├── session/                       [keep current children]
│   └── tests/                         [preserve private scopes]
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
│   │   ├── ability_esp/               [keep descendants]
│   │   ├── auto_parry/                [keep descendants]
│   │   ├── ball/                      [keep descendants]
│   │   ├── combat/                    [keep descendants]
│   │   ├── esp/                       [keep descendants]
│   │   ├── ranked_tracker/            [keep descendants]
│   │   └── recorder/                  [keep descendants]
│   ├── violence_district/             [keep current declared owners]
│   └── hypershoot/                    [keep profile identity]
├── settings/
│   ├── mod.rs
│   ├── apply.rs
│   ├── patches.rs
│   ├── validate.rs
│   ├── profile_types.rs
│   ├── types/                         [keep shared definitions]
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
├── configs/                           [keep current store owner]
├── services/                          [keep five declared owners]
├── security/                          [keep entire current graph]
├── diagnostics/                       [keep explorer and scan owners]
└── shared/                            [keep existing primitives]
```

`app` owns Tauri commands, application state, windows, and WebView bridges. Commands delegate to the existing runtime/domain owners rather than duplicating their implementation.

`runtime` owns lifecycle, sampling, scheduling, requests, and shutdown. Group presentation code without merging workers, changing cadence, or adding queues. Keep the distinction between runtime requests and control requests until their contracts are reviewed.

`games/runtime.rs` and `registry.rs` stay the shared profile interface. Do not recreate game internals from the older source-map document or merge alternative feature representations based on similar names.

`settings` owns schemas, validation, and application. `configs` keeps stored-preset responsibilities. Currently declared legacy setting modules stay supported until compatibility can intentionally be retired. A `legacy` directory is not an instruction to disable its contents.

Keep `security` out of the first migration. `auth_service.rs` and `auth_services.rs` are not automatically duplicates. Similarly, `shared/time`, `timer`, and `timing` should not be merged on name similarity alone.

Retain physical external-Lua-VM and decompiler sources in their current locations until full reachability is known; this diagram does not newly declare them active or authorize deletion. A separate scripting owner is justified only by verified consumers.

## Detailed platform target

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
    ├── mod.rs                         [current overlay implementation]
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

These test directories are physical destinations, not requirements to introduce different logical module ancestry. Preserve the existing private test scope; explicit `#[path]` declarations are acceptable during migration. Never expand production visibility to compensate for an incorrect test move.

`depth_reuse` refers to both exact and world renderers. Keep it at the common overlay owner rather than assuming it belongs only to world rendering. Keep shaders near the renderer that owns them. Confirm consumers before narrowing the owner of `depth_view`.

### Platform mapping

Paths are relative to `src-tauri/src/platform/`.

| Current | Proposed | Required care |
| --- | --- | --- |
| `overlay.rs` | `overlay/mod.rs` | Preserve implementation and nested imports |
| `overlay/__composition.rs` | `overlay/composition.rs` | Preserve native resource ownership |
| `overlay/__images.rs` | `overlay/images.rs` | Preserve helper scope |
| `overlay/paint.rs` | unchanged | No per-function split |
| `exact_overlay.rs` | `overlay/exact/mod.rs` | Update parent paths |
| `exact_overlay_pipeline.rs` | `overlay/exact/pipeline.rs` | No pipeline changes |
| `exact_overlay/__renderer.rs` | `overlay/exact/renderer.rs` | Check `mod` versus textual inclusion |
| `exact_overlay/__bundles.rs` | `overlay/exact/bundles.rs` | Preserve ownership |
| `exact_overlay/__uploads.rs` | `overlay/exact/uploads.rs` | Preserve behavior |
| `__exact_overlay_cache.rs` | `overlay/exact/cache.rs` | Verify consumers |
| `exact_overlay.wgsl` | `overlay/exact/shader.wgsl` | Update shader include |
| `__world_overlay.rs` | `overlay/world/mod.rs` | Preserve inclusion status |
| `__world_overlay/__*.rs` | matching `overlay/world/*.rs` | Explicit per-file mapping only |
| `__world_overlay.wgsl` | `overlay/world/shader.wgsl` | Update shader include |
| `__depth_view.rs` | `overlay/depth_view.rs` | Confirm common consumers |
| `__depth_reuse_tests.rs` | `overlay/tests/depth_reuse.rs` | Preserve cross-renderer scope |
| `exact_overlay_tests.rs` | `overlay/exact/tests.rs` | Preserve test access |
| `__exact_overlay_cache_tests.rs` | `overlay/exact/cache/tests.rs` | Preserve cache test ancestry |
| `__world_overlay_tests.rs` | `overlay/world/tests.rs` | Do not activate unused production code |
| `overlay/__error_tests.rs` | `overlay/tests/errors.rs` | Preserve logical test parent |
| `overlay/__icon_tests.rs` | `overlay/tests/icons.rs` | Preserve logical test parent |
| `overlay/__text_tests.rs` | `overlay/tests/text.rs` | Preserve logical test parent |
| `glass.rs` | `glass/mod.rs` | Preserve interface |
| `glass_bitmap.rs` | `glass/bitmap.rs` | Move with consumers |
| `glass.services.rs` | `glass/services.rs` if consumed | Otherwise a separate archive decision |
| `roblox.rs` | `roblox/mod.rs` | Preserve `crate::sdk` alias |
| `roblox/__attributes.rs` | `roblox/attributes.rs` | Keep target-specific behavior |
| `roblox/__children.rs` | `roblox/children.rs` | Preserve behavior |
| `roblox/__string.rs` | `roblox/string.rs` | Preserve encoding behavior |
| `roblox_tests.rs` | `roblox/tests.rs` | Preserve unit-test scope |
| `roblox/__children_tests.rs` | `roblox/children/tests.rs` | Preserve child test ancestry |
| `process_session.rs` | `roblox/session.rs` | Target-specific resolved addresses |
| `offsets.rs` | `roblox/offsets.rs` | Preserve generated inputs and alias |
| `process/memory.rs` | `process/memory/mod.rs` | Preserve API |
| `process/__account.rs` | `process/account.rs` | No identity behavior changes |
| `process/__account_tests.rs` | `process/account/tests.rs` | Preserve test ancestry |
| `process/memory/__debug.rs` | `process/memory/debug.rs` | Preserve conditional compilation |
| `process/memory/__pages.rs` | `process/memory/pages.rs` | Preserve semantics |
| `process/memory/__pages_tests.rs` | `process/memory/pages/tests.rs` | Preserve test ancestry |
| `process/memory_tests.rs` | `process/memory/tests.rs` | Verify current test parent |
| `__raw_input.rs` and `__raw_input/` | `input/raw/mod.rs` and `input/raw/` | Audit entry points first |
| `platform_input.rs` and `platform_input/` | `input/output/mod.rs` and `input/output/` | Verify ownership and inclusion status |
| `__shell.rs` | `shell.rs` | URI-opening adapter, not process session |
| `streamproof/mod.rs` | `streamproof.rs` | Preserve single-file behavior |
| `dll_search.rs` | unchanged | Preserve bootstrap hardening order |

## Frontend target

Keep `components`, `landing`, and `lib` as established roots inside the active frontend. Group composition files under `landing`; do not duplicate shared UI or native setting models.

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
    ├── lib/                           [audit imports before regrouping]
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

Other landing modules and tests remain until their imports are inspected. Omission is not a deletion instruction. Keep exported component names, IPC names, setting payloads, animation behavior, and styling unchanged.

Examples: move `landing/__bladeball_combat.tsx` and its test to `landing/bladeball/__combat.tsx` and the adjacent test. Move `landing/__login.tsx` to `landing/auth/__login.tsx`. Keep shared controls in a genuinely shared owner instead of copying them into profile folders.

## Proposed Rust policy amendment

This proposal does not itself override `AGENTS.md`. Approve these Rust-specific changes before implementation:

- Use ordinary `snake_case` for Rust module/source names, conventional type capitalization, and `SCREAMING_SNAKE_CASE` for free constants/statics. Preserve external identifiers and serialized/wire names.
- Stop requiring new Rust `__` prefixes and `.services.rs` suffixes. Rename existing owners only when their migration is in scope; do not perform a global replacement.
- Let rustfmt determine Rust formatting rather than mandatory internal blank lines or manual equals-sign alignment. Keep frontend formatting separately scoped.
- Keep cohesive features together, but do not force unrelated concerns into one large file or split every helper into a new file. File-count targets are not an architecture policy.
- Prefer ordinary module declarations. Keep `#[path]` for justified compatibility, generated inputs, or private test scopes. Textual `include!` is not interchangeable with a module declaration.
- Keep visibility narrow. Do not repair structural mistakes with public internal fields or broad wildcard exports.
- Preserve Windows FFI safety invariants. Do not add a blanket unsafe-code prohibition to a native application that needs reviewed Win32 calls.
- Keep unit tests with their private owner. Use crate integration tests only for an appropriate public surface, not as a reason to expose internals.

## Migration sequence

### 0. Record baseline and reachability

Record the commit, complete tracked-file inventory, active targets, module declarations, `#[path]`, `include!`, conditional compilation, build scripts, asset references, and frontend entry points. Record current validation failures without labeling them passing results.

Create a per-file manifest with current path, proposed path, logical module, consumers, keep/move/archive-candidate status, and required validation. The table above is a starting plan, not a completed reachability analysis. Preserve files whose status is unresolved.

### 1. Reconcile policy and documentation

Approve the Rust-specific amendment and bring the source map into agreement with the actual baseline. Do not combine this with a mass reformat. Preserve authorization, security, release, storage-management, and rendering requirements.

### 2. Move one platform owner at a time

Start with exact-overlay source, shader, cache, and tests, then remaining overlay helpers, glass, and the Roblox adapter. Move input/world sources only after their current inclusion status is established. Maintain existing crate aliases when useful. No implementation changes or new module activation.

### 3. Group application and runtime files

Move window, home, bridge, and notification families. Group presentation, request, and metrics files without changing state ownership, worker count, synchronization, scheduling, or cancellation. Inspect `super` references and impl-fragment inclusion before every move.

### 4. Group settings and frontend

Preserve serialization keys, defaults, validation, application behavior, and legacy compatibility. Move frontend files together with their tests and update imports/configuration without changing exported symbols or behavior.

### 5. Resolve alternate sources and repository material

Classify game `.services.rs` alternatives against actual feature trees. Archive only files proven unused across supported targets. Reclassify plans, research, QA evidence, and generated outputs; update references before removing old destinations. Keep package-root relocation, dependency updates, crate extraction, and auth redesign separate.

## Verification

For each move inspect:

- Rust imports, `super`/`self` references, restricted visibility, module declarations, and crate aliases.
- `#[path]`, `include!`, `include_str!`, `include_bytes!`, shader paths, and embedded font paths.
- `OUT_DIR` generation, Tauri/Vite configuration, capability files, script working directories, and package commands.
- Source-inspection tests, architecture/security contract paths, test discovery, and unexpected changes in compiled modules.
- Workflow filters, CODEOWNERS, release tooling, documentation links, and case-sensitive paths.

Run from the repository root on the supported Windows toolchain after following the development-storage policy:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
bun run test
bun run typecheck
bun run build
```

Use matching feature/target configurations before and after. Do not blanket-enable all features, execute ignored live tests automatically, disable failing tests, weaken assertions, or expand visibility to make a move appear successful. Validate additional touched packages using their own manifests and target requirements.

Native resource loading, window behavior, renderer initialization, input behavior, and shutdown need appropriate Windows smoke checks when those owners migrate. Render/sampling/scheduling changes or smoothness claims require the repository's documented live cadence gate in an authorized environment. This documentation-only proposal does not require gameplay validation.

No checks were run for source changes because this change contains no source modifications. Historical receipts are not presented as current results.

## Non-goals

No changes to target identity checks, process-access semantics, online authorization leases, credentials, capture-affinity behavior, signing, release encryption, persisted settings, IPC names, game identifiers, thread timing, algorithms, or generated offsets. No performance improvement is claimed from directory changes. No automatic merge into `main`.

## Sources

Repository observations refer to the pinned snapshot above.

- [Repository policy](../AGENTS.md)
- [Native manifest](../src-tauri/Cargo.toml)
- [Command routing](../package.json)
- [Native entry and compatibility aliases](../src-tauri/src/lib.rs)
- [Platform declarations](../src-tauri/src/platform/mod.rs)
- [Target-specific process session](../src-tauri/src/platform/process_session.rs)
- [Generated-offset wrapper](../src-tauri/src/platform/offsets.rs)
- [Current game declarations](../src-tauri/src/games/mod.rs)
- [Blade Ball declarations](../src-tauri/src/games/bladeball/mod.rs)
- [Universal declarations](../src-tauri/src/games/universal/mod.rs)
- [Settings declarations](../src-tauri/src/settings/mod.rs)
- [Service declarations](../src-tauri/src/services/mod.rs)
- [Runtime owner](../src-tauri/src/runtime.rs)
- [Earlier source map](./__rust_structure.md)
- [Rust modules](https://doc.rust-lang.org/reference/items/modules.html)
- [Rust visibility](https://doc.rust-lang.org/reference/visibility-and-privacy.html)
- [Rust naming](https://rust-lang.github.io/api-guidelines/naming.html)
- [Cargo targets and tests](https://doc.rust-lang.org/cargo/reference/cargo-targets.html)
