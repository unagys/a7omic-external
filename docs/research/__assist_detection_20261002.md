# Assist Singularity and Dribble detection

Research date: 2026-10-02. Scope: opponent activation warnings, one parry for a ball released by Singularity, and a red character overlay only during Dribble use. This note records observed client state and a proposed detector contract. It does not establish server acceptance, successful parries, or visible overlay behavior.

## Evidence and result

The strongest available evidence is the bounded, read-only [live marker capture](../../work/assist_detection_20261002_01a0fb19/markers_01.jsonl), recorded by [capture.py](../../work/assist_detection_20261002_01a0fb19/capture.py). It observed Roblox `version-02c37bc51a384b8f`, PID 64732, from 19:54:25.447 to approximately 19:57:25 Asia/Bangkok. The complete file contains 465 JSONL lines, 464 changed snapshots, 6,467,222 bytes, and SHA-256 `3075810f632d8ced1f1ee04e49fea26b3d9ed9f09171a27bb8502f2e3bca8b34`. Actor names are aliases. The user could not arrange or phase-confirm opponent casts. The collector did not launch A7OMIC or inject game input. [Local capture and collector](../../work/assist_detection_20261002_01a0fb19/)

Ten transitions into character `Ability = "Dribble"` and three transitions into `Ability = "Singularity"` were observed. These are observed string transitions, not independently confirmed counts of ability casts. The collector filters players by equipped ability before reading their character, so it is not a complete ability-independent roster audit. [Raw capture](../../work/assist_detection_20261002_01a0fb19/markers_01.jsonl)

| Signal | Observed evidence | Consequence |
| --- | --- | --- |
| Character `Ability = "Dribble"` | Appears transiently, then becomes the empty string | Useful current-use candidate for the requested red overlay |
| `DribbleDebounce` | True during several uses, but absent while `Ability = "Dribble"` in lines 256–257, 265–267, and 293–296 | Do not require it as the sole active marker |
| Character `DRIBBLE_IMMUNITY` child | Can appear before the active string or after it has disappeared, including line 106 | Immunity presence alone does not define the requested active interval |
| Character `Ability = "Singularity"` | Co-occurs with `SpeedAbility`, `PassiveLock_Singularity`, and `IS_EVENT_SINGULARITY` | Useful activation candidate for sound or the 0.3-second white overlay |
| `SingularityInOrbit` | True in two observed episodes, but not observed in the second episode | Its absence from a snapshot does not prove that a cast never captured a ball |
| Generic `AbilityActive` | Remains true with `Ability = ""` and `LastAbilityUsed = ""`, for example lines 115–124 | Reject as a stand-alone active-ability signal |
| Equipped ability | Present before and after the transient active string | Identifies loadout, not current use |

Every row above is based on the [raw capture](../../work/assist_detection_20261002_01a0fb19/markers_01.jsonl). Numeric line references are one-based JSONL record numbers.

## The Singularity release boundary is not the first empty string

The first observed episode shows the following ordering on the same character model:

| JSONL line | Time from capture start | State |
| --- | --- | --- |
| 84 | 24.948 s | `Ability = "Singularity"`, passive/event markers true |
| 92 | 31.034 s | `SingularityInOrbit = true` |
| 93 | 33.514 s | `Ability = ""`, but `SingularityInOrbit`, passive and event markers still true |
| 94 | 33.573 s | Returned attribute dictionary empty |

The second observed episode also retains passive/event markers after the active string becomes empty. Line 307 has the empty string with both markers true, line 310 no longer includes those two markers, and line 317 returns an empty dictionary. These sequences rule out treating the first empty active string as confirmed ball release. The capture contains no synchronized ball identity, target, velocity, or release event, so it cannot bind these character transitions to a particular incoming ball. [Raw capture](../../work/assist_detection_20261002_01a0fb19/markers_01.jsonl)

An empty dictionary is weaker evidence than an explicitly decoded empty string. The [external attribute reader](../../tools/bladeball_recorder/__world.py) discovers addresses at one-second intervals, validates cached ancestry and tags, and drops invalid entries while returning the remaining dictionary. A cache invalidation can therefore yield a partial or empty dictionary. The capture does not annotate completeness, and `{}` must not independently be promoted to authoritative attribute removal. [Reader implementation](../../tools/bladeball_recorder/__world.py)

## Public primary-source findings

Roblox documents that `GetAttribute` returns the assigned value, or `nil` when no attribute is assigned. `GetAttributes` returns non-nil values in a dictionary. Setting an attribute to `nil` removes it. This makes an assigned empty string different from an absent attribute. The native Lua API's guarantees do not make a partial external memory read equivalent to a successful `GetAttributes` call. [Official Roblox API source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/Instance.yaml), [attribute guide](https://create.roblox.com/docs/scripting/attributes)

Roblox offers an in-engine attribute-change signal. An external reader cannot claim it has subscribed to that signal. Roblox also documents that client object replication order is not guaranteed. If streaming is enabled, objects may be temporarily removed and parented to nil without ordinary destruction. Do not interpret a missing or replaced character as an ability release. This research did not establish Blade Ball's current streaming configuration. [Official Roblox API source](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/Instance.yaml), [instance streaming](https://create.roblox.com/docs/workspace/streaming)

The [first-party Blade Ball page](https://www.roblox.com/games/13772394625/Blade-Ball) confirms the game owner and general ability controls, but does not publish a contract for the internal Singularity or Dribble attributes. Searches for exact markers found no public game-owner source establishing their current activation/release semantics. This is a search result, not proof that no such source exists.

A [third-party bytecode inventory](https://github.com/robloxscripter6245366542/roblox-lua-obscator/blob/f4fafd6d79d91f3417683502639d95268b64feb0/BladeBall_ParryConstants.md) lists `SingularityInOrbit` as a recovered string. It does not show the instruction flow that assigns or clears it, or prove an actor-to-ball relationship. This is a discovery hint and is not the authority for automatic input. Public script snippets, wiki cooldowns, and visual demonstrations were not used to infer marker lifetimes.

The existing [local detector](../../apps/desktop/src/games/bladeball/auto_parry/reader/helpers.rs) checks a direct child named `SingularityCape`. Another retained reader checks it under the local root part. The capture enumerates only the character model's first 64 direct children, not root-part descendants. No direct cape in those snapshots cannot disprove a cape below a root part, and the old local-player check does not establish opponent release semantics. [Collector](../../work/assist_detection_20261002_01a0fb19/capture.py), [retained reader](../../apps/desktop/src/games/bladeball/auto_parry.services.rs)

## Proposed conservative implementation contract

The following rules are engineering recommendations derived from the observed gaps, not documented Blade Ball guarantees:

1. Keep activation, holding/orbit, release, inactive, and unknown distinct. Use an exact, typed character `Ability` value for activation notifications. A generic active flag, cooldown, immunity child, or equipped loadout must not independently mark the ability active.
2. For Dribble, render the observed actor red only while a validated current character reports `Ability = "Dribble"`. Clear on a validated different/empty value. Do not retain a highlight through stale or unknown state. This is a candidate visual contract pending phase-confirmed gameplay comparison.
3. A Singularity sound or white overlay may fire once per observed activation. Use a monotonic expiry for the user-requested 0.3-second duration and the existing presentation frame clock. Do not sleep a rendering/control thread or restart the flash on each active sample.
4. For the narrow Auto Parry option, a character activation alone is insufficient. Track a known caster and the same real ball through a validated holding/orbit phase and a subsequent release candidate. Then require the existing fresh incoming-local-target, timing, focus, cooldown, and input guards before one parry. Consume the opportunity once. Do not turn the setting into continuous Auto Parry.
5. If the holding/release association is unavailable, skip automatic input. An active string becoming empty may contribute to a release candidate, but it cannot bypass an observed true orbit/lock marker or substitute for ball evidence.
6. Bind cached state to the attached session, player identity, character model, parent, attribute header, and ball/pass generation. Death, respawn, reparenting, address reuse, ball replacement, a changed pass, simultaneous ambiguous casters, and unknown reads must cancel the one-shot opportunity. Character disappearance is not release.
7. Reuse shared player identities and projection. Discover only needed attributes on a bounded latest-only worker, validate cached ownership/header directly, and distinguish a complete validated absence from pending discovery or unreadable memory. Disabled detection must perform no discovery. Never add recurring broad child/descendant scans to combat or presentation.

The observation supports candidate activation settings without inventing internal names. Phase-confirmed active/release behavior, correct caster-to-ball association, one-parry consumption, visible 0.3-second flash, Dribble tint lifetime, and the required live cadence gate remain unverified. Dev mode was not started for this research.

## Review of the proposed release guard

The proposed narrow path is consistent with the conservative contract: observe exact `Ability = "Singularity"` for activation warnings, arm only with a known caster's `SingularityInOrbit = true` and that same real ball targeting the caster, then require explicitly empty `Ability`, orbit/passive lock false or conclusively absent, and a direct observed caster-to-local target transition. Fresh incoming motion, known cooldown readiness, and the existing keyboard input guard/ledger must also accept the attempt. Character/ball replacement, an intermediate other target, and unknown selected signal reads cancel it. These rules are a proposed inference from [character observations](../../work/assist_detection_20261002_01a0fb19/markers_01.jsonl), not a verified game release API.

Three evidence risks remain:

- A target equal to the caster plus an orbit attribute is stronger than activation alone, but this capture did not read ball state. It has not established that the ball target stays on the caster during every valid orbit. Missing that combination must skip the automatic action rather than broadening the contract.
- A direct transition is direct in the observed sample stream. Sampling can miss intermediate targets. Keep the character and ball observations fresh, record the arm/pass generation, reject known sampling gaps or discontinuities, and do not describe the inferred transition as server-confirmed causality. Roblox's [replication-order limitation](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/Instance.yaml) also means a legitimate release can be skipped when marker cleanup and target updates arrive in an inconvenient order.
- Conclusive absence requires a complete bounded catalog with readable entry keys and a stable header/ownership before and after the read. Truncation, undecodable keys, invalid bounds, or changing headers mean unknown. Only selected signal values require type decoding. The current capture's partial dictionaries are not such absence proofs. [External reader](../../tools/bladeball_recorder/__world.py)

Reserve the one-shot opportunity when enqueueing, before the next frame can enqueue it again. Any sent parry key-down, including a partial receipt, consumes the attempt and permits only input release afterward. A receipt with zero dispatched input must not be reported as a completed parry. Whether to retry a proven zero-input rejection is an explicit reducer policy, and it must never outlive the same fresh opportunity.

Recommended focused cases:

| Case | Expected result |
| --- | --- |
| Repeated readable active strings over many frames | One activation warning, no repeated flash extension |
| Active, unknown, active on the same character without verified inactivity | No second activation warning caused solely by a cache miss |
| Active string becomes empty while orbit or passive lock remains true | No release parry |
| Valid orbit and same ball targeting caster, then markers inactive and ball incoming directly to local | Exactly one guarded keyboard parry opportunity |
| No orbit witnessed, wrong caster target, false `realBall`, or ambiguous multiple casters | No arm |
| Intermediate other target, ball/pass replacement, caster respawn/death, focus loss, disabled setting, or profile/session change | Cancel the arm and any queued guarded request |
| Empty/false selected values versus wrong types, unreadable entry, partial catalog, over-bound catalog, or header change | Only complete typed inactive evidence can pass release checks |
| Marker and ball snapshots arrive in opposite orders or one is stale | Fail closed without combining stale state into release |
| Repeated incoming frames, partial key-down receipt, zero-input rejection, or delayed completion | No duplicate queued/sent parry and accurate attempt/completion accounting |
| Ball leaves local target after release before dispatch | Guard rejects the obsolete job |
| Dribble remains equipped but inactive, immunity outlives use, debounce disappears during use | Red only for validated exact active `Ability` |
| Disabled detector, repeated cache-hit ticks, catalog replacement, or missing attributes | No discovery when disabled, bounded rediscovery off hot paths, direct ownership/header validation on cache hits |

Reducer/reader tests would validate these implementation rules. They would still not establish gameplay success, warning presentation, or display cadence.

## Source implementation

The [Assist settings](../../apps/desktop/src/settings/types/assist.rs) and [control panel](../../apps/frontend/src/landing/games/bladeball/combat/__assist.tsx) now expose disabled-by-default Singularity and Dribble detectors. Singularity response is one of `sound`, `white_flash`, or `auto_parry`. Existing timing cues and cooldown protection remain independently configurable.

The [signal worker](../../apps/desktop/src/games/bladeball/assist/signals.rs) receives the shared player roster and the already-validated local character's Alive parent. It does not discover characters through a separate Alive traversal. Requests and results use one replaceable mailbox, retain only the current scope, and reject stale or over-bound rosters. An inactive worker has no pending memory job.

The [complete attribute catalog](../../apps/desktop/src/platform/roblox/attributes.rs) validates bounded vector headers, every entry key, names, and ownership before absence can count as inactive evidence. Cached reads validate existing bindings without enumerating instance children. Missing, unreadable, malformed, and unsupported legacy lane layouts remain distinct from conclusive absence. Selected signal type tags must remain unchanged after their first readable sample. A full absent `Ability` is represented separately from an assigned empty string.

The release reducer requires a witnessed orbit on a known caster and the same real ball targeting that caster. It waits for complete inactive orbit/passive evidence and a fresh local incoming pass, then uses the ordinary preferred physical lead instead of the advanced manual cue. A [guarded keyboard pulse](../../apps/desktop/src/games/bladeball/assist.rs) rechecks the hotbar cooldown, current local ball, focus, input policy, and held key. Reserving/consuming the opportunity before dispatch and the [shared action ledger](../../apps/desktop/src/games/bladeball/combat/__action_ledger/reservation.rs) prevent repeats after complete or partial submission. This remains a conservative causal inference, not a verified game-owner release contract.

The [white flash](../../apps/desktop/src/games/bladeball/assist/presentation.rs) is an opaque overlay over the game area for 300 ms, measured from a single activation edge. It follows the existing native presentation path. Active Dribble identities request full part motion only for matching player/character generations from the shared motion worker. Their red body-part overlay reuses the existing player projection. No separate avatar discovery or motion loop is added.

Native gameplay, audio/overlay appearance, successful parries, and the attached display-cadence gate remain unverified. The user requested that development mode stay off. Read-only marker capture and source tests cannot replace those checks. Capture and command receipts are retained in [the task workspace](../../work/assist_detection_20261002_01a0fb19/).

## Validation receipts

| Check | Result |
| --- | --- |
| Frontend `bun.cmd run typecheck` | Passed |
| Frontend `bun.cmd run build` | Passed, with the existing large-chunk warning |
| Assist and settings-store frontend tests | 16 passed |
| Native Assist tests, including signal reads and release reducer | 38 passed |
| Complete attribute catalog tests | 6 passed |
| Shared player-motion tests | 21 passed |
| Action ledger tests, including partial Singularity input | 8 passed |
| Native library check | Passed |
| Final native Clippy | 0 errors, 140 warnings; inspected complete diagnostics, no warning on new behavior |
| Canonical spacing and idempotence checks | 27 source/test owners passed |
| Attached gameplay and display cadence | Not run; development mode remains off |

The read-budget test first recorded 5,617 memory reads across 100 fixture samples. Reusing the already-validated key pointer removes the duplicate key read during catalog-name validation. The final suite passes the fewer-than-5,500-read gate and the bounded discovery/header checks. This is a fixture result, not measured Roblox performance. The global Blade Ball/full-crate suite was not run.
