# Repository structure migration

## Shared telemetry and retained player source, 2026-10-05

Live metrics and performance diagnostics share `apps/frontend/src/lib/__runtime_performance.ts`: one native event subscription and one initial request while mounted, with one bounded browser/fallback request in flight. The last consumer releases the transport. Universal diagnostics reuse its types but retain their session-generation fence and session-specific requests. The unused Universal patch sender was removed; writes and coalescing remain owned by the settings store.

The undeclared flat player service and its unregistered tests moved to `archive/native_legacy/services/players_services.rs` and `archive/native_legacy/services/tests/players_tests.rs`. All content is retained; only the archived test hook follows its new owner. The live service remains `apps/desktop/src/services/players/`. No player sampler or runtime pipeline was enabled, merged, or removed by this archival move.

## Backend ownership, 2026-10-04

The backend source and private test trees use ordinary lowercase file and folder names without a leading `__`. Frontend conventions, generated offset symbols, serialized identifiers, and external APIs are unchanged.

Shared native input belongs to `apps/desktop/src/services/input/`. Profiles import requests, receipts, and `InputSink` from this service instead of importing another game's implementation. The service has no production dependency on `games`.

- `mod.rs` defines the input interface and ownership map. `dispatch.rs` owns WindowsInput dispatch, with press, release, spam, and native event code beside it.
- `worker.rs` owns the bounded input mailbox, cancellation epochs, and guarded dispatch. Game profiles provide their frame reader through the service interface.
- `output/` retains the existing general-purpose output worker and its ownership model. The migration does not merge its release state with the other input implementation.
- `tests/unit/services/input/` mirrors both implementations and retains private test access.
- `games/<profile>/` owns gameplay decisions. `runtime/` owns attachment, control, scheduling, and presentation. `platform/` owns process, Roblox, Windows, and rendering adapters. `services/` owns reusable application operations, while `shared/` owns reusable primitives.

The inactive control request and metrics type sources that collided with active filenames are preserved under `archive/native_legacy/runtime/`. Their bytes are retained and they are excluded from active build inputs. Other retained alternative owners remain unwired.

The legacy `commands.services.rs`, `web_bridge.services.rs`, and `windows.services.rs` application owners are now preserved byte-for-byte under `archive/native_legacy/app/`. Current library and unit dependency records exclude them, active module declarations register their split replacements, and source/tool reference checks found only style-list entries. The active bridge test hook stays in `app/bridge/dispatch.rs`. Archive sources are not build inputs. The reviewed relocation and hashes are retained in `work/full_optimization_20261004_01a10130/legacy_app_archive.json`.

Module declarations, test and fixture paths, the canonical style owner list, contract tests, and source disposition records follow the new paths. Textual includes retain their original scope. The per-file manifests, original hashes, review patches, and native validation logs are retained in `work/structure_20261004_01a10130/`.

Spam batch construction uses a fixed eight-event buffer and submits only its initialized prefix. Burst limits, device order, authorization, partial-send recovery, and release timing retain their previous behavior. The source-extracted allocation probe compares buffer construction with mock input pairs. It is not attached-client, gameplay, latency, or FPS evidence.

## Root organization, 2026-10-03

The root now retains application/package entry points, environment and tool configuration, repository policies, and directories with explicit owners. `contracts/` remains a shared test-fixture owner. `apps/internal_tauri/` is a separate backend scaffold alongside the existing desktop and frontend packages.

- Agent reference guides moved to `.agent/reference/`, indexed by `.agent/README.md`. Root `AGENTS.md` and `README-FOR-AGENTS.md` remain the policy/context entry points.
- The nine Violence District packets previously under `logic/` moved to `docs/research/violence_district/`, with ordinary feature filenames and relative links preserving their original targets and fragments.
- Root slider QA and frontend settings QA moved to `docs/qa/slider_design.md` and `docs/qa/settings_design.md`. Frontend capture paths still identify `apps/frontend/qa/`.
- The two release Markdown guides moved from `scripts/` to `docs/operations/`. Their workflow path filters, CODEOWNERS entries, and maintained document references follow the new paths. Executable scripts retain their existing paths.
- The retained HTML visualization moved to `outputs/visualizations/`, which remains ignored and machine-local under the existing `outputs` sync exclusion.
- Two empty root placeholders and two malformed capture receipts moved intact to `work/root_structure_20261003/residue/`. The now-empty `logic/` and `visualizations/` directories were removed. No retained file content was deleted.

The [documentation index](../README.md) describes document ownership. Workspace Explorer exclusions hide dependencies, generated output, local metadata, and scratch work without relocating them. Exclusions name package output paths instead of hiding every directory named `target` or `build`, so source/build support and private test owners remain visible. Existing format-on-save settings are preserved.

The reviewed per-file relocation map, original hashes, dirty-worktree snapshot, and verification receipt are retained in `work/root_structure_20261003/`. This organization does not change application source, manifests, runtime behavior, or native cadence. The dated native and frontend results below belong to the earlier migration.

## Earlier source migration

Current layout (2026-09-28): the active application lives in `apps/desktop/` and `apps/frontend/`. Maintained documentation is grouped under `docs/architecture/`, `docs/guides/`, `docs/operations/`, `docs/plans/`, `docs/qa/`, `docs/research/`, and `docs/assets/`. The 2026-09-27 inventory and validation notes below describe the earlier owner migration and are historical receipts, not validation of this top-level relocation.

Date: 2026-09-27. Baseline: `966226fb8a9287e79ff3697f1f478f0107786766` on `codex/bladeball`, including existing working-tree edits.

The migration implements the attached repository structure proposal using the current checkout. The proposal reviewed a different commit. Existing feature changes and the newer policy that places private Rust tests under `tests/unit/` are preserved.

## Physical ownership

- Platform: common overlay code, exact/world renderer sources and shaders, glass, Roblox session/offsets, process memory, input sources, and streamproof.
- Application: commands, windows, notifications, home, bridge, state, and radar sources.
- Runtime: folder entry, presentation, metrics, requests, control, run, and trace owners.
- Settings: application schemas/validation and Universal apply/types/legacy sources.
- Frontend: auth, Blade Ball, settings, explorer, previews, notifications, and scripting pages. Components, libraries, exported symbols, and IPC names retain their existing interfaces.

The source relocation initially moves 168 files, including private test owners. Tests remain outside production source. `work/repository_structure_20260927/manifest.json` records source/destination paths, hashes, direct module consumers, and verification requirements. `tracked_before.txt` retains the complete tracked-file inventory. `relocation.patch` records the initial location edits.

The physical move does not force a logical module hierarchy change. Compatibility `#[path]` declarations retain sibling ancestry, restricted visibility, and existing aliases such as `crate::sdk`, `crate::process`, `crate::offsets`, and `crate::platform::process_session`. Impl fragments and generated `OUT_DIR` inclusion retain their original scopes.

## Deliberate retention

Game implementations, security, dependencies, package/library names, root entry points, offset generation inputs, release assets, icons, local WGPU directories, archives, and unrelated files are retained. Alternative `.services.rs` sources and physically present undeclared helpers are not enabled, merged, or deleted. A missing direct module declaration is not sufficient evidence of non-use across every target.

Documentation categories and existing plans are inventoried as retained material, with proposed categories recorded for reviewed future moves. External research links and historical receipts keep their current locations. No empty implementation directories or placeholder modules are introduced solely to imitate the proposal tree.

The concurrently owned Assist page remains at `landing/__bladeball_assist.tsx`, alongside its test. The relocated Combat page imports it from that location. The ping reader remains at `runtime/session/__ping.rs`.

## Validation

- Frontend typecheck passes before and after relocation.
- Full frontend suite: 537 tests discovered before and after, 536 pass and one fails in both runs. The failure is `Blade Ball settings writes Auto Parry and Auto Curve through the native top-level schema`. Assertions were not disabled or weakened.
- Static Rust inventory: all 682 discovered module edges retain their mapped owner, logical module name, and target. No test attribute count decreases, missing moved file, remaining old source path, changed shader, or missing literal include is reported.
- Cargo metadata preserves the library, application, integration test targets, feature definition, and existing target directory.
- `cargo fmt -- --check` fails before and after because of existing formatting differences. The final parser run reports no module-resolution error. This is parser evidence, not a native typecheck.
- Serena reports a `children_complete` diagnostic in the Roblox adapter. The baseline has no declaration connecting the existing children helper to that adapter, and this relocation adds no such declaration. Native compilation is required to establish the full diagnostic set. The helper is not newly enabled to hide the diagnostic.

Native `cargo check`, clippy, Cargo tests, frontend production build, and Windows smoke checks remain pending. D: had 8.29 GiB free at baseline and 13.29 GiB at the final measurement, still below the development floor. The D: increase occurred outside this task's cleanup and is not attributed to it. The existing development application and its generated target are active and are retained. Old inactive proc-macro DLL copies on C: were removed through a recorded allowlist. No runtime or smoothness claim is made.

See `work/repository_structure_20260927/verification.json`, the before/after test reports, formatting logs, and storage inventory for current evidence. Historical 2026-09-08 receipts are not validation of this migration.
