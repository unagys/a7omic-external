# Existing Windows auth v3 contract

This is a transcription of the client implementation at commit `f5fb85fc2356742205a1b088a74f6fe2e7caed58`, not a new protocol proposal or evidence of deployed backend support. The release builder explicitly sets `A7MC_AUTH_BODY_VERSION=3`; `src-tauri/build/support.rs` rejects every other version for release builds. Unsigned Windows publication does not change this requirement.

The backend owner reported that deployed revision `7ac876` accepts only v1 init/start bodies. That is a release integration blocker until server support and joint acceptance are verified. Do not downgrade the client or sign client-supplied release identities without resolving them against trusted registry state.

## Authoritative implementation

All paths below exist at the pinned commit in `bimoraa/a7omic-external`:

- `crates/a7mc_client/src/protocol_body_requests.rs`: `init_request_v3`, `start_request_v3`, `refresh_request`.
- `crates/a7mc_client/src/protocol_body.rs`: `AuthIdentity`, `parse_init_response`, `parse_runtime_start_response_v3`, `parse_bootstrapper_start_response`, `parse_refresh_response_v2`, `parse_lease_v2`.
- `crates/a7mc_client/src/protocol_body_helpers.rs`: canonical JSON, base64url, UUID, decimal, token, and manifest validation.
- `crates/a7mc_client/src/protocol_body_validation.rs`: identity/time binding, `lease_v2_transcript`, `signed_lease_v2_hash`.
- `crates/a7mc_client/src/protocol.rs`, `protocol_verification.rs`, `auth_envelope.rs`, and `wire_crypto.rs`: existing outer frame, request hash, HMAC, signatures, and encrypted wire. `ak1` remains a compatibility alias for `wire_crypto` in `lib.rs` at this commit.
- `crates/a7mc_client/src/core_crypto.rs` and `session_crypto.rs`: runtime key wrapping and bootstrapper session-only wrapping.
- `src-tauri/src/security/auth_service/flow.rs`, `auth_release.rs`, and `auth_refresh.rs`: the production runtime selection and validation path.
- `bootstrapper/src/runtime.rs` and `bootstrapper/build.rs`: bootstrapper purpose and identity checks.
- `scripts/__reserve_a7mc_update.ps1`, `__build_a7mc_update.ps1`, and `__publish_a7mc_update.ps1`: trusted release reservation, compiled identity, and publication expectations.

## Encoding and outer authentication

The arrays below show field order. Symbolic names are placeholders, not JSON string values. Actual wire bodies are canonical compact JSON arrays without whitespace. Version literals are JSON numbers. Counters and timestamps are minimal unsigned 64-bit decimal strings. UUIDs are canonical lowercase RFC 4122 version 4. Build IDs use ASCII `[A-Za-z0-9._-]`, 1 through 128 characters. Versions must round-trip through canonical semantic-version parsing.

`b64u` means canonical URL-safe base64 without padding. All encoded bytes use `b64u` except the two P-256 SPKI request fields, which use canonical standard base64 with padding and encode 91-byte DER SPKIs. Hashes, the hardware ID, and secrets are 32 bytes; Ed25519 signatures are 64 bytes. The hardware label is `tpm-ek-sha256-v1`, while the assurance label remains `claimed`. The hardware-ID claim does not itself constitute remote TPM attestation.

Auth v3 changes body identity binding; the authenticated outer frame still uses version 1. The existing paths are `POST /api/v9/auth/init`, `POST /api/v9/auth/start/{session_id}`, and `POST /api/v9/heartbeat` on `ext.luaegis.net`. Preserve the existing encrypted envelope, HMAC derivation, low-S P-256 device proof for start/refresh, pinned Ed25519 server signatures, response request-hash binding, timestamp checks, and strict transport/header checks. The type-specific body version must not be substituted for the outer-frame version.

## Request bodies

Init has exactly 17 fields:

```text
[3,"a7mc-desktop","1",script_id,client_version,auth_build_id,
 b64u(auth_binding_hash),"tpm-ek-sha256-v1",b64u(hardware_id),
 "ecdsa-p256-sha256",base64(sign_spki),"ecdh-p256",base64(wrap_spki),
 "claimed",purpose,client_release_id,client_build_id]
```

Start has exactly 12 fields:

```text
[3,b64u(challenge),"tpm-ek-sha256-v1",b64u(hardware_id),
 base64(sign_spki),base64(wrap_spki),client_version,auth_build_id,
 b64u(auth_binding_hash),purpose,client_release_id,client_build_id]
```

`purpose` is exactly `runtime` or `bootstrapper`. The client does not transmit `auth_release_id` in these bodies. It is compiled into the client and must match the release UUID resolved by the server and returned by signed init and lease responses. The server must retain the complete validated identity and device binding in the pre-session, then compare start against that state.

Refresh still has exactly six fields and body version 1:

```text
[1,device_id,generation,b64u(prior_signed_lease_hash),client_version,auth_build_id]
```

The session already binds the purpose and both release identities. They cannot be replaced from refresh metadata. The frame sequence advances from start sequence 1 to refresh sequence 2 and onward. A transport retry must preserve the exact original sealed wire, nonce, timestamp, device signature, request hash, and sequence. A committed duplicate needs its original authenticated response; replay must not create another lease advance. The client's original monotonic send anchor remains authoritative for expiry.

## Response bodies

Init is unchanged in shape: exactly 14 fields and body version 1:

```text
[1,session_id,b64u(challenge),b64u(pre_session_secret),pre_session_expires_at_s,
 server_time_s,device_state,sign_thumbprint_or_empty,wrap_thumbprint_or_empty,
 "claimed",auth_release_id,auth_build_id,b64u(auth_binding_hash),min_client_version]
```

The pre-session lifetime must be positive and at most 30 seconds. `device_state="new"` requires two empty thumbprints. `"known"` requires both SHA-256 SPKI thumbprints and they must match this device's keys. The release UUID, build ID, binding hash, and minimum version are checked against the compiled identity.

Runtime start is exactly 16 fields and retains body version 1:

```text
[1,device_id,"claimed",generation,b64u(manifest_json),
 "p256-hkdf-sha256-aes256gcm-v1",b64u(server_sec1),b64u(wrap_salt),
 b64u(wrap_iv),b64u(wrapped_ciphertext),b64u(wrap_tag),b64u(lease_json),
 lease_kid,b64u(lease_signature),server_time_s,"30"]
```

The manifest is a separate canonical nine-field array:

```text
[1,auth_release_id,auth_build_id,"aes-256-gcm",b64u(core_nonce),
 b64u(core_tag),b64u(cipher_hash),b64u(plain_hash),min_client_version]
```

`server_sec1` is a 65-byte uncompressed P-256 point beginning with `0x04`. Salt is 32 bytes, IV and core nonce are 12 bytes, tags are 16 bytes, and runtime wrapped ciphertext is exactly 84 bytes. Its decrypted form is `A7W1 || session_secret[32] || release_dek[32] || generation[u64be] || sequence[u64be]`, with sequence 1. Existing HKDF/AAD context binds the session, device, runtime release, core identity, and authenticated start request hash. Use the exact `core_crypto.rs` transcripts. Core AES-GCM AAD remains empty, and both ciphertext and plaintext hashes must verify.

Bootstrapper start instead uses body version 2, still with 16 fields:

```text
[2,device_id,"claimed",generation,"bootstrapper",
 "p256-hkdf-sha256-aes256gcm-session-v1",b64u(server_sec1),b64u(wrap_salt),
 b64u(wrap_iv),b64u(wrapped_session_ciphertext),b64u(wrap_tag),b64u(lease_json),
 lease_kid,b64u(lease_signature),server_time_s,"30"]
```

It contains no runtime manifest or DEK. The 52-byte decrypted session payload is `A7S1 || session_secret[32] || generation[u64be] || sequence[u64be]`, with nonzero secret and sequence 1. Preserve the separate `A7MC-SESSION-WRAP-KDF-V1` and `A7MC-SESSION-WRAP-AAD-V1` transcripts in `session_crypto.rs`.

Refresh success retains eight fields and body version 1:

```text
[1,"ok",generation,b64u(lease_json),lease_kid,b64u(lease_signature),server_time_s,"30"]
```

For v3 sessions, both start variants and refresh carry lease version 2. Error bodies retain `[1,machine_code,retryable,retry_after_ms,server_time_s]`, where `retryable` is a JSON boolean. Existing status/code/retry classification remains mandatory.

## Signed lease version 2

Exactly 17 fields:

```text
[2,"ext.luaegis.net",session_id,device_id,generation,auth_release_id,
 auth_build_id,b64u(auth_binding_hash),plain_hash_or_empty,min_client_version,
 issued_at_s,not_before_s,expires_at_s,sequence,purpose,client_release_id,client_build_id]
```

For `runtime`, `plain_hash_or_empty` is the 32-byte plaintext hash encoded with `b64u`. For `bootstrapper`, it is exactly the empty string. Generation and sequence must be nonzero. The signed lifetime is at most 90 seconds, with `issued_at <= not_before < expires_at` and `not_before <= server_time < expires_at`.

Start requires sequence 1 and mutual binding between init, manifest where present, lease, device, purpose, both releases, and minimum version. Start server time must remain inside the signed pre-session window. Refresh preserves all identities, generation, purpose, hashes, and client build, increments the previous sequence exactly once, and rejects rolled-back server time. Runtime validation functions are in `protocol_body_validation.rs`; bootstrapper refresh validation is in `bootstrapper/src/runtime.rs`.

The Ed25519 lease signature covers a typed binary transcript, not the JSON bytes. Define `LP(x) = u32be(len(x)) || x`, then concatenate these fields in order:

```text
LP("A7MC-LEASE-V2"), LP(u16be(2)), LP("ext.luaegis.net"),
LP(session_uuid_bytes), LP(device_uuid_bytes), LP(u64be(generation)),
LP(auth_release_uuid_bytes), LP(auth_build_ascii), LP(auth_binding_hash_bytes),
LP(plain_hash_bytes_or_zero_length), LP(min_version_ascii),
LP(u64be(issued_at)), LP(u64be(not_before)), LP(u64be(expires_at)),
LP(u64be(sequence)), LP(purpose_ascii), LP(client_release_uuid_bytes),
LP(client_build_ascii)
```

`lease_kid = b64u(SHA256(server_Ed25519_SPKI))`. The prior signed lease hash is `SHA256(LP(exact_lease_JSON_bytes) || LP(lease_kid_ASCII) || LP(raw_signature_64_bytes))`. These are distinct from hashing the JSON alone or hashing the signature transcript. Do not normalize a received lease before calculating its prior hash.

## Trusted registry requirements

These are client-side requirements inferred from the existing reservation/build/validation code. This repository does not contain the deployed backend database schema, and these requirements are not a claim that corresponding rows currently exist.

1. A runtime auth release is a separately registered, active, supported, unexpired, non-revoked core release belonging to the exact dedicated script. Its build ID matches the core build ID, and its binding hash is the SHA-256 of the tracked encrypted core bytes. The trusted registry supplies the auth release UUID, core manifest, and minimum version.
2. A client app release has its own backend-reserved UUID, app build ID, source SHA, semantic version, publisher policy, and exact runtime-release association. The auth service must resolve the requested client release/build/purpose against that trusted association and eligibility before issuing or refreshing a lease. Echoing a client UUID into a server-signed lease is not proof of release authorization.
3. `__reserve_a7mc_update.ps1` sends an app reservation with purpose `app`, empty `runtime_auth_release_id_or_empty`, and the expected runtime build ID. The broker must resolve the runtime release server-side and return distinct `release_id`, `auth_release_id_or_empty`, and `deployment_reservation_id` values. The builder sets app/client UUID equality, runtime purpose, exact core binding hash, and the separately resolved runtime auth UUID.
4. Bootstrapper artifacts have distinct reserved client-release, auth-release, and deployment UUIDs. Their auth build ID equals the bootstrapper build ID. Their binding hash is `SHA256("A7MC-BOOTSTRAPPER-AUTH-BINDING-V1\0" || auth_uuid_bytes || u32be(build_ascii_length) || build_ascii || source_sha_20_bytes)`, encoded with `b64u`. The trusted registry must derive this from validated reservation/source inputs. It must never substitute a runtime core hash or grant a runtime DEK to a bootstrapper session.
5. The authenticated pre-session/session must preserve script, credential, stable hardware identifier, both device keys, generation, purpose, and both validated release identities. Revocation, expiry, unsupported/minimum-version state, ban, or freeze must remain authoritative at issuance and refresh. The client's `claimed` hardware assurance does not authorize relaxing existing device enrollment or credential policy.
6. New core staging and activation are separate from routine app reservation/publication. [The core ceremony](../operations/__a7mc_core_ceremony.md) explicitly requires an eligible active runtime release and currently documents the absence of an automated frozen core-promotion contract. Do not infer activation from a staging receipt.

## Available fixtures and remaining evidence

- `crates/a7mc_client/tests/fixtures/a7mc_lease_v2.json` is copied byte-for-byte from `bimoraa/lua-aegis` commit `9a30b7bd1ae377dc7c371166c3e4617e57040ef0`, path `lua-aegis/test/fixtures/a7mc_lease_v2.json`. It contains independently generated runtime/bootstrapper canonical lease bytes, typed transcripts, server signatures, and prior signed-lease hashes. Every signing identity in it is explicitly test-only. `crates/a7mc_client/tests/__auth_lease.rs` verifies those fixed bytes and signatures without signing replacements, checks integers above JavaScript's exact-number range through `u64::MAX`, and rejects altered purpose or client-release UUID. Run the `__auth_lease` integration test on Windows; this is lease interoperability evidence, not a complete init/start or native acceptance exchange.
- `crates/a7mc_client/tests/unit/protocol_body_tests.rs::tests::v3_request_bodies_bind_bootstrapper_purpose` checks exact v3 request shapes: 17-field bootstrapper init and 12-field runtime start. Its repeated-byte SPKIs are serialization fixtures, not valid enrolled device keys.
- `src-tauri/tests/unit/security/__auth_refresh_tests.rs` constructs canonical runtime lease-v2 bodies and signed responses using explicit test-only Ed25519 and P-256 keys. `dropped_committed_response_replays_exact_wire_and_advances_once` exercises both legacy and v3 runtime leases through the real refresh flow with an injected transport. Verify execution against the exact revision's Windows CI result; the presence of test source alone is not acceptance evidence.
- `core_crypto.rs` and `session_crypto.rs` contain wrapping layout tests. `protocol_tests.rs` and `auth_envelope.rs` contain frame/envelope tests. `protocol_body_tests.rs::tests::matches_the_mac_lease_v1_golden_vector` is specifically a v1 vector, not a v2 lease interoperability receipt.
- A complete independently generated v3 init/start/lease-v2 golden exchange is not established by those fixtures. Add cross-language positive and negative vectors and real TPM/unsigned-release acceptance before claiming interoperability.

Required joint acceptance includes both purposes, strict release/purpose mismatch rejection, init/start/two refreshes, byte-identical committed-response retry, expiry under network loss, stale session replacement, and terminal server denial. No live credentials or production private keys belong in fixtures or logs.
