# Universal Game Selector End-to-End Migration

## Objective

Add the recovered Universal dispatcher from Roblox_External (2).exe to A7OMIC while preserving the existing Blade Ball implementation. The application must no longer enter Blade Ball automatically after login. Every application launch starts with no selected game and exposes only Game Selector and Settings until the user selects Universal or Blade Ball.

The Universal profile covers every runtime feature represented by the recovered Universal feature catalog:

- generic Aimbot and its prediction, smoothing, shake, fall, target, FOV, and activation controls;
- generic Triggerbot and its prediction, delay, threshold, hitchance, forcefield, FOV, team, and wall controls;
- generic ESP primitives and their filters, positions, colors, and drawing options;
- player modifiers with activation bindings and verified restoration;
- Universal FastFlag presets and the recovered restore/reapply lifecycle.

No Universal control may be UI-only. Every exposed setting must have a runtime consumer, persisted state, validation, observable status, and automated coverage. A feature that cannot operate on the attached client must report unavailable or unsupported and remain unapplied instead of presenting a false success.

## Approved scope

The selected scope is Universal plus Blade Ball.

Included:

- a startup Game Selector;
- the complete existing Blade Ball profile;
- the recovered Universal profile;
- profile-specific navigation and settings;
- safe switching between the two profiles;
- configuration persistence and profile-aware saved configurations;
- shared process attachment, player cache, overlay, input infrastructure, telemetry, and rollback;
- offline tests and builds without launching the legacy executable.

Excluded:

- Hypershot;
- the dedicated Blade Ball FastFlags dispatcher;
- Murder Mystery 2;
- Deepwoken;
- Phantom Forces;
- Curve Ball;
- DLL injection, Luau execution, Roblox remote invocation, or an internal executor;
- launching Roblox_External (2).exe during implementation or validation;
- claiming byte-identical source recovery or live server acceptance from offline tests.

## Evidence and fidelity boundary

The legacy executable is not packed or encrypted, but an executable does not preserve the original source tree, identifiers, types, comments, or build intent. The readable reconstruction is the migration oracle, not original source.

Recovered behavior has three fidelity classes:

1. Exact control flow: constants, state edges, formulas, restoration behavior, or input ordering are directly evidenced.
2. Semantic reconstruction: the feature route and observable purpose are evidenced, but the original game adapter or some arithmetic is not recoverable with source-level certainty.
3. Configuration-only evidence: a key exists in the executable, but no independent runtime consumer has yet been proven.

Universal player modifier behavior and the FastFlag lifecycle have exact-control-flow evidence. Generic Aimbot target selection, prediction, smoothing, and ESP composition are semantic reconstructions. The larger Aimbot, Triggerbot, and ESP configuration inventories contain controls whose exact legacy arithmetic still needs decompiler evidence.

The implementation rule is:

- preserve exact behavior when exact-control-flow evidence exists;
- use a deterministic, documented semantic implementation when only feature intent is recoverable;
- do not expose configuration-only evidence until a real consumer is implemented;
- label semantic behavior in tests and documentation without weakening runtime status;
- never call an enabled setting applied unless its required runtime action succeeded.

## Startup and navigation model

Authentication and game selection are independent states. Successful login enters the control shell with selected_game set to null.

Navigation is profile-derived:

| Active profile | Visible navigation |
| --- | --- |
| None | Game Selector, Settings |
| Universal | Game Selector, Aimbot, Triggerbot, ESP, Player Mods, FastFlags, Configs, Settings |
| Blade Ball | Game Selector, all existing Blade Ball feature panels, Configs, Settings |

The startup state is not restored from the previous process. Closing and reopening A7OMIC always returns to the selector even when Universal or Blade Ball was selected previously. Persisted feature values remain available and are reactivated only after that profile is selected again.

Game Selector contains two explicit cards or rows:

- Universal: generic Roblox features available across supported experiences;
- Blade Ball: the existing specialized combat and telemetry stack.

Selecting a card sends a backend profile-transition command. The frontend does not optimistically expose the destination sidebar. It waits for the acknowledged AppStateDto and renders the profile reported by the backend.

The title breadcrumb is profile-aware:

    A7OMIC > Game Selector
    A7OMIC > Universal > Aimbot
    A7OMIC > Blade Ball > Autoparry
    A7OMIC > Settings

Game Selector remains available after a profile is selected so the user can return to the unselected state or switch profiles. Settings is global and remains available in every state.

Developer-only panels are not part of the normal profile navigation. Existing diagnostics remain in the repository and may be reached only through the existing development gate. They must not appear beside Game Selector and Settings on normal startup.

All selector, sidebar, and panel transitions use motion/react. No CSS transition or keyframe is introduced.

## State model

Rust gains a serialized GameProfile enum:

    universal
    blade_ball

AppStateDto gains:

- selected_game: Option<GameProfile>;
- profile_status: idle, switching, active, or error;
- profile_error: optional transition failure text.

selected_game is runtime state, not persisted application configuration. Its default is always null.

AppSettings keeps the existing Blade Ball fields to preserve backward compatibility and adds one nested universal section. Existing settings files continue to deserialize through defaults. A versioned migration normalizes newly introduced Universal enums, colors, numeric ranges, and binding values without changing existing Blade Ball values.

The Universal settings root contains:

- aimbot;
- triggerbot;
- esp;
- player_mods;
- fastflags.

The existing Blade Ball settings remain authoritative for Blade Ball. Shared-looking values such as team check, player modifier speed, ESP colors, or FastFlag intent are not aliased across profiles. Changing Universal never changes Blade Ball and changing Blade Ball never changes Universal.

SettingsPatch mirrors the nested Universal structure. Patches remain transactional: the backend clones the current settings, applies the complete patch, validates every affected field, persists only after all validation passes, then swaps the shared state. A rejected field prevents the whole patch from being committed.

## Profile-aware saved configurations

Saved configurations gain a profile discriminator. A Universal configuration serializes Universal settings only. A Blade Ball configuration serializes Blade Ball settings only. Global Settings values are not silently replaced by a game configuration.

Loading a configuration is allowed only when its profile matches selected_game. A mismatch returns a typed error and does not partially apply values. The UI may offer to switch profiles first, but the switch and load remain two acknowledged backend transactions.

Older untagged configurations are treated as Blade Ball configurations because the current application only had the Blade Ball-shaped settings surface. Their payload remains backward compatible.

## Process attachment before selection

The current authenticated runtime may continue locating and attaching to the verified Roblox process before a game profile is selected. This keeps connection status and target-version information available in Settings.

An attached process with selected_game equal to null is observational only:

- no combat or generic fire input;
- no aim movement;
- no player modifier writes;
- no FastFlag writes;
- no feature overlay primitives;
- no feature hotkey activation;
- no ranked or game-specific worker behavior.

The existing auto_select_game setting must not select a A7OMIC game profile. Its current process-reconnect meaning may be retained or renamed to Auto Reconnect, but it cannot bypass the startup selector.

## Profile transition transaction

Profile selection is handled by the runtime thread through a RuntimeRequest. This prevents a transition from racing the feature loop, process restoration, or settings updates.

The transition order is:

1. set profile_status to switching and emit state;
2. block new feature activation and input dispatch;
3. clear all feature key edges, hold states, sticky targets, target latches, pending clicks, and combat ownership;
4. clear feature draw commands from the overlay;
5. restore active player modifications;
6. restore applied FastFlags;
7. reset the outgoing profile engines and telemetry;
8. set selected_game to the requested profile or null;
9. initialize the destination profile with the current persisted settings;
10. set profile_status to active for a profile or idle for null and emit the acknowledged state.

The new profile is never activated before outgoing writes are restored. If a required restoration fails while the target is still alive, the transition fails closed:

- selected_game becomes null;
- profile_status becomes error;
- the new profile remains inactive;
- restoration remains pending for retry;
- the exact failure is visible in Settings and runtime telemetry.

If the process has already terminated, no target memory remains to restore. The engines discard session-local addresses and captured values, report target_lost, and permit a clean future attachment without carrying stale addresses into the next process.

Eject, logout, authorization loss, runtime shutdown, target replacement, and normal process loss use the same cleanup primitive as a profile transition.

## Shared runtime architecture

A7OMIC keeps one scheduler. The migration must not recreate the legacy executable's detached worker collection.

The shared runtime owns:

- target identity and process attachment;
- foreground and menu focus gates;
- feature binding state;
- one player cache;
- view and camera samples;
- one overlay renderer;
- one native input dispatcher;
- one process-write capability with exact-session rollback ownership;
- settings snapshots and runtime events.

Profile engines consume immutable samples and request actions through narrow ports. They do not attach to the target independently, walk the same player tree in parallel, create another overlay window, or invoke Windows input directly.

The scheduler checks selected_game before every profile update. Persisted enabled values in an inactive profile are intent only and cannot run.

Recommended cadence:

| Work | Active cadence |
| --- | --- |
| Aimbot evaluation and aim movement | 4 ms when bound and eligible, otherwise 16 ms |
| Triggerbot evaluation | 4 ms when bound and eligible, otherwise 16 ms |
| Universal telemetry | state change or 50 ms |
| player position refresh | 16 ms while Aimbot, Triggerbot, or ESP requires it; otherwise 50 ms |
| full player metadata refresh | 250 ms |
| overlay frame | up to 16 ms while foreground |
| player modifiers | 16 ms |
| FastFlag lifecycle | 100 ms with five-second periodic reapply |

Cadence is scheduling intent, not a hard realtime guarantee.

## Shared player cache

The existing player_cache remains the only player discovery and position source. Its cached record is extended instead of replaced.

Universal consumers require:

- stable player address or session-local target ID;
- username and display name;
- character and humanoid addresses;
- health and maximum health;
- team identity;
- local-player flag;
- bot classification when a deterministic adapter can provide it;
- forcefield presence;
- equipped tool or weapon name;
- head, root, torso, limb, and configured bone addresses;
- part world positions and root velocity;
- character bounding data;
- current screen projection and depth;
- current visibility adapter result with supported, visible, and reason fields.

Fast position data and slow metadata use separate refresh paths. The overlay and targeting engines read one coherent generation so a target ID, position, health value, and team state cannot be mixed across cache generations.

Missing optional data does not invalidate the whole cache. Each consumer applies its own fail-closed rule. For example, Team Check rejects an unknown team, Wallcheck rejects an unsupported visibility result, and weapon text simply omits an unavailable weapon.

## Universal Aimbot

### Activation and output

Aimbot has enabled, keybind, activation mode, and notification settings. Hold and toggle behavior use the shared binding implementation. Selecting another profile, opening the menu, losing foreground ownership, losing authorization, or disabling the feature clears sticky state and stops aim movement immediately.

The production output is relative native mouse movement through the shared input dispatcher. Any recovered aiming_method value that requires a different output path must have a verified implementation before it is selectable. Unsupported methods are rejected during settings validation rather than silently falling back.

### Target eligibility

A target is eligible only when all required checks pass:

- nonzero session target ID;
- not the local player;
- live character and positive health;
- configured aim point available;
- finite projected screen position in front of the camera;
- world distance not greater than configured range;
- screen distance not greater than configured FOV;
- Team Check permits the target;
- Wallcheck permits the target when enabled;
- bot policy permits the target;
- the current profile is Universal;
- Roblox is foreground and the A7OMIC menu is not focused.

Unknown data fails closed for the filter that requested it. Disabling that filter removes only its own requirement.

### Selection and sticky aim

Without Sticky Aim, the engine chooses the eligible target with the smallest screen-space distance from the crosshair. Ties are resolved by stable target ID so target selection remains deterministic.

Sticky Aim retains the selected target while it remains eligible. dont_reacquire prevents choosing a replacement after the sticky target becomes invalid until the activation binding is released and armed again. Without dont_reacquire, the next eligible target may be selected on the following evaluation.

The trace reports candidate count, selected target, selection reason, world distance, screen distance, and every rejected filter count.

### Aim point and airborne behavior

target_bone selects the normal character part or interpolated bone point. airpart and airpart_bone select the point used when the target is classified airborne. A requested part that is missing rejects that target for the current sample; it never guesses an address.

aim_logic controls how the selected sample is transformed before projection. Every exposed mode must map to a named pure function with golden tests. Unknown legacy values fail settings validation.

### Prediction

Prediction has its own enabled state, keybind, activation mode, notification, mode, type, X time, Y time, only-FOV behavior, prediction-point display, and point color.

The baseline recovered semantic formula is:

    predicted.x = position.x + velocity.x * prediction_time_x
    predicted.z = position.z + velocity.z * prediction_time_x
    predicted.y = position.y + velocity.y * prediction_time_y

Additional prediction modes or types found during deeper decompilation become separate pure strategies. They may not mutate the baseline silently.

prediction_only_fov means prediction is applied only while the unpredicted aim point is already inside the configured FOV. The prediction point is an overlay diagnostic and never serves as proof that a target is eligible.

### Fall modifiers

dampen_fall, fall_multiplier, invert_fall, and their values modify only the predicted vertical component. Their order is explicit and tested. A setting is exposed only after its recovered consumer or deterministic semantic rule is defined. Non-finite results reject the sample and emit invalid_prediction.

### Smoothing and shake

The baseline smoothing route divides the screen delta by max(smoothness, 1). smoothness_multiplier is applied once to the configured value before clamping.

Shake is an independently bound modifier with enabled, keybind, mode, notification, smoothness, speed, X amplitude, and Y amplitude. It generates a bounded deterministic waveform from monotonic time and the current target ID, then blends it into the smoothed delta. Injected time makes the behavior reproducible in tests. Shake cannot move aim when the base Aimbot is inactive or ineligible.

### FOV rendering

show_fov_circle draws the configured circle around the current crosshair. FOV color, glow enable, glow color, and glow thickness are overlay properties. The renderer clamps radius and thickness to validated values. The FOV primitive is suppressed while no Universal profile is active.

### Aimbot telemetry

The Aimbot runtime DTO contains:

- status and active binding state;
- selected target ID and name;
- candidate and rejection counts;
- aim point, predicted point, and projected point;
- world and screen distances;
- requested and dispatched mouse delta;
- active strategy names;
- visibility support state;
- last input result;
- last error and update time.

dispatched is true only when the input dispatcher accepts the movement request. It is not represented as game acceptance.

## Universal Triggerbot

Triggerbot is generic weapon fire and is separate from Blade Ball Triggerbot. Its output is a complete left-mouse down/up click through the shared dispatcher.

Settings cover:

- enabled, keybind, activation mode, and notification;
- delay in milliseconds;
- screen threshold;
- hitchance;
- forcefield check;
- FOV check;
- Team Check;
- Wallcheck;
- prediction enabled, keybind, activation mode, and notification;
- prediction mode, type, X time, Y time, and only-FOV rule;
- prediction-point display and color.

Triggerbot consumes the same coherent target samples and the same pure prediction strategies as Aimbot. It does not run Aimbot or depend on Aimbot being enabled.

A target is fire-ready when:

1. the Universal profile and Triggerbot binding are active;
2. focus, menu, and authorization gates permit input;
3. an eligible target sample passes health, team, forcefield, wall, and optional FOV filters;
4. the crosshair lies inside the predicted target screen bounds expanded by the validated threshold;
5. the target has remained eligible through the configured delay;
6. the injected hitchance sampler accepts the attempt;
7. the per-target click latch is armed.

The latch prevents a hot loop from clicking every poll while the same target remains continuously under the crosshair. It rearms after the target leaves the threshold, becomes invalid, the binding is released, or the configured minimum rearm interval passes. Delay state is target-specific and resets when target identity changes.

Hitchance uses an injectable session random source so boundary behavior is testable. Zero never fires and 100 always passes. A rejected chance consumes that armed attempt and waits for a valid rearm edge; it does not reroll at 4 ms until it succeeds.

Triggerbot telemetry exposes target, crosshair hit state, delay progress, threshold, hitchance result, latch state, filter reason, click result, last error, and update time.

## Universal ESP

Universal ESP uses the existing GPU overlay and Streamproof window. It never creates a second overlay or draws through Roblox.

The settings model includes:

- master enable;
- Box and box style/color;
- Chams and chams color;
- Glow, glow color, and glow value;
- Name, username/display-name selection, color, and position;
- Health bar, bar color, and position;
- Health text, text color, and position;
- Distance, color, and position;
- Weapons, color, and position;
- Skeleton and color;
- Flags, color, and position;
- Tracers, color, start, thickness, straight/curvy mode, and Bezier tension;
- China Hat and color;
- Indicator and color;
- Sonar, color, base radius, pulse multiplier, and thickness;
- Team Check;
- Wallcheck, wall action, and not-visible color;
- bot policy;
- maximum distance;
- configurable normalized origin X and Y where applicable.

The recovered readable primitive set is Box, Glow, Name, Health Bar, Health Text, Distance, Weapon, Skeleton, Flags, Tracer, China Hat, and Indicator. Chams and Sonar are evidenced by configuration strings and receive documented overlay implementations rather than in-game material writes.

### Filtering and colors

ESP rejects the local player, invalid characters, dead characters, targets behind the camera, targets beyond max distance, disallowed teammates, and disallowed bots.

When Wallcheck is disabled, normal colors are used. When enabled:

- wall action Hide suppresses a non-visible target;
- wall action Color renders it with not_visible_color;
- an unsupported visibility adapter reports wallcheck_unavailable and fails closed.

Per-primitive colors override the generic visible color where the legacy settings provide one.

### Primitive mapping

The frame and overlay pipeline gains only the smallest reusable commands needed:

- line and polyline;
- rectangle outline and filled rectangle;
- circle outline and filled circle;
- convex polygon;
- centered and positioned text;
- layered copies for glow and outline effects.

Box uses the projected character bounds. Chams uses a translucent filled projected body or bounds representation and remains explicitly labeled overlay chams. Glow layers expanded low-alpha geometry behind the primary primitive.

Health Bar uses clamped health divided by maximum health. Health Text shows a bounded integer value. Skeleton draws only edges whose two cached bones are valid in the same generation.

Flags are composed from known cached facts such as BOT, TEAM, FORCEFIELD, VISIBLE, or weapon state. Unknown facts are omitted rather than guessed.

Tracers start at the configured screen origin or named edge. Curvy tracers use a quadratic Bezier path with validated tension. China Hat is a projected polygon anchored above the head. Indicator renders a bounded off-screen direction marker and never draws for an on-screen target. Sonar uses a monotonic, bounded pulse around the configured origin or target anchor.

Text placement enums are normalized to supported anchors such as top, bottom, left, and right. Colliding text primitives share a layout stack so Name, Health Text, Distance, Weapons, and Flags do not render on top of one another.

### ESP telemetry

ESP runtime state reports cache generation, considered and rendered target counts, per-primitive command counts, skipped reasons, visibility support, render status, last renderer error, and update time.

An enabled toggle is not proof that a primitive was drawn. Command counts are based on the frame actually submitted to the renderer.

## Universal player modifiers

Universal player modifiers reuse the current PlayerModsEngine, current generated offsets, separate ProcessWrite capability, original-value capture, read-back checks where available, and restoration paths.

Each modifier gains its recovered binding surface:

- enabled;
- keybind;
- hold or toggle activation mode;
- notification;
- numeric value when applicable.

Supported modifiers are:

- Walkspeed;
- Jump Power;
- Camera FOV;
- Noclip;
- Fly;
- Spinbot.

The Universal defaults remain 32 Walkspeed, 50 Jump Power, 70-degree FOV, 50 Fly speed, and 1 Spinbot speed unless stronger recovered evidence says otherwise.

Behavior remains:

- Walkspeed writes the rounded value and restores 32;
- Jump Power writes the rounded value and restores 50;
- Camera FOV writes rounded degrees converted to radians and restores 70 degrees;
- Noclip captures exact original collision flags before clearing CanCollide and retries failed restores;
- Fly follows the current camera basis, normalizes movement, and uses the recovered idle velocity (0, 2.6, 0);
- Spinbot rotates the cached initial root basis by elapsed seconds times speed.

The profile gate is an additional requirement. Universal modifier intent cannot write while Blade Ball or no profile is selected. Switching away restores Universal writes before the destination profile starts.

Telemetry stays per modifier and includes binding state, applied state, write count, restoration status, and exact errors.

## Universal FastFlags

Universal FastFlags reuse the current exact-version FastFlag port, embedded recovered JSON assets, original-byte capture, read-back verification, serialized mutation, and restore/reapply state machine.

The Universal dispatcher exposes these recovered preset families:

1. FPS Boost;
2. Gray Sky;
3. Force Region;
4. Lag Ball;
5. Disable Shadows;
6. Ping Boost;
7. Low Quality;
8. Display Roblox FPS;
9. FPS and Ping Boost Streamable.

Hide GUI remains a Blade Ball preset because no Universal-prefixed configuration key was recovered for it.

Disable Shadows and Low Quality retain their recovered associated value fields. Those values are validated independently from each preset's enabled intent and are included in the exact preset request sent to the FastFlag port. A value change while its preset is enabled follows the same serialized restore-and-reapply transaction as another preset transition.

The lifecycle is:

- enable edge applies the selected preset;
- disable edge restores all captured originals and reapplies remaining enabled Universal presets;
- enabled presets reapply every five seconds;
- profile switch, return to selector, eject, logout, authorization loss, target replacement, and shutdown restore applied values;
- unsupported client versions or missing write rights keep every applied field false.

universal_continuously_set_fastflags is configuration-only evidence; the recovered worker reapplies unconditionally. It is retained only as migration metadata unless a runtime consumer is proven. The production lifecycle therefore keeps the evidenced unconditional five-second reapply and does not expose a fake switch.

universal_explorer_popup is application/menu metadata, not an evidenced runtime game feature. Existing Workspace diagnostics remain the host equivalent and are not presented as a Universal memory feature.

Blade Ball and Universal maintain separate enabled intent. The FastFlag engine holds one session-wide original-byte map so switching profiles cannot overwrite a captured original with a value already modified by the outgoing profile.

## Input and focus ownership

All Universal input routes use the existing foreground, menu, authorization, exact-target, and complete-input-pair rules.

The shared dispatcher supports typed requests:

- relative mouse movement;
- left-mouse click;
- existing Blade Ball keyboard or mouse parry actions;
- existing Blade Ball Q action.

Profile exclusivity prevents Universal fire input and Blade Ball combat input from competing. The dispatcher still has one owner per action class and records requested, sent, partial, failed, and blocked outcomes.

Menu focus, Roblox focus loss, profile switching, logout, or target loss cancels pending delays and clears pressed-state bookkeeping. Shutdown emits any required release event before the dispatcher is dropped.

A successful Windows input call is local dispatch telemetry only. It is never labeled as a hit, shot accepted, parry accepted, or server success.

## Runtime events and frontend status

AppStateDto remains the authoritative settings and profile snapshot. Universal runtime details are emitted through a bounded Universal state DTO, either as one app://universal-state event with typed substructures or separate events if nearby code makes that cleaner.

Required status vocabulary includes:

- idle;
- waiting_for_profile;
- waiting_for_target;
- ready;
- active;
- applied;
- blocked_focus;
- blocked_menu;
- unsupported;
- unavailable;
- restoring;
- restored;
- restore_error;
- input_error;
- render_error.

Panels show concise live state and the latest error. They do not infer application from settings values. Runtime events update status-only local state and are never written back into persisted settings.

Settings shows:

- selected profile;
- profile transition state;
- target PID and version;
- process connection state;
- write capability state;
- visibility adapter support;
- latest restoration error;
- Streamproof status.

## Frontend composition

Reusable UI remains under v2_ui_beta/src/components. Game Selector and page composition remain under v2_ui_beta/src/landing. Navigation data, profile filtering, types, and helpers remain under v2_ui_beta/src/lib.

Planned frontend responsibilities:

- v2_ui_beta/src/lib/__universal.ts: Universal settings and runtime DTOs;
- v2_ui_beta/src/lib/__navigation.ts: base, Universal, and Blade Ball navigation maps;
- v2_ui_beta/src/lib/__bridge.ts: commands and runtime event listeners;
- v2_ui_beta/src/landing/__app.tsx: null startup profile, acknowledged navigation, profile switching state, and panel composition;
- v2_ui_beta/src/landing/__features.tsx: selector UI and transition errors;
- focused Universal panels for Aimbot, Triggerbot, ESP, Player Mods, and FastFlags;
- shared compact controls reused from existing Blade Ball panels.

The app does not default selected_panel to the first navigation item. selected_panel is derived safely from the active profile. On a successful profile transition, the first destination feature may be selected explicitly. On return to null, the Game Selector is selected. A stale panel ID from an outgoing profile can never render under the destination profile.

The breadcrumb, back/forward history, sidebar active item, and keyboard navigation operate on the filtered navigation list, not the global catalog.

## Backend composition

Planned backend responsibilities:

- src-tauri/src/settings.rs: Universal settings, patches, validation, and migration;
- src-tauri/src/app/state/app_state.rs: selected profile and transition status;
- src-tauri/src/runtime/mod.rs: profile request, transition transaction, profile gate, cadence, hotkeys, events, and cleanup;
- src-tauri/src/runtime/session.rs and src-tauri/src/services/hub.rs: shared cache and per-session ownership;
- src-tauri/src/games/universal/engine/targeting/target_selection.rs: pure target selection, prediction, smoothing, shake, and trace;
- src-tauri/src/games/universal/engine/combat/control.rs: target hit testing, delay, hitchance, latch, and trace;
- src-tauri/src/games/universal/engine.rs: Universal engine orchestration and state DTO;
- src-tauri/src/runtime/session/player_cache.rs: coherent target samples and additional metadata;
- src-tauri/src/games/esp.rs and src-tauri/src/shared/render.rs: generic Universal drawing and reusable overlay primitives;
- src-tauri/src/services/player_mods.rs: profile-gated bindings and existing restoration engine;
- src-tauri/src/services/fastflags.rs: profile-specific intent over one session-wide rollback map;
- src-tauri/src/shared/frame.rs and src-tauri/src/platform/overlay/mod.rs: reusable primitive commands required by Universal ESP.

Exact filenames may be adjusted to match nearby code, but responsibilities must not be collapsed into one oversized runtime or React file.

## Validation rules

All numeric settings reject NaN and infinity. Proposed bounded validation includes:

- FOV radius: 1 through the current maximum screen dimension;
- world range and ESP max distance: positive and bounded;
- smoothing and multipliers: positive and bounded;
- prediction times: finite bounded seconds;
- shake amplitudes and speed: finite bounded values;
- Triggerbot delay: 0 through 5,000 ms;
- Triggerbot threshold: nonnegative bounded pixels;
- hitchance: 0 through 100;
- color values: normalized uppercase #RRGGBB or #RRGGBBAA according to the existing color contract;
- line and glow thickness: positive renderer-safe ranges;
- origin X and Y: normalized 0 through 1;
- health ratios: clamped at render time, never trusted as already valid;
- keybinds: valid Windows virtual-key values or zero only where unbound is allowed;
- enum strings: exact supported serialized values plus explicit legacy aliases.

Final numeric bounds must match existing component ranges and tests. Frontend limits are convenience; Rust validation remains authoritative.

## Failure behavior

- Unknown profile values fail deserialization or command validation without changing state.
- A profile transition failure leaves no active profile.
- A stale panel ID falls back to Game Selector or the first valid panel for the acknowledged profile.
- Missing target data suppresses only the dependent action and records a reason.
- Unsupported Wallcheck fails closed when Wallcheck is enabled.
- Unsupported write access never breaks read-only Aimbot, Triggerbot, ESP, or Settings.
- A partial process write is rolled back immediately when possible and remains pending when restoration fails.
- Renderer failure clears the submitted frame and reports render_error instead of retaining stale ESP.
- Input failure uses the existing backoff and does not spin at the active cadence.
- Target replacement invalidates every cached address, target ID, sticky target, delay, and original-byte map.
- Settings persistence failure leaves the in-memory settings unchanged.
- Event-listener failure does not turn a feature on or report applied.

## Offline verification

The legacy executable is not launched. Verification uses the reconstructed source as a readable oracle, extracted configuration inventory, pure model tests, and the current A7OMIC build.

Rust coverage must include:

- GameProfile serialization and null startup state;
- acknowledged profile transition order;
- no feature activity with no selected profile;
- outgoing input cancellation and engine reset;
- restoration before destination activation;
- transition failure on live restoration error;
- backward settings migration;
- profile-specific saved configurations;
- Universal settings validation and transactional patches;
- target eligibility and deterministic tie breaking;
- Sticky Aim and dont_reacquire state;
- baseline prediction vectors and every exposed strategy;
- smoothing, fall modifiers, and shake bounds;
- Triggerbot hit testing, delay, hitchance, and rearm behavior;
- zero and 100 percent hitchance boundaries;
- ESP filters and each primitive command mapping;
- text stacking, off-screen indicators, Bezier tracers, and sonar pulse bounds;
- visibility unsupported behavior;
- player modifier bindings, writes, and every restoration path;
- Universal FastFlag preset coverage, exact-version rejection, restore/reapply behavior, and profile switching;
- target replacement clearing stale addresses and original values;
- runtime DTO status truthfulness.

Frontend coverage must include:

- login opens Game Selector with Settings as the only other normal navigation item;
- no Blade Ball panel is selected on launch;
- Universal selection waits for backend acknowledgement;
- Universal navigation contains the complete approved panel set;
- Blade Ball navigation retains every existing feature panel;
- failed transition remains on Game Selector and shows the error;
- returning to selector hides all game panels;
- switching profiles cannot render a stale panel;
- Universal settings patches use the correct namespace;
- runtime unavailable and restoration errors are visible;
- all motion uses motion/react;
- no profile choice is restored after a simulated process restart.

Repository checks after source implementation:

    bun.cmd run test
    bun.cmd run typecheck
    bun.cmd run build
    C:\Users\User\.cargo\bin\cargo.exe fmt --manifest-path src-tauri\Cargo.toml -- --check
    C:\Users\User\.cargo\bin\cargo.exe test --manifest-path src-tauri\Cargo.toml
    C:\Users\User\.cargo\bin\cargo.exe clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
    C:\Users\User\.cargo\bin\cargo.exe build --manifest-path src-tauri\Cargo.toml

## Acceptance contract

The migration is complete only when:

1. Every process launch starts unselected.
2. Only Game Selector and Settings appear before selection.
3. Universal and Blade Ball have isolated navigation and settings.
4. Every approved Universal control has a real runtime consumer or is omitted as configuration-only metadata.
5. No Universal action runs outside the Universal profile.
6. No Blade Ball action runs outside the Blade Ball profile.
7. Profile switching clears input and restores writes before activation.
8. A failed write, input, visibility adapter, or renderer action is visible and never reported as success.
9. Universal Aimbot, Triggerbot, ESP, Player Mods, and FastFlags have backend state, persistence, telemetry, frontend controls, and tests.
10. Existing Blade Ball behavior, Streamproof, and player_cache ownership are preserved.
11. All offline verification commands pass.
12. The legacy executable remains unopened.

Offline completion does not prove current Roblox compatibility, authoritative hit registration, server acceptance, or visual quality in a live game. Those require a separate authorized foreground validation pass and must be reported independently.
