# A7MC production runbook

This runbook is the release boundary for the Windows external client. No step may be replaced by a fixture, a debug build, or a key from a Lua loader project.

## Required backend state

Before a Windows production build:

1. Apply the reviewed Lua Aegis migration ledger through migration 147 after a verified database backup and snapshot manifest.
2. Run the external runtime separately from the legacy Lua runtime with PostgreSQL and Redis available. Redis failure must remain fail closed.
3. Provision `ext.luaegis.net` with trusted TLS, HSTS, no redirect, no CORS, no cache, exact host routing, and only the three existing POST paths.
4. Create one dedicated A7MC project containing exactly one dedicated A7MC script. The Discord `/whitelist` command binds new users to `project.scripts[0]`; mixing Lua and A7MC scripts in this project can issue the wrong credential.
5. Provision current and next Ed25519 server signing identities. Private keys remain only in the external runtime secret store. Their public SPKI-derived KIDs must match the active and staged database rows.
6. Provision the dedicated A7MC root KEK and the fixed server-side importer at `/opt/lua-aegis-ext/bin/a7mc-import-release`. Its production interface is exactly `--commit --frame-fd 0` on a non-TTY descriptor. It accepts one binary frame and then EOF: ASCII `A7I1`, a big-endian 32-bit manifest length from 1 through 16384, the exact UTF-8 manifest bytes, a big-endian 32-bit encrypted-core length from 1 through 1048576, the exact ciphertext bytes, and the raw 32-byte DEK. No trailing bytes are allowed. The importer must reject duplicate manifest, core, or public identity values in arguments or environment variables; verify the canonical manifest, empty AES-GCM AAD, ciphertext size/hash, tag, plaintext hash, exact zero-import/three-function/no-memory-export WASM surface, and both locked bind/authorize/clear vectors; enforce the dedicated allowlisted script and one-script project rule again under database locks; register the sealed release transactionally; zero plaintext and DEK buffers; and return only the locked JSON receipt. A separate `--check --manifest <absolute-path> --core <absolute-path>` mode may inspect public inputs but must never read a DEK. The DEK must never enter standard output, a command argument, environment variable, clipboard, chat, log, database plaintext column, or repository file.
7. Put the reviewed backend SSH host public key in a dedicated `known_hosts` file that contains no unrelated hosts. Run `pwsh -File scripts/__import_a7mc_release.ps1 -BuildId <build-id> -ScriptId <script-uuid> -ImportTarget <operator@host> -KnownHostsPath <dedicated-known-hosts-file>`. All A7MC release tooling requires PowerShell 7.4 or newer. This launcher uses only the Microsoft-signed and timestamped `System32\OpenSSH\ssh.exe`, disables ambient SSH config, DNS host-key trust, global host files, forwarding, and automatic host-key updates, and trusts only the supplied file. It first builds the verifier with the exact pinned Rust toolchain before opening the DPAPI key. The local verifier receives only the raw DEK on standard input. The remote importer receives exactly one A7I1 frame on standard input and only `--commit --frame-fd 0` as importer arguments; manifest, core, public identities, and DEK are not duplicated into remote arguments or environment variables. `cargo` and the PowerShell pipeline never receive the DEK. Run `pwsh -File scripts/__test_a7mc_import_frame.ps1` before import, preserve the returned local backend receipt, and verify the backend row is staged before activation.

## Build and provenance

1. Choose a never-before-used BuildId.
2. Pack once with `scripts/__pack_a7mc_core.ps1 -BuildId <build-id> -ScriptId <dedicated-script-uuid>`. The generated public manifest must use the backend-owned `a7mc-release/1` schema and bind the exact dedicated script. Reusing a BuildId is intentionally rejected.
3. Review and commit every release input, including the versioned encrypted core bundle. Create the signed tag `a7mc/<build-id>` on that commit and pass the approved full GPG or OpenSSH `SHA256:` signer fingerprint to the release build. Build only from that exact clean tag; a merely valid signature from an unapproved key is rejected.
4. Run `scripts/__check_a7mc_production.ps1` with the dedicated script UUID, current and next server SPKIs, and trusted Windows code-signing certificate.
5. Run `scripts/__build_a7mc_release.ps1` with the same identities and an HTTPS timestamp service. The build bypasses command shims, requires the real Bun binary to have a valid trusted Authenticode signature and timestamp, uses only the exact pinned x64 Rust toolchain directory, and records the tool hashes in signed provenance. It temporarily moves the developer `node_modules` aside, installs every frontend dependency from the frozen lock into a clean directory with scripts disabled, builds from a unique Cargo target, then restores the original developer dependencies even when a gate fails. A stale `.a7mc-node-modules-*` recovery directory is a hard stop, never an input to a release.
6. Keep the complete `artifacts/a7mc/<BuildId>` directory. It contains the exact signed app, signed installer, encrypted core, manifest, DPAPI-protected release DEK, dependency locks and inventories, provenance JSON, detached CMS signature, and RFC 3161 timestamp response. The DPAPI copy is recovery material for the same Windows user profile, not portable escrow.
7. Re-run `scripts/__verify_a7mc_archive.ps1` with the trusted signer thumbprint before any install or rollback. It verifies the CMS chain, trusted timestamp, server pins, every archived hash, both Authenticode signatures, and the exact flat archive inventory.
8. Keep the separate backend deployment receipt containing the backend release ID, script UUID, BuildId, manifest hash, current and next server KIDs, activation time, and operator audit ID. Do not modify the signed build provenance.
9. Before deleting the build profile, escrow the release DEK to an offline recovery public key through an approved secret-management workflow. Never store a plaintext or password-only encrypted DEK backup.

Production publication may use only an installer present in the immutable artifact archive and covered by its provenance signature.

## Test credential

Issue the test credential only after the dedicated project and release are staged:

1. In the Lua Aegis Discord panel, verify the selected project is the dedicated A7MC project and it contains only the dedicated script.
2. Run `/whitelist user:<test account> expire_day:1 user_note:a7mc production e2e`.
3. Retrieve the generated 32-character key through the existing private panel flow. Never copy it into source, logs, command arguments, environment variables, screenshots, or chat.
4. Enter it only into the installed signed client login UI on the clean test machine.

## Clean-machine acceptance

Use a disposable supported Windows x64 machine with a real TPM and no development toolchain:

1. Verify the NSIS installer and installed executable Authenticode signer and timestamp.
2. Verify the installed encrypted core hash matches the signed provenance and manifest.
3. Confirm the client creates two persistent, non-exportable P-256 keys in Microsoft Platform Crypto Provider.
4. Complete init, start, and at least two refreshes against `ext.luaegis.net`.
5. Confirm the signed lease, device ID, release ID, BuildId, core hashes, generation, and sequence remain consistent.
6. Restart the client and prove a fresh online init is required.
7. Suspend past lease expiry and prove privileged runtime state is cleared before use resumes.
8. Cut the network and prove the gate survives only until the current signed lease expires, then clears the session, core, and privileged dispatch.
9. Exercise freeze, ban, expiry, device revoke, release revoke, outdated client, wrong KID, replay, sequence conflict, ciphertext/tag/hash tamper, and server unavailability. Every terminal result must stop immediately; retryable failures may continue only inside the existing lease.
10. Confirm redirects, alternate hosts, query credentials, proxy fallback, browser CORS, and offline grace are absent.
11. Uninstall and confirm no plaintext core, license, release DEK, session secret, or response wire remains on disk.

Store only redacted status codes, request IDs, timestamps, KIDs, public IDs, hashes, and pass/fail evidence. Never store credentials or private key material.

## Canary and rollback

1. Activate the release for one owner-controlled device first.
2. Observe init/start/refresh error rates, Redis and database latency, replay counters, lease expiry behavior, and external-runtime resource use for at least 30 minutes.
3. Expand only after the canary and the agreed load gate pass.
4. Keep the previous signed installer, immutable encrypted core, manifest, provenance, backend receipt, and public pins available for rollback.
5. Rollback means stopping new issuance for the bad release, revoking its active sessions, reactivating the previous server release row, restoring its compatible minimum client version, and redistributing only its archived signed installer. Never reuse a revoked BuildId or DEK.
6. If the current signing key is compromised, revoke it, activate the already-pinned next key, revoke affected sessions, and require the minimum client build that contains the next key. Old binaries without the replacement pin remain intentionally unusable.

## Go or no-go

Production is a go only when the production preflight returns `ready: true`, the immutable signed artifact archive exists, the backend deployment receipt is complete, clean-machine acceptance passes, and rollback has been rehearsed. Any missing item is a no-go.
