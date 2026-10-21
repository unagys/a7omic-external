# Violence District radar

Status: integrated source implementation. Native visual, capture, lifecycle and cadence acceptance is pending. Synthetic geometry tests do not establish complete map coverage.

## Minimap appearance

The current September 8 minimap is an opaque circle with lock, view and close controls on one side and three configurable layer controls on the other. Chase uses the 2D cutaway; Explore uses actual indexed XYZ triangles with a depth-tested orthographic projection. Current actors, objective positions and available pose links share that projection. Missing pose falls back to a marker. The local actor uses a white heading arrow. No decorative terrain or fabricated wall extrusion is added.

The September 7 rounded-hexagon preview, 280 by 280 saved layout and edit-only-control descriptions are historical. Current dimensions come from normal persisted layout settings. The roof patch leaves the native window implementation unchanged. Browser replay of actual captured geometry demonstrates worker rendering, not current native appearance or cadence acceptance.

## Trigger

Enable **Map Radar** in the Violence District Visuals tab. The dedicated window requires an authenticated session, the selected Violence District profile, enabled radar settings, and no panic stop. Its visibility is independent of the main menu. Defaults are locked and capture protected.

## Cutaway and threat rework (September 8)

The current renderer prioritizes a quiet north-up map, a white local arrow, and a red killer marker. Surface fills and warm wall cut lines have separate contrast. Wall strokes use the displayed world scale, keeping their main cut edge approximately 2.4 CSS pixels wide across raster resolutions. Butt caps retain supplied doorway endpoints. This is a readability stroke, not a claim about physical wall thickness. Unobserved areas remain plain and dark; no room, wall, or route is inferred.

Nearly-horizontal geometry above the selected floor tolerance is serialized separately as `raised_surfaces`. Each tuple contains six world X/Z coordinates and the mean height above the selected floor of that emitted, vertically clipped triangle. Floor and raised polygons share the existing 30,000-triangle output budget. Slopes retain the floor-layer behavior. The existing upper clipping band and wall cut at `floor + 3` are unchanged. The renderer fills raised tops separately without drawing internal triangle edges. This records observed height, not an obstacle or walkability classification. Older geometry payloads without this optional frontend field still render.

When a current local player exists but a matching floor map does not, the surface becomes **Players only**. Current players still render, and map-only objectives and special markers are withheld. A small bottom status replaces the central floor warning. It does not retain stale floor geometry, relax player freshness, or guess a support height. A missing local player snapshot is still reported truthfully.

Known current killers are painted after other players. The closest killer receives an always-visible role/distance label, independently of the Names setting. Beyond the inset circular map boundary, the killer becomes an edge bearing rather than disappearing. Distances are in Roblox studs, not inferred meters. Above/below chevrons require a known floor. Unknown roles or stale identities are never promoted to killer markers. The directional cone is a small heading cue, not a camera FOV or a suggested route.

`work/vd_minimap_rework_preview.ts` renders the production worker/canvas with a synthetic room and a no-floor/off-range-killer case into `work/vd_minimap_rework_preview.png`. This is renderer evidence only. It does not establish coverage, floor stability, or cadence in a live Violence District map. Those earlier deferred tests are now included in the passing configured VD suite; the final suite passes 670 tests with nine live tests ignored.

Remaining source restrictions include unsupported exact geometry, pending/failed mesh assets, and explicitly bounded geometry output. The 500,000-triangle input cap now follows local spatial selection. Unavailable exact assets and incomplete scene coverage remain unresolved. A fresh focused native session is required to identify the actual missing wall sources.

## Actual 3D structure and roofs

The native worker exports actual XYZ vertices and indices for the selected local scene. The WebGL worker draws depth-tested faces and edges; floor slicing does not become a guessed fixed-height wall extrusion. A separate translucent roof layer uses `roof_vertices` and `roof_indices` and the same camera as the main mesh and markers.

Roof selection reuses the 32-stud spatial support cells. In each cell it selects the lowest qualifying near-horizontal observed level above the selected floor plus 5.6 studs, using 0.5-stud level buckets and at least 20 square studs of clipped XZ area. Only actual triangles clipped to that cell are emitted, preserving original/interpolated Y. Different cells may retain different roof heights. This rule does not prove that every ceiling or sloped roof is represented. Clipping computes intersections in f64 and converts once to f32 so adjacent cells share seam endpoints. Main and roof meshes share a 150,000-vertex / 300,000-index budget with main geometry first; no partial roof polygon is emitted when the remaining budget is insufficient.

## Execution flow

1. The profile requests the shared world-depth sample. Enabling radar also requests full-rate control updates and, for the Characters style, shared avatar pose data.
2. The normal profile render pass publishes references to the latest player generation, objective snapshot and world geometry into one replaceable worker slot. Radar does not scan the process independently.
3. The worker transforms observed mesh triangles into world coordinates. Spatially indexed support queries select an observed floor below the local character. Manual floor selection uses the observed level list.
4. A horizontal plane intersects actual vertical triangles to produce wall segments. Floor triangles are clipped to the selected vertical band, retaining supported slopes while excluding high roof surfaces. The worker regenerates a slice when geometry, floor, range, or the local map chunk changes.
5. Explore separately uses indexed main and roof meshes with actual XYZ heights. Both map and markers use the same orthographic camera. Frame IPC returns current actors and objective state. Separate revision-based geometry IPC transfers the map only when needed. A browser worker rasterizes the map with one current job and one replaceable pending job.
6. The window paints the latest valid map and actor state on every browser animation frame. In the north-up Chase view, world X maps right, world Z maps down, and north is negative Z. Explore transforms XYZ through the shared 3D camera. Marker positions retain the world scale. Character pose glyphs have a minimum readable scale, so glyph dimensions are not collision dimensions.

## Components and state

- `games/violence_district/visuals/radar.services.rs`: replaceable requests, identity epochs, worker lifecycle, serialized actor/objective/frame data, geometry transformation, support queries and floor slicing.
- `app/__radar_window.rs`: native visibility, placement, lock state, capture affinity and layout persistence.
- `app/__radar_commands.rs`: authenticated frame/geometry access and bounded frontend timing receipts.
- `landing/__vd_radar_page.tsx`: independent window controls, latest frame requests and animation-frame painting.
- `lib/__radar_worker.ts` and `lib/__radar_canvas.ts`: map rasterization and live overlay drawing.
- `lib/__radar_metrics_worker.ts`: percentile calculation outside the animation-frame callback.
- `settings/__vd_radar.rs`: persisted enabled, locked, capture, range, style, floor, label and window layout settings.

## Runtime identification

Actors reuse the same local identity and current roster as the profile. Each identity epoch combines player generation and character address. Role, life state, equipped item and pose are observed shared data. The radar does not classify arbitrary Models as players or invent NPC identities. Objective categories come from the shared world observer.

Geometry age comes from the shared world-depth observation time, not the time radar receives or repaints it. Actor snapshots older than the shared freshness limit are rejected. The shared world-depth reader supplies samples within its 750 ms freshness limit. Radar may retain a previously supplied scene only within its existing two-second limit, measured from that original observation. It still queries actual support at the current player position. New identity epochs invalidate earlier maps and actors.

The geometry worker takes the newest request from the same identity after rebuilding mesh geometry, before selecting the current floor and constructing player/objective markers. This avoids rejecting a fresh player solely because scene preparation aged the request that started the work. Empty frames caused by transient stale player data retain the identity epoch; an actual clear or identity change advances it.

The native `get_vd_radar_map` command serializes geometry off the window thread and returns raw bytes through Tauri's buffer response. The authenticated local HTTP bridge exposes the same byte payload. The WebView transfers the buffer to the map worker, which decodes it and returns an image plus small bounds/floor/revision metadata. Triangle arrays stay in the worker. At most one raster job runs and one newer job waits; a new identity clears queued work. The original JSON geometry command remains available for diagnostic receipts.

Timing samples are collected every visible animation frame. A separate worker calculates each completed observation window's percentiles. Reports from a replaced identity or refresh target are discarded. Window-close settings persistence also runs off the native window event callback.

## Failure handling

Unknown support, unavailable/expired geometry, or a pending matching raster displays **Players only** while the local player remains fresh. Missing/stale local player data displays **Waiting for players**. The status title distinguishes source absence, unknown support, pending rasterization and truncated coverage. Coverage remains explicitly partial because the source does not prove that every map mesh was resolved. Triangle and output bounds report truncation rather than fabricating geometry.

A failed raster worker releases its active job and is recreated after a bounded background retry delay, including when the map revision has not changed. Retries back off from 250 ms to 5 seconds without slowing presentation. A worker that does not answer within two seconds is terminated and retried. An identity change terminates the old raster worker immediately; late replies from retired workers close their bitmap. The previous bitmap can remain visible only while its original floor, epoch and age are still valid. Native recovery acceptance is pending.

Geometry transport may satisfy a requested revision with a newer revision in the same identity epoch. The raster worker preserves the returned revision. A completed bitmap can wait for frame IPC to catch up, but the drawing path still requires a fresh frame, matching floor and epoch, and a current geometry observation. Optional metric validation or a metrics-worker failure does not reject otherwise valid map frames.

Missing pose data uses a marker. Unreadable objective progress remains unknown. Native capture or placement failures hide the window and expose an error. Locked mode ignores cursor events; edit mode enables dragging and resizing. Gesture changes are coalesced and saved after mouse release.

## Verification

September 8, 22:41 +07 verification: the configured development executable built in 2m 02s and started as PID 115368. It includes the indexed 3D mesh, separate translucent observed-roof layer, menu-key repair and retryable auth-refresh repair. The current UI is a circle with six side controls and 2D Chase / 3D Explore views. The final VD suite passes 670 tests with nine live tests ignored; four asset-cache tests, 23 frontend tests, frontend typecheck/build and configured Clippy pass. The roof-specific source review has no findings. Adjacent-cell clipping now uses f64 intersections before one f32 conversion, with a regression for visible grid seams. These checks do not establish complete map coverage or live visual acceptance. At the user's request, target selection changed to biixiann (display name bryann, UserId 9138945623), while x28bian is reserved for the user. The post-build app was authenticated but reported an unavailable game connection; a DataModel/process alone does not establish a connected round. The user stopped Computer Use with Escape before server switching. Desktop control and the AFK helper remain paused. A verified connected bryann session, roof appearance and the native cadence gate remain pending. The latest measured cadence is still red at 134.29/480 FPS with 3,457 additional dropped frames. Receipts: `work/vd_roof_receipt.json`, `work/vd_native_test_1788881784686.log`, `work/vd_native_clippy_1788881890835.log`, `work/vd_accounts_1788882081956.json` and `work/vd_radar_live_1788878498750.json`.

Synthetic tests cover an opening below a lintel, floor/roof separation, stair support, transforms and malformed indices. Frontend tests cover the coordinate transform, freshness, floor relation and floor selection. These are source-level checks only.

Live acceptance must cover a recognizable current room and doorway, walking around an obstacle, ascending stairs, an actor moving above or below the selected floor, independent operation with the menu closed, lock/edit/resize persistence, detach/reconnect and actual capture behavior. Browser timing reports must be distinguished from operating-system presentation evidence. The repository native cadence gate remains required.
