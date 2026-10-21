# Repository Agent Instructions

## Language

Everything written to the repository must be in English, including source code, comments, strings, tests, and documentation.

## Project layout

This repository contains the A7OMIC Windows application, its active V2 control panel, native runtime, release tools, and explicitly archived reference code:

```text
apps/
  desktop/         active Tauri host, runtime, overlay, and game domains
  frontend/        active React/TypeScript control panel
crates/            shared Rust crates
bootstrapper/      installer and launcher
tools/             release and repository tooling
scripts/           repository automation
docs/              architecture, guides, operations, plans, QA, research, and assets
archive/           retired code and reference snapshots only
```

* Treat `apps/frontend` as the only active frontend. Root UI V1 is archived under `archive/ui_v1` and must never be imported or built.
* Keep reusable UI in `apps/frontend/src/components`, page composition in `apps/frontend/src/landing`, and shared data or helpers in `apps/frontend/src/lib`.
* Keep game-specific Rust behavior under `apps/desktop/src/games/<profile>` and shared runtime behavior under `apps/desktop/src/runtime` or `apps/desktop/src/shared`.
* Do not add new active source roots at the repository top level. Retired implementations belong in `archive`, never beside production modules.
* Do not use `archive` code as a build input or runtime dependency.

## Naming

* Use lowercase `snake_case` for folders and source filenames.
* Keep Rust features cohesive. Existing `<domain>.services.rs` and `<domain>.static.rs` owners remain valid until their consumers are audited. New Rust owners do not require these suffixes or `__` prefixes.
* Keep private helpers with their feature or engine owner and focused tests under the crate's `tests/` directory. Do not create a file for each function, reader, worker, or test case.
* Keep game entry files as short ownership maps. Prefer ordinary module declarations. Use `#[path]` for compatibility, generated data, or private test ancestry. Preserve textual `include!` scope rather than silently converting an implementation fragment into a module.
* Prefix frontend feature and component source files with two underscores, for example `__hero.tsx` and `__navigation.ts`.
* Name every frontend function declaration and export in lowercase `snake_case`, including React component implementations. Prefix exported components with `__`, for example `__northstar_hero`.
* Use module-level `__double_underscore` prefixes for frontend constants.
* Use `snake_case` for project-owned Rust modules, functions, free constants, and statics, and `UpperCamelCase` for types, traits, and variants. Preserve external, serialized, generated, and trait-required identifiers. Rename existing symbols within a reviewed owner batch, never as an unrelated global layout-only replacement.
* Keep cohesive services together instead of creating files for individual types, events, or short helpers. Extract shared behavior when real callers reuse it, and keep implementation details private.
* All function names must be lowercase.
* Prefer lowercase `snake_case` for functions, for example `load_config`, `get_user`, `handle_click`, and `__render_dock`.
* Never use PascalCase or camelCase for regular function names.
* JSX may use a local PascalCase alias for a lowercase component implementation, for example `import { __status_card as StatusCard } from "./__status_card"`.
* Do not use AI-looking, over-engineered, or unnecessarily descriptive names.
* Name functions based on what they actually do. Keep names short, obvious, and natural.
* Match the naming style already used in the surrounding code.
* Do not invent abstractions or fancy names just to make simple code sound more professional.
* Avoid unnecessary words such as `Safe`, `Secure`, `Protected`, `Enhanced`, `Advanced`, `Manager`, `Processor`, `Handler`, `Wrapper`, `Utility`, or `Helper` unless the word describes a real distinction in the code.
* Slightly informal internal names are fine when they naturally fit the codebase.
* Do not turn simple concepts into enterprise-sounding names.

Bad:

```ts
function __SafeCallback() {}
function processValidatedUserRequest() {}
function initializeAdvancedConfiguration() {}
function createSecureNavigationHandler() {}
function executeProtectedStateUpdate() {}
```

Good:

```ts
function __callback() {}
function ____handle_request() {}
function _load_config() {}
function ___setup_nav() {}
function update_state() {}
```

Rule of thumb: if a function name looks like it was generated to make simple code sound smarter or more sophisticated than it is, simplify it.

## Rust constants and statics

Use lowercase `snake_case` for new project-owned free constants and statics. Rename existing project identifiers only within a reviewed owner migration, updating declarations, references, tests, imports, and re-exports together.

Preserve Win32 and dependency constants, generated names, serialized or wire identifiers, trait-required names, macros, and external API symbols. Do not add compatibility aliases solely to avoid updating a reviewed owner.

## Rust formatting

Use compact code with open spacing. Keep visibility narrow and preserve Windows FFI safety invariants.

* Use stable rustfmt for indentation and baseline wrapping, with a 120-column target in `apps/desktop/rustfmt.toml`.
* Keep each nonempty multiline named function or method visually open: leave one blank line after its opening brace and before its closing brace.
* Keep empty functions and trivial nested blocks compact. Do not put blank lines around a single early return inside a nested block.
* Use one blank line between logical phases, not between individual statements.
* Keep related operations together.
* Group related locals and state mutations together, separating different semantic phases with exactly one blank line. Group large object/map literals by field category, never by padding every field.
* Prefer fewer physical lines when an expression remains easy to read.
* Keep short calls, struct literals, conditions, and return values on one line when practical.
* Use multiline expressions when their length or nested arguments make them easier to read.
* Do not split expressions vertically just to make code look more structured.
* Do not create tiny helper functions solely to reduce the size of another function.
* Prefer early returns over deep nesting.
* Never use multiple consecutive blank lines.
* Apply this style to new or edited Rust owners. Do not mass-format untouched owners during a location-only migration.
* Read the owner, edit source directly, inspect one small batch, then run one relevant validation before continuing. The formatter is only for final consistency and validation, never a substitute for source editing.
* Do not repeat formatter/check commands without intervening source changes. Keep formatting, ownership restructuring, and optimization in separate reviewable batches. Formatting and restructuring must preserve behavior; optimizations require before/after evidence.
* Report a rustfmt/block-padding conflict before continuing a formatting pass. Do not add mass `rustfmt::skip`, disable rustfmt, or introduce unrelated workarounds.

Rustfmt removes deliberate block-boundary padding. The canonical style tool under `tools/code_style/` applies the required padding after baseline formatting. Its no-write check and golden fixtures are the final spacing authority once the pilot gate passes. A raw `rustfmt --check` does not validate this spacing convention and can report a spacing-only difference. Preserve macro token trees, string contents, attached attributes, module paths, and inclusion scope. Do not mass-format owners before the pilot and idempotence gates pass.

```rust
pub(crate) fn attach(pid: u32) -> Result<ProcessSession, AttachError> {

    let process = TargetProcess::open(pid)?;
    let identity = resolve_identity(&process)?;

    if !identity.is_supported() {
        return Err(AttachError::UnsupportedBuild);
    }

    let addresses = resolve_addresses(&process)?;

    Ok(ProcessSession { process, addresses })

}
```

## Frontend formatting

The alignment, internal blank-line, and export-marker conventions below apply to frontend code.

* Align `=` signs in multiline declarations and JSX props.
* Leave one blank line immediately after every function's opening `{` and immediately before its closing `}`.
* Leave one blank line immediately after `return (` and immediately before its closing `);`.
* Leave one blank line inside multiline constant objects and arrays, above the first item and below the last item.
* Group related locals together and separate semantic phases with one blank line. Group large object/map literals by category instead of inserting a blank line between every field.
* Keep one blank line between function declarations.
* Use one-line lowercase `/**begin ... */` markers above exported functions.
* Keep new comments lowercase, short, blunt, and English-only. See "Comment style (unfiltered dev mode)" for tone guidance.
* Skip filler, slurs, and jokes that make the code harder to maintain. Mild profanity is fine when it fits naturally.
* Do not use separator-style comments.

## Comment style

* Explain non-obvious reasons and invariants, not obvious operations.
* Keep comments short, lowercase, blunt, and English-only.
* Mild profanity is optional; never force jokes, slurs, or filler.
* Avoid tutorial blocks and verbose JSDoc. Keep required safety invariants precise.

Use this shape for style constants:

```ts
const __styles = {

  __desktop_dock: "...",

} as const;
```

## Animation

* Always use Motion/Framer Motion through `motion/react` for every animation and transition, including shared-layout selection indicators.
* Do not implement animations with CSS keyframes, CSS transitions, or another animation library.

## Runtime cadence contract

This contract applies to every visible surface: native overlays, ESP, game profiles, React/WebView UI, previews, indicators, animations, transitions, and every control-to-presentation pipeline.

* Render and present at the full native refresh rate of the display hosting the visible surface. When a surface can move between displays or span displays, target the highest refresh rate among the displays it can occupy.
* Re-enumerate display topology and modes while attached. A monitor move, hot-plug, resolution change, or refresh-rate change must update the target cadence without requiring an application restart.
* Do not add intentional presentation delay. Fixed `16ms`, `8ms`, or `4ms` throttles, arbitrary sleeps, timer-based frame caps, render-path debounce, FIFO frame queues, and buffering stale visual states are invalid.
* Apply input and visible state changes on the next eligible display frame. Long-running work must never block that frame; publish the latest completed state and replace stale pending work.
* Drive React/WebView animation through `motion/react` and the browser animation frame clock. Do not throttle visible animation with `setTimeout`, `setInterval`, polling cadence, or CSS transitions.
* Keep presentation running at full display cadence even when source data updates more slowly. Re-present the latest valid snapshot instead of lowering render frequency or waiting for fresh data.
* Use one shared player projection and presentation contract. Blade Ball Ability ESP must reuse Universal's player snapshot, projection, and full-refresh presentation path; any future game-specific extension must do the same.
* Sample motion for every tracked player as one latest-state generation. Round-robin player sampling is invalid because it divides per-player update rate by player count.
* Keep process scans, motion reads, asset discovery, avatar pose reads, mesh parsing, and other blocking work off the control and presentation hot paths. Use bounded latest-only workers and replace stale requests or frames instead of queueing them.
* Run the following live cadence validation when changing rendering, motion sampling, scheduling, or the control-to-presentation pipeline, or when claiming smoothness. Documentation-only changes do not require gameplay validation.
* A build or configured target rate is not smoothness evidence. Validate a focused, attached, active profile against the highest detected display for at least 10 seconds and record `refresh_hz`, `present_fps`, present p50/p95, render p95, control p95, maintenance p95, snapshot age, and dropped-frame delta.
* The live cadence gate is red when rounded `present_fps` is below rounded `refresh_hz`, present p50 exceeds the frame budget by more than `1us`, present p95 exceeds `1.10x` the frame budget, any hot-path p95 exceeds the frame budget, or dropped frames increase during the validation window. A lower target requires the user's explicit approval.

## Hierarchy discovery and caching

This applies to every game profile and reader, including Blade Ball, and to `GetChildren`, `GetDescendants`, Rust `children`/`descendants`, `find_child`/`find_class`, and equivalent custom traversal.

* Enumerate only when a feature needs the result. Disabled features must not discover their parents, attributes, GUI trees, or effect objects. Do not scan every special signal because one detector is enabled.
* Prefer a known parent and exact child path over a broad search. Resolve the path once, cache the addresses, and reuse them while their ownership and identity remain valid. A cached lookup must not secretly enumerate the parent's children again.
* Validate cached ownership with direct parent or identity reads. Invalidate on removal, reparenting, respawn, address reuse, session change, or target change. Never keep using a detached object merely because its old memory remains readable.
* When a parent or child has not appeared, wait without blocking the control or presentation loop. Use verified lifecycle notifications when available. External readers must use bounded discovery retries on a worker instead of pretending they have a native `WaitForChild` subscription. Missing objects must not trigger full discovery on every tick.
* Separate discovery from sampling. Cache misses and retries must not throttle live motion, ball targets, attribute values, input processing, or presentation. Continue publishing the latest valid state at the cadence required above.
* Read a parent's child list once per discovery pass and reuse it for filtering and selection. Do not enumerate the same folder for a preliminary check and then enumerate it again in a helper.
* Reuse shared player snapshots and existing projection or motion data. Do not rescan `Alive`, all characters, or every `HumanoidRootPart` when the shared player pipeline already supplies the required identities and positions.
* Use recursive traversal only when the required object cannot be resolved through a verified direct path. Keep fallback traversal off hot paths, bound its node count and depth, cancel stale requests, and stop when the required object is found. Missing labels or empty catalogs need bounded retries too.
* For traversal changes, add focused checks that count child-list or memory reads across repeated ticks, missing parents, disabled detectors, and object replacement. Passing tests or a build do not replace the live cadence validation required above.
* If a parent or attribute appears only while an ability is active, ask the user to trigger the specific ability at the required capture time. State which signal is needed. Do not guess an attribute or compensate with continuous broad scans.

## Change discipline

* Match existing patterns before introducing a new one.
* Keep reusable components independent from page-specific copy and data; pass page-specific values through props.
* Run `bun.cmd run typecheck` and `bun.cmd run build` from the affected frontend package after source changes.

## Rust tests

* Keep Rust test bodies, fake implementations, and fixtures outside production `src/` trees.
* Put integration tests for public APIs directly in the owning crate's `tests/` directory.
* Put tests requiring private access under `tests/unit/`, mirroring the source domain. Load them from the original module with a small `#[cfg(test)]` and `#[path]` declaration so module names and private access stay intact.
* Do not widen production visibility just to make tests accessible. Small test-only constructors, fields, and instrumentation may remain with their owning types when needed to preserve existing behavior.
* Keep fixtures beside their test suite. Update relative module and fixture paths when moving tests.
* Run integration tests explicitly or with the full Cargo test command. `cargo test --lib` only runs unit tests and does not run integration targets.

## Development storage management

* Read and follow [MEMORY_MANAGEMENT.md](MEMORY_MANAGEMENT.md) before development builds, dependency installation, native validation, or other disk-heavy work. It governs disk storage, not agent conversation memory.
* Measure current free space on the system drive and every volume receiving development output. Keep at least 30 GiB free, plus headroom for the planned operation.
* Below the development floor, pause new disk-heavy work and recover space within the cleanup policy. Continue useful lightweight work when possible.
* Below 10 GiB free or after a disk-full error, enter the mandatory PC-wide recovery workflow in that document. Inspect all local fixed volumes and clean verified disposable, inactive caches and generated output without repeatedly asking for permission within that scope.
* This standing cleanup authorization does not include personal files, source, dirty worktrees, active output, Codex data, installed applications, or Windows configuration changes. Ask only for a concrete action outside the authorized scope.
* Verify reclaimed space and report remaining blockers before resuming builds. These are agent instructions, not proof that launch scripts enforce storage limits.

## Research and Tool Routing

For this Rust + Windows project:

### Local codebase

Use Serena when semantic understanding is useful, including:

* symbol lookup
* references
* implementations
* trait relationships
* struct/function relationships
* cross-file navigation
* architectural exploration
* semantic refactoring

Use normal local Codex tools for simple file reads, grep-style search, edits, Cargo commands, and Git operations.

Do not invoke Serena unnecessarily for trivial operations.

### Terminal output efficiency

Use the installed `rtk` CLI for routine, noisy command output when its deterministic filter preserves the evidence needed for the task, such as `rtk git status`, `rtk git log`, `rtk cargo check`, `rtk cargo build`, `rtk cargo clippy`, and `rtk cargo test`.

Treat RTK as an output view, not a source-of-truth layer. Do not use filtered reads, summaries, or search modes as a substitute for raw source when reasoning depends on surrounding code, ownership, lifetimes, unsafe code, concurrency, synchronization, macros, traits, generics, call sites, IPC, serialization, security, or architecture. Use Serena for semantic retrieval, then raw local reads and searches for whatever context is needed.

For Rust warnings, errors, or uncertain results, retrieve the complete raw diagnostic through RTK's printed recovery path or rerun the native Cargo command. Never infer a fix from a compact diagnostic alone. Preserve exit status and relevant stderr, and use native commands for machine-readable, structured, or interactive output. For Bun commands, use the repository's native `bun.cmd` invocation unless RTK explicitly supports the exact command.

Save tokens by avoiding irrelevant information, never by making necessary evidence inaccessible. Expand context whenever uncertainty exists.

### Rust libraries / crates

For current APIs of Rust crates and third-party libraries:

1. use Context7 first when supported
2. inspect the crate's official documentation/source if additional precision is needed
3. check GitHub issues/PRs when behavior may involve a regression or unreleased fix

Never confidently invent a crate API.

### Windows APIs

For Win32 or other Microsoft Windows APIs:

1. Microsoft Learn is the primary authority for Windows semantics
2. Context7/crate docs may be used to understand the Rust binding
3. distinguish between:
   * native Win32 behavior
   * the Rust binding/API exposed by windows-rs or another crate

For example:

Microsoft Learn:

what `OpenProcess` actually does, flags, failure behavior, compatibility, lifetime rules.

Rust documentation:

how `windows-rs` exposes `OpenProcess`, Rust types, feature flags, and return wrappers.

### GitHub

Use GitHub MCP when investigating:

* upstream bugs
* recent pull requests
* regressions
* unreleased fixes
* dependency source
* release history
* CI problems
* implementation details not obvious from documentation

Before assuming a strange dependency behavior is our own bug, check upstream when reasonable.

### Live web

Use live web search for information that is:

* new
* obscure
* time-sensitive
* poorly documented elsewhere

Prefer primary sources over articles whenever possible.

### Exa

Use Exa only when broader/deeper source discovery is beneficial.

Do not query Exa automatically if official documentation or GitHub already provides the answer.

### X

Use X only as an early-warning/discovery source for very recent community signals.

Do not treat X as authoritative technical documentation.

Never use a tweet as sufficient evidence for an important technical implementation decision.

Verify important claims found on X against official documentation, upstream source, GitHub issues/PRs/releases, or another primary source.

## Rust-Specific Engineering Behavior

When working on this repository:

* respect Rust ownership and lifetime semantics rather than working around them unnecessarily
* avoid unnecessary `unsafe`
* if `unsafe` is necessary, document the invariant that makes it safe
* minimize unnecessary allocations in hot paths
* watch lock contention
* watch long-held mutex/RwLock guards
* identify blocking work inside async contexts
* avoid blindly cloning large structures to satisfy borrow-checker errors
* keep hot loops efficient
* avoid unnecessary polling
* inspect CPU-sensitive code carefully
* use strongly typed errors where useful
* preserve existing architecture unless there is a strong reason to change it

When interacting with Windows APIs:

* check return values
* correctly handle Windows errors
* verify structure initialization
* verify flags
* verify handle ownership/lifetime
* close/release resources correctly
* check Unicode/UTF-16 requirements
* verify architecture assumptions such as x64 vs x86
* verify OS-version requirements

## Debugging / Research Workflow

When a difficult Rust/Windows bug needs investigation, generally follow this workflow when relevant:

```text
problem
   ↓
inspect local code
   ↓
Serena semantic analysis if needed
   ↓
cargo check / clippy / tests
   ↓
Context7 for third-party Rust APIs
   ↓
Microsoft Learn for native Windows behavior
   ↓
GitHub for upstream regressions/issues/PRs
   ↓
live web if still unresolved
   ↓
Exa for deeper discovery if necessary
   ↓
X only for very recent community signals
   ↓
verify evidence
   ↓
implement smallest correct fix
   ↓
fmt + check + clippy + tests
   ↓
verify regression is actually fixed
```

Do not mechanically invoke every research tool for every problem.

Use judgment.

## Cross-machine development

Read [.agent/STATUS.md](.agent/STATUS.md) for the project handoff and [the development workflow](docs/operations/cross_machine_development.md) before coding. Mac owns primary source edits; Windows owns native check/build/test/run. Use `./dev` from Mac after saving source. Preserve the existing dirty work and independent Git metadata on both devices; never sync `.git`, dependencies, secrets, or generated output. Coordinate source-writing Git operations because checkout changes also sync.
