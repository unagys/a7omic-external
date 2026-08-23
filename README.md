# Fatomic

Fatomic is a Windows x64 control panel for an authorized Roblox test target. Fishstrap may launch the target; attachment is based on the `RobloxPlayerBeta.exe` process, an HWND owned by the same PID, and the expected client build. The launcher folder is not part of the trust decision.

## Architecture

- Tauri 2 hosts the React/TypeScript menu.
- A separate transparent, click-through native window renders the overlay with WGPU and egui.
- The Rust runtime owns process discovery, documented Win32 memory APIs, player caching, ESP rendering, window tracking, cancellation, and shutdown joins.
- ESP frame data stays in Rust and is never sent through WebView IPC.
- Overlay and menu visibility are armed only while the Roblox target owns the foreground; switching to another application hides both windows and disables the Insert hotkey until Roblox is focused again.
- The control panel is locked behind the A7MC external auth client. Settings and feature commands are unavailable until a signed online lease is active.

The legacy `External` C++/ImGui project remains only as a parity reference. It is not referenced by Cargo, Tauri, Vite, or the production build.

Feature code is grouped by responsibility:

```text
src/landing/features/
  misc/
  visuals/

src-tauri/src/
  auth_services/
  external_services/
    ball_services.rs
    esp_services.rs
  settings/
    apply.rs
    combat_apply.rs
    patches.rs
    types.rs
    universal_apply.rs
    universal_types.rs
    validate.rs
  runtime/
    ball_events.rs
    control.rs
    gates.rs
    keys.rs
    requests.rs
    run.rs
    window.rs
  recorder/
    analysis.rs
    death.rs
    engine.rs
    types.rs
  features/
    session.rs
    resolve.rs
    ball/
      tests/
        connection.rs
        motion.rs
        target.rs
      connection.rs
      heartbeat.rs
      motion_detector.rs
      target_detector.rs
      types.rs
    auto_parry/
      engine/
        dispatch.rs
        evaluate.rs
        intent.rs
        pass.rs
        random.rs
        tick.rs
      tests/
        external2_input.rs
        external2_state.rs
        generation.rs
        safety.rs
        timing.rs
        trajectory.rs
      engine.rs
      input.rs
      latency.rs
      physics.rs
      reader.rs
      rules.rs
      source_logic.rs
      timing.rs
      types.rs
    combat/
      tests/
      engine.rs
      input.rs
      rules.rs
      trigger.rs
      types.rs
    esp/
    fastflags/
      engine.rs
      helpers.rs
      types.rs
    player_cache/
    player_mods/
      engine.rs
      math.rs
      types.rs
    universal/
      camera.rs
      engine.rs
      esp.rs
      esp_shapes.rs
      target.rs
  shared/
    ball_pos_heartbeat.rs
```

The retired aimbot, animation, and local-modification sources are preserved under `archive/legacy_features`. That directory is outside both active source roots and is not included in production builds.

Shared React controls remain in `src/components`. `auth_services` is a thin access facade; auth protocol and cryptographic implementation stay in their domain modules. `external_services::ball_services` owns the typed input facade and orchestrates the ball heartbeat, detectors, and connection without owning their domain logic. `external_services::esp_services` only routes cache and frame operations to the selected profile. Combat arbitration and trajectory prediction remain under `features`; the final combat sample feeds `features/ball` at the active combat polling cadence. Target edges are forwarded to Tauri as `app://ball-target-changed`, `app://ball-target-trigger`, and `app://ball-target-lost`. Continuous ball, velocity, direction, and trajectory signals remain native Rust subscriptions by default so the WebView is not flooded. Cross-domain Rust primitives such as math, render frames, timers, and the slower UI ball-position heartbeat live under `src-tauri/src/shared`. Process access, offsets, SDK types, runtime scheduling, and overlay rendering remain directly under `src-tauri/src`.

## Offsets

The build uses the vendored [`bimoraa/a7omic` offset snapshot](https://github.com/bimoraa/a7omic/blob/main/__offsets.json) at `src-tauri/offsets/__offsets.json`. `build.rs` validates the required keys and generates only the Rust constants used by Fatomic. The application performs no runtime network request.

Refresh the snapshot manually after reviewing the upstream Roblox build version:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/__sync_offsets.ps1
cargo check --manifest-path src-tauri/Cargo.toml
```

## Requirements

- Windows 10 2004 or newer, or Windows 11, x64
- Rust stable MSVC and Visual Studio Build Tools
- WebView2
- Bun

## Verification

```powershell
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
bun run test
bun run typecheck
bun run build
cargo build --manifest-path src-tauri/Cargo.toml --lib
```

The ignored live attach test is read-only and requires exactly one authorized target:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml attaches_live_target_and_resolves_offsets -- --ignored
```

## External authentication

The Windows client uses only `POST https://ext.luaegis.net/api/v9/auth/init`, the existing versioned start path, and `POST /api/v9/heartbeat`. It does not fall back to another Lua Aegis host, follow redirects, use query-string credentials, or provide an offline grace period.

AK1 remains the outer wire encoding. Canonical request and response frames add direction-separated HMAC keys, pinned Ed25519 server signatures, strict sequence and nonce checks, a device proof from a non-exportable TPM P-256 signing key, and a separate TPM P-256 wrapping key. A signed lease lasts at most 90 seconds and is refreshed every 30 seconds. Input, process-memory writes, application state, settings, configs, and recorder state fail closed when the lease expires.

The sensitive authorization core is bundled as AES-256-GCM ciphertext. A successful device-bound start response wraps its release DEK and session secret. The client verifies the ciphertext hash before decryption, verifies the plaintext hash after decryption, derives a domain-separated core-binding key from the session secret and signed release identity, loads the WebAssembly core without imports, verifies exact key-dependent binding and authorization receipts, and clears its bound secret state when the session runtime is dropped. The raw transport secret is never passed into the core, and the plaintext remains only in process memory. The release DEK is generated and stored outside the repository under Windows DPAPI protection:

```powershell
pwsh -File scripts/__pack_a7mc_core.ps1 `
  -BuildId <build-id> `
  -ScriptId <dedicated-script-uuid>
```

After the fixed backend importer is provisioned, stage the exact release without exposing the raw DEK to a PowerShell pipeline:

```powershell
pwsh -File scripts/__import_a7mc_release.ps1 `
  -BuildId <build-id> `
  -ScriptId <dedicated-script-uuid> `
  -ImportTarget <operator@ext-origin>
```

Production builds require the matching staged backend receipt, a clean commit with a verified signed `a7mc/<build-id>` tag, current and next server signing pins, a trusted Windows code-signing certificate, and an HTTPS RFC 3161 timestamp service. The release script builds NSIS and rejects any output whose Authenticode signer, timestamp, or immutable archive cannot be verified:

```powershell
pwsh -File scripts/__build_a7mc_release.ps1 `
  -ScriptId <dedicated-script-uuid> `
  -BuildId <build-id> `
  -CurrentServerSpkiB64 <unpadded-base64url-spki> `
  -NextServerSpkiB64 <unpadded-base64url-spki> `
  -ReleaseTagSignerFingerprint <approved-gpg-or-ssh-fingerprint> `
  -CertificateThumbprint <code-signing-certificate-thumbprint> `
  -TimestampUrl <https-timestamp-url>
```

Recheck an archived release before installation or rollback:

```powershell
pwsh -File scripts/__verify_a7mc_archive.ps1 `
  -ArchivePath artifacts/a7mc/<build-id> `
  -CertificateThumbprint <code-signing-certificate-thumbprint>
```

An unconfigured release build is intentionally rejected. Fixture identities and the public golden-vector signing key are also forbidden in release builds.

Run the secret-safe production preflight before issuing a test key or building the installer. It checks the encrypted artifact, local DPAPI release key, dedicated script identity, server signing pin, trusted Windows signing identity, TPM keys, clean worktree, and the live `ext.luaegis.net` TLS boundary. It never accepts or prints a license:

```powershell
pwsh -File scripts/__check_a7mc_production.ps1 `
  -BuildId <build-id> `
  -ScriptId <dedicated-script-uuid> `
  -CurrentServerSpkiB64 <unpadded-base64url-spki> `
  -NextServerSpkiB64 <unpadded-base64url-spki> `
  -CertificateThumbprint <code-signing-certificate-thumbprint>
```

The Discord `/whitelist` command binds a generated key to the first script in its selected project. The A7MC production project must therefore contain only the dedicated A7MC script before a test key is issued. A key from a Lua loader project is not a valid external-client E2E credential.

The complete backend-registration, clean-machine E2E, canary, key-rotation, and rollback sequence is locked in [`docs/__a7mc_production_runbook.md`](docs/__a7mc_production_runbook.md). A signed installer is not production-ready until every go/no-go item in that runbook has evidence.

## Stream proof

Stream proof is enabled by default. The menu and overlay use `WDA_EXCLUDEFROMCAPTURE`, and the Settings toggle updates the native window affinity instead of keeping a UI-only value. The runtime verifies the value returned by `GetWindowDisplayAffinity` for each window and keeps that window hidden while protection is requested but not confirmed.

This is best-effort protection for supported public Windows capture APIs. It is not a universal recording or capture guarantee. See [Microsoft's SetWindowDisplayAffinity documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) and the local [capture matrix](STREAMPROOF_TEST_MATRIX.md).
