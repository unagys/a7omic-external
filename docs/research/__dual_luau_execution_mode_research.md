# Dual Luau execution mode research

## Scope

This note evaluates a user-selectable `LuaVM (External)` mode and `True Internal` mode for the owner-controlled `RobloxPlayerBeta.exe` test game described in `README-FOR-AGENTS.md`. It does not assume the official Roblox client or services, and it does not cover remote injection or bypassing a third-party anti-cheat.

The anti-cheat script is user-owned and fetched or delivered through `HttpRequest`. It is not the archived script in this repository. This note treats HTTP as the script delivery and telemetry transport, while keeping the script runtime, native process-integrity sensor, and server-side verifier as separate trust boundaries.

## Verdict

The two-mode product is feasible, but `True Internal` cannot be implemented from this checkout alone yet.

- The active Fatomic code is an external Windows control process. Its maintained runtime note explicitly says it does not inject a DLL or execute Luau (`docs/architecture/universal_external_2_runtime.md:263`).
- The active Rust package contains no Lua or Luau runtime dependency. `wasmi` in `src-tauri/Cargo.toml` and `src-tauri/src/security/core_runtime.rs` is a WebAssembly authorization core, not a Lua VM.
- The maintained source outside `archive/` does not contain the C/C++ target source or a CMake/Visual Studio project that produces `RobloxPlayerBeta.exe`. A true in-process runtime needs a target-owned static link or a plugin interface loaded by that target.

The correct first implementation boundary is therefore:

1. add a common execution-mode contract and an external Luau worker to Fatomic;
2. add a target-owned internal host to the game source/build;
3. connect both through the same versioned, capability-scoped script API;
4. bind the selected mode and capabilities into the existing signed authorization lease.

## Precise mode definitions

`LuaVM` and `external/internal` describe different axes. `LuaVM` names the execution engine. `External` and `internal` name the process boundary. `True Internal` is a project label, not a term defined by Luau. The definitions below are acceptance criteria for this product.

| Mode | Where the Luau VM exists | How a script reaches game state | Honest label |
| --- | --- | --- | --- |
| `LuaVM (External)` | In a separate Fatomic-owned worker process. The target process has no `lua_State` for that script. | Versioned IPC/RPC to a narrow game bridge, or an explicitly supported external adapter. | Separate-process Luau runtime |
| `True Internal` | A `lua_State` is created and owned inside `RobloxPlayerBeta.exe`, either by statically linked code or a module loaded by the game's own plugin/loader path. | Direct calls into target-owned host interfaces, while respecting engine thread affinity and lifecycle. | In-process Luau runtime |

There is a second distinction inside `True Internal`:

- **Internal embedded VM:** the target hosts a new, isolated Luau VM created for Fatomic scripts. This is genuinely in-process, but it is not the game's pre-existing VM or scheduler.
- **Native VM integration:** scripts execute in a VM and scheduling environment the game already owns. This requires an existing target VM plus stable source-level integration points.

The current checkout does not establish that the target already has a Lua/Luau VM. Until the game source is available, the implementable internal design is an embedded VM specification, not a claim of native scheduler integration.

Luau's official C API defines `lua_newstate`/`luaL_newstate` as creating a VM instance and `lua_close` as destroying that VM and all of its Luau execution threads. It also states that Luau threads are VM execution states, not parallel OS threads. Those facts provide a concrete lifecycle boundary for both modes: [Luau C API, Virtual Machine State and Threads](https://luau.org/api/#virtual-machine-state).

On Windows, a loaded DLL is mapped into the virtual address space of the process that loaded it, and its exported functions run in the calling thread's process context. That is sufficient for an in-process module to count as internal, provided the owner-controlled game loads it through an intended integration path: [Microsoft Learn, About Dynamic-Link Libraries](https://learn.microsoft.com/en-us/windows/win32/dlls/about-dynamic-link-libraries#dlls-and-memory-management).

Matching function names, proxying game objects, using process-memory reads/writes, or running a standalone VM beside the game does not satisfy the internal definition. Those designs may expose similar script APIs, but execution still occurs outside the target process.

## Recommended architecture

```text
                         A7MC auth / policy service
                                  |
                    signed, short-lived mode lease
                                  |
                              Fatomic UI
                                  |
                         execution controller
                         /                  \
              external mode              internal mode
          luau_worker.exe              game-owned bridge
          owns lua_State                inside target process
                 |                             |
       authenticated named pipe      owns lua_State + host API
                 |                             |
           target game bridge --------------- game systems
```

The UI is only the control plane. It requests a mode and displays the backend-confirmed state. It must not be the authority for either the actual mode or the granted capabilities.

### Shared contract

Both backends should implement one small versioned contract:

```text
prepare(mode, lease, target_identity) -> runtime_generation
start(source_or_signed_bytecode, script_manifest) -> script_id
cancel(script_id)
drain(deadline)
shutdown(runtime_generation)
capabilities() -> api_version + granted_capabilities
health() -> actual_mode + generation + target_instance
```

The public script API should be capability-based rather than a promise that every external and internal primitive is identical. An API function is exposed only when both the selected backend and the server-issued lease grant it. Unsupported functions should be absent or return a stable `unsupported_in_mode` error; they must not silently use another execution path.

### External runtime

Use a dedicated `luau_worker.exe` rather than embedding untrusted scripts in the Tauri process. This confines a VM crash, runaway allocation, or forced worker restart to the worker and keeps the UI/control process available. The worker owns the Luau compiler/VM, script scheduler, per-script environments, quotas, and cancellation.

Use a local named pipe for worker-to-game commands. Windows named pipes are securable objects; Microsoft recommends setting an explicit security descriptor, and documents using a logon SID in the DACL to prevent access from remote users or another terminal-services session: [Microsoft Learn, Named Pipe Security and Access Rights](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights). The pipe should additionally authenticate the runtime generation and target instance at the application layer, because an ACL identifies an OS principal, not the intended Fatomic session.

### Internal runtime

Prefer statically linking the Luau host into the owner-controlled game. If independent servicing is required, use a signed plugin DLL loaded by the game's own loader and an explicit exported `initialize`/`shutdown` ABI.

Do not perform meaningful initialization, IPC, thread joins, or VM teardown in `DllMain`. Microsoft warns that DLL entry points run under the loader lock and recommends a separate initialization function for anything beyond simple initialization: [Microsoft Learn, DllMain entry point](https://learn.microsoft.com/en-us/windows/win32/dlls/dllmain#remarks).

The game must own the internal runtime's scheduling hook. Fatomic may submit scripts and control commands, but the target chooses the engine thread and frame phase on which host calls execute. A generic DLL cannot infer those thread-affinity rules safely.

## Mode selection and lifecycle

Use an explicit state machine:

```text
stopped
  -> authorizing(requested_mode)
  -> starting(mode, generation)
  -> ready(mode, generation)
  -> draining(generation)
  -> stopped
```

A mode switch should be a stop-and-start operation, not a live Boolean flip:

1. reject new script starts;
2. interrupt/cancel running scripts and wait only to a bounded deadline;
3. revoke the old generation so delayed callbacks and IPC messages fail;
4. unregister host callbacks and release script-owned game handles;
5. call `lua_close` for that runtime;
6. close the old pipe or internal control channel;
7. obtain a new mode-bound lease and generation;
8. start the selected backend and complete a fresh target handshake;
9. update the UI only after the backend reports `ready` for the expected mode and generation.

No script coroutine, closure, userdata, or global environment should be migrated across modes. Persist source, user settings, and an explicitly serializable data store only, then compile and start a new script instance.

Never run both backends against the same target instance. Never silently fall back from internal to external after a failed internal start. Both behaviors make the UI mode label and anti-cheat telemetry unreliable.

Luau exposes a VM interrupt callback for terminating runaway scripts, but its sandbox guide notes that memory limits are not automatic and a long-running host C function can still delay interruption. Both backends therefore need a custom allocator budget, instruction/time deadline, and bounded host calls: [Luau sandbox guide, Interrupts](https://luau.org/sandbox/#interrupts).

## Luau sandbox and host API requirements

Luau is designed for embedding, but its official documentation says a fully sandboxed environment still requires cooperation from the embedder. It recommends immutable shared libraries/metatables, separate globals per script thread, pointer encoding, an interrupt callback, and memory tracking: [Luau C API, Sandboxing](https://luau.org/api/#sandboxing).

Minimum rules for both modes:

- call `luaL_sandbox` for built-ins and `luaL_sandboxthread` for each script environment;
- expose only typed host functions from an allowlisted API registry;
- give each script an independent environment and quota account;
- cap source size, bytecode size, stack growth, memory, result size, concurrent requests, and wall-clock execution;
- make every host call cancellation-aware and validate every argument again at the host boundary;
- do not expose raw native pointers, arbitrary DLL loading, unrestricted filesystem access, raw process handles, or auth/device keys;
- pin Luau to a reviewed tag/commit rather than floating on `master`; official releases are published by the Luau project at [luau-lang/luau releases](https://github.com/luau-lang/luau/releases).

Luau warns that the VM assumes bytecode came from the Luau compiler and recommends protecting bytecode against modification in transit. Accept source and compile it in a trusted component, or accept only bytecode covered by the release/script manifest signature: [Luau sandbox guide, Library](https://luau.org/sandbox/#library).

### Script delivery and script-visible `HttpRequest`

The user-owned anti-cheat package is delivered through `HttpRequest`. If the same HTTP function is also exposed to arbitrary scripts, that script-visible path must be a brokered capability rather than direct access to Fatomic's auth client.

- keep license values, session secrets, device signatures, mode leases, and anti-cheat endpoints out of script-visible headers and responses;
- allowlist schemes, methods, destinations, ports, headers, body sizes, response sizes, and timeouts;
- disable redirects or revalidate every redirect target;
- block loopback, link-local, private-network, metadata-service, file, and non-HTTP schemes unless a specific test explicitly requires one;
- apply per-script and per-session rate limits and cancellation;
- return a redacted response shape instead of the underlying HTTP client object.

OWASP describes user-controlled outbound requests as an SSRF boundary, recommends allowlisting identified trusted destinations when possible, and calls out redirect handling, private/loopback targets, and URL parsing as security-sensitive: [OWASP Server-Side Request Forgery Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html).

## What HTTP-based auth or anti-cheat can and cannot prove

HTTPS is the required transport, but transport security is not client integrity. OWASP states that HTTPS protects credentials in transit and authenticates the service; it separately requires authorization at every non-public endpoint: [OWASP REST Security Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html#https).

A client-supplied field such as `mode: "internal"`, `module_hash: "known-good"`, or `anti_cheat_ok: true` is only a claim. OWASP requires server-side validation even for a value selected from a fixed UI list because client-side controls can be bypassed: [OWASP Input Validation Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html#client-side-vs-server-side-validation).

Signing a request proves possession or use of a key, not that all client code is trustworthy. RFC 9449 explicitly says DPoP is not client authentication and that its security is no longer guaranteed when an adversary can execute code in the client context. Even a non-exportable key can be used by malicious code as an online signing oracle: [RFC 9449 sections 2 and 11.4](https://www.rfc-editor.org/rfc/rfc9449.html#section-11.4).

Remote attestation is a separate trust construction. RFC 9334 says integrity claims normally should not be self-asserted; they should be collected by an attesting environment that is difficult for the target environment to modify, then appraised against reference values by a verifier. It also requires freshness and binding evidence to the intended target environment: [RFC 9334 sections 3.2 and 8.1](https://www.rfc-editor.org/rfc/rfc9334.html#section-8.1).

Accordingly:

- server-side game outcomes and policy enforcement must remain authoritative;
- client telemetry is useful for detection, correlation, and revocation, but is not standalone proof that a client is clean;
- a mode lease authorizes a mode; it does not remotely prove where the VM is executing;
- stronger device assurance requires a real attestation flow, not only a hash or Boolean reported over HTTP.

## Publicly documented Roblox Hyperion logic

### Evidence boundary

Roblox does not publish Hyperion's complete implementation, detector list, thresholds, telemetry schema, or current privilege architecture. This section therefore separates Roblox-confirmed behavior from defensive design inference. It does not rely on exploit-vendor claims, reverse-engineering posts, or bypass material.

The most important naming distinction is:

- **Hyperion** is publicly described by Roblox as an anti-tamper system deployed on Windows.
- **Roblox anti-cheat as a whole** also includes modified-client checks, abnormal-behavior models, bot and alt-account work, creator tooling, and server authority.

Roblox explicitly calls Hyperion an anti-tamper solution intended to prevent obvious cases such as executors, while warning creators that it is not a complete defense and that server-side logic and telemetry remain necessary: [Roblox Developer Forum, Hyperion is anti-tamper rather than a magic bullet](https://devforum.roblox.com/t/exploit-prevention-update/2663101/1334). Roblox's 2025 platform update separately lists Hyperion anti-tamper on Windows, AI-based abnormal-activity detection, creator tooling, bot/alt detection, and server authority as different initiatives: [Roblox Developer Forum, Preventing Account Farming and Exploits](https://devforum.roblox.com/t/preventing-account-farming-and-exploits/3360580).

### Roblox-confirmed client-side signals and outcomes

| Publicly documented behavior | What it establishes | What it does not establish |
| --- | --- | --- |
| Hyperion treats an unauthorized process opening the client as `Badware`. Roblox specifically discusses read/write handles, unsigned software requesting `PROCESS_ALL_ACCESS`, and actual writes triggering additional integrity checks. | Process-handle access level, caller trust/signature, and subsequent process integrity are real Hyperion signal families. | The exact handle-monitoring mechanism, scan cadence, or full integrity algorithm. |
| Roblox defines modified clients as altered application binaries or official binaries modified by external tools at runtime, and says it uses multiple layers of automated checks. | On-disk build integrity and runtime modification are enforcement inputs. | That every external tool or separate VM is detected merely because it exists. |
| Public anti-cheat messages include badware, modified version, process suspension, boot-integrity compromise, blocked image, virtual-machine, and third-party software interaction categories. | The product has distinct prevention and diagnostics paths for several environment and tamper conditions. | The private detector behind each message or whether one detector maps one-to-one to one message. |
| Roblox says Badware alone is too ambiguous for a ban, generally preferring a client crash. It correlates multiple factors and history over time before account action. | Detection and enforcement are separate; weak signals should not directly become permanent punishment. | Public thresholds, weights, exact retention periods, or ban-wave timing. |

The process-access details come directly from a Roblox Hyperion engineer: unsigned software requesting broad write-capable access can be treated as Badware, signed software may be tolerated at the access stage, and actual writes can trigger integrity checks and a crash: [Roblox Developer Forum, Hyperion Badware and process handles](https://devforum.roblox.com/t/64-bit-client-crashing-after-a-couple-minutes-of-play-every-time/2315314/5). Windows defines `PROCESS_VM_READ`, `PROCESS_VM_WRITE`, `PROCESS_VM_OPERATION`, `PROCESS_CREATE_THREAD`, `PROCESS_SUSPEND_RESUME`, and `PROCESS_ALL_ACCESS` as distinct process-object rights, so a defensive implementation should record the requested rights rather than reduce all handles to a Boolean: [Microsoft Learn, Process Security and Access Rights](https://learn.microsoft.com/en-us/windows/win32/procthread/process-security-and-access-rights).

Roblox's current support page exposes the user-facing failure categories listed above, including a specific `Badware detected` path and a `Process suspended` path: [Roblox Support, Anti-cheat Messages](https://en.help.roblox.com/hc/en-us/articles/24275616578708-Anti-cheat-Messages). These messages are useful evidence of broad protection categories, but they are not documentation of private detection internals.

Roblox also defines a modified client as either a custom application binary or an official application instance changed by an external tool at runtime, and says its enforcement uses multiple layers of automated checks: [Roblox Developer Forum, automated action against modified clients](https://devforum.roblox.com/t/an-update-on-automated-action-against-modified-clients/3640609).

For enforcement, Roblox says an unauthorized process open is not enough to call software malicious, that it prefers crashing to banning in ambiguous cases, and that client-supplied evidence can itself be compromised. The same engineer states that account action requires multiple factors for higher confidence: [Roblox Developer Forum, Badware response](https://devforum.roblox.com/t/roblox-should-start-banning-cheaters-theyre-already-detecting/3040956/9), [Roblox Developer Forum, multiple-factor requirement](https://devforum.roblox.com/t/roblox-should-start-banning-cheaters-theyre-already-detecting/3040956/18). A separate Roblox post describes observing activity over time and treating Badware as only one of several criteria: [Roblox Developer Forum, longitudinal multi-factor decisions](https://devforum.roblox.com/t/welcoming-byfron-to-roblox/2018233/693).

### What should not be claimed as public Hyperion fact

Do not describe any of the following as confirmed merely from the public sources above:

- an exact memory scanner, page hash, hook list, thread-start scan, or obfuscation scheme;
- kernel-mode, hypervisor-mode, or purely user-mode implementation status;
- exact executor fingerprints, thresholds, telemetry fields, or ban-wave schedule;
- detection of a standalone external VM that never accesses or modifies the target;
- gameplay validation as a Hyperion function.

Memory-region inspection, module catalogs, code-section hashes, thread provenance, and process mitigations are reasonable defensive techniques for an owner-controlled Windows target, but they are design recommendations, not claims about Roblox's undisclosed code. Windows provides documented building blocks such as `VirtualQueryEx` for classifying virtual memory and `SetProcessMitigationPolicy` for dynamic-code, signature, image-load, CFG, and related hardening policies: [Microsoft Learn, VirtualQueryEx](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualqueryex), [Microsoft Learn, SetProcessMitigationPolicy](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessmitigationpolicy).

## Hyperion-inspired design for the owner-controlled target

The target should copy the separation of responsibilities, not pretend to clone Hyperion's private internals:

```text
target-owned native bootstrap
    -> establish target/build/runtime identity before Luau starts
    -> load expected-mode policy and signed reference manifest
    -> collect narrow process-integrity measurements
    -> verify and launch the delivered anti-cheat script
    -> publish fresh, sequence-bound evidence to the verifier

server verifier
    -> validate evidence freshness, build, mode, generation, and target instance
    -> correlate native integrity, script telemetry, and session history
    -> keep gameplay and entitlement decisions authoritative
    -> choose a proportionate response
```

### Reference manifest

Each release should have a signed manifest containing:

- target executable digest and signer identity;
- expected native modules and their digests/signers;
- selected execution mode;
- expected external worker identity or internal host identity, never both;
- Luau revision, script digest, script API version, and capability set;
- policy revision and expiry;
- whether the session is production, developer test, or explicit anti-cheat test mode.

Use Authenticode as one input, not the entire decision. `WinVerifyTrust` can verify that a PE came from a trusted publisher and has not been modified since signing, but the product still needs an explicit publisher allowlist, expected file digest, and release manifest: [Microsoft Learn, WinVerifyTrust](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust).

### Dual-mode interpretation

| Condition | Expected policy result | Reason |
| --- | --- | --- |
| Selected external mode; exact signed worker, build, PID/start time, session generation, and narrow IPC match the manifest | Allow and label as sanctioned external runtime | The companion is part of the selected product mode, not unknown Badware. |
| External process asks for write-capable target access outside the declared bridge contract | Record a high-value integrity event and terminate or quarantine the test session | This matches the public Hyperion distinction between harmless process existence and unauthorized target access. |
| Selected internal mode; exact target-owned internal host is linked into the build or loaded through the game's signed plugin path | Allow and label as sanctioned internal runtime | Internal execution is expected only when it is part of the trusted release definition. |
| Unknown image, altered expected image, unexpected executable memory, or unexpected runtime generation appears in internal mode | Record tamper evidence, invalidate the session lease, and require a clean restart | The observed process no longer matches the declared internal build. |
| Any single ambiguous environmental signal without actual integrity mismatch | Warn, collect diagnostics, or fail the current session; do not permanently punish an identity | Roblox's public Badware policy demonstrates why ambiguous software compatibility signals need a lower response tier. |

The approved external worker should use a target-owned authenticated IPC bridge instead of direct arbitrary process memory access. Give it only the minimum process rights it needs. The approved internal runtime should be part of the target build or loaded by the target's own signed plugin loader. This is how the anti-cheat can distinguish a selected product mode from unexpected tampering without a fragile process-name allowlist.

### Minimal defensive sensor families

These are recommended for the owner-controlled target and are not claimed to be Hyperion's exact implementation:

1. **Boot and release identity:** verify the target, native anti-cheat bootstrap, internal host or external worker, Luau revision, and script package against the signed manifest before gameplay authority is granted.
2. **Expected process relationship:** bind target PID, process start time, executable identity, worker PID when applicable, selected mode, and runtime generation into one session record.
3. **Process access policy:** distinguish query-only access from read, write, memory-operation, thread-creation, suspend/resume, and all-access rights. Treat signer trust as context, not proof of harmless behavior.
4. **Image and memory integrity:** compare expected executable images and immutable code against release reference values; record unexpected executable mappings or code changes without publishing detector details to the script.
5. **Runtime integrity:** require one current generation, one selected backend, the expected Luau build, an immutable host API registry, isolated script environments, and bounded execution.
6. **Fresh telemetry:** use server challenges, monotonic sequence numbers, short expiries, target/build/mode binding, and authenticated evidence envelopes.
7. **Server and behavior validation:** validate actions, rates, permissions, movement, inventory, combat, and progression independently of client anti-tamper evidence.
8. **Tiered response:** separate diagnostics, current-session denial, clean-restart requirement, quarantine, and durable account action. Require multiple independent high-confidence factors for durable action.

Roblox's own security guidance says the client must be treated as attacker-controlled and that critical decisions belong on the server: [Roblox Creator Hub, Security and cheat mitigation tactics](https://create.roblox.com/docs/scripting/security/security-tactics). It separately requires server validation of context, type, structure, value, and rate for client-triggered actions: [Roblox Creator Hub, Securing the client-server boundary](https://create.roblox.com/docs/scripting/security/client-server-boundary).

## The `HttpRequest`-delivered anti-cheat boundary

Fetching the anti-cheat script over HTTPS changes distribution and update cadence. It does not make that script a trustworthy root of measurement.

The correct order is:

1. a native bootstrap creates a fresh target session and obtains a server challenge;
2. it downloads a signed manifest and script package over HTTPS;
3. it verifies the manifest signature, script digest, target build, selected mode, expiry, and challenge binding outside the script VM;
4. it creates the selected, sandboxed Luau runtime and loads only the verified package;
5. native and script telemetry are sent as separate evidence classes under the same target instance, mode, generation, challenge, and sequence;
6. the server correlates those reports with authoritative gameplay state and never accepts `anti_cheat_ok = true` as a standalone verdict.

TLS authenticates the server and protects channel confidentiality and integrity. It does not attest which local process made the request or prove that the receiving VM is untampered: [RFC 8446, TLS 1.3 security goals](https://www.rfc-editor.org/rfc/rfc8446.html#section-1). HTTP messages carry protocol control data, headers, content, and trailers; process placement is not an intrinsic HTTP property: [RFC 9110, HTTP message abstraction](https://www.rfc-editor.org/rfc/rfc9110.html#section-6). Therefore, the HTTP service cannot distinguish `LuaVM (External)` from `True Internal` from the network request alone. It can only evaluate cryptographically bound evidence supplied by a measurement component whose own trustworthiness is established separately.

If an attacker controls the same VM that downloads and runs the anti-cheat script, they can potentially replace the script result, suppress a request, replay an old result, or invoke any signing capability exposed to that VM. Keep signing keys, release policy, native measurements, and enforcement outside the Luau environment. Luau itself recommends signing or encrypting bytecode in transit and separating trusted from untrusted code, preferably with distinct VMs when strong isolation is required: [Luau sandbox guide](https://luau.org/sandbox/).

## Reuse the existing A7MC protocol

The current repository already has a stronger base than a plain `HttpRequest` heartbeat:

- `src-tauri/src/security/auth_transport.rs:31-40` creates an HTTPS-only client, disables proxies and redirects, and sets timeouts;
- `crates/a7mc_client/src/protocol.rs:101-155` binds operation, timestamp, random nonce, sequence, session, body, MAC, and device signature into request frames;
- `src-tauri/src/security/protocol_verification.rs:56-79` binds responses to the request hash, session, operation, and sequence, then verifies a MAC and pinned server signature;
- `src-tauri/src/security/auth.rs:35-45` already models a lease with session, device, release, build, generation, sequence, issue time, not-before time, and expiry;
- `crates/a7mc_client/src/device.rs:70-105` requires the Microsoft Platform Crypto Provider and creates TPM-backed signing and wrapping keys.

Do not replace that with a new bearer-token-only endpoint. Extend its canonical request/lease schemas.

### Fields to add to the signed lease

```text
execution_mode          = external_luau | internal_luau
runtime_abi_version     = exact protocol version
script_api_version      = exact exposed API contract
capabilities            = sorted allowlisted identifiers
target_build_id         = owner-controlled game build identity
target_instance_id      = random value created for one game launch
runtime_generation      = incremented on attach, restart, or mode switch
runtime_expiry          = short server-defined expiry
```

The server must validate the requested mode against the user's entitlement, release policy, target build, and allowed capabilities. The signed response should contain the granted mode/capabilities. The client must reject a response that differs from the request unless the UI explicitly presents and confirms a new selection; no silent downgrade is allowed.

### Per-request binding

For runtime start, privileged host calls, heartbeat, and mode switch, bind at least:

```text
protocol_version
operation
direction
method and route identity
session_id
target_instance_id
execution_mode
runtime_generation
monotonic sequence
server challenge / nonce
request body hash
capability and normalized arguments hash
created time and expiry
```

Reject unknown enum values, duplicate fields, stale generations, reused nonces, sequence rollback/gaps, expired leases, a mismatched target instance, and a capability absent from the lease. RFC 9449 documents unpredictable server nonces and short proof/token lifetimes as replay defenses: [RFC 9449 sections 8 and 11.2](https://www.rfc-editor.org/rfc/rfc9449.html#section-8). If the project later replaces its canonical frame format with standard HTTP signatures, RFC 9421 provides canonical component signing, but the body must also be covered through a content digest: [RFC 9421](https://www.rfc-editor.org/rfc/rfc9421.html).

The active `CoreCapability` enum currently has only `Input` and `MemoryWrite` (`src-tauri/src/security/core_runtime.rs:7-11`). It must become a versioned capability set that can represent script execution, local bridge access, and each privileged host API group without granting a single all-powerful `Internal` capability.

### TPM boundary

The existing TPM-backed keys improve resistance to offline key extraction, but this repository does not show a CA-verified TPM key-attestation artifact being sent to the server. Microsoft distinguishes ordinary TPM-backed key use from TPM key attestation, where a certification authority verifies that a trusted TPM protects the private key: [Microsoft Learn, TPM fundamentals, Key attestation](https://learn.microsoft.com/en-us/windows/security/hardware-security/tpm/tpm-fundamentals#key-attestation).

Even with key attestation, do not advertise an unforgeable anti-cheat result. It strengthens device/key identity, while runtime integrity still requires trustworthy measurements and verifier policy, and code already executing in an authorized process may still invoke allowed signing operations.

## Local bridge security

The current browser-facing development bridge binds to loopback and exposes its token through `/api/health` (`src-tauri/src/app/bridge/mod.rs:73-96`). That bridge is appropriate for local UI development, not for authorizing a privileged game runtime.

The repository already contains a stronger named-pipe precedent in `bootstrapper/src/launch.rs:48-133`: it uses a random token in a per-launch pipe name, a current-user DACL, `PIPE_REJECT_REMOTE_CLIENTS`, `FILE_FLAG_FIRST_PIPE_INSTANCE`, `GetNamedPipeClientProcessId` binding to the process it launched, an exact fixed-size health frame, and bounded waits. Reuse that pattern as the starting point for the runtime bridge, then add bidirectional message authentication, generation/sequence binding, and the signed mode lease.

Create a separate runtime pipe with:

- a unique random name per target launch;
- an explicit DACL for the expected logon SID and least-privilege access rights;
- verification of server/pipe ownership where available;
- a handshake bound to the signed mode lease, target instance, runtime generation, both process identities, and a fresh challenge;
- length-prefixed canonical messages with strict size limits;
- a MAC or signature over message type, sequence, generation, body, and challenge;
- immediate closure on malformed, replayed, stale, or unauthorized messages.

Microsoft's IPC guidance treats unexpected local callers as an attack surface and recommends authenticating callers in addition to securing the IPC transport: [Microsoft Learn, Inter-process communication with gRPC, Security considerations](https://learn.microsoft.com/en-us/aspnet/core/grpc/interprocess?view=aspnetcore-10.0#security-considerations).

Derive distinct keys for auth frames, the external worker pipe, the internal control pipe, and script HTTP brokerage. Domain separation prevents one component from reusing a valid artifact in another protocol role.

## Open-source Roblox executor/tool sweep

This is a tool/executor comparison, not a mod-loader comparison. The sweep was refreshed on 2026-09-11 across GitHub source, repository metadata, and YouTube search results. A repository counts as **internal** here only when its native code runs inside Roblox Player and directly uses the target's Luau state. An external memory writer, an in-target interpreter bootstrapped by an external writer, an API-based UI, and a Roblox Studio-only executor are separate categories.

No reviewed repository supplies a production-ready, independently verified, current Windows Roblox Player executor, and none supplies the requested dual `LuaVM (External)` plus `True Internal` design. The strongest source references are still research bases with missing provenance, build, synchronization, authentication, target-selection, or runtime evidence.

### Current-source shortlist

| Rank | Repository and snapshot | Actual boundary | What the source establishes | Why it is not a usable dependency |
|---:|---|---|---|---|
| 1 | [`itz-vuxqzo/YuB-X-Public`](https://github.com/itz-vuxqzo/YuB-X-Public/tree/8e82318dd0c41ee58c192acb6e65f528df9e78ca), commit `8e82318dd0c41ee58c192acb6e65f528df9e78ca`, 2026-08-11, 14 stars, no license | True internal Windows DLL plus a WinForms sender | It obtains the Roblox state, creates an exploit thread, installs a `RenderStepped` callback, and consumes queued source on that callback. This is the clearest small example of transport-to-engine-thread handoff: [`TaskScheduler.cpp` lines 56-90](https://github.com/itz-vuxqzo/YuB-X-Public/blob/8e82318dd0c41ee58c192acb6e65f528df9e78ca/YuB-X-Module/Exploit/TaskScheduler/TaskScheduler.cpp#L56-L90). | The injector is not present; the UI contains a placeholder download URL. The fixed 8 MiB loopback TCP endpoint has no authentication, session binding, or replay protection, and the socket thread pushes into the same vector the render callback reads and erases without synchronization: [`Communication.cpp` lines 37-100](https://github.com/itz-vuxqzo/YuB-X-Public/blob/8e82318dd0c41ee58c192acb6e65f528df9e78ca/YuB-X-Module/Communication/Communication.cpp#L37-L100). It is version-pinned, unlicensed, and has no project tests, CI, or current runtime receipt. |
| 2 | [`tatomodrekilaze/Dragonite-Exploit`](https://github.com/tatomodrekilaze/Dragonite-Exploit/tree/bf2cc3e1601c23172b3e7930c157cae51a5277ec), commit `bf2cc3e1601c23172b3e7930c157cae51a5277ec`, 2026-09-05, 4 stars, no license | True internal Windows DLL with an in-process ImGui overlay | The source compiles Roblox-formatted Luau bytecode, creates a child thread, schedules scripts from `RenderStepped`, and hooks the target's DX11 presentation path. | The repository contains no injector/loader source and only two commits. Its README's historical Hyperion-bypass claims are not supported by a build log or live receipt. The implementation still uses hard-coded offsets, an unauthenticated 8 MiB TCP server, and an unsynchronized request vector shared between the socket thread and render callback: [`server.cpp` lines 59-125](https://github.com/tatomodrekilaze/Dragonite-Exploit/blob/bf2cc3e1601c23172b3e7930c157cae51a5277ec/DragoniteBase/Module/server.cpp#L59-L125). Bundled `.lib`, `.obj`, and `.pdb` artifacts also prevent a source-only provenance claim. |
| 3 | [`BBRenxo/renzbase`](https://github.com/BBRenxo/renzbase/tree/b0d0d83a106df6c2c5cc783af1fa55b5eff6dacb), commit `b0d0d83a106df6c2c5cc783af1fa55b5eff6dacb`, 2026-09-04, 1 star | True internal Windows DLL plus injector, script sender, and incomplete Tauri UI | It is the most complete published artifact stack in this sweep. Its license file uses the MIT text and lists SkidBase, Integrity, and Tauri/Monaco derivations: [`LICENSE`](https://github.com/BBRenxo/renzbase/blob/b0d0d83a106df6c2c5cc783af1fa55b5eff6dacb/LICENSE). | GitHub reports the license as `NOASSERTION`, and the stated "educational reference" provenance does not establish permission for all derived injector code. More importantly, both its default-security named pipe and unauthenticated loopback TCP listener call `Execution::execute` directly from transport threads instead of handing work to an engine-owned scheduler: [`dllmain.cpp` lines 24-120](https://github.com/BBRenxo/renzbase/blob/b0d0d83a106df6c2c5cc783af1fa55b5eff6dacb/dll/Source/Core/dllmain.cpp#L24-L120). The repository commits release binaries, selects a target by executable name, uses fixed offsets, and offers only a self-reported "last verified" date, not an independent runtime receipt. |
| 4 | [`meltedcubes/Aliteria`](https://github.com/meltedcubes/Aliteria/tree/a2ca454e420a9617cf5b08544973c7f02322055c), commit `a2ca454e420a9617cf5b08544973c7f02322055c`, 2026-06-20, 2 stars, no license | True internal Windows DLL base | It demonstrates direct target-state lookup, Roblox bytecode compilation, capability assignment, and `task.defer`. | Its own README reports injection and communication crashes. It polls an unbounded `%LOCALAPPDATA%\taskscheduler.txt` every second and invokes Luau from that worker thread. A compile failure logs and pops the error but then continues to treat the now-invalid stack entry as a closure: [`Execution.cpp` lines 13-39](https://github.com/meltedcubes/Aliteria/blob/a2ca454e420a9617cf5b08544973c7f02322055c/Aliteria_Main/Execution/Execution.cpp#L13-L39). There is no sender UI, injector, license, test suite, CI, or runtime receipt. |
| 5 | [`physics1514/unix-roblox`](https://github.com/physics1514/unix-roblox/tree/51815be7e72c5ed48e18806a14511fd03984b4b0), commit `51815be7e72c5ed48e18806a14511fd03984b4b0`, 2026-08-22, 7 stars, no license | True internal macOS arm64 dylib | It is a compact macOS target-state and `task.defer` example, and it explicitly identifies the Roblox build used by its fixed offsets. | It requires stripping the Roblox binary's code signature, has no script intake/UI, polls on a detached thread, and is not a Windows source. The current source also refers to `offsets::taskspawn` even though the offsets header defines `taskdefer`, so the pinned snapshot is not build-clean as written: [`executor.hpp`](https://github.com/physics1514/unix-roblox/blob/51815be7e72c5ed48e18806a14511fd03984b4b0/src/executor.hpp), [`offsets.hpp`](https://github.com/physics1514/unix-roblox/blob/51815be7e72c5ed48e18806a14511fd03984b4b0/src/offsets.hpp). |
| 6 | [`lowlevelklinti/FunnyExecutor`](https://github.com/lowlevelklinti/FunnyExecutor/tree/edce0da10a417e06dfcb273db9c71b21dff66c02), commit `edce0da10a417e06dfcb273db9c71b21dff66c02`, 2026-09-11, 13 stars, MIT | Hybrid external memory injector plus in-target Fiu interpreter, not a native internal Luau host | It is a compact example of a Python controller, bytecode replacement bootstrap, and an in-target Luau interpreter. Its own README labels it detected and self-reports 59% UNC/sUNC: [`README`](https://github.com/lowlevelklinti/FunnyExecutor/blob/edce0da10a417e06dfcb273db9c71b21dff66c02/README.md). | It finds Roblox by executable name and first window, writes third-party offsets into target memory, and serves privileged host operations from a fixed unauthenticated `ThreadingTCPServer` on port 9475. The bridge has no per-launch session, nonce, generation, or request-size contract. Decompilation is sent to `api.lua.expert`, `saveinstance` downloads a remote script, dependencies are unpinned, and the bundled `compile.exe` has no source/build provenance. The latest commit only moved injection work to a UI background thread and bumped the version to `v0.417`; it did not change the trust boundary. |

`YuB-X-Public` and Dragonite are the closest source examples of the requested internal execution boundary. RenzBase is the closest end-to-end tool-shaped repository and the only recent internal candidate here with an explicit permissive license text, but its direct transport-thread VM entry makes it a worse scheduler reference. None should be executed or copied wholesale.

### Historical and adjacent references

| Repository | Snapshot | Category | Usefulness and limit |
|---|---|---|---|
| [`xmsw747/XMSW-Easy-Roblox-Exploit-Base`](https://github.com/xmsw747/XMSW-Easy-Roblox-Exploit-Base/tree/bcdc19b40966c4fe09245cfa0f945c07a8bf5740) | MIT; commit `bcdc19b40966c4fe09245cfa0f945c07a8bf5740`, 2025-05-25 | Historical internal Windows DLL | Smallest licensed scheduler/queue example. It still uses private fixed offsets, privilege elevation, and unauthenticated local TCP, and has no current receipt. |
| [`copreus/SkidBase`](https://github.com/copreus/SkidBase) | MIT; last source push 2025-06-20 | Historical internal Windows DLL | Upstream base named by RenzBase. The README says it derives from leaked Arctic-Internal source, so MIT labeling does not by itself resolve all provenance questions. |
| [`ShouxTech/RobloxQuickXecute`](https://github.com/ShouxTech/RobloxQuickXecute/tree/63bca53c4edf4fd70017c5a06b52dfb6e182d814) | No license; commit `63bca53c4edf4fd70017c5a06b52dfb6e182d814`, 2024-11-15 | Historical internal Windows DLL | Confirms the in-process state/bytecode shape, but the author explicitly calls it non-thread-safe and crash-prone. |
| [`SecondNewtonLaw/RbxStu`](https://github.com/SecondNewtonLaw/RbxStu) | MIT; archived 2024-09-06 | Roblox Studio-only internal executor | The most mature licensed source in this set, with 193 commits and 77 stars, but its README explicitly says its methods do not apply to the live client because of fundamental differences. |
| [`plusgiant5/TaaprWareV3`](https://github.com/plusgiant5/TaaprWareV3) | Unlicense; archived, last source push 2024-09-16 | Historical internal Windows DLL | A larger pre-current-client reference. It is archived, has no UI, and is not evidence of post-update compatibility. |
| [`tyronetheqt/Xeno`](https://github.com/tyronetheqt/Xeno/tree/3785b403de16b12a28f19998eb615f852688b2de) | Apache-2.0; commit `3785b403de16b12a28f19998eb615f852688b2de`, 2025-04-24 | External CoreScript bytecode writer | Useful only for UI/multi-instance separation. Its README says the method is detected and vulnerable; it is not true internal or an isolated external Luau VM. |
| [`markitos4/GLExternal`](https://github.com/markitos4/GLExternal/tree/7c8bf6394a7601f934675d8e6c56378b9c8d9d01) | No license; commit `7c8bf6394a7601f934675d8e6c56378b9c8d9d01`, 2025-06-21 | External memory executor | It contains a driver, controller, and interface, but is outside the requested internal boundary and includes committed executables and libraries without a reusable license. |
| [`C5Hackr/Polycheat`](https://github.com/C5Hackr/Polycheat/tree/a1c3ef7320b76e70028531768dfd13d20fdd80f7) | No license; commit `a1c3ef7320b76e70028531768dfd13d20fdd80f7`, 2026-05-22 | Internal executor for Polytoria 2.0, not Roblox | A newer reference for scheduler-owned execution and coroutine retention, but it targets a different game/runtime and bundles third-party binaries. |
| [`luau-lang/luau`](https://github.com/luau-lang/luau/tree/47cda63705c25633d757bacdcb7c9c6190625cad) | MIT; commit `47cda63705c25633d757bacdcb7c9c6190625cad`, 2026-09-08 | Tool-owned embeddable VM | Production-quality VM base for an isolated worker or owner-controlled target host. It provides no Roblox engine bindings, injector, scheduler integration, or Hyperion logic. |

### YouTube cross-check

YouTube is useful only as behavior/demo evidence. It cannot establish which source revision ran, whether the binary matches the source, whether a claimed UNC score used an unmodified checker, or whether the target survived later anti-cheat review.

- Search results for `YuB-X-Public Roblox executor` returned several 2026 product demos, including [a 2:38 showcase](https://www.youtube.com/watch?v=FDbf6lflhkY), [a video claiming 100% UNC](https://www.youtube.com/watch?v=ZMRlxLjhcAw), and [a video claiming 100% sUNC](https://www.youtube.com/watch?v=TLdXcAEhnmw). Those videos do not identify commit `8e82318...` or prove that they run the public repository. The mismatch is material because the repository README describes only `3 sUNC`, while the videos market a much more capable product.
- [Neuro RRB's 2026 "open source" SYNTAX video](https://www.youtube.com/watch?v=qEcMhv93bVQ) shows an Identity 6 and 89% UNC claim, but its description sends viewers through Linkvertise rather than to a source repository. It is demo evidence for a product claim, not an auditable open-source candidate.
- Exact searches for FunnyExecutor produced no matching current demo, and a combined search for Dragonite/RenzBase produced generic executor promotion rather than a repository-bound demonstration. No reviewed video supplied a commit SHA, reproducible build, hash, independent checker log, or exact-account/runtime receipt.

The GitHub source therefore outranks every YouTube claim in this comparison. Star counts, recent pushes, and polished demos are discovery signals only.

### Tool architecture worth retaining

The source review supports this product shape without copying the exploit-specific mechanics:

```text
Fatomic UI/tool
    -> selected backend: external_luau | internal_luau
    -> one versioned script/capability contract

external_luau
    -> Fatomic-owned worker process
    -> isolated Luau state
    -> authenticated IPC into narrow target services

internal_luau
    -> target-owned signed host module
    -> isolated in-process Luau state
    -> target scheduler/engine-thread dispatcher
    -> same contract and generation rules
```

For the owner-controlled target, the useful lessons from the open-source tools are: keep UI/control outside the target, queue work rather than touching engine state from the transport thread, execute only on the target's owning thread, retain yielded coroutines safely, and revoke an entire runtime generation on detach or mode switch. Replace raw loopback sockets, fixed offsets, state recovery, hooks, and privilege elevation with the target's supported plugin/static interface and the authenticated A7MC-derived bridge described above.

Build both VMs from [`luau-lang/luau`](https://github.com/luau-lang/luau). The official README documents the minimum CMake dependencies, source-to-bytecode load flow, global sandboxing, and per-thread sandboxing: [Luau README lines 50-66](https://github.com/luau-lang/luau/blob/47cda63705c25633d757bacdcb7c9c6190625cad/README.md#L50-L66). Its CLI demonstrates explicit state ownership with `luaL_newstate` and `lua_close`: [`Repl.cpp` lines 553-566](https://github.com/luau-lang/luau/blob/47cda63705c25633d757bacdcb7c9c6190625cad/CLI/src/Repl.cpp#L553-L566).

The research verdict is therefore not "fork an executor." Use the historical tools to validate the queue/scheduler boundary, use official Luau for the VM, and implement the internal half through an owner-controlled target interface. No searched tool is safe to run unchanged against current Roblox Player, and none supplies the dual-backend trust, lifecycle, or anti-cheat contract required here.

## Required target-side integration

`True Internal` needs these artifacts from the owner-controlled game repository:

1. target source/build system and exact supported architecture;
2. an intended static-library or plugin loading seam;
3. an engine-thread dispatch API and shutdown point;
4. stable game-object handles or a typed host service, not guessed offsets;
5. a target instance identity created at process launch;
6. a verifier for the signed A7MC mode/capability lease;
7. a narrow IPC endpoint for Fatomic control commands;
8. a signed build manifest containing target, internal host, Luau, and script API revisions.

Without those artifacts, Fatomic can build the picker and external worker, but an enabled `True Internal` option would be a stub. The UI should keep it disabled with a precise incompatibility reason until the target bridge handshake succeeds.

## Implementation inputs still missing

1. Where is the source/build project for `RobloxPlayerBeta.exe`, and is it C++, Rust, C#, or another host stack?
2. Does the game already embed Lua/Luau, or would this be its first VM?
3. Must external and internal modes run the same scripts, or may capabilities intentionally differ?
4. Which exact host APIs are required in the first release?
5. Are scripts trusted first-party scripts, user-authored scripts, or deliberately hostile anti-cheat test cases?
6. Must mode switching work while a match/session is active, or is a target restart acceptable?
7. Which anti-cheat responsibilities already exist in the fetched script, native target, and server respectively?
8. Does the server already consume the current A7MC protocol fields, and can its signed lease schema be versioned atomically with the client?
9. Is TPM availability mandatory for every supported machine, and is remote TPM key attestation an actual product requirement?

## Implementation order

1. Freeze the names as `LuaVM (External)` and `True Internal`, with the process boundary explained in UI copy.
2. Specify `runtime_abi_version`, `script_api_version`, capability IDs, errors, lifecycle states, and generation rules.
3. Extend the existing signed A7MC lease and tests with mode, capability, target build, and target instance binding.
4. Build the sandboxed external worker and authenticated named-pipe protocol.
5. Add the target-owned internal host in the game repository, using the same contract.
6. Add the picker only after both backends can report truthful capabilities and lifecycle state.
7. Run adversarial protocol, sandbox, crash, restart, replay, and mode-switch tests before enabling internal mode by default.

## Acceptance gates

The feature is not complete until all of these are demonstrated in the owner-controlled target:

- external execution occurs in the worker process and a worker crash does not terminate the game;
- internal execution owns a Luau VM inside `RobloxPlayerBeta.exe` through the target's intended build/plugin path;
- the same conformance script reports the expected shared API behavior in each mode, with intentional differences documented;
- only one runtime generation can issue accepted commands to a target instance;
- switching modes drains scripts, closes the old VM, revokes the old generation, and starts a fresh runtime without stale callbacks;
- malformed, replayed, reordered, stale, wrong-mode, wrong-build, wrong-target, and ungranted-capability requests are rejected;
- expired or revoked leases fail closed after the documented grace policy;
- untrusted scripts cannot access auth secrets, arbitrary native APIs, unapproved files, private network destinations, or another script's globals;
- CPU, memory, HTTP, and host-call quotas terminate abusive scripts without hanging the target;
- server-side game policy remains authoritative when the client withholds or fabricates telemetry.

## Bottom line

The product can truthfully offer both modes. The clean design is one script contract with two real execution backends, a stop-and-start mode transition, a target-owned internal host, and server-signed mode/capability leases layered onto the existing A7MC protocol.

The Hyperion lesson is architectural rather than a private detector recipe: keep native anti-tamper, server-authoritative gameplay validation, behavior analysis, and enforcement as separate layers. Treat expected external and internal components as mode-bound release artifacts, distinguish ambiguous process access from verified modification, and require correlated evidence before durable punishment. `HttpRequest` can distribute the user-owned anti-cheat package and carry telemetry, but it cannot by itself prove that the client is clean or that the VM is internal.
