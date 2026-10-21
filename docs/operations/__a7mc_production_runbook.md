# A7MC production runbook

This runbook is the release boundary for the Windows external client. No step may be replaced by a fixture, a debug build, or a key from a Lua loader project.

Windows releases intentionally use `AuthenticodePolicy=free`. The app and bootstrapper are unsigned. A trusted Authenticode certificate or timestamp service is not required. Server Ed25519 signatures, signed update manifests, HMAC, TPM device keys, request binding, integrity hashes, and lease expiry remain mandatory.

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

1. Read `MEMORY_MANAGEMENT.md`, verify output ownership, and keep at least 30 GiB free on the system and output volumes plus operation headroom before building or running native tests.
2. Use the existing tracked encrypted core whose runtime release is active and eligible on the backend. Creating a new core is a separate operation governed by [the core ceremony](__a7mc_core_ceremony.md). Its `scripts/__pack_a7mc_core.ps1 -BuildId <build-id> -ScriptId <dedicated-script-uuid>` output must use the backend-owned `a7mc-release/1` manifest schema and bind the exact dedicated script. Routine app publication must not open a DEK or register a runtime auth release.
3. Use `.github/workflows/a7mc_update_release.yml` and its protected-main qualification, reservation, build, payload check, and publication stages. New app release identities come from this workflow. Never invent release UUIDs or reuse a build ID.
4. `scripts/__build_a7mc_update.ps1 -AuthenticodePolicy free` is the active build entrypoint. Supply its required reserved release identities, runtime auth release, source SHA, server pins, update-root pins, and payload directory. It compiles purpose-bound auth v3 and clears Authenticode signing configuration in free mode. Do not pass a Windows certificate or timestamp URL.
5. Run `scripts/__test_a7mc_publisher.ps1` and the relevant Rust and frontend checks. Run `scripts/__check_a7mc_update_payload.ps1 -AuthenticodePolicy free` with the exact workflow identities. The executable status must be `NotSigned`, the publisher SPKI must be empty, and the exact payload hashes and inventory must pass. A broken signature is not an unsigned artifact.
6. Preserve the generated build submission, payload-check result, backend deployment receipt, and cryptographically verified update manifest with the immutable payload. Label the Windows binaries **unsigned**. Do not report Authenticode or timestamp validation as passed.
7. `scripts/__check_a7mc_production.ps1 -AuthenticodePolicy free -ReadOnly` provides diagnostics without compiling, opening a DPAPI release DEK, or creating TPM device keys. Skipped checks remain false and `ready` remains false. Its legacy core-staging receipt is not proof that an active runtime release is eligible for an app update. The active workflow and backend resolve that independently.
8. Without `-ReadOnly`, the legacy core preflight can build the packer and execute native TPM tests. Use it only within the separately authorized core ceremony after storage and process checks. Its default publisher policy is unsigned. `trusted_publisher` remains an explicit compatibility mode requiring a valid certificate.

`scripts/__build_a7mc_release.ps1` and `scripts/__verify_a7mc_archive.ps1` belong to the legacy signed CMS/NSIS archive flow. The builder still supplies auth v2, which the current production build rejects. Do not use or weaken that historical verifier to publish a new unsigned app. The active v3 updater flow already supports unsigned Windows binaries while retaining signed manifests and exact payload hashes.

## Test credential

Issue the test credential only after the dedicated project and release are staged:

1. In the Lua Aegis Discord panel, verify the selected project is the dedicated A7MC project and it contains only the dedicated script.
2. Run `/whitelist user:<test account> expire_day:1 user_note:a7mc production e2e`.
3. Retrieve the generated 32-character key through the existing private panel flow. Never copy it into source, logs, command arguments, environment variables, screenshots, or chat.
4. Enter it only into the installed release client login UI on the clean test machine.

## Clean-machine acceptance

Use a disposable supported Windows x64 machine with a real TPM and no development toolchain:

1. Verify that the delivered bootstrapper and app are unsigned and their exact hashes match the authenticated release manifest and payload evidence.
2. Verify the installed encrypted core hash matches the authenticated release manifest.
3. Confirm the client creates two persistent, non-exportable P-256 keys in Microsoft Platform Crypto Provider.
4. Complete init, start, and at least two refreshes against `ext.luaegis.net`.
5. Confirm the signed lease, device ID, release ID, BuildId, core hashes, generation, and sequence remain consistent.
6. Drop a committed refresh response and prove the retry has byte-identical encrypted wire and request hash, advances the lease once, and retains the first request's monotonic deadline anchor. Restart the client and prove a fresh online init is required.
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
4. Keep the previous verified unsigned payload, immutable encrypted core, authenticated manifest, provenance, backend receipt, and public pins available for rollback.
5. Rollback means stopping new issuance for the bad release, revoking its active sessions, reactivating the previous server release row, restoring its compatible minimum client version, and redistributing only its previously verified payload. Never reuse a revoked BuildId or DEK.
6. If the current signing key is compromised, revoke it, activate the already-pinned next key, revoke affected sessions, and require the minimum client build that contains the next key. Old binaries without the replacement pin remain intentionally unusable.

## Go or no-go

Production is a go only when the active workflow qualification and unsigned payload checks pass, the authenticated immutable release manifest and backend deployment receipt are complete, clean-machine acceptance passes on those exact binaries, and rollback has been rehearsed. Source changes, unit tests, read-only preflight, and configured unsigned policy do not establish installed or live acceptance. A missing Windows Authenticode certificate is not a blocker for this release policy.
