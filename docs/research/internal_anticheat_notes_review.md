# Internal anticheat notes: concept and evidence review

Date: 2026-10-03

Scope: defensive understanding and planning for actual Luau execution through an owned test build or supported engine integration. This review does not implement protection bypasses or establish current Hyperion compatibility.

## Source identity

| Field | Supplied material |
| --- | --- |
| File | `Hyperion Anti-Cheat Security Research Notes - Internal Team.docx` |
| Document ID | `AC-HYP-2026-1003` |
| Revision | `R1` |
| Declared source basis | Legacy technical research notes |
| Declared review cycle | `TESTED: NOW`, dated 2026-10-03 |
| Example target build | `version-df7528517c6849f7` |
| SHA-256 | `3f0e28ba8806fba127c5cce378e4f5d7151b1cd0f5ce92f9f5e58af2363b43b9` |

The introduction explicitly says the review-cycle label does not establish that every bypass was retested against the latest Roblox build. Build-specific examples remain historical input until supported by matching test evidence. The twelve experiment IDs organize topics; they are not twelve observed successful executions.

The review read the document's extracted paragraph and table text and hyperlink relationships. Embedded code illustrations were not executed or validated as working implementations. Page layout and pagination were not verified. The original DOCX was left unchanged.

## Concepts to learn first

| Concept | Plain meaning | Defensive question |
| --- | --- | --- |
| Binary integrity and patching | Integrity controls check whether protected code or data still matches an expected state. Patching changes that state. | Which changes are legitimate, which controls observe them, and what evidence distinguishes the two? |
| Virtual dispatch and VTables | An object uses function pointers to select behavior. Unexpected dispatch changes can redirect execution. | Is a dispatch target appropriate for this object, module, lifetime, and call path? |
| CFG | A control-flow mechanism restricts valid destinations for indirect calls. | Which check belongs to Windows, and which belongs to a target-specific protection layer? |
| Protected code and decryption | A runtime may obscure code representation or change it while running. A recovered analysis image is not necessarily a runnable original. | What build and capture state does an analysis artifact represent? |
| Hardware virtualization | A separate execution layer can change what a component observes. | What is the actual visibility boundary, and is there evidence of a missed event? |
| VM pointer protection | A target can encode or otherwise protect internal references. | What invariant does the owning runtime enforce, and how is corruption reported? |
| Luau compiler, VM, and scheduler | Compilation produces bytecode. The VM runs it. The engine schedules work and supplies engine APIs. | Does a permitted execution use the real engine context, with correct lifetime, permissions, and cancellation? |
| IPC | A separate process delivers requests and receives results. | Who is allowed to connect, what requests are accepted, and how are results tied to one execution? |

[Microsoft's CFG documentation](https://learn.microsoft.com/en-us/windows/win32/secbp/control-flow-guard) describes compiler checks and Windows runtime support. It does not document Hyperion's private state or validate the notebook's bitmap examples.

## Protection and execution boundaries

```text
test controller
    -> authenticated request
    -> test-build integration
    -> engine-owned dispatch
    -> compatible compiler and engine Luau context
    -> target output and correlated completion
```

Loading, dispatch, scripting permissions, and command delivery are separate boundaries. A module being present does not prove a script ran. A script running does not prove that a detector observed it. A missing alert does not prove a bypass unless detector configuration, collection health, and the observation window are known.

The execution path uses the test build's own integration. The notebook's integrity-disabling patches, dispatch hijacking, and CFG manipulation are subjects for defensive analysis, not prerequisites or implementation steps for this plan.

## Claim and evidence ledger

Statuses describe the evidence reviewed here, not the authors' intent.

| Claim or assumption | Source section | Review result |
| --- | --- | --- |
| `TESTED: NOW` means all techniques work on today's build. | Introduction: methodology and validation limits | Unsupported interpretation. The introduction explicitly limits the label to an internal cycle. No matching current-target execution receipt was established. |
| Reusing a game thread makes execution undetected. | Historical Bypass Evolution; Adversarial Technique Validation | Unverified. Thread reuse alone does not establish coverage of dispatch changes, module provenance, or behavior. |
| The various bitmap examples describe one validated mechanism. | CFG Bypass-Path Validation; CFG Function / Bitmap Identification; supplied screenshot | Unresolved. Their granularity descriptions differ. Do not merge them or transplant an example into another build. |
| Pattern matches and published offsets remain valid across builds. | Reverse-Engineering Validation Workflow | Unverified. The notebook itself ties examples to one build. No source revision or current matching binary was established. |
| A new Lua coroutine or `task.defer` guarantees that game work cannot block. | Luau Execution-Path Review | Overstated. Scheduling is distinct from CPU/memory limits, interruption, and responsiveness evidence. |
| Sandbox setup makes any injected native API safe. | Luau Execution-Path Review; Lua Interception | Unsupported. Host API exposure needs its own permission, lifetime, and resource review. |
| Standard Windows named pipes are inherently harmless or authenticated. | IPC / Named-Pipe Channel Review | Unsupported. Transport type alone establishes neither caller authorization nor detector outcome. |
| Upstream Luau APIs prove a private engine ABI or interception point. | Executor DLL; Luau Execution-Path Review | Unsupported. Upstream compilation/loading documentation does not identify private target symbols or prove engine compatibility. |
| Hooking, mapping, or a named public project is currently undetected. | Tooling & Reference Inventory; Adversarial Technique Validation | Unverified. Project names and descriptions are source leads, not test results. |
| Hypervisor techniques operate outside all relevant checks. | Historical Bypass Evolution | Unverified. The notebook describes a visibility hypothesis without a matching practical result. |

The [upstream Luau README](https://github.com/luau-lang/luau) documents separate source compilation and VM loading. [Luau's sandbox guidance](https://luau.org/sandbox/) also discusses host API exposure, isolation, CPU interruption, and memory limits. Those platform facts support the conceptual review, not private engine compatibility or anticheat bypass claims.

[Microsoft's named-pipe security guidance](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights) documents access checks and security descriptors. The test controller therefore needs explicit peer authorization and session-bound requests in addition to transport framing.

## Source provenance still missing

The DOCX provides repository links for several named tools. This resolves the screenshot's missing link identities, but not their revision, authenticity, supported build, or present behavior. Their code was not downloaded or run for this review.

- The `HyperionDumper` link points to a GitHub owner/root rather than an exact repository revision.
- The label `vulkan` refers to a named research repository in the notebook. It does not establish a dependency on the Vulkan graphics API.
- No pinned commits, matching binary hashes, detector configuration, raw telemetry, or independently correlated current execution results were established from the supplied material.

Keep attribution from the original material. Any future evidence record should identify the exact source revision rather than treating a rewritten notebook or project name as the primary experiment result.

## Actual execution remains the acceptance criterion

The user states that this is anticheat testing and requires real Luau execution. The user named the available target as `frostrap`. If that means public Froststrap, its [upstream README](https://github.com/Froststrap/Froststrap) describes a Roblox bootstrapper. A launcher name does not establish a test engine build, native SDK, or Luau integration. The user's installed artifact and any custom fork have not been inspected here.

Before target execution, identify the owned test/debug build or supported integration that provides engine-context access. A standalone VM can validate compiler and transport behavior, but cannot satisfy execution in the requested engine context.

The first benign execution must return a fresh nonce, the result `42`, and an independently checked engine-owned value. Record target identity, actual engine output, execution completion, and detector telemetry as separate evidence. Compilation/runtime error handling, repeat execution, stale-session rejection, cancellation, and detach remain part of acceptance.

For anticheat conclusions, also record the enabled controls, collector health, observation window, expected signal, actual signal, and a normal-operation comparison. Successful execution without this context is execution evidence only.

## Roadmap consequence

Initial concept and source review is complete at the document-text level. Historical mechanism claims and current build compatibility remain unverified. The next dependency is the actual test build's supported loading and scripting integration. Until that is identified, implementation can validate general host lifecycle and protocol behavior, but must not claim target execution or protection coverage.
