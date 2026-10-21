# Violence District chase route advice

Updated: 2026-09-07. Source implementation and regression evidence; active-game acceptance remains open.

## Feature

C01 displays a direct route to an observed available pallet or window when measured survivor motion reaches that resource before the observed Killers. It is advice only. It does not steer, interact, find paths around corners, or establish that using the resource will prevent damage.

## Trigger

The Chase Route control must be enabled. The mechanic observer must report a current `IsChased=true` for the same data model and local character. The local player must be an active survivor with fresh canonical motion and state. Its sequence belongs to the local-player service and is independent of the remote roster sequence.

## Execution flow

1. Runtime supplies the shared canonical local player, remote roster, objective snapshot and immutable world-depth mesh snapshot.
2. The control path publishes the newest request to one replaceable pending slot. A worker finishes its active request while newer motion publications replace the pending request.
3. The worker reuses its spatial index while the data model, depth Arc and objective geometry are unchanged. A new ordinary world publication does not force rebuilding the index. Exact geometry transformations, part/mesh identity, objective generation/position and pallet state participate in comparison. Generator progress and distance changes do not change collision geometry.
4. The solver checks actual root dimensions and swept volume against floor and obstacle triangles. It considers only directly traversable candidates with usable exact geometry. A floor gap, obstacle, missing geometry, unsupported motion or nonpositive interception margin rejects the candidate.
5. The result retains the original input snapshots and observation timestamp. The consumer can accept a completed result after newer motion publications, provided its source remains eligible and at most 100 ms old.
6. Presentation revalidates the source against the current local character, Killers, world and depth before projecting the route through the shared player view. It draws a line, target dot and observed interception margin. It does not relabel old observation times as current.

## Components

- `__external_features.rs`: setting, mechanic and worker coordination; completed-result retention and current-source validation.
- `__chase_assist.rs`: request/result contracts and interception calculation.
- `__chase_worker.rs`: latest-only work, lifecycle cancellation and geometry reuse.
- `__chase_geometry.rs` and `__chase_route.rs`: spatial index, floor support and swept route calculation.
- `__chase_source.rs`: current identity, freshness, Killer membership and immutable geometry comparisons.
- `__external_render.rs` and `__runtime_render.rs`: final identity/age checks and shared projection.
- Existing canonical player, world and depth services remain the data owners. Chase does not perform process or asset reads on the control or presentation path.

## Data and state

The recommendation records the data model, local key and character, objective key/kind/position, measured travel times, margin, source roster/world sequence and original capture time. Its retained request also carries the actual shared geometry observation time. Fresh player publications cannot renew cached geometry age. Sequence numbers remain diagnostic source metadata. They are not required to equal later motion-publication numbers.

The worker holds one active request, at most one pending request and one completed slot. Its cached geometry retains its immutable source. Starting another request for the same player does not cancel active work. Disable, missing mechanic/player/world state, stopped chase, data-model replacement or local-character replacement cancels the lifecycle epoch. A result from a cancelled epoch cannot be consumed even if publication races with cancellation.

## Runtime identification

Use the mechanic observer's data model and character together with the canonical local key. Killer matching requires the same keys and character addresses, readable current state and an eligible Killer role. Missing, added or replaced Killers invalidate prior advice. The world must remain fresh and contain the same relevant geometry and objective identities. Replacing the depth Arc invalidates the old recommendation, even when an independently allocated mesh might describe equivalent triangles.

## Failure handling

- Reject undated, future-dated or expired evidence. Motion/mechanic/completion evidence expires at 100 ms; local and Killer state use the shared state freshness contract. World geometry retains its actual 750 ms source-age bound, and the objective snapshot retains its existing freshness contract. A still-populated filtered-depth presentation cache is insufficient when the shared geometry sample is unavailable.
- Reject respawns, role/life-state changes, removed/replaced Killers or objectives, pallet drops, geometry changes and depth replacement.
- Cancel and clear on disable, loss of current chase state or unavailable source identity. Preserve the worker for later reuse.
- Keep at most the latest pending request. Do not queue historical frames or block presentation waiting for a new solution.
- Report unavailable geometry or motion without inventing floor support or a successful gameplay result.

## Verification

The initial independent-local regression reproduced rejection of a fresh local sequence and acceptance of expired local state. The corrected focused suite passed 11 tests in `work/vd_chase_local_regression_sep7.log`.

`work/vd_chase_pipeline_regression_sep7.log` passed 16 focused tests, including bounded pending replacement under 500 submissions, active-work completion, cancellation, source replacement and character rejection. `work/vd_chase_geometry_age_regression_sep7.log` passed the final 535-test VD suite, with zero failures and seven ignored native tests. A consumer-to-render regression supplies a completed route, publishes newer local/roster/world generations and requires the three route draw commands while preserving the original capture time. Additional tests reject missing, expired and future geometry despite fresh players and a populated filtered-depth cache.

After separating the existing worker, index and route algorithms into files below 400 lines, `work/vd_chase_full_regression_sep7.log` recorded 1127 passing library tests, 18 ignored and one failed architecture file-length gate in 32 other files. All chase tests passed. `work/vd_chase_split_clippy_sep7.log` completed with 165 warnings. This is not a repository-wide green result.

Live 45-second observations before these repairs produced no usable route. The historical capture ended disconnected; it is not a statement of the current game session. No new live route, doorway traversal, gameplay benefit or native cadence acceptance is claimed. Metadata comparisons avoid triangle-array traversal, but their control/presentation cost must still pass the repository's attached-display cadence gate on the actual scene.

The earlier configured debug executable included those repairs and the module split. `work/vd_chase_split_native_sep7.log` records the successful build; `work/vd_chase_split_native_state_sep7.json` records PID 35440 with no verified game connection. This establishes loaded native code only.

## Mechanic observer startup and source age, September 7 afternoon

The mechanic observer was started from the VD control update and synchronously waited up to one second for a worker startup acknowledgement. Removed that acknowledgement channel and wait. Requests can already be published before the worker starts because LatestSlot retains the newest pending request. Thread creation errors still propagate, finished workers remain detectable, and drop still sets the running flag and wakes the request slot. A startup timeout can no longer leave an unowned scanning thread running.

The observation timestamp now precedes the character attribute and Killer-template reads. Time spent scanning counts toward the existing 100 ms freshness limit instead of refreshing an earlier IsChased observation at publication.

The startup change passed Cargo check including test targets in 31.40s (`work/vd_mechanic_start_check_sep7.log`). Both changes passed Clippy including all targets in 22.01s (`work/vd_mechanic_start_clippy_sep7.log`), with 133 lib-test warnings including duplicates. No tests were executed. No native application was restarted and no gameplay input was sent. This removes one explicit control-path wait and repairs observation age; it does not establish the native cadence gate or complete the missing Killer ability contracts.