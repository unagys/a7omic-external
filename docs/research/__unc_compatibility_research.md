# UNC Compatibility Research

## Scope

This note defines what an accurate "100% UNC" claim can mean for the owner-controlled `RobloxPlayerBeta` test application. It does not cover injection, third-party targets, security bypasses, or target acquisition.

## Authoritative status

The original authoritative source is the official [Unified Naming Convention `NamingStandard` repository](https://github.com/unified-naming-convention/NamingStandard). Its README describes UNC as a common executor scripting API, then explicitly says that UNC has retired, that the repository may still be used as a benchmark, and that it will become outdated. GitHub marks the repository read-only and archived as of May 4, 2024.

The official organization currently exposes only [`NamingStandard`](https://github.com/unified-naming-convention/NamingStandard) and the old [`website`](https://github.com/unified-naming-convention/website). The standard repository is archived, and the README says the public website was removed. It has no tags or releases, and no maintained authoritative successor is identified by the official organization. Community forks and replacement checkers therefore must not be presented as the canonical UNC standard unless their exact source and revision are named separately.

For a reproducible legacy baseline, pin the repository to commit [`305c31e4f469c056812c9f412c9a4d78293021bc`](https://github.com/unified-naming-convention/NamingStandard/tree/305c31e4f469c056812c9f412c9a4d78293021bc), the final `main` commit before archival. The checker file itself was last changed by commit [`c675c51d45be765fe80430084fd2fa8f93840cf9`](https://github.com/unified-naming-convention/NamingStandard/commit/c675c51d45be765fe80430084fd2fa8f93840cf9) on September 10, 2022; its content at that commit is byte-for-byte identical to the final repository revision.

## What the official percentage measures

The official [`UNCCheckEnv.lua` at the pinned final revision](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/UNCCheckEnv.lua) registers each named API through `test(name, aliases, callback)`.

- A callback-backed test passes only when the named global exists and its callback completes without an assertion or runtime error.
- A missing callback is printed as "No test" and does not enter either the pass or fail counter. The checker does not even require that global to exist in this branch.
- Missing aliases increment a separate warning counter and do not reduce the success percentage.
- The displayed rate is `round(passes / (passes + fails) * 100)`.

At the pinned revision, a source-level inventory finds 106 registered names: 83 callback-backed scored checks and 23 unscored "No test" entries. Consequently, "100%" from this checker means that all 83 scored callbacks passed in that particular run. It does **not** mean that all 106 registered names exist, that every documented API behavior was exercised, or that every alias exists.

## Tested API categories

The checker groups its 106 registered names as follows. Counts are derived directly from the pinned source; "semantic" means a callback executes behavior and assertions, while "unscored/no test" means the checker neither scores behavior nor requires the named global to exist.

| Category | Registered | Semantic | Unscored/no test |
| --- | ---: | ---: | ---: |
| Cache | 5 | 5 | 0 |
| Closures | 10 | 9 | 1 |
| Console | 6 | 0 | 6 |
| Crypt | 7 | 7 | 0 |
| Debug | 11 | 11 | 0 |
| Drawing | 7 | 6 | 1 |
| Filesystem | 11 | 10 | 1 |
| Input | 10 | 1 | 9 |
| Instances | 12 | 11 | 1 |
| Metatable | 6 | 6 | 0 |
| Miscellaneous | 8 | 5 | 3 |
| Scripts | 11 | 11 | 0 |
| WebSocket | 2 | 1 | 1 |
| **Total** | **106** | **83** | **23** |

The official `api` directory further documents the intended contracts by topic, including [cache](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/cache.md), [closures](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/closures.md), [cryptography](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/crypt.md), [debug state](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/debug.md), [filesystem](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/filesystem.md), [instances](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/instances.md), [metatables](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/metatable.md), [scripts and runtime state](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/scripts.md), and [WebSocket](https://github.com/unified-naming-convention/NamingStandard/blob/305c31e4f469c056812c9f412c9a4d78293021bc/api/WebSocket.md). Passing the checker is weaker than proving every documented precondition, return value, side effect, failure mode, and cross-call invariant in those contracts.

## Required claim format

An auditable compatibility claim should be phrased as:

> `83/83 scored checks passed using official UNCCheckEnv.lua from NamingStandard@305c31e4f469c056812c9f412c9a4d78293021bc on <target build ID>, <agent build ID>, and <date>. The checker also reported <N> unscored entries and <N> missing-alias groups.`

The evidence bundle should retain:

- the exact checker commit and SHA-256 of the executed file;
- the exact owner-controlled target binary/build identity and internal agent build identity;
- the raw, complete console output, including failures, no-test entries, and alias warnings;
- the target state required by tests, such as a local character and scripts referenced by the checker;
- network availability and endpoint outcomes for HTTP and WebSocket tests;
- a second contract suite for the 23 unscored entries and for documented semantics that the official checker does not exercise.

This pinning is necessary because test behavior depends on the checker revision, the target runtime, live object state, network services, and the executor implementation. A list of exported function names or stubs is not equivalent to a semantic run. Likewise, the UNC percentage says nothing about whether execution is internal, how the agent is loaded, sandbox safety, stability, or compatibility with arbitrary scripts; those are separate properties and require separate evidence.

## Legacy UNC versus current sUNC

The separately maintained [sUNC documentation](https://github.com/sUNC-Utilities/docs.sunc.su) calls sUNC "senS' Unified Naming Convention" and explicitly describes original UNC as outdated and unsuitable for deep environment testing. This is a successor benchmark, not a maintained revision of the original UNC. For a dated documentation baseline, pin sUNC documentation commit [`0eacf1919d556476efa668ee98d914ff0bfbb52b`](https://github.com/sUNC-Utilities/docs.sunc.su/tree/0eacf1919d556476efa668ee98d914ff0bfbb52b).

The pinned [sUNC introduction](https://github.com/sUNC-Utilities/docs.sunc.su/blob/0eacf1919d556476efa668ee98d914ff0bfbb52b/docs/About/what-is-sunc.md) says its actual test script is obfuscated. Its [V2 result rules](https://github.com/sUNC-Utilities/docs.sunc.su/blob/0eacf1919d556476efa668ee98d914ff0bfbb52b/docs/About/test-results.md) require execution in the official sUNC testing game and cryptographically signed server results. Therefore, a local run inside the owner-controlled `RobloxPlayerBeta` test application cannot honestly be labeled an official "100% sUNC V2" result. It can claim conformance to a pinned set of public sUNC API contracts, but an official score requires the official test environment and a verifiable signed result.
