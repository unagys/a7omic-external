# ESP performance follow-up

## Cached draw commands and pose clocks, 2026-09-05

Final installation receipt: the configured development build completed in 24.22 seconds and launched PID 139620 from the existing target directory. Bridge read-back confirms active VD attached to verified target PID 130924 without a profile error. This build includes both pose-clock fixes and the render-bundle candidate. All 13 player-service checks passed after the final source changes. Logs: `work/vd_source_final_native.log`, `work/vd_source_final_receipt.json`, and `work/vd_local_pose_green.log`. Live acceptance remains deferred; this supersedes the pending-installation sentence below.

Exact rendering now records its four stable draw lists in reusable wgpu render bundles. Camera, model, tint, and bone buffers still receive current data for every submitted scene. Mesh replacement, removal, order changes, and style changes invalidate the character bundles; world geometry changes invalidate its depth bundle; resize invalidates the bundle that samples the replaced world-depth view. The same passes, geometry, clipping, fill, outline widths, and draw order are retained.

Fourteen focused renderer checks passed, including GPU readback across wallcheck changes. The expanded cache regression also verifies that pose-only changes reuse bundles, resize replaces the depth-sampling bundle, and invalid poses discard stale character commands. The 32-mesh CPU timing harness measured 905/1,135 us p50/p95 before caching, 1,022/1,343 us in the first mixed test run, and 738/1,067 us in an isolated follow-up. The variation prevents a firm performance claim. The configured build completed in 29.93 seconds and attached successfully, but the subsequent capture was unfocused with no scene. Live comparison remains open at the user's request to continue source work while away from the PC. Receipts: `work/vd_bundle_*.log`, `work/vd_bundle_receipt.json`, and `work/vd_bundle_cadence.json`.

The previous capture script mixed telemetry publication latency into frame age. Runtime performance DTOs are published every 100 ms. Calculating frame age against the DTO's own `updated_at_ms` gives 0-2 ms in the resumed focused capture, rather than the previously printed 3-104 ms wall-clock difference. The script now reports metric age separately and leaves never-produced frame ages null. This corrects diagnostic interpretation; it does not change presentation cadence or close the FPS gate.

Two additional ordering regressions were reproduced. Remote roster refreshes retained old pose data but assigned it the newer metadata timestamp, rejecting a genuinely newer motion completion sampled between those timestamps. Local roster completions could replace a newer motion sample with their older pose. Remote retained poses now retain their original timestamp, and aggregate snapshot time never regresses when an older motion completion updates only pose. Roster scans carry their observation-start timestamp through completion. Local actors and the session's local-position cache retain newer motion for the same character/root; genuinely newer roster samples and replacement identities still update normally. Source receipts: `work/vd_pose_clock_red.log`, `work/vd_pose_clock_green.log`, `work/vd_local_pose_red.log`, and `work/vd_local_pose_green.log`. These changes require a final configured build before installation can be claimed.

## Resumed configured runtime, 2026-09-05

The authorized configured development restart succeeded. The build completed in 29.46 seconds, attached to verified target PID 130924, and reported no profile error. This loaded the character uniform upload, motion ordering, avatar cache, and projection changes described below. Their earlier pending-restart notes are historical. Receipts: `work/vd_resume_native.log` and `work/vd_resume_receipt.json`.

The subsequent 48-sample capture stayed focused with exact character and world scenes present throughout. The display remained 480 Hz; rolling presentation ranged 261.5-307.9 FPS. In the final sample, present p50/p95 were 3,239/4,099 us, render p95 was 4,054 us, control p95 was 1,518 us, maintenance p95 was 1,798 us, and world age was 4 ms. Dropped frames increased from 375 to 6,291. The scene changed during capture (198,717 depth triangles initially and 209,007 finally), so this is not a controlled before/after benchmark. The full-refresh gate remains red. Full evidence: `work/vd_resume_cadence.json`.

## Identity card stability and projection allocations, 2026-09-05

`cached_image` previously returned no image whenever a thumbnail writer held the cache lock, even if the avatar had already been displayed. That changed the identity card's icon and width for a frame. A deterministic regression warmed an avatar, held the writer lock, and reproduced the disappearance. Rendering now keeps the last completed immutable cache snapshot on its thread while the writer is busy, then adopts the latest snapshot when available. Background writers use copy-on-write maps; rendering neither waits for the writer nor performs disk reads. A newly requested image may still be absent until it is first observed, as before.

Shared hitbox corner enumeration is now a lazy iterator, and avatar bounds accumulate minimum/maximum coordinates in one pass. This removes each part's temporary corner vector and the combined projected-point vector from label/box bounds. Corner order, projection, clipping and final rounding remain unchanged. The generic trigger-hitbox consumer also avoids per-part corner vectors through the shared iterator.

The busy-writer regression passes and verifies replacement images become visible afterwards. All 15 VD player-ESP checks pass when run serially, and the existing trigger-hitbox sizing regression passes. An initial parallel ESP run exposed the busy-cache avatar miss; it was not a projection mismatch. Receipts: `work/vd_avatar_cache_red.log`, `work/vd_avatar_cache_green.log`, `work/vd_projection_check.log`, and `work/vd_projection_trigger.log`. This confirms a source-level card flicker mechanism, not every reported label disappearance or the live cadence gate. The configured dev restart and live verification remain pending.

## Motion and roster ordering follow-up, 2026-09-05

The motion worker copied health, maximum health, forcefield, and grounded state from its input roster instead of reading them. When that worker finished after a newer roster update, `commit_motion` could overwrite newer state with the cached values. Remote motion also lacked the older-timestamp rejection already present for the local actor. Both behaviors were reproduced in focused service regressions before the fix.

Motion samples now contain motion data only. Roster updates retain ownership of state metadata and its freshness timestamp. Remote samples older than the player's published timestamp, and samples with a zero timestamp, are rejected. Current motion continues to update the shared pose and generation. Character identity and ESP freshness checks remain intact.

All 12 player-service tests pass, including both new regressions. The signal test now sends pose changes through the motion path and metadata through the roster path, then repeats the same motion to verify signals only fire for actual changes. Receipts are retained in `work/vd_motion_state_red.log` and `work/vd_motion_state_green.log`.

This fixes a demonstrated state rollback, not a confirmed explanation for every intermittent label disappearance. The changes are compiled into the test target but still await the configured dev restart requested after automatic review rejected the earlier detach command. No new live acceptance or release-readiness claim follows.

## Character upload follow-up, 2026-09-05

The exact renderer now stores its five character-layer uniforms in one buffer with independently aligned binding ranges. A moving silhouette updates that buffer once instead of issuing four separate layer writes. Bone updates remain separate, unchanged data is still skipped, and each layer retains its existing color, width, depth behavior, and draw order. The adapter's uniform-offset alignment determines the stride. No presentation cap, geometry reduction, feature removal, or design change was introduced.

An ignored, explicitly invoked CPU timing harness exercises `ExactRenderer::prepare_targets` with 32 meshes, 16 bones per mesh, changing model and bone transforms, and 128 measured frames after warm-up. This corresponds to the production scene builder's changing model-transform path. The before measurement was p50 821 us / p95 1,253 us. The final isolated measurement was p50 439 us / p95 483 us. These are component timings in the debug test profile, not FPS improvements or low-end-PC acceptance.

All 13 focused exact-renderer checks passed, including real GPU pixel readback for fill, outline, occlusion, and wallcheck. The reused-renderer wallcheck regression now changes tint and model position between frames to cover updated shared-buffer bindings. Evidence: `work/vd_upload_before.log`, `work/vd_upload_after.log`, and `work/vd_upload_final.log`. The timing harness stays ignored during normal test runs and adds no runtime instrumentation.

The running configured dev application has not loaded this optimization. Automatic review rejected a combined instrumentation/detach command without a detailed reason; local compilation and GPU tests proceeded without detaching the game. A configured dev restart and focused live capture are still required. The earlier 480 Hz cadence gate remains red, and unresolved world geometry plus the VD mechanism gaps remain open.

## Product constraint

Preserve every feature and the existing visual design. Optimize CPU work, GPU uploads, allocations, and hidden-surface activity for lower-end PCs. Do not lower display cadence, remove wall fill, replace body outlines with skeletons, reduce mesh detail, or silently disable controls to obtain a faster result.

## Reproduced bottleneck

On 2026-09-05, a continuously focused VD capture reproduced the reported stutter with both exact character and world rendering enabled. The rolling presentation rate fell to 38.4 FPS on a 480 Hz display, render p95 reached 279,850 us, and dropped-frame accounting increased from 18,798 to 24,680 over approximately 12 seconds. World snapshot age was 3-7 ms. This was a render stall, not evidence of a 280 ms player-read delay.

Temporary stage instrumentation identified repeated CPU preparation and upload of world-depth geometry in both renderers. Later loaded map data reached 1,865,541 depth triangles. Replacing one combined immutable world mesh invalidated the full upload whenever a relevant part or asset changed. Separate world-object preparation also rescanned unchanged indices, allocated instance arrays, and rewrote unchanged instance data on new scene generations.

Evidence is retained in `work/vd_esp_stutter_active.json` and `work/vd_esp_profile_native.log`. Instrumentation tagged `[DEBUG-vd-esp]` has been removed from source.

## Changes

- The background world-depth cache keeps independent groups of up to 64 source parts. Moving one part replaces its group while unchanged groups retain their immutable geometry. Geometry excluded from occlusion no longer invalidates the filtered map merely because its source generation changed.
- Both GPU depth caches retain unchanged group uploads. Already baked identity-transform vertices upload directly without another CPU transformation and concatenation pass. All source triangles remain present.
- World-object uploads retain both immutable vertex and index sources, validate geometry only when those sources change, reuse instance storage and active-key storage, and skip writes when instance values are unchanged. Replaced indices invalidate the upload even when their count is unchanged. Invalid replacements still remove stale geometry.
- Losing target focus clears and parks presentation through the existing mailbox. Returning focus submits a fresh frame and requires a completed presentation before revealing the overlay. Hidden time is excluded from presentation timing and does not create artificial frame misses on resume.

## Verification and limits

One ignored-geometry invalidation regression failed before the cache fix. Fifteen focused checks subsequently passed across three runs, including changed-part cache reuse, independent GPU chunk uploads, invalid replacement handling, through-wall silhouette fill, near-coplanar depth, continuous outer outlines, instance/index replacement, and presentation pause/resume timing. Logs: `work/vd_esp_depth_red.log`, `work/vd_esp_depth_green.log`, `work/vd_esp_batches_green.log`, and `work/vd_esp_pause_green.log`.

The first post-change capture with approximately 480 FPS had no exact character or world scene and is not acceptance evidence. A later retained-scene sample reported approximately 241 FPS and 5.3 ms render p95, but its continuously focused follow-up was unavailable. That sample is not a like-for-like success claim. The final build still needs a continuously focused, feature-populated capture and gameplay visual confirmation. Low-end hardware performance has not been measured, and the 480 Hz cadence gate has not passed.

Read-only capture script and temporary receipts remain under `work/`. No quality settings, feature toggles, visual design, or production release were changed by this follow-up.

The final configured development build completed in 26.23 seconds and launched PID 73000. Its bridge reports active VD attached to verified target PID 130924 without a profile error. Final receipts: `work/vd_esp_optimized_native.log` and `work/vd_esp_optimized_receipt.json`. The final snapshot has no presented exact/world scene and does not satisfy the focused gameplay acceptance requirement.

## VD ESP usability controls

`Character Wallcheck` is an independent, persisted VD visual setting (default off to preserve existing profiles). It depth-tests the exact body outline per pixel, without substituting skeletons or adding presentation-thread process reads. Occluded outline fragments and the through-wall fill are hidden while enabled. Player labels and other 2D player annotations remain visible, as stated beside the toggle. The body outline is withheld while character depth is unavailable.

Character depth uses the same background geometry observation as world markers. Its cached mesh list shares the existing map chunks and adds the interactable geometry excluded from marker self-occlusion. Moving an excluded object rebuilds the extra blocker geometry without replacing unchanged map uploads. The renderer does not assume this geometry is a complete representation of every game effect, transparent surface, or streamed-out object.

`Fade During Interactions` defaults on. A fresh, readable observation of the current character's progress bar or skill check reduces player/world ESP opacity to 20 percent of the configured value. It restores the normal value when that observation is absent, stale, unreadable, or belongs to another character. It reuses the action observer without enabling automated inputs. Crosshair and combat indicators retain their existing appearance. This de-emphasizes ESP during interactions; it does not detect or mask every arbitrary game HUD rectangle.

Focused verification covers GPU outline clipping and toggle transitions, hidden-marker blocker restoration/cache reuse, stale/foreign HUD rejection, and persisted visual settings. The VD UI file's 26 tests and frontend typecheck/build passed. Logs for this follow-up are retained under `work/vd_esp_ux_*`. Gameplay visual acceptance and the low-end/high-refresh performance gate remain separate and unverified.

The final focused Rust run passed 11 checks. The configured development build completed in 36.45 seconds and launched PID 60492. Bridge read-back confirmed active VD, verified target PID 130924, no profile error, character wallcheck off, and interaction fade on. `work/vd_esp_ux_receipt.json` records this state. No exact or world scene was presented in that receipt, so it is installation/read-back evidence only.


### Character-depth clock follow-up

A regression reproduced a fresh depth completion being rejected when it arrived after the timestamp captured at the beginning of the control tick. The character-depth getter now evaluates freshness against the current consumption time, retaining rejection of genuinely expired or replaced geometry. The failing and passing receipts are `work/vd_esp_depth_clock_red.log` and `work/vd_esp_depth_clock_green.log`.

A new 48-sample, continuously focused capture with exact character ESP active reported approximately 157-178 FPS on the 480 Hz display. Render p95 ranged approximately 6.7-7.8 ms, and dropped-frame accounting increased from 25,147 to 31,078. World ESP was not drawn in this window, so duplicate world rendering is not established as its bottleneck. `work/vd_esp_ux_followup_cadence.json` retains the full measurements. This capture occurred while the focused test build was running and is not an isolated performance comparison. The full-refresh acceptance gate remains red.

## Shared pose storage and motion reads, 2026-09-05

The exact renderer now keeps all character bone and layer data in one reusable GPU buffer. Each mesh binds aligned ranges directly. A frame uploads the changed span once, without per-mesh staging allocations or GPU copies. Growth, reordered characters, replaced geometry and changed bone layouts rebuild affected bindings and draw bundles; ordinary pose changes preserve them. The allocation follows the adapter's storage and uniform alignment limits. Mesh detail, layer colors, widths, draw order and wallcheck semantics are unchanged.

The motion worker reads each full part's adjacent rotation and position in one operation, including velocity for the root. It validates finite values and falls back to separate reads if generated offsets no longer describe contiguous fields. This removes a split read within each part, not synchronization across every engine object.

The same ignored 32-mesh CPU render benchmark measured p50/p95 of 732/1,082 us before this work and 490/638 us with shared storage. This is approximately 41% lower component p95 in the debug fixture, not a live FPS improvement claim. Thirteen focused checks passed. The GPU pixel regression additionally passed after exercising consecutive frames with reversed character order, buffer growth, tint changes and wallcheck transitions. Receipts: `work/vd_stable_upload_before.log`, `work/vd_stable_arena_bench.log`, `work/vd_stable_arena_tests.log` and `work/vd_stable_arena_reorder.log`.

The live baseline reproduced 106 FPS, render p95 11,742 us, 1,538,414 depth triangles and approximately 17,550 MiB process working set in a 2560x1369 window (`work/vd_stable_focus_retry.json`). A subsequent intermediate-build capture contained 48 focused samples over 12.328 seconds, ending at 245.8 FPS, present p50/p95 4,001/5,441 us, render p95 5,406 us, control p95 1,298 us, maintenance p95 2,017 us, snapshot age 1 ms, and 5,883 additional dropped frames (`work/vd_stable_profile_warm.json`). That scene had 346,731 triangles and a 1216x817 window, so the FPS and memory differences are not comparable optimization evidence. The initial approximately 480 FPS reading had no exact/world scene and does not count. The 480 Hz acceptance gate remains red.

Temporary per-stage logging localized recurring CPU work to character preparation and 2D painting, with additional geometry-update spikes. It was removed before the final configured build. That build completed in 26.98 seconds and launched PID 92864. The bridge confirms active VD attached to verified target PID 130924 without a profile error (`work/vd_stable_final_native.log`, `work/vd_stable_final_receipt.json`). The first final-build capture contained only two focused samples and no focused exact scene, so it is not acceptance evidence (`work/vd_stable_final_cadence.json`). Read-only capture scripts, benchmarks and logs remain under `work/`.

A final follow-up captured 17 focused exact-scene samples across 4.202 seconds before focus was lost. At 2560x1369 with 116,680 world-depth triangles, the last sample reported 271.46 FPS, present p50/p95 3,346/6,763 us, render p95 6,746 us, control p95 1,296 us and maintenance p95 1,670 us. Dropped frames increased by 2,051. The window is too short for acceptance and its observed cadence is still below 480 Hz (`work/vd_stable_final_followup.json`). Working set was approximately 730 MiB; this short, smaller-scene observation does not establish that the earlier memory growth is fixed. No beta-ready or stutter-free claim follows.

## World draw command reuse, 2026-09-05

The world renderer now records reusable depth and object render bundles. Camera, pose and tint changes update existing GPU buffers without rebuilding unchanged draw commands. Replaced geometry, changed draw order, instance counts, buffer growth and changed depth sources invalidate the affected bundle. Fill/outline order, stencil reference, two-sided wall depth, mesh detail, opacity, width and full-refresh scheduling are preserved. The outer render pass binds the stencil-using fill pipeline before setting its stencil reference, as required by the installed wgpu backend's state tracking.

The same debug CPU fixture (80 depth chunks, 32 object batches) measured p50/p95 535/785 us before and 321/499 us after the change. A later verification run measured 310/389 us. These are component timings with synthetic geometry, not live FPS or low-end hardware acceptance. Twelve focused checks passed, including GPU fill/outline pixels, changed draw order, resized instance storage/counts, changed geometry and unchanged-depth reuse. Receipts: `work/vd_light_world_before.log`, `work/vd_light_world_final.log`, `work/vd_light_world_verified.log`.

A proposed text-layout cache did not improve the moving-label benchmark and was removed. The ignored label timing harness remains available; no extra layout cache is shipped. All temporary timing/probe receipts remain under `work/`. Human testing is deferred by the user. The previous live 480 Hz gate remains red and no stutter-free, low-end-ready or beta-ready claim follows from these source checks.

The configured final build completed in 38.67 seconds and launched PID 75444 with the MouseService candidate and world command reuse. Bridge read-back confirms an active VD profile attached to verified target PID 130924 without a profile error. Cleanup of the prior runtime succeeded without pending work or errors. Receipts: `work/vd_light_native.log`, `work/vd_light_native_receipt.json`, `work/vd_light_cleanup.json`. No new focused gameplay cadence measurement was requested after the user deferred human testing.
