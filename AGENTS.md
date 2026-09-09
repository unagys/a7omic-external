# Repository Agent Instructions

## Language

Everything written to the repository must be in English, including source code, comments, strings, tests, and documentation.

## Project layout

This repository contains the A7OMIC Windows application, its active V2 control panel, native runtime, release tools, and explicitly archived reference code:

```text
v2_ui_beta/       active React/TypeScript control panel
src-tauri/        active Tauri host, runtime, overlay, and game domains
crates/           shared Rust crates
bootstrapper/     installer and launcher
tools/            release and repository tooling
scripts/          repository automation
docs/             maintained documentation
archive/          retired code and reference snapshots only
```

* Treat `v2_ui_beta` as the only active frontend. Root UI V1 is archived under `archive/ui_v1` and must never be imported or built.
* Keep reusable UI in `v2_ui_beta/src/components`, page composition in `v2_ui_beta/src/landing`, and shared data or helpers in `v2_ui_beta/src/lib`.
* Keep game-specific Rust behavior under `src-tauri/src/games/<profile>` and shared runtime behavior under `src-tauri/src/runtime` or `src-tauri/src/shared`.
* Do not add new active source roots at the repository top level. Retired implementations belong in `archive`, never beside production modules.
* Do not use `archive` code as a build input or runtime dependency.

## Naming

* Use lowercase `snake_case` for folders and source filenames.
* Consolidated Rust domain files may use `<domain>.services.rs`, `<domain>.static.rs`, and `<domain>.tests.rs`. Use `#[path]` to preserve their logical module names.
* Game folders must use one complete `.services.rs` owner per feature or engine concern. Keep private helpers and focused tests inside that owner instead of creating a file for each function, reader, worker, or test case.
* Keep game entry files as short ownership maps. Use `#[path]` for one logical module per owner and root-level `include!` only when one physical feature owner must preserve several existing sibling module names.
* Prefix feature and component source files with two underscores, for example `__hero.tsx` and `__navigation.ts`.
* Prefix exported React components with `__` and keep the remainder PascalCase, for example `__NorthstarHero`.
* Use module-level `__double_underscore` prefixes for constants.
* Name project-owned Rust constants and statics in lowercase `__snake_case`. Preserve external library identifiers and upstream trait contracts.
* Keep cohesive services together instead of creating files for individual types, events, or short helpers. Extract shared behavior when real callers reuse it, and keep implementation details private.
* All function names must be lowercase.
* Prefer lowercase `snake_case` for functions, for example `load_config`, `get_user`, `handle_click`, and `__render_dock`.
* Never use PascalCase or camelCase for regular function names.
* React components are the exception and may use PascalCase as described above.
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

## Formatting

* Align `=` signs in multiline declarations and JSX props.
* Leave one blank line immediately after every function's opening `{` and immediately before its closing `}`.
* Leave one blank line immediately after `return (` and immediately before its closing `);`.
* Leave one blank line inside multiline constant objects and arrays, above the first item and below the last item.
* Keep one blank line between function declarations.
* Use one-line lowercase `/**BEGIN ... */` markers above exported functions.
* Keep new comments lowercase, short, blunt, and English-only. See "Comment style (unfiltered dev mode)" for tone guidance.
* Skip filler, slurs, and jokes that make the code harder to maintain. Mild profanity is fine when it fits naturally.
* Do not use separator-style comments.

## Comment style (unfiltered dev mode)

### Core rule

Comments can sound like a developer running on fumes.

Keep them short, honest, and human.

Explain why, not what.

### Never

* Do not explain obvious code.
* Do not write tutorial comments.
* Do not sound like ChatGPT.
* Do not over-document.
* Do not write corporate comments.
* Never use verbose `/** @description ... @param ... @returns ... */` blocks. Leave a short lowercase comment instead.

Bad:

```ts
// calculate the total price.
```

```ts
// loop through the array.
```

```ts
// return the result.
```

### Personality

Comments may contain:

* sarcasm
* frustration
* jokes
* mild profanity
* self-notes
* "future me" messages

Understandable is enough. Do not polish the life out of it.

Examples:

```ts
// fuck this API

// why the hell does this work

// don't touch this shit

// future me, good luck

// this is cursed

// somehow this fixes it

// no idea why this works

// blame safari

// windows being windows

// thanks apple

// thanks chrome

// backend moment

// legacy garbage

// cursed but stable

// ugly as fuck

// this ain't pretty

// not worth rewriting

// todo: unfuck this

// fixme: race condition from hell

// hack: third-party bullshit

// yes... this is intentional

// trust me bro

// please don't optimize this

// if you remove this, everything dies

// one more edge case...

// another edge case...

// this api lies

// don't ask

// ask backend

// ask god

// welcome to hell

// survived another refactor

// todo: kill this later

// temporary... probably forever

// tech debt++
```

### Optional slang

Use sparingly:

```ts
// bruh

// bro...

// lmao

// tf?

// wtf

// ffs

// yikes

// rip

// gg

// welp
```

### Avoid

Do not force profanity into every comment. Use it only when it feels natural.

A codebase with one funny comment every few hundred lines feels human. A codebase where every comment says "fuck" feels generated.

### Final rule

If the code is obvious, write no comment.

If the code is confusing, write the comment you would leave for your future self at 2 AM.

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
* A build or configured target rate is not smoothness evidence. Validate a focused, attached, active profile against the highest detected display for at least 10 seconds and record `refresh_hz`, `present_fps`, present p50/p95, render p95, control p95, maintenance p95, snapshot age, and dropped-frame delta.
* The live cadence gate is red when rounded `present_fps` is below rounded `refresh_hz`, present p50 exceeds the frame budget by more than `1us`, present p95 exceeds `1.10x` the frame budget, any hot-path p95 exceeds the frame budget, or dropped frames increase during the validation window. A lower target requires the user's explicit approval.

## Change discipline

* Match existing patterns before introducing a new one.
* Keep reusable components independent from page-specific copy and data; pass page-specific values through props.
* Run `bun.cmd run typecheck` and `bun.cmd run build` from the affected frontend package after source changes.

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
