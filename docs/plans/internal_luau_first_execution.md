# A7OMIC internal Luau: first execution plan

Date: 2026-10-03

Status: planning only. No binary patch, executor, transport, target loader, or engine adapter is implemented by this document.

## Outcome

The milestone ends when A7OMIC submits Luau source, the verified owner-controlled target executes it in its real engine scripting environment, and A7OMIC receives the matching result and output. The target must remain usable, and explicit detach must release the executor's resources.

The user selected a Luau executor. Native DLL startup, successful transport, and execution in a standalone Luau VM are intermediate receipts. They do not satisfy the final milestone.

The user clarified that the purpose is anticheat testing and actual execution is required. Implement that execution through an owned test/debug build or supported engine integration. Protection-disabling binary patches, VTable hijacking, CFG bypass, and privilege elevation are not implementation stages of this roadmap.

Use Rust for the host, DLL lifecycle, transport, and execution coordination. If the target requires the upstream Luau compiler or a native engine SDK, expose it through a narrow FFI boundary. Do not rewrite the Luau VM in Rust or assume the target's VM ABI matches an arbitrary upstream build.

## Verified starting point

| Owner | Current behavior |
| --- | --- |
| `apps/internal_tauri` | Separate headless Tauri host. `internal_status` reports disconnected. `--dll-check` loads a DLL in the host process, checks its lifecycle, then unloads it. |
| `crates/a7omic_internal_runtime` | Rust `cdylib` with explicit start/status/stop exports. No script execution, VM access, worker, or target integration. |
| `crates/a7omic_internal_protocol` | ABI version 1, fixed C-compatible structures, and session result codes. No cross-process message contract. |
| `apps/frontend/src/lib/bridge/__bridge.ts` | Existing frontend transport modes are `app`, `native`, and `template`. They do not select external versus internal execution. |

The previous implementation turn passed the DLL build, six lifecycle tests, Clippy, style checks, and three host-local load cycles. The retained receipt is `work/internal_dll_smoke.json`, with `scope: host_local` and `game_features_available: false`. Those checks were not rerun for this planning-only change.

`README-FOR-AGENTS.md` describes `RobloxPlayerBeta.exe` as an owner-controlled test executable. This is repository-provided context. The actual executable path, binary identity, build, source integration point, engine VM, and scheduler have not been verified for this executor. A filename alone is insufficient target identity.

The user named the available target as `frostrap`. If this refers to public [Froststrap](https://github.com/Froststrap/Froststrap), it is a Roblox bootstrapper. The installed artifact, any team-owned fork, and a supported target scripting integration remain unidentified. A launcher name does not resolve the engine-integration dependency.

## Proposed pipeline

```text
internal_tauri CLI
    -> source request + execution ID
    -> authenticated local IPC
    -> Rust DLL in verified test target
    -> target-owned engine-thread dispatch
    -> target-compatible compile/load/execute
    -> bounded result and output
    -> matching completion receipt in internal_tauri
```

The first execution interface is CLI-based. A new editor, panel design, game features, UNC compatibility, and release packaging are outside this milestone. Existing external sessions and settings must remain intact.

## 0. Understand the team's anticheat material first

This is the first roadmap stage, before selecting a supported target integration. Inputs are the team-provided screenshot titled "Basic concepts" and `Hyperion Anti-Cheat Security Research Notes - Internal Team.docx`, received on 2026-10-03. The document identifies itself as `AC-HYP-2026-1003`, revision `R1`, with legacy technical notes as its source basis. Its "Phase 1" through "Phase 4" labels describe protection-bypass topics in that material. They are not the implementation stages of A7OMIC.

The [initial concept and evidence review](../research/internal_anticheat_notes_review.md) records the document hash, glossary, protection boundaries, claim ledger, and outstanding dependencies. The DOCX explicitly says `TESTED: NOW` marks an internal review cycle and does not establish that every bypass was revalidated on the latest build. Its technical examples are tied to `version-df7528517c6849f7`.

Start with a plain-language explanation of each topic, then connect it to the runtime, target loading, or engine integration work. Treat the screenshot as research input. It does not authorize executing its code or modifying a target.

### Topics to understand

| Topic from the supplied material | Claim in the material | What the review must establish |
| --- | --- | --- |
| Binary Patching | Historical techniques modified Hyperion integrity checks. | What integrity controls protect and what evidence distinguishes legitimate changes from tampering. Do not turn check-disabling examples into executor implementation tasks. |
| VTable Hijacking / Threadless Injection | Existing game threads and altered virtual dispatch can be used for execution. | Virtual dispatch, object lifetime, scheduler ownership, and thread affinity. Assess the claim of greater stealth separately from basic execution behavior. |
| CFG Bitmap Manipulation | A named project changes CFG-related state and supports manual mapping. | The difference between Windows CFG and target-specific validation. Identify the exact project/source and supported build before judging the screenshot's claims. |
| Code Decryption Tools | Named tools recover protected code using internal protection data. | What code protection changes about authorized analysis, where the underlying sources come from, and whether those techniques are relevant to the actual test build. |
| Hardware Virtualization | Hypervisor-based techniques may operate below a detection layer. | The claimed visibility boundary, prerequisites, and available evidence. Keep this as a research topic outside the first-execution implementation unless a concrete requirement is established. |
| VM Pointer Protection | Internal references use target-specific representations. | The protected invariants, ownership, lifetime, and corruption signals. Do not adopt an example layout as a current engine contract. |
| Luau Compilation / Scheduling / Sandbox | The material describes compilation, coroutine setup, deferred execution, and custom APIs. | Separate upstream Luau behavior from engine integration, permissions, resource limits, interruption, and observed responsiveness. |
| IPC / Named Pipes | The material describes delivering scripts from a UI to a runtime. | Peer authorization, bounded framing, execution correlation, replay rejection, and separate detector evidence. |

Windows CFG restricts indirect call targets through compiler and runtime support, as described in [Microsoft's CFG documentation](https://learn.microsoft.com/en-us/windows/win32/secbp/control-flow-guard). That documents the platform mechanism. It does not verify the screenshot's claims about Hyperion, a particular bypass project, or current target compatibility.

### Source and claim review

- The original DOCX and its hyperlink relationships have now been read. It supplies source links behind most screenshot project names. Exact source revisions and supported builds remain unresolved. The `HyperionDumper` link identifies an owner/root rather than an exact repository.
- Record each source's date, revision, target build, architecture, and test environment. Separate historical descriptions from claims about a current build.
- For each important claim, record its source, the protected property involved, the evidence available, and the relevance to A7OMIC. Classify it as verified, unverified, outdated for the selected build, or not applicable only when evidence supports that classification.
- Treat phrases such as "working", "stealthier", and "lacks checks" as unverified claims until supported by target-specific evidence. Reusing a thread is not itself evidence of undetected execution.
- Keep conceptual understanding separate from source inspection and controlled reproduction. Any later experiment needs its own explicit scope, verified owned target, and measurable result.

### Completion criteria

Produce a short concept glossary, a protection map, and a claim/evidence table. The explanation should make clear which parts concern DLL loading, dispatch, integrity, code protection, and Luau integration.

End this stage with a recommendation for the next target inspection and a list of unresolved dependencies. Decide which topics are relevant, which are unnecessary for first execution, and which remain unknown. Unresolved claims stay labeled as such. No bypass compatibility or successful execution is claimed by completing this review.

The initial document-text review is recorded. It does not establish working code, current Hyperion compatibility, detector coverage, or live target execution. Embedded examples were not executed and DOCX pagination was not verified.

## 1. Verify the owned test target and supported integration

The phase-0 review informs this stage. Its outcome is a verified source/SDK or developer integration through which the test target can load and explicitly start the Rust DLL and expose its engine scripting context.

Inspect the available test build and integration contract first. A team description, a process filename, or Froststrap launching Roblox does not establish that contract. Use target-owned source, a test-build extension, or a documented engine integration. VM/scheduler implementation remains stage 5. Do not use the notebook's protection bypasses to substitute for an unavailable integration.

### Target integration record

- Identify the intended test binary using resolved path, architecture, build identity, and file hash. Identify each process instance by PID and creation time.
- Locate the target's source, SDK, developer module-loading mechanism, or documented owner-controlled native integration point.
- Trace the permitted integration path. Record the owning function, its callers, calling convention, and lifecycle contract.
- Establish how the DLL can be loaded and its explicit startup called in that target. Record the supported loading route and its limitations.
- Establish how the target exposes its existing Luau state, creates a per-execution context, dispatches engine work, and revokes that context during world/session changes.
- Check compiler/VM compatibility, execution permissions, and the target's cancellation and output APIs. Do not infer these from the open-source Luau embedding API.

Exit evidence: the verified target integration contract, expected module identity, startup/shutdown ownership, and permitted scripting API. Actual target-side loading is validated in stage 4. Successful startup alone does not satisfy first Luau execution.

If the required native or engine seam is unavailable, record that specific dependency. Infrastructure work may continue, but the target-execution milestone remains pending. No guessed offsets, fabricated callbacks, or standalone VM results can replace this evidence.

## 2. Add the execution contract and persistent host session

Keep the current ABI v1 export layouts and calling conventions stable. Add a separately negotiated configuration/transport interface if startup requires new fields. Keep native ABI versioning separate from wire-protocol versioning.

Proposed initial messages:

| Message | Purpose |
| --- | --- |
| `hello` / `hello_reply` | Negotiate protocol, target identity, runtime instance, and capabilities. |
| `status` | Report transport, engine readiness, and current execution state. |
| `execute` | Submit UTF-8 source and a unique execution ID for the current session. |
| `output` | Return bounded output associated with that execution ID. |
| `complete` | Return success, compile error, runtime error, or confirmed cancellation. |
| `cancel` | Request cancellation through the established engine mechanism. |
| `detach` | Revoke execution and shut down this owned session. |

Bind requests to process instance, runtime instance, session generation, and monotonic sequence. The current DLL session counter resets on complete unload. Add a fresh runtime-instance identity so an old request cannot accidentally match a new DLL instance or a reused PID.

Use explicit states such as disconnected, connecting, connected, engine-ready, executing, detaching, and faulted. Transport connection must not imply engine readiness. Availability must come from the negotiated live session rather than hardcoded success flags.

Exit evidence: protocol and state tests reject incompatible versions, stale instances, duplicate execution IDs, and requests sent before engine readiness. Host status reflects an actual persistent session.

## 3. Build and validate local IPC

Use a Windows named pipe between `internal_tauri` and the target-side runtime. Start with framed, length-prefixed messages and bounded source/output sizes. Final limits belong in the protocol contract and must be tested.

- Use an explicit DACL for the intended logon session, local-only access, peer identity checks, and a per-session authentication secret delivered through the verified startup route.
- Do not treat a pipe name or the same user SID as complete authentication. Avoid logging authentication secrets.
- Handle partial reads, truncated frames, excessive lengths, malformed messages, disconnects, and version mismatches.
- Run cancellable transport work away from the Tauri event loop and target engine thread. Use event-driven I/O, with no busy polling or unbounded frame queues.
- Revoke a disconnected session. A later connection receives a new lease and cannot replay the old session's commands.

Initialization and worker shutdown stay in explicit exports outside `DllMain`, following [Microsoft's DLL guidance](https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-best-practices). Named-pipe permissions require an explicit access design, as described in [Microsoft's pipe security documentation](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights). Pipe reads and disconnects must account for the blocking behavior documented in [named-pipe operations](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-operations).

Exit evidence: the host communicates with the DLL in a separate owned test process. Wrong peers, stale leases, invalid messages, and disconnects fail predictably. This is transport evidence, with the engine-ready capability still false until stage 5 passes.

## 4. Load and start the DLL in the verified target

Implement only the supported route established in stage 1, informed by the phase-0 review. Use the verified test artifact and process instance. Keep loading and target integration separate from the existing host-local smoke checker.

- Select the matching-architecture DLL and validate its expected artifact identity.
- Load it through the verified test-target route and invoke explicit startup after loader initialization has finished.
- Validate the target-side handshake against the selected process instance, runtime artifact, and build.
- Establish target-exit, session-change, disconnect, and detach behavior before accepting scripts.

Exit evidence: the runtime module is observed in the verified target, the peer process matches that target, and a live handshake returns its actual runtime instance and capabilities. A host-side message saying "loaded" is insufficient.

## 5. Integrate the engine Luau context and scheduler

Keep this target-specific adapter cohesive inside the DLL crate. Use the verified target SDK/source contract rather than guessing a third-party VM layout.

- Acquire the target's existing engine scripting context and its lifetime rules.
- Dispatch engine operations through the verified scheduler. IPC threads never call engine or VM functions directly.
- Create an isolated per-execution context and expose only the target-approved engine environment required for the probe.
- Compile source with the target-compatible compiler/version. Load and execute it using the target's validated APIs.
- Preserve the VM stack and execution references on success and error. Bound output and supported result serialization.
- Support compilation errors, runtime errors, yields when supported, and revocation on target/world changes.
- Use the target's documented interrupt/cancellation mechanism. A host timeout is not proof that a script stopped.

The [upstream Luau source](https://github.com/luau-lang/luau) documents source compilation and VM loading, and [Luau's sandbox documentation](https://luau.org/sandbox/) covers environment isolation. These inform the implementation, but do not establish compatibility with the selected target's engine ABI, compiler, or scheduler.

Exit evidence: engine readiness is observed through the verified adapter, and a diagnostic execution records the actual scripting context, engine dispatch thread, and runtime instance. Independent Luau embedding can be used for unit tests only.

## 6. Deliver the first execution command and proof

Add a minimal `internal_tauri` execution command that submits a local UTF-8 script file to an already verified session, prints bounded output/results, and returns a meaningful exit code. Do not fold target execution into `--dll-check`.

The success probe must:

1. Receive a fresh diagnostic nonce tied to its execution ID.
2. Compute a small result such as `6 * 7` inside the engine scripting context.
3. Read a known engine-owned object or property through the target's real API, chosen after stage 1 verifies that API.
4. Emit the nonce through the target's engine output mechanism and return the nonce, computed result, and observed engine value to A7OMIC.

Record the expected value independently from the owned target session. Do not synthesize engine objects or results in the host. Pair the correlated receipt with the target-side output or execution trace so a successful round trip alone cannot stand in for actual execution.

For the initial command, allow one active execution. Reject a second submission as busy rather than queueing arbitrary scripts. Bound compilation, execution, output, and response resources. Report accepted, running, completed, failed, and confirmed-cancelled states distinctly.

Final acceptance requires:

- The same nonce and execution ID appear in submitted source, target-side execution evidence, and returned result.
- The observed target identity matches the selected binary and process instance.
- The result is `42`, and the engine-derived value matches the independently observed target value.
- A compile error and a runtime error return useful failures without crashing the host or target.
- Ten small sequential executions complete without stale results or duplicate completion.
- Reconnect or target session replacement invalidates old execution/session requests.
- Explicit detach cancels or completes owned execution, joins transport workers, releases VM references and handles, and then allows unloading. If shutdown cannot be confirmed, keep the DLL loaded and report the failure.

Do not run an unbounded script test until the target's interruption mechanism is verified. Cancellation evidence must come from target execution state rather than a host deadline alone.

## Validation and scope discipline

Use scoped Cargo check/build/test/Clippy and the canonical owner style check for changed Rust owners. Keep private tests under the owning crate's `tests/unit/`. Preserve the existing three-cycle DLL smoke check as a regression check, separately labeled host-local.

Before native validation, repeat process ownership, source-sync, and storage checks. Reuse the existing Cargo output. Retain at least 30 GiB plus planned build headroom on each relevant volume. Do not stop shared sessions or switch the dirty checkout's branch for convenience.

The CLI-first milestone does not add a visible surface. If later work changes motion sampling, rendering, scheduling of a visible surface, or a control-to-presentation pipeline, the live cadence gate in `AGENTS.md` applies: focused attached active profile for at least ten seconds against the highest detected display, with all required cadence metrics and thresholds. A passing build or executor round trip is not cadence evidence.

No native builds or gameplay validation are needed for this documentation-only change. The final execution milestone remains unverified until the phase-0 review and stages 1 through 6 have their required evidence.

For anticheat testing, record execution success separately from detector coverage. Detector conclusions also require the enabled controls, collector health, observation window, expected and observed signals, and a normal-operation comparison. No alert alone is not proof of a bypass.

## File ownership for implementation

| Area | Owner |
| --- | --- |
| ABI and execution message contract | `crates/a7omic_internal_protocol` |
| Runtime lifecycle, IPC endpoint, engine adapter, and focused tests | `crates/a7omic_internal_runtime` |
| Persistent connection, execution command, host status, and receipts | `apps/internal_tauri` |
| Anticheat concept review and claim/evidence table | Maintained documentation under `docs/research/` during the phase-0 review |
| Target identity, integration contract, and execution/telemetry receipts | Task-scoped `work/` records during implementation, with retained test artifacts identified separately |
| Actual target loader/engine seam | Verified owner-controlled target source or SDK identified in stage 1 |
| Future panel adapter, outside this milestone | `apps/frontend/src/lib/bridge` |

Use existing owners before adding files. Do not duplicate the external application, create another active source root, or migrate game features during the first execution milestone.

The initial phase-0 review is recorded in `docs/research/internal_anticheat_notes_review.md`. The next dependency is identification of the actual owned test/debug build or supported engine integration. The remaining order is the execution/session contract, IPC, verified target startup, engine integration, and the final correlated execution proof. A public launcher alone does not resolve the target integration dependency.
