# A7MC core ceremony boundaries

The routine updater workflow never opens a DEK, repacks a core, registers an auth release, or activates one. It accepts only a tracked encrypted core whose exact build ID resolves server-side to one already active, supported, unexpired, non-revoked runtime release for the same script.

## 1. Prepare

Run `__prepare_a7mc_core_release.ps1` on the dedicated maintainer Windows profile from a clean checkout. This phase runs the existing packer and creates only the immutable encrypted candidate plus its DPAPI-protected DEK. It has no GitHub OIDC token and makes no backend call.

## 2. Verify

Run `__verify_a7mc_core_candidate.ps1`. It rebuilds the verifier with the pinned Rust toolchain, opens the DPAPI key only in the current maintainer profile, sends the raw DEK only through the verifier's standard input, verifies the ciphertext and plaintext contract, clears key material, and emits only public hashes.

Review the candidate, commit the exact `core.bin` and `release_manifest.json`, and create the approved signed tag `a7mc/<build-id>`. Never commit the DPAPI key or a backend receipt.

## 3. Publish as staged

Run `__publish_a7mc_core_candidate.ps1` from the clean signed-tag checkout. It verifies the approved tag signer and inspects only the exact tracked `core.bin` and `release_manifest.json` allowlist, public metadata, and ciphertext hash. It cannot open a DPAPI record, accept a DEK, run the plaintext verifier, or invoke the legacy importer.

Publication is intentionally blocked with `CORE_PUBLISH_CONTRACT_REQUIRED`. The only existing importer opens the DPAPI key and sends it beside the ciphertext, which would collapse the verify and publish trust domains. Luaegis needs a reviewed staged-runtime publication contract with an independently authorized key-ingest path before this phase may call a backend. Do not route this through the updater deployment endpoints.

## 4. Promote

Promotion is intentionally blocked by `__promote_a7mc_core_release.ps1`. The repository has no frozen, independently authenticated core-activation endpoint and no signed promotion-receipt schema. Do not reuse `/api/internal/a7mc/update/promote`; that endpoint controls updater deployment cohorts, not runtime auth releases.

Before core promotion can be automated, Luaegis must expose a reviewed core-only contract that binds the staged release UUID, script UUID, build ID, ciphertext hash, previous active runtime release, operator identity, approval identity, monotonic activation sequence, activation time, and a signed public receipt. It must atomically activate exactly that staged row, retain the previous row for rollback, reject ambiguous or revoked state, and never accept or return a plaintext DEK. Until then, a candidate remains staged and routine app publication fails closed because it cannot resolve an eligible runtime release.

## Legacy entrypoint

Do not use `__build_a7mc_release.ps1` for a new Fatomic app release. It mixes core staging, app packaging, and provenance in one trust domain and still supplies auth body v2. Production build support requires explicit purpose-bound v3, so that path stops before producing a valid new app release. The updater workflow does not invoke it.
