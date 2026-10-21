# Matcha External Universal Parity Research

September 13 update: the [six-showcase UI inventory](__matcha_showcase_inventory.md) and the pinned [32-page GitBook contract](../assets/__matcha_luavm_contract.json) now drive the comparison. The original September 9 source review remains below for provenance. Runtime parity still requires feature-specific live receipts.

## Scope

This note checks the public Matcha feature baseline against the current A7OMIC Universal source through **September 13, 2026**. Only Matcha-controlled or Matcha-branded sources are used for Matcha feature claims. No Matcha binary or buyer-only Discord channel was tested.

The comparison separates three different things:

1. Matcha's publicly advertised built-in controls.
2. Matcha's separately documented LuaVM primitives.
3. A7OMIC controls and native paths visible in the current dirty checkout.

Source presence is not live acceptance. A7OMIC still needs a controlled native attach before any runtime-parity claim is final.

## Conclusion

**A7OMIC now covers Matcha's public built-in categories and registers the complete public GitBook LuaVM contract. Exact live behavior is still feature-specific.**

A7OMIC covers Matcha's advertised aim assist, ESP, speed, fly, freecam, silent aim, decompiler, server-sided Desync, Timer, and external-overlay categories. Universal also includes Backtrack, Hitbox Extender, Target Hovering, Click TP, Custom Sky, custom NPCs and teams, server browsing and hopping, player actions, music, Array List, Lag Notifier, Damage Reticles, Trigger Bot, prediction, richer ESP, world controls, input utilities, macro recording, Target HUD, crosshair, and FastFlags.

The formerly recorded source gaps are implemented. The decompiler has a user-facing Lua workspace path, Desync is always server-sided and restores its reserved FastFlags and motion leases, and Timer applies verified integer world-step overrides with rollback. The external LuaVM provides code loading, an emulated Roblox object model, Drawing, V2 UI binding, input primitives, bounded HTTP, a capability-rooted workspace, GC value editing, and opt-in raw memory access.

This does not establish side-by-side equivalence with a Matcha binary. Matcha's public material does not publish enough implementation detail to reproduce every product quirk, and external emulation cannot supply Roblox-native signals, simulation phases, remotes, or private engine calls.

## Current Matcha built-in baseline

The current [Matcha product hub](https://matchalatte.win/) and its live [application bundle](https://matchalatte.win/assets/CM1AxAB1.js) publish this concrete feature set:

| Tier | Publicly named capability | Detail published by Matcha |
| --- | --- | --- |
| Normal | Aim assist | Configurable aim / smooth aimbot |
| Normal | ESP | Outlines, boxes, and distance |
| Normal | Movement | Speed, fly, and freecam |
| Normal | External overlay | Insert-key menu; explicitly described as not a Lua executor |
| Normal | Decompiler | Advertised as built in |
| Normal | Multi-game support | Claimed, but no public supported-game matrix is provided |
| Pro | Desync | Advertised as `server-sided`; no public mechanics or acceptance evidence is provided |
| Pro | Timer | Advertised to speed up actions and movement |
| Pro | Silent Aim | Advertised as `Magic Bullet` |
| Pro | Early access | Early access to new features |

The hub currently lists Normal at USD 12.50 lifetime and Pro at USD 22 lifetime. Purchase, redemption, downloads, tutorials, updates, and support route through the Matcha Discord.

The public hub does **not** name Trigger Bot, skeletons, tracers, names, health, weapons, off-screen indicators, object ESP, radar, a macro recorder, world controls, or a complete built-in toggle inventory. These must not be attributed to Matcha's shipped menu from public first-party evidence alone.

The site provides no dated changelog, version number, supported-game table, or independently auditable update history. `Undetected`, `server-sided`, `fast updates`, and `24/7 support` remain vendor claims rather than verified behavior.

## MatchaScripts/LuaVM: separately published capability

The current [MatchaScripts hub](https://matchascripts.com/) lets creators publish Matcha scripts by game and directly links the current [MatchaScripts Docs](https://docs.matchascripts.com/). The docs say Matcha externally emulates Roblox APIs instead of internally hooking them and lacks direct access to private engine APIs. They publish these concrete primitives:

- code loading, decompilation, script enumeration, bytecode/hash access, world-to-screen, notifications, ping/time/type helpers, environment control, and Base64 through [globals](https://docs.matchascripts.com/globals);
- console, keyboard, mouse, clipboard, Roblox-focus, and input-routing operations through [console and input](https://docs.matchascripts.com/console);
- workspace-scoped file and folder operations through the [file system API](https://docs.matchascripts.com/filesystem);
- synchronous HTTP GET/POST plus JSON support through [HTTP](https://docs.matchascripts.com/http) and the emulated HttpService;
- Roblox-like DataModel, Workspace, Players, Player, Instance, BasePart, Humanoid, Camera, RunService, GUI, mesh, mouse, and input-event wrappers through [classes](https://docs.matchascripts.com/classes);
- Square, Line, Circle, Text, Triangle, and Image screen primitives through [Drawing](https://docs.matchascripts.com/drawing);
- tabs, sections, toggles, keybind modes, integer/float sliders, combos, buttons, color pickers, and text inputs through [UI widgets](https://docs.matchascripts.com/ui/widgets);
- opt-in unsafe process base/read/write through [memory](https://docs.matchascripts.com/memory), plus named Lua-GC lookup and mutation through [garbage collector APIs](https://docs.matchascripts.com/gc).

The official-style [Aimbot and ESP UI example](https://docs.matchascripts.com/ui/examples) demonstrates menu controls for Aimbot, team check, hitbox, FOV, smoothing, Silent Aim, hitchance, weapon toggles, ESP box/visibility/name/health/distance, and colors. It demonstrates what scripts can build with the UI/API surface; it does **not** establish those rows as maintained Matcha built-in Universal toggles.

The older branded [Matcha GitBook](https://matcha-latte.gitbook.io/matcha/) independently describes the same external-emulation model, but it is less complete and is not linked from the current product hub. It remains corroborating historical documentation, not the primary September 9 API inventory.

## Current A7OMIC source comparison

| Area | Current A7OMIC source | Matcha public built-in baseline | Result |
| --- | --- | --- | --- |
| Aim assist | Aimbot with output method, target part, team/visible checks, sensitivity, smoothing, prediction, FOV gating, and presets (`v2_ui_beta/src/landing/__universal_combat.tsx:446`) | Configurable aim / smooth aimbot | A7OMIC broader in published control depth |
| Silent Aim | Target part, team/visible checks, prediction, FOV, activation, and runtime status (`v2_ui_beta/src/landing/__universal_combat.tsx:475`) | Pro Magic Bullet | Category parity in source; behavior was not compared live |
| Trigger Bot | Hit-area, team/visible checks, delay, hold, cooldown, and FOV (`v2_ui_beta/src/landing/__universal_combat.tsx:496`) | Not publicly named | A7OMIC-only from current public evidence |
| Player ESP | Box, name/display name, health, distance, weapon, skeleton, tracer, off-screen indicator, team/bot filtering, occluded fill, colors, and max distance (`v2_ui_beta/src/landing/__universal_visuals.tsx:144`) | Outlines, boxes, distance | A7OMIC broader in public built-in controls |
| Player movement | Walkspeed, jump power, fly, noclip, spinbot, and camera FOV with apply status (`v2_ui_beta/src/landing/__universal_player.tsx:184`) | Speed and fly | A7OMIC broader |
| Freecam | Keybind, speed, sensitivity, restoration state, and review/confirm teleport UI (`v2_ui_beta/src/landing/__universal_utilities.tsx:399`), with native ownership, restore, and teleport paths (`src-tauri/src/games/universal/session.services.rs:1`, `src-tauri/src/runtime/session/__freecam.rs:20`) | Freecam | Source parity; current live acceptance still required |
| Utilities | Auto Clicker, Anti-AFK, one-session macro recording/playback, Target HUD, crosshair, and panic stop (`v2_ui_beta/src/landing/__universal_utilities.tsx:337`) | None of these are publicly named | A7OMIC-only from current public evidence |
| World | Camera FOV, clock time, brightness, ambient color, and fog controls (`v2_ui_beta/src/landing/__universal_world.tsx:226`) | Timer is advertised, but its exact mechanism is unpublished | Not equivalent to Matcha Timer |
| FastFlags | Read-back-gated presets and rollback UI (`v2_ui_beta/src/landing/__universal_fastflags.tsx:215`) | LuaVM docs mark `setfflag` and `getfflag` incomplete | A7OMIC has a product control; not a script-API match |
| Decompiler | User-facing Lua workspace plus bounded `decompile`, `getscripts`, `getscriptbytecode`, and `getscripthash` paths | Built-in decompiler advertised | Source category covered; output quality remains input-dependent |
| Desync | Always-server-sided pulse with three reserved network FastFlags, readback, rollback, optional server-position marker, animation control, and reset | Pro server-sided desync advertised | Source category covered; side-by-side server behavior is unpublished |
| Timer | Version/hash-gated integer world-step override with readback and exact restoration | Pro Timer advertised | Source category covered; exact Matcha scaling is unpublished |
| Script runtime | Sandboxed external Luau host, complete GitBook registration contract, Drawing, V2 controls, HTTP, workspace, GC, FastFlags, and raw-memory permission gates | Current MatchaScripts hub and LuaVM docs | Public registration parity; individual script behavior still needs execution receipts |

## Change since the August 29 repo report

Matcha's public built-in claims appear unchanged from `docs/research/__external_competitor_feature_gap_research.md` when rechecked on September 9. The public research surface did change materially: the current MatchaScripts hub now links a substantially broader, current docs site covering UI binding, file access, HTTP POST, garbage-collector editing, richer classes, and Image Drawing. This strengthens evidence for an active script ecosystem, while the missing cross-link/tier mapping from the product hub still prevents counting every API as a built-in purchased feature.

A7OMIC's current source has materially moved forward since that report:

- Freecam is no longer only a hotkey shell; current UI and native session code implement camera ownership, movement state, restoration, and review/confirm teleport paths.
- Skeleton, tracer, off-screen indicator, and bot-filter controls are now exposed in the active V2 Universal Visuals page instead of existing only in backend settings/rendering.
- Auto Clicker, Anti-AFK, macro recording/playback, Target HUD, and crosshair controls are now present in the Universal Utilities surface.

This closes the earlier direct Freecam, hidden-ESP, decompiler, Desync, Timer, and LuaVM registration gaps. The remaining limits are runtime evidence and capabilities that an external emulator cannot truthfully provide.

## Evidence limits

- Sources were accessed on **September 9, 2026**. Neither Matcha surface exposes a useful public revision date; the date here is the access date.
- The Matcha buyer Discord and binary were not accessed, so buyer-only toggles, current release notes, and real behavior remain unverified.
- The product hub and MatchaScripts docs use different language around Lua execution. Treat the LuaVM as a separate documented surface until Matcha publishes a product-hub cross-link and current tier/version mapping.
- The A7OMIC checkout is heavily dirty and actively changing. This is a source snapshot, not a release inventory.
- A7OMIC has current live host/UI receipts on the verified `biixiann` client, but no Matcha binary was available for a side-by-side runtime comparison.

## First-party source register

All sources were accessed September 9, 2026.

| Source | URL | What it proves |
| --- | --- | --- |
| Matcha product hub | https://matchalatte.win/ | Current public positioning, OS, prices, Discord flow, and built-in category claims |
| Matcha live web bundle | https://matchalatte.win/assets/CM1AxAB1.js | Exact feature and tier strings rendered by the hub on the access date |
| MatchaScripts hub | https://matchascripts.com/ | Current Matcha script publishing surface; directly links the docs below |
| MatchaScripts Docs | https://docs.matchascripts.com/ | Current LuaVM, engine, Drawing, and UI-binding index |
| MatchaScripts globals | https://docs.matchascripts.com/globals | Code loading, decompiler, introspection, projection, environment, and utility APIs |
| MatchaScripts console/input | https://docs.matchascripts.com/console | Keyboard, mouse, focus, clipboard, and console APIs |
| MatchaScripts file system | https://docs.matchascripts.com/filesystem | Workspace-scoped file and folder APIs |
| MatchaScripts HTTP | https://docs.matchascripts.com/http | HTTP GET/POST behavior |
| MatchaScripts classes | https://docs.matchascripts.com/classes | Current emulated Roblox wrapper inventory |
| MatchaScripts Drawing | https://docs.matchascripts.com/drawing | Current screen primitive types and properties |
| MatchaScripts UI widgets | https://docs.matchascripts.com/ui/widgets | Script menu-control API |
| MatchaScripts UI example | https://docs.matchascripts.com/ui/examples | Aimbot, Silent Aim, weapon, and ESP script-menu example; not built-in-toggle proof |
| MatchaScripts memory | https://docs.matchascripts.com/memory | Opt-in unsafe process base/read/write API |
| MatchaScripts garbage collector | https://docs.matchascripts.com/gc | Named Lua-GC lookup and mutation API |
| Matcha LuaVM introduction | https://matcha-latte.gitbook.io/matcha/introduction/getting-started.md | External-emulation architecture claim and limits |
| Matcha LuaVM documentation index | https://matcha-latte.gitbook.io/matcha/llms.txt | Complete current public GitBook page index |
| Matcha global functions | https://matcha-latte.gitbook.io/matcha/luau-environment/functions/globals-functions.md | Code loading, decompiler, introspection, projection, notification, and Base64 API |
| Matcha input functions | https://matcha-latte.gitbook.io/matcha/luau-environment/functions/input-functions.md | Keyboard, mouse, focus, clipboard, and input APIs |
| Matcha miscellaneous functions | https://matcha-latte.gitbook.io/matcha/luau-environment/functions/miscellaneous-functions.md | Modules, scheduling, incomplete FastFlags, and unavailable public code protection |
| Matcha memory functions | https://matcha-latte.gitbook.io/matcha/luau-environment/functions/memory-functions.md | Opt-in unsafe base/read/write API |
| Matcha class index | https://matcha-latte.gitbook.io/matcha/luau-environment/classes.md | Roblox-like wrapper inventory |
| Matcha HTTP service | https://matcha-latte.gitbook.io/matcha/luau-environment/classes/httpget-service.md | HTTP and JSON primitives |
| Matcha Drawing | https://matcha-latte.gitbook.io/matcha/luau-environment/drawing/drawing.md | Supported overlay primitive types |
| Matcha DrawingObject | https://matcha-latte.gitbook.io/matcha/luau-environment/drawing/drawingobject.md | Drawing properties and removal API |

No third-party storefront, reseller, review, Reddit post, or download mirror was used as feature evidence.
