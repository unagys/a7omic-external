# Blade Ball sword asset pilot

The Rust owner is `apps/desktop/src/games/bladeball/skin_changer.rs`. It adapts selected sword resources to the shared Rust `AssetReplacement` transport used by Universal avatar changes. It does not start another proxy or expose the sword dropdown.

## Current scope

`SkinPack::load(root, manifest, source_sword, sword)` checks the exact selected pair, local filenames, path ancestry, bounded stored bytes, stored SHA-256, bounded gzip decoding, and decoded bytes/SHA-256. `replacements()` returns immutable payloads for the shared transport without starting a listener. Loading and replacement preparation belong on a worker; neither is a presentation-path getter.

The example manifest is `docs/assets/bladeball/prince_asset_pilot.json`. Its asset root is the retained `work/bladeball_cache_substitution/roblox_sword_complete_20260924_internal/asset_blobs` directory. Both original `.bin` files are gzip containers:

| Asset | Stored bytes | Served bytes | Served SHA-256 |
| --- | ---: | ---: | --- |
| Prince blade mesh `14911535488` | 39,214 | 100,101 | `ef081b88f86f178f430e1098c066417b4b3b52efac987b356357d2c5ff2ff65a` |
| Prince blade texture `14911535565` | 85,692 | 85,644 | `0828b2dc5cff5aeb1c72d2d76d71bbc029e03572287b3dbf382db8d8df0db91e` |

The mesh decodes to Roblox v4.01 and the texture to PNG. The example replaces historical Base Sword mesh `15295911948` and texture `443853675`. These historical asset IDs are not a fresh observation of the current equipped sword. Verify the donor's current asset requests before a live trial.

This is resource replacement only. A successful blade mesh/texture substitution cannot construct Prince Blade's full part hierarchy, mounts, animation, particles, or sounds. It also affects matching asset requests within the routed client; it has no account-specific visual boundary within that client. Local presentation and second-client isolation must be observed separately.

## Rust tests

Serialize Cargo with the shared proxy owner before running these from the repository root:

```powershell
cargo test --locked --manifest-path apps/desktop/Cargo.toml --lib games::bladeball::skin_changer::tests -- --test-threads=1
cargo test --locked --manifest-path apps/desktop/Cargo.toml --lib games::bladeball::skin_changer::tests::captured_prince_payloads_match_the_rust_transport -- --ignored --exact --test-threads=1
```

Ordinary tests use generated fixtures and require no Roblox process or network. The explicitly ignored capture test requires retained local exports and verifies that the actual decoded Prince assets are accepted by the real shared Rust constructor. Neither test is renderer acceptance.

On 2026-10-12 the compiled Rust test host ran all 10 ordinary cases successfully, then the real-capture case passed when explicitly selected with `--ignored --exact`. The shared proxy owner also ran seven transport tests successfully, including real loopback CONNECT/TLS, exact served bytes, and cancellation. Both Blade Ball Rust owners passed the canonical no-write style check.

The initial Cargo-built test host exited with `STATUS_ENTRYPOINT_NOT_FOUND` before test execution. The proxy owner diagnosed the missing Common Controls v6 manifest and implemented a persistent build fix. Following that fix, ordinary `cargo test --lib --locked` independently passed the ten adapter tests, and the explicitly selected retained-payload test passed. These are standard Cargo results, not only executions of a manually repaired binary.

The packed-model decoder under `skin_changer/model.rs` is a separate data reader. It preserves explicit booleans, typed transforms, effect curves, reference strings, and absent properties without creating game objects. See `docs/research/bladeball_sword_effects.md` for the verified legacy boolean regression, capture boundaries, and remaining full-model gate.

## Native acceptance still required

Resolve the exact current executable, process lifetime, account, place/universe, and current offsets. Configure only the intended Player session. Keep auto parry off and manually equip the donor. Require the shared proxy's served-body receipt to match the decoded payload hash, then verify the rendered result and the original appearance from an independent client. Existing memory readback, batch HTTP 200, stored-file hashes, and route-registration receipts do not close this gate.

No client restart, certificate installation, cache reset, target memory mutation, or live proxy trial is part of the non-starting adapter validation. Coordinate these separately with the shared proxy owner and current client owner. Keep the dropdown hidden until the required native model result is demonstrated.
