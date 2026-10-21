# External Competitor Feature-Gap Research

## Scope and evidence rules

This note compares the current, user-facing A7OMIC V2 surface with Matcha, Photon, DX9WARE, Lumen, Nova, and Aimmy as of **August 29, 2026**. It focuses on product breadth, supported games, Windows/platform coverage, pricing, update and support signals, configuration, community distribution, telemetry, and user experience.

This is a source review, not a runtime evaluation. A feature shown on an accessible first-party page is recorded as a **current vendor claim**; it is not treated as independently proven. A repository implementation or release is stronger evidence than marketing copy. Cached pages, customer reviews, community trackers, and Discord member counts are not accepted as proof of current functionality. No binaries were downloaded or executed.

Roblox itself says that modified clients and tools that modify Roblox can lead to automated account action. These competitors should therefore be treated as market references, not as safety or compliance endorsements. See Roblox's first-party [modified-client announcement](https://devforum.roblox.com/t/an-update-on-automated-action-against-modified-clients/3640609).

## Executive conclusion

A7OMIC is already differentiated in areas that competitors rarely document well: exact target validation, full-refresh native presentation, Roblox FPS and ping telemetry, present/render/control timing, system telemetry, sustained performance alerts, transactional scoped configs, per-surface capture-affinity status, and redacted diagnostics. Its active UI, however, currently overstates the implemented breadth of the Violence District profile.

The clearest current gaps are not another prediction slider or another low-level targeting mode. They are:

1. **Violence District UI/backend mismatch:** the active page contains 104 literal `update_value(...)` controls that only mutate component-local state. The Rust `ViolenceDistrictSettings` contract persists only `full_bright`, `no_fog`, and `no_blur`. Until each control has a real runtime/persistence path or is clearly disabled, the page is a product-truth problem rather than deep profile coverage.
2. **Blade Ball product regression:** the active V2 profile exposes only Ability ESP; active source has no Blade Ball Auto Parry module, while Nova now advertises Blade Ball Auto Parry as a paid headline feature.
3. **Existing Universal capabilities are hidden:** the Rust renderer already implements skeletons, tracers, off-screen indicators, and bot filtering, and their settings are persisted. The active V2 page exposes only box, name, health, distance, weapon, and wall-color controls. DX9WARE, Lumen, and Nova publicly expose comparable advanced visual controls.
4. **Matcha's Universal breadth is under-answered:** Matcha's verified built-in baseline already includes Freecam and a decompiler, while its documented external LuaVM adds code loading, Roblox-like read models/events, custom Drawing, input primitives, HTTP/JSON, and low-level memory access. The LuaVM proves a broad scriptable platform, not that every possible script outcome is a shipped toggle. A7OMIC has strong built-in combat, ESP, telemetry, and config mechanics, but its Freecam rows have no runtime consumer and it has no supported profile/runtime SDK.
5. **Weak release-service UX:** A7OMIC's current Updates page explicitly reports that no authoritative update service is exposed. Competitors make update status, key/device management, downloads, and support part of the product journey. Photon's seized storefront shows why continuity and provenance need to be first-class.
6. **Thin session and utility layer:** Nova in particular exposes rejoin, server hop, direct join, recent servers, activity alerts, macros, auto-clicking, anti-AFK, crosshair tooling, and presence/overlay utilities. A7OMIC has useful native primitives, but many are not assembled into a coherent session toolkit.

The highest-value product move is to make the current UI truthful, expose the Universal capabilities A7OMIC already owns, finish the existing Freecam shell, and then add a safe signed profile ecosystem that answers Matcha's attainable script breadth without copying unrestricted memory access. Chasing untestable "undetected," "server-sided," or raw feature-count claims would weaken the product.

## Current A7OMIC baseline from the active checkout

The baseline below is derived from the active V2 and Rust source, not archived implementations.

### Available and user-facing

- **Universal combat:** Aimbot, Silent Aim, and Trigger Bot with keybinds, activation modes, target-part selection, team and visibility checks, FOV gates, prediction, multiple aim-output methods, smoothing, and trigger timing. Evidence: `v2_ui_beta/src/landing/__features.tsx:77-84` and `v2_ui_beta/src/landing/__universal_combat.tsx:443-521`.
- **Universal player visuals:** box, username/display-name selection, health bar/text, distance, equipped weapon, visible color, text color, wall color, team check, wall check, and distance limit. Evidence: `v2_ui_beta/src/landing/__universal_visuals.tsx:277-324`.
- **Universal player controls:** speed, fly, jump power, noclip, spin, and camera FOV are wired through Home/quick actions. The shell also displays Freecam and Teleport-to-Freecam hotkey entries, but no active backend/runtime consumer was found for either entry, so they are not counted as implemented features. Evidence: `v2_ui_beta/src/components/__home.tsx:611-694` and `v2_ui_beta/src/landing/__app.tsx:124-129`.
- **Game-profile surfaces:** Blade Ball currently exposes Ability ESP. The Violence District page displays Auto Parry, targeting and killer actions, player and world ESP, generator/healing/rescue/pallet/window/exit helpers, player movement/camera/visual controls, alerts, and performance/config settings. This is UI inventory, not implemented-feature evidence: 104 literal `update_value(...)` calls remain component-local. Evidence: `v2_ui_beta/src/landing/__features.tsx:61-103`, `v2_ui_beta/src/landing/bladeball/__visuals.tsx:205-221`, and `v2_ui_beta/src/landing/__violence_district.tsx:222-452`.
- **Local configuration:** transactional versioned configs with scoped save/load, import/export, copy, rename, delete, search, sort, and auto-load. Evidence: `v2_ui_beta/src/landing/settings/__settings_pages.tsx:1392-1433` and `src-tauri/src/configs/v3.rs`.
- **Telemetry and diagnostics:** Roblox FPS, ping, refresh rate, present FPS, dropped frames, snapshot ages, CPU/RAM/GPU/process metrics, thresholded alerts, trace state, and a redacted diagnostics export. Evidence: `v2_ui_beta/src/landing/settings/__settings_pages.tsx:865-939` and `v2_ui_beta/src/landing/settings/__settings_pages.tsx:1440-1513`.
- **Trust and capture controls:** saved-login state, per-surface capture-affinity reporting, streamer/privacy controls, and private-data clearing. Evidence: `v2_ui_beta/src/landing/settings/__settings_pages.tsx:783-847`.

### Present in contracts or UI shell, but not complete

- The Violence District page's generic `update_value(...)` function changes React component state only. The only controls routed through the backend-specific `update_visual(...)` path are Full Bright, No Fog, and No Blur, matching the complete Rust `ViolenceDistrictSettings` and patch structs. Evidence: `v2_ui_beta/src/landing/__violence_district.tsx:222-238`, `v2_ui_beta/src/landing/__violence_district.tsx:412-414`, and `src-tauri/src/settings/violence_district_types.rs:4-36`.
- Universal `skeleton`, `tracers`, `indicator`, and `render_bots` are not merely placeholder fields: the Rust settings apply path persists them and the active renderer consumes them for skeleton drawing, tracer drawing, off-screen indicators, and bot filtering. The active Universal Visuals page does not expose these controls. Evidence: `src-tauri/src/settings/universal/visuals.rs:9-24`, `src-tauri/src/games/universal/engine/visuals/visual_render.rs:251-307`, `src-tauri/src/games/universal/engine/visuals.rs (inline visual_shapes module)`, `v2_ui_beta/src/lib/__universal.ts:406-428`, and `v2_ui_beta/src/landing/__universal_visuals.tsx:277-324`.
- The active Blade Ball Rust root contains only Ability ESP. Evidence: `src-tauri/src/games/bladeball.rs` and `src-tauri/src/games/bladeball/ability_esp.rs`.
- Most global shortcuts, Quick Launch, apply-active-config shortcut, launcher lifecycle, last-server restore, and join-link registration are explicitly unavailable. Evidence: `v2_ui_beta/src/landing/settings/__settings_pages.tsx:741-768` and `v2_ui_beta/src/landing/settings/__settings_pages.tsx:1026-1041`.
- The Updates page explicitly has no authoritative backend update service. Evidence: `v2_ui_beta/src/landing/settings/__settings_pages.tsx:1520-1523`.
- Notification sound and volume controls are visible but unavailable. Evidence: `v2_ui_beta/src/landing/settings/__settings_pages.tsx:1125-1128`.

## Competitor findings

### Matcha

**Evidence confidence: high for the capabilities that the current product hub and branded GitBook explicitly publish; low for any attempt to reconstruct a complete built-in toggle inventory.** Matcha is broader than the earlier summary implied, but its shipped menu and its scriptable LuaVM surface must be counted separately.

#### Confirmed built-in product surface

Current first-party product claims from [matchalatte.win](https://matchalatte.win/):

- Windows 10/11 external overlay with an Insert-key menu.
- Configurable aim assistance; ESP outlines, boxes, and distance; speed, fly, and freecam.
- Multi-game support and a built-in decompiler.
- **Normal:** USD 12.50 lifetime, including the built-in baseline above.
- **Pro:** USD 22 lifetime, adding desync, timer, silent aim/Magic Bullet, and early access.
- Purchase, redemption, download, tutorials, updates, and support all route through the product's Discord community.

Against that confirmed built-in baseline, A7OMIC already has parity or greater visible control depth for aim assist, boxes, distance, speed, fly, silent aim, multi-game/profile routing, and an external/native overlay. A7OMIC does **not** currently expose a working Freecam despite showing Freecam and Teleport-to-Freecam hotkey rows, and it has no user-facing decompiler, desync, or Matcha-style timer. Evidence: `v2_ui_beta/src/landing/__universal_combat.tsx:467-521`, `v2_ui_beta/src/landing/__universal_visuals.tsx:277-324`, `v2_ui_beta/src/components/__home.tsx:653-674`, `v2_ui_beta/src/landing/__app.tsx:124-129`, and `src-tauri/src/app/bootstrap.rs:85-97`. A search of the active `v2_ui_beta/src` and `src-tauri/src` roots found no product implementation for `decompile`, `bytecode`, `loadstring`, `LuaVM`, or `luau`.

The hub does **not** confirm built-in skeletons, tracers, health/name ESP, chams, off-screen arrows, look direction, object ESP, radar, Trigger Bot, team/visibility checks, or a full toggle list. Those features must not be attributed to Matcha's shipped menu from the public evidence alone. The hub also does not publish a supported-game list, dated changelog, public status history, or objective update-latency record. "Undetected," "server-sided," "fast updates," and "24/7 support" remain vendor claims only.

#### LuaVM and custom-script capability, not shipped toggles

The branded [Getting Started](https://matcha-latte.gitbook.io/matcha/introduction/getting-started.md) page documents a LuaVM that emulates Roblox-like behavior externally rather than hooking an internal Roblox executor. The complete current [documentation index](https://matcha-latte.gitbook.io/matcha/llms.txt) and its linked pages document:

- code loading, decompilation/source-bytecode introspection, world-to-screen projection, and notifications through [global functions](https://matcha-latte.gitbook.io/matcha/luau-environment/functions/globals-functions.md);
- keyboard and mouse primitives through [input functions](https://matcha-latte.gitbook.io/matcha/luau-environment/functions/input-functions.md);
- local Lua/Luau module loading and scheduling through [miscellaneous functions](https://matcha-latte.gitbook.io/matcha/luau-environment/functions/miscellaneous-functions.md), while explicitly marking both documented Fast Flag functions incomplete;
- Roblox-like `DataModel`, `Workspace`, `Players`, `Player`, `Instance`, `BasePart`, `Humanoid`, `Camera`, input-event, GUI, and mesh wrappers through the [class index](https://matcha-latte.gitbook.io/matcha/luau-environment/classes.md);
- `Vector2`, `Vector3`, and `Color3` value types through the [datatype index](https://matcha-latte.gitbook.io/matcha/luau-environment/dataypes.md);
- custom squares, lines, circles, text, and triangles through [Drawing](https://matcha-latte.gitbook.io/matcha/luau-environment/drawing/drawing.md) and [DrawingObject](https://matcha-latte.gitbook.io/matcha/luau-environment/drawing/drawingobject.md);
- JSON/HTTP access through the [HTTP service](https://matcha-latte.gitbook.io/matcha/luau-environment/classes/httpget-service.md), plus a separately documented low-level [memory API](https://matcha-latte.gitbook.io/matcha/luau-environment/functions/memory-functions.md).

This substrate can be used to build custom ESP, targeting, input automation, object inspection, and game-specific scripts. It proves that Matcha's attainable Universal breadth is much larger than its landing-page toggle list. It does **not** prove that skeletons, tracers, Trigger Bot, object ESP, or any other derived feature ships as a maintained first-party preset. API primitives and user-authored outcomes are not built-in feature parity.

**Exact Matcha-equivalent gaps in A7OMIC:** working built-in Freecam; built-in decompiler; a supported external script/runtime surface with code loading, custom Drawing, Roblox-like read models/events, input primitives, and HTTP/JSON; and the Pro-only desync/timer features. Of these, Freecam is the smallest direct product gap. A constrained signed profile SDK is the defensible answer to Matcha's LuaVM breadth; raw memory access and unrestricted scripting should not be copied.

**A7OMIC-only strengths in this comparison:** Trigger Bot as a shipped first-party control; richer published aim targeting/prediction/output controls; name, health, weapon, team, visibility/wall, and color controls in the built-in ESP UI; implemented skeleton, tracer, off-screen indicator, and bot-filter render paths awaiting UI exposure; Roblox-derived FPS/ping and native presentation telemetry; exact target validation; transactional scoped configs; per-surface capture-affinity state; and redacted diagnostics. Matcha's current public sources do not document equivalent product surfaces.

### Photon

**Evidence confidence: low for features; high for current service-continuity risk.**

The former first-party [PhotonSys storefront](https://photonsys.sellpass.io/) currently renders a page titled **"Seized by the Federal Bureau of Investigation."** Consequently, Photon cannot be treated as a currently purchasable or supported benchmark.

Search caches still expose older first-party material from the [Photon FAQ](https://photonsys.sellpass.io/faq) and product pages. Historically, those pages claimed:

- Windows 10/11 support with DirectX 11, 8 GB RAM, and an old Core i5-class minimum.
- Updates every one to two weeks.
- Capture/stream concealment.
- EUR 10 for one month and EUR 20 lifetime.
- Discord support and KeyAuth-based redemption.

Those are stale historical claims. Cached customer reviews mentioned broad aimbot controls, a custom Lua engine, custom ESP for unsupported games, and a DeX-style viewer, but customer reviews are not a product specification. Current supported games, feature set, configs, telemetry, pricing, update cadence, data handling, and support status are all unverified.

**Product lesson for A7OMIC:** Photon is more useful as a warning than a feature target. A7OMIC should make current publisher identity, signed download provenance, service status, ownership of the update channel, support continuity, and offline failure behavior visible to users.

### DX9WARE

**Evidence confidence: medium-high for the documented surface.** Its first-party site and detailed feature table are currently accessible. Status marks are still vendor assertions, not independent tests.

The official [DX9WARE product page](https://cultofintellect.com/dx9ware) claims:

- Windows 10+, USD 15 lifetime, instant key delivery, dashboard redemption, and Discord support.
- Broad native support across most Roblox games, with custom community Lua profiles for games using nonstandard models.
- External and internal builds bundled under one purchase; this report considers only the advertised external surface.

The official [feature table](https://docs.cultofintellect.com/DX9WARE/features/) lists:

- ESP health, tracers, skeleton, facing direction, movement prediction, chams, off-screen arrows, distance, names, occlusion coloring, team filters, and distance limits.
- Aimbot prediction, wall check, trigger bot, target display, hit feedback, body-part randomization, first/third-person modes, sticky targeting, several movement paths, and extensive hotkeys.
- Player selection, whitelist, spectate, teleport, targeting lists, an Explorer, DX9WARE-specific Lua, local config CRUD, fly, speed/jump changes, desync, auto-strafe, bunny hop, click teleport, display proof, watermark, and hotkey overlay.

The same table marks some advertised items as not working, including radar, team-color ESP, noclip, and several UI helpers. This candor makes the table more useful than a pure marketing feature count.

**What DX9WARE exposes that A7OMIC does not:** a much broader visible Universal ESP surface, player/team lists and whitelists, a documented custom-profile ecosystem, a cohesive hotkey overlay, and a clear dashboard/redeem/support journey. A7OMIC has stronger performance evidence, more explicit fail-closed state, and deeper local configuration validation.

### Lumen

**Evidence confidence: medium-high for the documented interface; low for performance and availability claims.**

The first-party [Lumen landing page](https://getlumen.net/) advertises a Windows external with Aimbot, a scripting engine, many visuals, a modern UI, and rapid Roblox-client updates. It claims very high uptime, updates within minutes, low overhead, and no crashes; none of those performance claims are independently substantiated by a public benchmark or dated status history. The first-party site does not expose a public price.

The first-party [Lumen documentation](https://getlumen.net/docs) currently indexes 432 functions and documents:

- An editor/console with tabs and local saved scripts.
- Roblox-like object navigation, datatypes, Drawing primitives, input, HTTP/WebSocket, and a product-control library.
- ESP boxes, bones, health, names, distance, tracers, look direction, team/knock checks, colors, and placement controls.
- Aimbot priority, part selection, smoothing, FOV, visibility/team checks, sticky targeting, trigger delay and burst controls.
- Fly, speed, jump, float, gravity, anti-laser, noclip, chams, visibility range, a target HUD, indicator, keybind window, and UI frame-rate controls.

This documents breadth; it does not prove that all 432 entries work on the current Roblox build. The documentation also exposes low-level capabilities that would not be appropriate to copy into an unrestricted A7OMIC end-user API.

**What Lumen exposes that A7OMIC does not:** a documented scripting workbench, a script-to-product settings bridge, richer universal visuals, a target HUD, and a discoverable function reference. A7OMIC's superior path would be a constrained, typed profile SDK with permissions and owner-controlled targets, not an unrestricted low-level clone.

### Nova

**Evidence confidence: medium.** Nova has the clearest current first-party marketing and documentation set, but its very broad feature list remains vendor-supplied and was not runtime-tested.

The first-party [Nova home page](https://externals.gg/) describes a Windows 10/11 app, Discord-linked access, loader status for account/update/offsets/Roblox, and 95 documented features. Its [pricing page](https://externals.gg/pricing) currently lists:

- **Standard:** USD 7.99 one-time/lifetime.
- **Pro:** USD 11.99 one-time/lifetime.
- Automatic updates for the lifetime of the license, Discord redemption, dashboard download, and linked-device management with a reset cooldown.

The official [feature directory](https://externals.gg/docs/features) groups the product into:

- Aimbot, Trigger Bot, Silent Aim, prediction, priority, wall/visibility checks, hitbox tools, and presets.
- Player and object ESP, boxes, names, health, tools, chams, skeleton, head dot, look direction, off-screen arrows, snaplines, radar, trails, world controls, and a 3D preview.
- Character and movement controls, freecam, spectate, waypoints, and anti-void.
- Player browser, watch/ignore/teleport actions, activity alerts, rejoin, server hop, direct join, automatic reconnect, recent servers, and place notes.
- Macro recorder, auto-clicker, feature keybinds, anti-AFK, chat logger, crosshair builder, game profiles, custom cursor, FPS target, notifications, Discord presence, and a music overlay.
- Pro-only Blade Ball Auto Parry, LuaVM, editor/console, community scripts, autoexec, Explorer, source viewer, place download, and replication/voice features.

The most relevant competitive signal is not Nova's raw count. It is that Nova presents game-specific support, automation, community content, player/server lifecycle, and product operations as one coherent app.

**What Nova exposes that A7OMIC does not:** current Blade Ball Auto Parry, object ESP and advanced Universal visual categories, server/session navigation, a macro/utility layer, community scripts, an extension/editor surface, automatic update UX, and a customer dashboard. A7OMIC should not copy risky replication, voice-moderation, or arbitrary scripting claims simply because they appear in the list.

### Aimmy

**Evidence confidence: high for architecture, pricing, and release history.** Aimmy is source-available on GitHub, but it is a screen-based AI aim-alignment product rather than a full memory-derived Roblox external.

The official [Aimmy repository](https://github.com/Babyhamsta/Aimmy) documents:

- Free use with no ads, key system, or paywalled features.
- DirectML, ONNX, and YOLOv8 screen recognition rather than game-memory-derived player state.
- Aim alignment, FOV and confidence tuning, detected-player ESP, multiple mouse-output methods, hot-swappable models/configs, and a model/config store with repository support.
- Community-trained models that can target many games, not just Roblox.

The official [release history](https://github.com/Babyhamsta/Aimmy/releases) shows a latest release of v2.5.0 on January 17, 2026. That release added/refined theming, dynamic model support, bundled a new universal model, and reworked several prediction methods. The repository has newer activity, but there has been no newer public release as of this review.

**What Aimmy exposes that A7OMIC does not:** a free entry point, portable screen-based fallback, hot-swappable model/config repositories, and community asset discovery. Aimmy cannot replace A7OMIC's exact state, object, wall, and profile knowledge; it is mainly a benchmark for community distribution and graceful cross-game fallback.

## Cross-product matrix

`Yes` means the capability is exposed by the current first-party product surface or current source. It does not mean independently verified behavior. `Historical` means only stale/cached first-party material exists.

| Capability | A7OMIC current | Matcha | Photon | DX9WARE | Lumen | Nova | Aimmy |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Windows 10/11 | Yes | Yes | Historical | Yes | Yes | Yes | Windows/.NET |
| Public current price | Not exposed | $12.50 / $22 lifetime | Unavailable; old €10 month / €20 lifetime | $15 lifetime | Not exposed first-party | $7.99 / $11.99 lifetime | Free |
| Universal aim controls | Yes, detailed built-in UI | Yes, built-in; public detail is limited | Historical/unclear | Yes | Yes | Yes | AI screen aim |
| Trigger Bot | Yes, built-in | Not published as built-in; LuaVM input/state can support scripts | Historical/unclear | Yes | Yes | Yes | Yes in releases |
| Silent Aim | Yes, built-in | Yes, Pro claim | Historical/unclear | Yes | Not explicit on public settings list | Yes | No |
| Basic player ESP | Box, names, health, distance, weapon | Built-in outlines, boxes, distance | Historical/unclear | Yes | Yes | Yes | Detection ESP |
| Skeleton/tracers visible in active UI | Backend implemented, V2 controls missing | Not published as built-in; custom Drawing can implement | Historical/unclear | Yes | Yes | Yes | Tracers in release UI |
| Chams/off-screen/look direction | Wall color in UI; off-screen backend implemented | Not published as built-in; script primitives only | Unknown | Yes | Chams/look direction | Yes | No |
| Object ESP | VD UI controls only; runtime path not established | Not published as built-in; object/Drawing APIs support custom scripts | Historical review only | Script/profile dependent | Script dependent | Yes | No |
| Universal movement controls | Speed, fly, jump, noclip, spin, camera FOV | Built-in speed, fly, freecam | Unknown | Yes | Yes | Yes | No |
| Working built-in Freecam | No; hotkey rows only | Yes | Unknown | Yes | Yes | Yes | No |
| Game-specific profile | Blade Ball Ability ESP; VD backend persists 3 visual fields | Multi-game claim, no list | Unknown | Custom-profile library claim | Not publicly listed | Blade Ball Auto Parry | Community models/configs |
| External scripting/profile SDK | No user-facing SDK | Documented LuaVM with read model, Drawing, input, HTTP/JSON, and low-level memory APIs | Historical reviews only | Limited custom Lua | Documented scripting engine | Pro LuaVM | Model/config repository, not Lua |
| Built-in decompiler/source viewer | No | Claimed | Historical review only | Explorer/custom Lua | Object/script tooling | Pro | No |
| Config import/export | Strong local V3 | No built-in config UI published; LuaVM can load modules and use JSON/HTTP | Unknown | Local CRUD | Local scripts/settings | Profiles | Config store/repositories |
| Community catalog | No | No first-party catalog published; Discord distribution flow only | Unknown | Script library claim | No public catalog found | Community scripts | Models/configs |
| Public changelog/release history | No current updater surface | No dated public changelog | Store seized | No dated public changelog found | No dated public changelog found | No public changelog found | GitHub releases |
| Capture protection | Per-surface native status | Unknown | Historical claim | Display proof claim | Not found | Stream Proof claim | Not central |
| Runtime/system telemetry | Extensive | No product dashboard found | Unknown | Watermark only | UI FPS control only | Watermark FPS/ping/session | Detection/confidence tooling |

## Prioritized A7OMIC backlog

### P0: restore the product's missing core

#### 1. Make Violence District controls real or unavailable

The active page has 104 literal `update_value(...)` calls that remain in component-local state, while `ViolenceDistrictSettings` persists only `full_bright`, `no_fog`, and `no_blur`. Audit every displayed control against a runtime command and saved setting. Wire and verify supported controls; mark unsupported controls unavailable or remove them from the active surface. Do not count a local toggle as feature coverage.

Acceptance should prove, for every enabled row, UI-to-command delivery, runtime state, persistence/load behavior, unavailable and error state, target/profile gating, and focused live behavior. This truthfulness pass should precede competitor-parity expansion.

#### 2. Restore Blade Ball Auto Parry as an active V2 profile

The active Blade Ball module currently contains only Ability ESP. This is a direct capability regression and Nova now uses Blade Ball Auto Parry as a Pro selling point. Restore it only against the current shared player snapshot, exact target-identity gate, full-refresh presentation contract, and measurable live cadence. Do not revive archived modules as build inputs.

Acceptance should include current-ball identity, local-target verification, close-return behavior, cooldown/rearm state, input receipt, active-profile visibility, and a focused live cadence window. Marketing should follow evidence, not precede it.

#### 3. Ship an authoritative signed updater and status surface

The current Updates page is knowingly empty. Add release channel, installed/available version, target compatibility, update progress, signature result, rollback state, and an honest service-status link. Keep update payload signing, loader provenance, entitlement, and client compatibility visible and separable.

Photon's seizure makes this a trust feature, not merely convenience. A7OMIC should fail closed when distribution identity or signature validation is unavailable and should retain a usable diagnostic state rather than presenting a generic offline error.

#### 4. Expose the Universal visuals already implemented in the backend

The renderer already consumes `skeleton`, `tracers`, `indicator`, and `render_bots`; the settings layer already persists them. Add the missing active V2 controls and verify them against the same player snapshot and native full-refresh presentation path. Then consider, in order:

1. look-direction line;
2. off-screen arrows;
3. occluded/visible color modes and chams controls around the existing exact-scene path;
4. object ESP rules and first-party game presets;
5. radar only after the shared world-to-map and rotation contract is proven.

This closes the most visible feature gap without introducing a new architecture. Each element should reuse the same player snapshot and native full-refresh presentation path.

#### 5. Finish Freecam as a real Universal feature

Matcha confirms Freecam as part of its built-in movement baseline. A7OMIC already shows `Freecam` and `Teleport to freecam` hotkey rows in `v2_ui_beta/src/landing/__app.tsx:124-129`, but the active frontend and Rust roots contain no runtime consumer for either action. Implement camera ownership, movement, exit/restore, focus loss, target detach, profile switching, and teleport confirmation, or mark both rows unavailable until those paths exist.

This is a smaller and more defensible Matcha-parity win than attempting a decompiler or unrestricted LuaVM first. Acceptance should cover camera restoration after every exit path, no stale movement after focus loss, explicit teleport state, and full-refresh presentation on the active display.

### P1: create defensible ecosystem and session advantages

#### 6. Build a constrained, signed profile SDK instead of an unrestricted executor

Matcha's documented LuaVM makes extensibility a direct Universal-platform gap, not merely an ecosystem signal. A7OMIC can answer it with a typed owner-controlled profile SDK: read-only normalized snapshots, Drawing primitives, bounded latest-only subscriptions, declared permissions, versioned capabilities, profile test fixtures, and signed package manifests. Add an editor/decompiler only if it operates on authorized, provenance-visible inputs and has an explicit product need.

Do not expose arbitrary process addresses, unrestricted memory writes, or pretend external wrappers are native Roblox APIs. Label observed state, derived state, requested input, and server-confirmed state separately. This preserves the pure-external architecture and makes claims testable.

#### 7. Add a curated config/profile catalog on top of V3 configs

A7OMIC already has the hard local foundation. Add signed first-party presets and, later, moderated community packages with:

- game/build compatibility;
- author and signature;
- required capabilities;
- import diff/preview;
- conflict detection;
- rollback;
- ratings or usage only after provenance is reliable;
- no credentials, device identifiers, or live process state in packages.

This answers Matcha/DX9/Nova/Aimmy's community advantage without adopting an unsafe script-hub model.

#### 8. Assemble a coherent session toolkit

Prioritize rejoin, last-server restore, direct Place/Job join, recent servers, watched-player alerts, and a real Quick Launch flow. A7OMIC already has auto-reconnect, player actions, and target discovery primitives; the gap is lifecycle ownership and user-facing continuity.

Server hop and external join-link registration should wait until target identity, user intent, and failure recovery are explicit. Never silently change game/profile state.

#### 9. Improve onboarding and support visibility

Add a single status page showing account/license, build, release channel, update state, Roblox build compatibility, detected target, selected profile, capture state, support link, and redacted-copy diagnostics. Publish a dated changelog and a supported-profile matrix.

Matcha's funnel is simple and Nova's dashboard is comprehensive. A7OMIC can surpass both by coupling convenience with evidence and clear unavailable states.

### P2: optional breadth after the core is reliable

- Macro recorder and auto-clicker with explicit replay state and emergency stop.
- Anti-AFK, crosshair builder, custom cursor, and per-feature hotkey overlay.
- Player activity feed, place notes, and recent-session history with privacy controls.
- Discord Rich Presence only as opt-in with privacy-safe defaults.
- Community-facing model/config repository only after signed packages and moderation exist.
- Screen-based AI fallback only if cross-game breadth becomes a strategy; it should not replace exact A7OMIC state where exact state exists.

## What not to chase

- **"Undetected" as a requirement.** It is not a durable or independently provable product feature.
- **"Server-sided" labels without observed server acceptance.** Requested input and server-confirmed state must remain distinct.
- **Raw API/function counts.** Lumen's 432 documented functions and Nova's 95 features say little about correctness, latency, or failure behavior.
- **Unrestricted memory/scripting APIs.** They would weaken A7OMIC's owner-controlled, fail-closed boundary and increase security risk.
- **Cross-platform ports before Windows is complete.** The strongest direct competitors reviewed here are also Windows-first or Windows-only.
- **Internal-build bundling.** DX9WARE's external/internal bundle is not an architectural target for A7OMIC.
- **UI-only parity.** A displayed toggle is not a feature until the backend, live state, cadence, persistence, and failure handling are verified.

## A7OMIC advantages worth preserving

- Exact target identity and fail-closed attachment.
- Roblox-derived FPS and ping rather than WebView cadence or generic network latency.
- Native refresh/presentation metrics and dropped-frame evidence.
- Shared snapshot/presentation architecture instead of per-feature readers.
- Transactional, scoped, versioned local configs.
- A broad Violence District product model that can become a real advantage after UI/backend parity is completed.
- Per-surface capture-affinity status instead of a single unverifiable "streamproof" badge.
- Redacted diagnostics and clear unavailable metrics.
- Saved-login handling and local private-data controls.

These are more defensible than the market's common safety and uptime superlatives. New features should extend these contracts rather than bypass them.

## Source register

All sources were accessed on August 29, 2026.

| Product | First-party source | Use and caveat |
| --- | --- | --- |
| Matcha | [Product hub](https://matchalatte.win/) | Current platform, features, price, Discord flow; marketing claims not independently tested. |
| Matcha | [LuaVM getting started](https://matcha-latte.gitbook.io/matcha/introduction/getting-started) and [docs index](https://matcha-latte.gitbook.io/matcha/llms.txt) | Current branded technical surface; not visibly linked from product hub. |
| Photon | [PhotonSys storefront](https://photonsys.sellpass.io/) | Current seizure page; proves present storefront failure, not cause or legal disposition. |
| Photon | [Cached first-party FAQ URL](https://photonsys.sellpass.io/faq) | Historical platform/update/support claims only. |
| DX9WARE | [Product page](https://cultofintellect.com/dx9ware) | Current platform, price, support and broad game-support claims. |
| DX9WARE | [Feature table](https://docs.cultofintellect.com/DX9WARE/features/) | Current vendor status matrix, including explicitly non-working entries. |
| Lumen | [Product page](https://getlumen.net/) | Current broad feature/performance claims; no first-party public price found. |
| Lumen | [Documentation](https://getlumen.net/docs) | Current scripting/settings reference; behavior not independently tested. |
| Nova | [Product page](https://externals.gg/) | Current Windows, dashboard, and category claims. |
| Nova | [Pricing](https://externals.gg/pricing) | Current lifetime tiers, updates, redemption, and device-management claims. |
| Nova | [Feature directory](https://externals.gg/docs/features) | Current 95-feature vendor inventory. |
| Aimmy | [Official repository](https://github.com/Babyhamsta/Aimmy) | Source-available architecture, pricing policy, features, and community distribution. |
| Aimmy | [Official releases](https://github.com/Babyhamsta/Aimmy/releases) | Public dated release history; latest release is v2.5.0 from January 17, 2026. |
| Roblox | [Modified-client announcement](https://devforum.roblox.com/t/an-update-on-automated-action-against-modified-clients/3640609) | First-party platform-risk context. |

No recommendation in this note depends on a third-party download mirror, anonymous review, or community claim.
