# 08 - Implementation sequence and agent brief

[Back to index](README.md)

## 1. Working rules

Read the complete plan and root `AGENTS.md`. Recheck branch HEAD and actual module wiring. Preserve unrelated user changes. Implement on `codex/bladeball` unless the user selects a different branch. Keep commits narrowly scoped; do not force-push or silently merge to main.

The source baseline for this specification is `278230838097269834945b0230657c9c1ccecfcf`. If HEAD differs, inspect relevant diffs before reusing any baseline finding. The documents describe a target architecture, not proof that all referenced baseline behavior remains unchanged forever.

Do not implement a second independent input writer. Do not replace the renderer or auth system. Do not invent unverified game bindings. Use explicit unavailable states and the prescribed calibration procedures.

## 2. Ordered work packages

### P00 - Freeze baseline and map active ownership

**Dependencies:** none.

Trace active source ownership from game/runtime entry points, including any `.services.rs`, `#[path]`, or `include!` alternatives. Enumerate every path that can send a primary, ability press, repeated press, or mouse delta. Map settings to effective runtime and UI status.

Add the pinned baseline metadata and initial regression fixtures for reported failures. Verify which existing tests run on the supported Windows toolchain and which require authorized live attachment.

**Done when:** an ownership/call-site map identifies the sole real input writer, every automatic caller, and the active copies of the reviewed code. No behavior change yet.

### P01 - Observation and identity contracts

**Dependencies:** P00.

Introduce typed sample quality, source lineage, monotonic age intervals, and session/round/ball/character identities. Preserve existing DTO compatibility through adapters. Stop silently refreshing cached source age. Implement coherent bounded reads and stale/missing behavior.

**Done when:** S12-S18, S28, and source-age properties pass. No invented source timestamps or identity reuse across lifecycles.

### P02 - Common action ledger and permit boundary

**Dependencies:** P01.

Centralize token ownership and receipt semantics before adding a stronger predictor. Route all legacy primary owners through the common final gate. Separate deferred/cancelled/not-inserted/submitted/unknown. Preserve submitted state through focus/config changes. Implement owned-input cleanup.

**Done when:** S34-S42, S53-S55, and dispatch fault-interleaving tests pass. A feature toggle cannot bypass the ledger. No double primary can be created just by switching owners.

### P03 - Whole-rally state in shadow

**Dependencies:** P01; P02 remains the real input authority.

Implement the global exchange model, event association, late-label merging, motion epochs, and current-target versus next-recipient distinction. Remove defensive dependency on cursor selection. Build one-step branch preparation with unknown mass preserved.

**Done when:** S01-S11 pass in deterministic shadow mode. The new component cannot submit input. It handles rallies local has not touched.

### P04 - Motion/contact mathematics

**Dependencies:** P01 and P03.

Implement weighted initialization, the chosen checked filter, innovation/regime handling, relative velocity, sphere contact, supported narrow phase, bounded curved-motion contact, and uncertainty intervals. Port the reference checks to production tests. Keep collider versus acceptance geometry distinct.

**Done when:** S19-S28 and mathematical properties pass; a bounded-work test proves pathological input cannot create unbounded subdivisions. Model uncertainty and no-contact alternatives survive into telemetry.

### P05 - Acceptance profiles and feasible send windows

**Dependencies:** P02 and P04.

Implement adapter-specific action acceptance, remaining-delay accounting, the two-sided send interval, readiness semantics, and final-time revalidation. Add synthetic profiles first. Capture/measure real supported profiles using chapter 07; do not claim they are validated from synthetic tests.

Convert kill pre-parry into readiness and remove its independent timing bypass. Keep the legacy engine available as an explicitly selected compatibility strategy until revised supported profiles are ready, but retain the new shared input ledger.

**Done when:** S29-S33 and S35 pass; all send paths agree on timing; unsupported calibration is visible. The system distinguishes `window_empty` from `ready_now`.

### P06 - Strict threat qualification and controlled activation

**Dependencies:** P03-P05.

Activate the global-rally proposal source for strict validated local-target behavior in an authorized test cohort. Keep old/new comparisons on identical observation streams. Confirm event identity and deduplication through rapid returns and delayed labels.

**Done when:** the whole-rally engine can be selected with one real dispatcher; its event/action timeline is explainable; false-other-target fixture actions remain zero.

### P07 - Dribble/SoF and effect adapters

**Dependencies:** P02, P03, P05.

Implement scoped effect sessions, real effective support status, typed phase behavior, charge-step ledger, and atomic handoff. Prioritize Dribble/SoF and held/released motion before adding a long list of unvalidated detectors. Trace the baseline signal-reader default fields explicitly.

For each additional named ability, implement its capability contract, deterministic fake, positive/negative/scoped tests, calibration procedure, and real binding only when verified.

**Done when:** S43-S50 pass and each enabled capability has a support evidence row. No stale repeat queue survives release. Unsupported adapters do not masquerade as inactive working detectors.

### P08 - Streamer/manual experience

**Dependencies:** stable P06 and P07.

Add bounded optional curve presentation, manual takeover, minimal HUD, capability/conflict display, clip bookmarks, and versioned presets. Keep timing variation off until interval-constrained behavior is validated. Use existing Motion/React and native overlay architecture.

**Done when:** S51-S52 and the relevant cadence gates pass. Camera work never delays defense or fights user input. Streamer and aggressive presets share all correctness invariants.

### P09 - Diagnostics, replay, and evaluation

**Dependencies:** start instrumentation in P00; complete after P06-P08.

Upgrade death reporting to an evidence timeline. Add structured reason codes, receipt/outcome separation, bounded export, profile/build metadata, and shadow comparisons. Implement deterministic replay and closed-loop simulator tests as different tools.

**Done when:** S56 and S60 pass, exports identify missing context, and no heuristic output asserts an unobserved server rejection as fact.

### P10 - Optional calibrated target inference

**Dependencies:** strict engine already passes all relevant gates; independently labeled data exists.

Implement the conditional recipient prior, independent/lineage-aware candidate scoring, unknown bucket, and explicit inferred-local qualification. Use session-separated calibration and the predeclared risk budget. Keep tendencies preparation-only.

**Done when:** S07-S09 pass for strict and inference policies, confidence is demonstrably calibrated in the stated domain, and fresh-other evidence always vetoes. Otherwise leave inference disabled with a complete tested contract; do not block release of the strict supported core solely to enable this optional policy.

### P11 - Performance, migration, and release

**Dependencies:** supported capabilities complete.

Run the full scenario matrix, numeric tests, concurrency/fault injection, configuration migration, hardware/streaming benchmarks, cadence validation, and rollback rehearsal. Verify every new feature is wired through runtime, settings, UI, recorder, and input.

**Done when:** Gates A-F in chapter 07 have evidence. Publish actual results and remaining supported-domain limitations. Never write a never-lose or zero-latency claim from unit tests.

## 3. Parallel work boundaries

Parallelize only bounded independent responsibilities: rally/state, motion math, effect adapter tests, and recorder/UI can be separate work streams once shared contracts are frozen. A single integration owner controls the action ledger, permit boundary, config epochs, and real input wiring.

Do not have multiple agents independently changing `pass_generation` semantics or creating competing input queues. Changes to shared contracts require updating dependent fixtures and the integration map in the same reviewed change.

## 4. Verification commands

Use the repository's actual manifests and scripts after confirming their current presence. The baseline README lists these checks:

```powershell
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
bun run test
bun run typecheck
bun run build
cargo build --manifest-path src-tauri/Cargo.toml --lib
```

For affected frontend source, follow `AGENTS.md` and run the native `bun.cmd` typecheck/build from the affected package. Use the required installed output-filtering tools only where they preserve evidence, and recover raw diagnostics for failures. Do not report Windows/live checks as passed when run in an incompatible environment.

Run the offline formula reference independently:

```text
python docs/plans/bladeball_system/reference_checks.py
```

The reference program is a documentation verification asset, not a production runtime dependency.

## 5. Deliverable checklist per work package

- [ ] Active production ownership and call sites identified.
- [ ] Logic implemented without bypassing common permits or auth.
- [ ] Deterministic regression tests added for the changed behavior.
- [ ] Relevant property/fault tests pass.
- [ ] Settings/UI/effective support status agree.
- [ ] Recorder exposes decisions and uncertainty accurately.
- [ ] Profile-dependent behavior has evidence or a visible unavailable state.
- [ ] Performance/cadence evidence exists where required.
- [ ] Migration/rollback implications are tested.
- [ ] Commit summary states what was actually run and what was not.

## 6. Ready-to-use implementation brief

> Implement the complete Blade Ball revision specified in `/plan`, starting with `README.md` and reading all linked chapters before editing. Work on the requested branch and preserve unrelated changes. First verify active module ownership and the current source diff from the documented baseline. Execute P00-P11 in dependency order. The central change is global multiplayer rally awareness with separate observed target, next-recipient preparation, local threat qualification, and a shared action ledger. Never assume a chosen opponent returns to local. Never let speculative preparation spend an input. All automatic primary actions must pass the same current-context, target, acceptance-window, and deduplication gate. Reuse the existing platform writer, authorization, renderer, settings, and recorder seams. Implement and test the mathematics, bounded uncertainty, ability scope/phase transitions, SoF charge handoff, manual-first camera behavior, and diagnostic evidence described here. Use verified bindings only; unavailable game-specific measurements require the prescribed calibration procedure and an explicit unsupported status, not an invented constant. Add production equivalents of the reference checks and all S01-S60 fixtures. Prove source/UI/runtime wiring, run supported toolchain checks, and collect authorized live/cadence evidence before claiming runtime success. Commit coherent changes and report actual verification, supported domains, and unresolved evidence gaps. Do not equate high CPS, a successful SendInput receipt, or observational replay survival with a guaranteed match win.
