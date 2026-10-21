# Avatar asset download

`avatar_assets` downloads original asset content through the authenticated Roblox Open Cloud Asset Delivery API. It does not attach to Roblox, install an avatar, apply effects, or change an account.

The input is a completeness manifest containing `user_id`, a 64-digit `profile_sha256`, and a nonempty `missing` array with unique numeric `id` entries. Existing additional fields are preserved in the source file and ignored by the downloader. The receipt hashes the complete input file; it does not independently verify that the supplied IDs belong to the named user's current outfit.

Use an explicitly supplied API key with the `legacy-asset:manage` scope. Store it in a UTF-8 file outside the repository; the file must contain only the key and optional trailing line endings. Do not put the secret itself in command-line arguments, source, logs, or chat. The tool does not discover credentials or read browser sessions.

```powershell
cargo run --locked --manifest-path apps/desktop/Cargo.toml --example avatar_assets -- ABS_MANIFEST_JSON ABS_API_KEY_FILE ABS_NEW_OUTPUT_DIRECTORY
```

All three paths must be absolute. The output directory must be absent, and its parent must exist. The tool exclusively creates asset files and `receipt.json`, preserving existing paths rather than overwriting them. It stops at the first failure and retains any downloaded files with an incomplete receipt. It performs no automatic retry or cache cleanup.

The API key is attached only to the Open Cloud request. A separate credential-free client downloads the returned HTTPS `rbxcdn.com` location. Redirects, partial-content responses, error envelopes, unsupported origins, empty content, and oversized decoded bodies are rejected. API JSON is limited to 64 KiB, each decoded asset to 8 MiB, and the collection to 128 MiB. API-key memory is marked sensitive for HTTP diagnostics; the source key bytes are zeroized after parsing. Temporary signed CDN URLs are not written to the receipt.

The receipt records each downloaded file's ID, size, SHA-256 and CDN hostname. `requested_assets_downloaded` means the requested response bodies were saved; it does not establish their model/mesh/image validity, dependency completeness, or rendering fidelity. Further format and dependency validation is required. `local_character_installed` and `full_avatar_verified` remain false.

Focused checks:

```powershell
cargo test --locked --manifest-path apps/desktop/Cargo.toml --example avatar_assets -- --test-threads=1
```

Tests use local HTTP fixtures and fake credentials. Live asset availability, permissions, full-character installation, restoration and cadence require separate verification.

Contract: [Roblox Assets reference](https://create.roblox.com/docs/cloud/reference/features/assets.md).
