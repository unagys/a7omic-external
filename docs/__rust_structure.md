# Rust Source Map

**Updated:** 2026-09-08  
**Scope:** active first-party Rust source in `src-tauri/src`.

## Where to start

Use the smallest owning module for the behavior you are changing:

```text
src-tauri/src/
  app/                         Tauri commands, windows, and WebView bridges
  games/
    game_runtime.services.rs   shared profile interface
    registry.rs                profile selection
    universal.rs               thin Universal entry
    universal/
      runtime.services.rs      Universal profile runtime
      engine.rs                engine interface
      combat.services.rs       combat, control, dispatch, and combat math
      targeting.services.rs    selection, projection, and visibility
      scene.services.rs        exact geometry and asset loading
      session.services.rs      freecam and session tools
      visuals.services.rs      shared player visuals
      world_depth.services.rs  depth sampling worker
      engine.tests.rs          engine integration tests
    bladeball.rs               thin Blade Ball extension entry
    bladeball/
      ability_esp.services.rs  complete Ability ESP owner
      auto_parry.services.rs   complete Auto Parry owner
    violence_district.rs       Violence District profile entry
    violence_district/
      profile.services.rs      profile orchestration and GameRuntime implementation
      actions/                 six feature owners
      combat/                  seven feature owners
      observation/             chase, external, and gate owners
      players/                 player owner plus Mouse Free
      runtime/                 one profile runtime owner
      visuals/                 effects, player ESP, radar, and runtime owners
      world/                   one world owner
  runtime/                     attach, sampling, presentation, and input runtime
  services/                    cross-domain application modules
  settings/                    persisted settings and apply paths
  platform/                    Windows, process, and renderer adapters
  security/                    identity and authorization gates
  diagnostics/                 metrics and verification
  shared/                      cross-domain primitives
```

Physical owner files do not change logical Rust paths. Universal and Blade Ball use explicit `#[path]` declarations. Violence District includes feature-owner files at the profile root, so existing sibling module paths remain intact.

## Consolidation result

| Inventory | Initial | Current | Change |
|---|---:|---:|---:|
| `src-tauri/src` Rust files | 570 | 287 | -283 |
| current game-domain phase | 235 | 43 | -192 |
| Violence District, including entry | 135 | 26 | -109 |
| Blade Ball, including entry | 23 | 3 | -20 |
| Universal, including entry | 70 | 10 | -60 |
| cross-domain services | 31 | 11 | -20 |

Violence District now has 24 complete feature-owner files plus `players/mouse_free.rs`. The separate 26-line `violence_district.rs` file is the profile entry and readable ownership map. Tests stay inside the feature that owns their private seams, so they no longer flood the file explorer.

Blade Ball has one complete file for Ability ESP and one for Auto Parry. Universal has one file for each engine concern: combat, targeting, scene, session, visuals, world depth, runtime, and integration tests. The consolidation preserves the existing logical module interfaces while removing physical navigation hops.

## Ownership rules

- Put cross-game behavior behind `games/game_runtime.services.rs`, `services`, or `shared`; do not duplicate it in profiles.
- Put one game's mechanics below that game's profile folder.
- Use `.services.rs` for a complete game feature owner. Keep tests beside the private seam inside that owner.
- Keep entry files short and use them to show the domain map.
- Keep free constants and statics lowercase with the repository `__snake_case` convention. Generic `const N` parameters are type parameters and retain their conventional spelling.
- Keep presentation at display cadence. File consolidation does not justify changing sampling, worker, render, or input timing.

## Verification

The final integrated source has these receipts:

- `cargo check --manifest-path src-tauri/Cargo.toml --all-targets --no-default-features --locked --offline`: passed.
- complete Rust module graph parsed through `rustfmt --emit stdout src-tauri/src/lib.rs`: passed.
- structure ownership contract: passed after updating the expected consolidated dispatch owner.
- security contracts: 4 passed.
- full library run after profile consolidation: 1,253 passed, 5 failed, and 22 ignored. The same four pre-existing Violence District behavior fixtures/issues still fail, plus the existing architecture line-limit inventory outside the new game owners. No test was loosened to make the restructure green.
- after folding the final shared game-runtime and ESP test shards into their owners, the all-target check passed again and all 11 moved focused tests passed.
- structural preservation: every transformed source input, its SHA-256 manifest, and the module embedding map are retained under `work/rust_structure/game_owners/`. Concurrently owned `players/mouse_free.rs` was excluded from the transform. The all-target build and full library test discovery confirm that the logical module paths and private test seams still compile.
- no uppercase first-party free `const` or `static` declarations were found under `src-tauri/src`.

The main A7OMIC window remains configured with `skipTaskbar: true`. The rebuilt development app was previously verified with Win32 window enumeration and taskbar UI Automation: the main, overlay, and notification windows existed while both taskbars contained zero A7OMIC/A7MC buttons.

## Performance boundary

This refactor improves source locality and navigation. It does not by itself make generated machine code faster. The earlier focused 480 Hz native receipt remained below the repository cadence gate because present p95 exceeded the frame budget and dropped frames increased while compilation was active. Runtime performance requires a new controlled attached-session comparison after concurrent renderer work settles.

## References

1. Rust Reference, [Modules](https://doc.rust-lang.org/stable/reference/items/modules.html)
2. Rust Reference, [Paths](https://doc.rust-lang.org/reference/paths.html)
3. Rust Reference, [Visibility and privacy](https://doc.rust-lang.org/nightly/reference/visibility-and-privacy.html)
4. Rust Reference, [Constant items](https://doc.rust-lang.org/nightly/reference/items/constant-items.html)
5. Rust Performance Book, [Profiling](https://nnethercote.github.io/perf-book/profiling.html)
6. Rust Performance Book, [Benchmarking](https://nnethercote.github.io/perf-book/benchmarking.html)

## Retained artifacts

`work/rust_structure/` and `work/game_structure/` contain the scoped before snapshots, maps, patches, parser receipts, Cargo logs, and test logs. No target cleanup, cache cleanup, process stop, reset, or restore was performed.
