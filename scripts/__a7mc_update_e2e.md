# A7MC update E2E

Run the complete credential-free release rehearsal from the Fatomic repository root:

```powershell
bun run release:e2e
```

The command writes `work/a7mc_update_e2e/report.json`. A passing report still has `production_ready: false` on purpose: the rehearsal uses synthetic public identities and never reserves, uploads, publishes, deploys, migrates, or contacts production services.

The full rehearsal covers:

- root and V2 frontend typecheck, tests, and production builds;
- shared Rust update verification, bootstrapper tests, Clippy, and the main-app health pipe contract;
- Luaegis typecheck plus the backend/update gateway contract tests;
- a fail-closed bootstrapper release build with missing configuration;
- a real optimized bootstrapper build using non-secret synthetic public identities;
- the exact production payload checker and upload manifest generator;
- negative fixtures for source markers, extra debug files, plaintext WASM, and non-main workflow provenance;
- the 10 MiB bootstrapper hard limit and final artifact hashes.

For a fast contract-only check:

```powershell
pwsh -NoLogo -NoProfile -File scripts/__test_a7mc_update_e2e.ps1
```

## Release handoff

1. Run `bun run release:e2e` and require a passing report.
2. Commit only the intended release changes and push the protected `main` branch.
3. Let `.github/workflows/a7mc_update_release.yml` qualify the exact push range, reserve immutable identities through GitHub OIDC, build without credentials, validate the exact payload, upload through Luaegis, and start owner canary.
4. Stop if the workflow reports `CORE_RELEASE_REQUIRED`; complete the separate core ceremony before retrying a routine app release.
5. Promote only through the backend canary gates. Do not reuse a local synthetic E2E artifact.

Real GitHub OIDC exchange, private R2 streaming, database migration execution, production signing keys, and clean-machine TPM/DPAPI behavior remain live-environment gates. The local rehearsal cannot safely impersonate those systems.
