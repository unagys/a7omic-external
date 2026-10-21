# Blade Ball Assist

Assist keeps parry manual. Cooldown Protection may submit the currently equipped ability when a measured parry cooldown cannot finish before a verified incoming ball. A submission receipt records local input delivery, not a successful parry, defensive effect, or rescue.

## Controls and persistence

The active V2 page is `Combat > Assist`, owned by `apps/frontend/src/landing/games/bladeball/combat/__assist.tsx`. Settings use the active flat `AppSettings.assist` contract and are saved by global settings, scoped Blade Ball configs, and V3 config payloads.

| Control | Default | Range |
| --- | --- | --- |
| Assist binding | Disabled, no key, Toggle | Hold / Toggle |
| Cooldown Protection | Enabled | On / Off |
| Timing Cue | Visual + Sound | Off / Visual / Sound / Visual + Sound |
| Cue Advance | 100 ms | 0–200 ms |
| Rescue Lead | 180 ms | 0–500 ms |
| Sound Volume | 30% | 0–100% |

Old configs default to Assist disabled. Enabling Assist clears automatic parry, trigger, ability trigger, spam, and automatic camera toggles while retaining their tuning. Settings patches and hotkeys cannot reactivate those toggles while the Assist binding is enabled, including when its Hold key is released. Turning Assist off leaves the automatic toggles off.

## Runtime

`apps/desktop/src/games/bladeball/assist.services.rs` owns Assist behavior, hotbar discovery, sampling, native audio, cue drawing, and focused tests. Both combat modes publish the shared motion estimate and timing envelope without enabling Auto Parry or producing its input intent.

Protection uses conservative TTI and a measured cooldown ramp. The margin is shared hard lead plus one actual display frame. A rescue requires `remaining_cooldown + margin >= tti` and `tti <= max(rescue_lead, margin)`. Static or unavailable cooldown progress, missing readiness, missing key, stale motion, invalid trajectory, and predicted returns do not authorize input.

Hotbar discovery runs on a latest-only worker. It caches `PlayerGui > Hotbar > Block/Ability`, their gradients, and the mapped ability key label. Sampling validates ownership and identity with direct reads. The label's text determines the ability key. Its mapped object name does not determine the submitted key. Missing paths retry at bounded intervals without GUI enumeration on cached sampling ticks.

The native KeyPulse dispatcher rechecks the live ball and character, hotbar readiness, cooldown risk, focus, manual key ownership, input pause, and settings revision before insertion. Ability input has its own reservation in the existing rally ledger. Complete and uncertain submissions remain deduplicated through transient missing observations. Only an explicit zero-insertion result permits the ledger's existing bounded retry. Verified target departures or physical outbound/return legs establish a new manual threat.

Unsent work is revoked on policy changes, target changes, character replacement, focus loss, menu opening, detach, or disabling Assist. No Assist path submits a parry, spam, or camera movement.

## Cues

The native overlay draws a small ring and text near the crosshair from the latest snapshot on each eligible display frame. Known non-local targets hide it. Fresh valid states are WAIT, PREPARE, PARRY, COOLDOWN, or ABILITY. Uncertain or stale states become UNKNOWN.

The countdown window begins 900 ms before the cue deadline. PREPARE begins 250 ms before it. Cue Advance adjusts the shared preferred lead within hard and acceptance lead bounds. PARRY requires the deadline, valid motion, and a ready parry cooldown. Active cooldowns never produce a parry tone.

PREPARE, PARRY, and ability submission have distinct short tones, consumed once per physical threat. Cue mode changes do not replay elapsed edges. Audio uses a native latest-only worker with memory WAV data. The buffer remains alive until playback is stopped, return values are checked, and audio errors do not block visual output. See [Microsoft PlaySound documentation](https://learn.microsoft.com/en-us/previous-versions/dd743680(v=vs.85)).

## Verification state

Source implementation and frontend validation are present. Native validation and gameplay acceptance remain outstanding. This document is not a runtime acceptance receipt.

Completed checks on September 27, 2026:

- All four Assist UI tests passed, covering legacy snapshots, defaults, all cue choices, keybind, Hold mode, tuning, persistence, and automatic-input exclusivity.
- The focused Combat Assist route test passed, with 22 unrelated cases skipped.
- Frontend `bun.cmd run typecheck` passed after the repository path migration.
- Frontend `bun.cmd run build` passed. Vite reported its standard large-chunk warning.
- The Assist owner parsed and passed baseline Rustfmt checking before repository-required outer function spacing was reapplied.
- Scoped diff whitespace checks passed. Serena error diagnostics returned no errors for the inspected owners. These checks do not replace Cargo compilation or Rust test execution.

The owner includes 21 focused Rust tests for timing risk, unknown or static cooldowns, readiness, manual input, curve/stale/other-target cases, object replacement, cache-read counts, manual threat progression, receipt deduplication, cancellation, mode-change audio behavior, shared observations in both modes, settings exclusivity, and scoped config round trips. Test compilation initially exposed two obsolete offset references and two receipt assertions, which were corrected. The next compilation stopped because concurrent formatting replaced `src-tauri/src/runtime/window.rs` with Rustfmt configuration text. No Rust test result is claimed.

Two failures were observed in a broader frontend run outside the Assist assertions: the older Humanizer label expectation and the exact Universal navigation expectation that excludes the concurrent Avatar page. They were not changed by this task.

## Storage and remaining gates

The initial relevant volumes were below the 30 GiB floor in `MEMORY_MANAGEMENT.md`. This task removed verified inactive compiler entries and two manifest-matched generated targets, reclaiming a measured net 5.01 GiB on D:. Source, investigation captures, unrelated work, and the existing dev app were retained. A later external recovery brought C: to about 40 GiB and D: to about 154 GiB, independently verified before builds resumed. This task does not attribute that larger recovery to its cleanup. Space must be measured again before further builds.

The existing native process was inspected without restarting it. Its local bridge reported a stopped runtime, a profile error, and no Assist settings contract. It cannot provide acceptance evidence for the updated feature.

Retained cleanup inventories, allowlists, results, and source inspection scripts are under `work/assist/`.

Once every relevant output and system volume has at least 30 GiB plus estimated build headroom, and shared target writers are serialized:

1. Preserve the completed frontend checks unless subsequent changes require rerunning them.
2. After the shared runtime source is repaired, run scoped Rust format, check, Clippy, and `cargo test --manifest-path apps/desktop/Cargo.toml --lib --no-default-features games::bladeball::assist::tests`. Keep the configured target and respect the repository's function-spacing convention. Fix failures before native acceptance.
3. Use a task-owned rebuilt native session with Blade Ball active, Auto Parry off, manual parry, and an equipped ability. Validate Visual, Sound, and Visual + Sound, as well as Off, keybind Hold/Toggle behavior, focus/menu cancellation, and configured persistence.
4. Record ability name, measured cooldown/TTI, native submission outcome, and actual gameplay outcome separately. Confirm protection against the particular equipped ability. Rescue Lead does not assume a shared startup time, duration, or defensive effect.
5. Run the focused active-profile cadence gate for at least 10 seconds on the highest detected display. Record refresh Hz, present FPS, present p50/p95, render/control/maintenance p95, snapshot age, and dropped-frame delta. Apply the acceptance thresholds in `AGENTS.md`. A configured cadence or passing build is insufficient evidence.
