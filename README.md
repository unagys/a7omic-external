# A7OMIC

A7OMIC is a Windows x64 control panel for an authorized Roblox test target. Fishstrap may launch the target; attachment is based on the `RobloxPlayerBeta.exe` process, an HWND owned by the same PID, and the expected client build. The launcher folder is not part of the trust decision.

## Architecture

- Tauri 2 hosts the React/TypeScript menu.
- A separate transparent, click-through native window renders the overlay with WGPU and egui.
- The Rust runtime owns process discovery, documented Win32 memory APIs, player caching, ESP rendering, window tracking, cancellation, and shutdown joins.
- ESP frame data stays in Rust and is never sent through WebView IPC.
- Overlay and menu visibility are armed only while the Roblox target owns the foreground; switching to another application hides both windows and disables the Insert hotkey until Roblox is focused again.
- The control panel is locked behind the A7MC external auth client. Settings and feature commands are unavailable until a signed online lease is active.

The legacy C++/ImGui project is archived at `archive/external_cpp`. It remains a parity reference and is not referenced by Cargo, Tauri, Vite, or the production build.

Feature code is grouped by ownership:

```text
apps/frontend/src/                  only active React/TypeScript control panel
  components/                    reusable UI
  landing/                       page composition
  lib/                           shared data, types, and helpers

apps/desktop/src/                   native application
  app/                           Tauri commands and window ownership
  games/
    universal/                   shared combat, targeting, and rendering
    violence_district/           Violence District mechanics and presentation
    bladeball/                   Auto Parry and Ability ESP extensions
    registry.rs                  profile discovery and selection seam
    runtime.rs                   shared profile runtime seam
  runtime/session/               attach, sampling, overlay, and input runtime
  settings/                      persisted settings and apply paths
  services/                      cross-domain application services
  platform/                      Windows and process adapters
  security/                      target identity and authorization gates
  diagnostics/                   metrics and verification
  shared/                        cross-domain primitives

crates/a7mc_client/              external authentication client
contracts/                      shared serialization fixtures
bootstrapper/                    installer and launcher
apps/internal_tauri/             separate internal backend scaffold
tools/a7mc_pack/                 release packer
scripts/                         development and release automation

docs/                            maintained documentation
archive/game_profiles_v1/        retired Blade Ball and Violence District V1 snapshots
archive/legacy_features/         retired feature implementations
archive/external_cpp/            retired C++/ImGui parity reference
```

Documentation starts at [docs/README.md](docs/README.md). Agent handoff and retained reference guides live under [.agent/](.agent/README.md). Root files are limited to project entry points, package/toolchain configuration, environment files, and repository policies. Feature research and QA reports belong under `docs/`; exports belong under `outputs/`; temporary work belongs under `work/`.

The workspace Explorer hides dependencies, build output, analysis caches, and scratch files using [.vscode/settings.json](.vscode/settings.json). Those directories remain on disk. Source directories such as `apps/desktop/build` and the private Rust tests under `games/universal/engine/target` remain visible.

The active profiles are Universal and Violence District. Blade Ball Auto Parry and Ability ESP extend Universal; Ability ESP uses the same V2 player snapshot, projection, and presentation path. Start with the [Rust source map](docs/architecture/__rust_structure.md) to find a feature's owning module.

The only active frontend is `apps/frontend`. UI V1 is preserved under `archive/ui_v1`; retired Blade Ball and Violence District V1 implementations are preserved under `archive/game_profiles_v1`. Archived directories are excluded from development and release builds and cannot be imported by active modules. `games/runtime.rs` and `games/registry.rs` remain the stable seams used by the shared runtime.
## Offsets

The build uses the vendored [`bimoraa/a7omic` offset snapshot](https://github.com/bimoraa/a7omic/blob/main/__offsets.json) at `apps/desktop/offsets/__offsets.json`. `build.rs` validates the required keys and generates only the Rust constants used by A7OMIC. The application performs no runtime network request.

Refresh the snapshot manually after reviewing the upstream Roblox build version:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/__sync_offsets.ps1
cargo check --manifest-path apps/desktop/Cargo.toml
```

## Requirements

- Windows 10 2004 or newer, or Windows 11, x64
- Rust stable MSVC and Visual Studio Build Tools
- WebView2
- Bun

## Verification

```powershell
cargo fmt --check --manifest-path apps/desktop/Cargo.toml
cargo clippy --manifest-path apps/desktop/Cargo.toml -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml
bun run test
bun run typecheck
bun run build
cargo build --manifest-path apps/desktop/Cargo.toml --lib
```

The ignored live attach test is read-only and requires exactly one authorized target:

```powershell
cargo test --manifest-path apps/desktop/Cargo.toml attaches_live_target_and_resolves_offsets -- --ignored
```

## External authentication

The Windows client uses only `POST https://ext.luaegis.net/api/v9/auth/init`, the existing versioned start path, and `POST /api/v9/heartbeat`. It does not fall back to another Lua Aegis host, follow redirects, use query-string credentials, or provide an offline grace period.

AK1 remains the outer wire encoding. Canonical request and response frames add direction-separated HMAC keys, pinned Ed25519 server signatures, strict sequence and nonce checks, a device proof from a non-exportable TPM P-256 signing key, and a separate TPM P-256 wrapping key. A signed lease lasts at most 90 seconds and is refreshed every 30 seconds. Input, process-memory writes, application state, settings, and configs fail closed when the lease expires.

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

The complete backend-registration, clean-machine E2E, canary, key-rotation, and rollback sequence is locked in [production runbook](docs/operations/__a7mc_production_runbook.md). A signed installer is not production-ready until every go/no-go item in that runbook has evidence.

## Stream proof

Stream proof is enabled by default. The menu and overlay use `WDA_EXCLUDEFROMCAPTURE`, and the Settings toggle updates the native window affinity instead of keeping a UI-only value. The runtime verifies the value returned by `GetWindowDisplayAffinity` for each window and keeps that window hidden while protection is requested but not confirmed.

This is best-effort protection for supported public Windows capture APIs. It is not a universal recording or capture guarantee. See [Microsoft's SetWindowDisplayAffinity documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) and the local [capture matrix](docs/qa/streamproof_test_matrix.md).
