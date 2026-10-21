# Blade Ball runtime ownership

## Evidence boundary

This map records the active source graph in the `codex/bladeball` checkout. The behavior plan was written against `278230838097269834945b0230657c9c1ccecfcf`, imported from remote head `e62ea9c34cfc34c751b0c8efa8fcf`, and integrated against local implementation baseline `330f68f8a87e3a2012434894ec7e5da68df22017`.

This document is source evidence. It does not claim live Roblox acceptance, native cadence, win rate, or server acknowledgement.

## Active module graph

`apps/desktop/src/games/bladeball/mod.rs` owns the active profile modules. `auto_parry/mod.rs` owns the physics, timing, reader, latency, intent, and platform input modules. `combat/mod.rs` owns arbitration, rally tracking, the primary action ledger, cursor clash state, SoF state, and the feature schedulers.

No consolidated `.services.rs` file is wired into this module graph. Similar archived or unwired files are not runtime owners.

## Observation owners

| Concern | Active owner | Contract |
| --- | --- | --- |
| Ball and local-player observation | `auto_parry/reader` and `auto_parry/engine` | Publishes one latest `BallTelemetryDto` snapshot. |
| Global rally identity | `combat/__rally.rs` | Derives lifecycle, observation revision, exchange, motion epoch, and primary threat identity without cursor dependence. |
| Cursor-selected opponent | `combat/__cursor_clash.rs` | Supplies attack pairing and presentation context. It is not a defensive eligibility gate. |
| Ability state | `auto_parry/__dribble.rs`, `auto_parry/reader`, and `combat/__slashes_fury.rs` | Publishes observed or explicitly unknown ability state and scopes SoF charging to its ability session. |
| Local input history | `auto_parry/__input_history.rs` | Records requested events and the events actually reported as inserted. |

## Decision and action owners

| Concern | Active owner | Contract |
| --- | --- | --- |
| Primary parry timing | `auto_parry/engine` | Creates and revalidates Auto Parry intent from current geometry and timing evidence. |
| Feature arbitration | `combat/engine/update.rs` | Selects one owner for the current tick. |
| Final dispatch | `combat/engine/dispatch.rs` | Revalidates the selected action and obtains the shared primary permit at the final send boundary. |
| Primary deduplication | `combat/__action_ledger.rs` | Shares one threat token across Auto Parry, Triggerbot, and Kill Pre-Parry. Submitted and unknown submissions remain authoritative across policy changes. |
| Repeated clash input | `combat/engine/__auto_spam.rs` | Schedules current-state pulses without replaying stale debt. |
| SoF charging input | `combat/__slashes_fury.rs` | Bounds start, terminal braking, release, and handoff behavior. |
| Ability input | `combat/engine/update.rs` and `combat/engine/dispatch.rs` | Keeps ability actions separate from the primary parry token while preserving owner arbitration. |

## Platform writer

All active Blade Ball input reaches `combat/input.rs::InputDispatcher`, then `ball/service.rs::BallService`, then the `InputSink` implementation in `auto_parry/input_platform.rs`. `WindowsInput` is the only production owner that calls Win32 `SendInput`.

Automatic call sites are Auto Parry, Triggerbot, Kill Pre-Parry, Ability Triggerbot, Auto Spam, Manual Spam, SoF charging, and Anti-Phantom. These call sites may propose or schedule actions, but they do not own a second platform writer.

## Presentation owners

`__parry_visualizer.rs` renders the local-player countdown from the same ball deadline published by Auto Parry. Its input flash comes from the inserted-event history. It cannot submit input or create a second combat decision.

## Verification still required

Rust and frontend checks establish source compatibility only. Live acceptance requires a focused attached Blade Ball session, the configured 10-bot gameplay run, manual outcome evidence, and the native cadence metrics required by `AGENTS.md`.
