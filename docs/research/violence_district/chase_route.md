# Chase route: connected floors and interception

Status: connected visual-route source integrated September 8, 2026. Rust compilation, test execution and live acceptance remain pending at the user's request.

Read the [shared external contract](external_contract.md) first. This packet covers the pending Chase Assist only. The output remains route advice, with no automatic movement.

## Current source and remaining gaps

### Supplied FLNS and Vora movement routines

The supplied [FLNS source](../../../../FLNS.VD.FREE.lua), lines 3402-3412 and 5037-5053, selects the cached generator point farthest from the killer in straight-line distance, then assigns the local root's `CFrame` above it. The supplied [Vora source](../../../../Vd-VoraHub1.txt), lines 1545-1587, prefers the gate farthest from the killer, then a generator, then a point 80 studs directly away. Its `Vora_TeleportToPosition` at lines 1187-1218 anchors the root, disables character collisions and directly relocates it. The killer farming routine at lines 1660-1731 similarly relocates near a selected survivor and attempts a basic attack.

These inspected flows provide neither a walkable route nor evidence that a resource can be reached before interception. The gate-first preference is a script choice, not a safety ranking. Direct relocation and collision disabling bypass the very floor, wall and travel constraints this feature must evaluate. None should be transplanted into Chase Assist, whose accepted scope is route advice without automatic movement.

Retain the connected-support and along-route interception methods below. Use the supplied routines as negative cases: a far resource across a sealed wall, a preferred gate on another floor, an 80-stud away point without support, and a destination whose approach is intercepted. A far endpoint must not pass route acceptance merely because these scripts can teleport to it. Exact file fingerprints are recorded in the shared contract.

### Source corrections verified during deep research

The September 7 re-read found that `__chase_route.rs` now searches near `start.y - root_size.y/2`, retains the nearest initial floor within `__SUPPORT_GAP`, and follows neighboring floor heights. `__chase_assist.rs` now calls `first_interception` along the direct segment and minimizes its arrival margin. The earlier highest-overhead-floor and endpoint-only descriptions are historical problems, not descriptions of this current source. Their regression cases remain useful. These are source observations, not a compiled/native acceptance claim.

The September 8 implementation supersedes that direct-only baseline. `__mechanic_support.rs` reads standard R6/R15 rig, HipHeight, MaxSlopeAngle, FloorMaterial, root and body-part transforms through the existing process reader in the observation worker. It rejects missing/ambiguous parts and unsupported states, checks character/Humanoid/root associations, and publishes a separately sourced support record. The horizontal visual-body envelope conservatively contains turns; it is not a measured physics collision shape.

`__chase_route.rs` now uses a direct fast path and bounded connected search with level-aware nodes, supported approaches outside resource bounds, continuous support intervals and swept body clearance. It retains resource triangles as obstacles and does not invent jump, step, vault or drop transitions. Interception is evaluated along each segment with accumulated route time. Completed results are revalidated against current identity, freshness, support and body containment without cancelling every solve on a newer pose. Shared overlay/radar render the actual polyline, including clipped off-screen-crossing segments, as `VISUAL ROUTE ESTIMATE`.

The geometry still lacks physical collision eligibility and missing-asset coverage. Moving-support identity and controlled traversal remain unresolved. Conservative visual clearance may reject routes the actual body could take; a visual pass does not prove physical traversability.

### Root center is not the standing contact plane

The earlier `root_size` model used only `HumanoidRootPart` dimensions, not whole-body height. The new observer uses standing root clearance of half the root height plus observed `HipHeight` for R15, additionally including observed `LeftLeg.Size.Y` for R6. These are documented engine formulas, not proof of live offset correctness. [Roblox Humanoid source](https://raw.githubusercontent.com/Roblox/creator-docs/main/content/en-us/reference/engine/classes/Humanoid.yaml).

An arithmetic regression example uses an R15 root centered at Y=3, root height 2 and `HipHeight=2`, standing on Y=0. The documented clearance is 3. The former root-bottom model assumed feet at Y=2 and rejected Y=0. These are illustrative inputs, not measured VD dimensions or a test execution result.

Implement a support observation separate from the collision envelope:

1. Identify the current Humanoid/rig/character generation and acquire supported `HipHeight`, root size/pose and necessary R6 leg geometry. The offsets file lists relevant fields, but an offset name alone is not a validated read or proof they reach the current Player snapshot.
2. Form the expected standing plane using the observed rig model. Check it against actual support geometry and current grounded state. `FloorMaterial` distinguishes a reported floor from Air but does not supply a floor instance or world coordinate. [Roblox FloorMaterial source](https://github.com/Roblox/creator-docs/blob/d6c42cac06f61535fc5316e1287dbdacc8f2e403/content/en-us/reference/engine/classes/Humanoid.yaml#L365-L408).
3. Preserve the support part/surface, contact point and observation time. A crouch, scale change, airborne state or moving support can invalidate the standing estimate. Do not turn every foot animation into a new floor or assume an airborne root's projected plane is occupied ground.
4. Build body clearance from the established physical character envelope, with its own center relative to support. Do not set body height equal to root height, visible accessory bounds, or the support offset. These describe different things.
5. Use a measured/numerically justified support tolerance. The former `0.35` application constant was not an engine or VD step-height specification. Evaluate step and slope legality independently of horizontal sampling stride.

Add R15 nonzero-HipHeight, R6 leg-height, scaled/crouched rig, moving support and airborne fixtures. The expected result is correct support or a specific unresolved support reason, never a widened vertical search that snaps to another floor.

### Render triangles do not establish the physics collision surface

Roblox's collision documentation distinguishes mesh visual geometry from Box, Hull, Default and convex-decomposition collision representations, and collision-group filtering can let physically overlapping parts pass through each other. Even the most precise documented mesh option is not a guaranteed one-to-one visual surface. [Roblox collisions](https://github.com/Roblox/creator-docs/blob/d6c42cac06f61535fc5316e1287dbdacc8f2e403/content/en-us/workspace/collisions.md#L345-L356).

Current `DepthMesh` contains vertices, indices and a model transform. `WorldPartGeometry` similarly exposes render geometry/pose rather than a per-character collision rule. `__chase_geometry::build_geometry` consumes those triangles. The upstream `engine/scene/__depth_mesh.rs` also skips mesh assets that are not available. That omission can be appropriate for visual occlusion, but an omitted mesh is not evidence of an unobstructed walking corridor. A fresh generation does not prove geometry completeness.

For route acceptance, preserve or acquire:

- Source part/generation and whether its relevant geometry was loaded, omitted, unsupported or outside the scanned region.
- The physical shape or a validated collision representation for that part. A visual cavity may be blocked by a hull; a visual protrusion may not match the collision surface.
- Current character/obstacle collision eligibility, including `CanCollide`, group relationships and applicable pair constraints. Visibility/query eligibility is a separate policy. [Roblox raycast filter semantics](https://github.com/Roblox/creator-docs/blob/d6c42cac06f61535fc5316e1287dbdacc8f2e403/content/en-us/reference/engine/datatypes/RaycastParams.yaml#L90-L116).
- A generation-bound coverage result for the swept route corridor and start/end support. Missing relevant geometry leaves that corridor unresolved; unrelated distant missing assets need not suppress an otherwise fully covered route.

Use render meshes for broad-phase candidate discovery or explicitly visual advice until the physical mapping is supported. Do not label their clearance test as a proven traversable route. An AABB may conservatively flag a possible obstruction; it cannot prove the exact path through an unknown mesh. Keep this geometry contract separate from rendering so visible surfaces continue at display cadence while the worker resolves physics evidence.

Regression controls: a visible hollow arch with a solid hull, transparent collidable wall, visible noncollidable decoration, noncolliding character group, unresolved wall asset in the corridor and unresolved asset far outside it. Apply the same distinction to Cure/Leap impact prediction, while preserving each mechanic's own collision filters.

### Retained interception regression

Planar counterexample under constant observed speeds:

- Survivor starts at (0, 0), travels toward (20, 0) at 10 studs/s.
- Killer starts at (5, 1), with a reachable speed of 3 studs/s.
- Survivor endpoint time is 2 seconds. Killer endpoint time is sqrt(226)/3, approximately 5.011 seconds.
- The endpoint margin looks favorable by 3.011 seconds.
- Zero-radius contact is nevertheless reachable at approximately 0.422244 seconds, when the survivor reaches X=4.22244.

The contact inequality is `91*t*t - 100*t + 26 <= 0`. No assumed attack radius is needed for this counterexample. It establishes reachability under that model, not the killer's actual intention or an observed hit.

## Proposed method

1. Establish the current support surface beneath the verified local body using observed grounded state, body placement, and current geometry. Do not use the highest surface in an unrestricted vertical column.
2. Follow connected support surfaces. Validate slope, steps, body clearance, and the destination approach. Missing evidence means an unavailable route; it does not justify snapping to another floor.
3. Parameterize survivor position by elapsed travel time on each valid segment. For a straight constant-speed segment, solve `||S0 + Vs*t - K0||^2 <= (vk*t)^2` over the segment's time interval. Include elapsed prefix time for later segments.
4. Check whether the killer can reach that contact through current collision geometry and connected floors. Shared XZ coordinates alone do not establish access between floors.
5. Rank using the minimum estimated interception margin along the route. Preserve uncertainty about acceleration, attack reach, stun duration, and traversal timing. Do not label this a guaranteed safe route.
6. Perform bounded, cancellable work in the existing latest-only worker. Presentation continues independently from the latest valid result.

## Validation cases

- Stacked floors with identical XZ footprints; lower corridor blocked and upper corridor clear.
- Real stairs or ramps connecting floors, low ceilings, jumping, missing support, and map replacement.
- The lateral-interception example above, a slower killer behind the survivor, a blocking wall, different floors, and interception on a later segment.
- No interception detected solely because a sparse sample skipped the crossing.

## Source reference and limitations

[Pinned public route implementation](https://github.com/amyyzing/violence-district/blob/d8268836a134f813165153a8c92d251098607251/features/logic.luau) separates support projection, body clearance, and obstacle checks around lines 1544–1630 and 2137–2194. This is third-party script logic, not the original game controller.

Do not copy its permissive fallbacks: a failed bounds query returns clearance at lines 1557–1559, its projection permits a configured upward snap, and its obstacle loop returns clear after exhausting 24 hits. Its constants and internal PathfindingService calls are not evidence of an externally available navigation contract.

No native scene, movement, or damage trial was performed for these findings.

## External implementation specification

### A. Inputs and ownership

Use the existing `__chase_assist::Request` as the entry point. Keep its current DataModel, local player, roster, world, depth, geometry observation time, chase state and timestamps. Do not start another process scan from `recommend` or a draw function.

| Input | Existing source | What must be established |
| --- | --- | --- |
| Chase state | `__mechanic_observer::Snapshot.chased` | Fresh observed `IsChased == true`; unknown does not mean chased |
| Survivor pose/motion | Request's local `PlayerSnapshot` | Current character, finite position/velocity, independent state age |
| Killer pose/motion | Request's committed roster | Current Killer role, alive/action state, current pose generation |
| Body dimensions | Current body/part geometry | A real collision envelope and root-to-support offset; root size alone is only the current approximation |
| Support and obstacles | `__chase_geometry::build_geometry`, current world/depth | Correct transforms, collidable surface coverage and relevant dynamic state |
| Pallet/window destination | `WorldEntitySnapshot`, entity key/generation | Current usable state and a reachable approach side, not merely its model center |
| Traversal capability | Observed or calibrated movement contract | Slope, step, vault/drop behavior and timing; missing capability prevents claiming that edge is usable |

Never treat render mesh presence alone as proof of exact character collision. If the shared geometry path lacks a relevant collidable region or dynamic obstacle, return an explicit geometry limitation. Visual bounds are useful for broad-phase rejection, not proof of an opening.

### B. Establish the starting support

1. Determine whether the character is supported or airborne from an established state/geometry relationship. Do not fabricate a grounded attribute name.
2. Resolve the actual foot/support region from current body placement and a validated root-to-support offset. Do not universally assume `root.y - root_height/2` equals the feet.
3. Query candidate surfaces beneath that support region within the measured positional uncertainty. Do not start above the destination or another floor.
4. Reject candidate support intersecting the body or requiring an unexplained upward snap. Distinguish contact with the current floor from an overhead platform.
5. Retain the supporting surface/component identity with the route request. At consumption, an incompatible support change invalidates the route.

When airborne, either use a separately validated landing prediction or wait for support. A generic vertical ray hitting some floor is insufficient to claim a route begins there.

### C. Build a connected route, including indirect routes

The current direct-line test is an optimization candidate, not the complete route algorithm. A resource around a wall should be considered when a legal route exists.

Proposed geometry method:

1. Build walkable support patches from the current geometry. Keep vertical levels separate even when their XZ footprints overlap.
2. Connect patches only across shared/legal transitions. A connection requires supported traversal, enough body clearance, and a valid step/slope relationship. Use actual permitted traversal values; do not copy Lua constants.
3. Erode available space by the validated body footprint, or use continuous body sweeps when evaluating an edge. Point rays cannot prove a character fits through a gap.
4. Represent stairs/ramps as connected transitions. Treat vaults, drops and jumps as distinct action edges only when their eligibility and timing are known.
5. Construct approach points on the correct side of each pallet/window. Preserve terminal object collision until the body reaches the actual interaction region. Do not ignore the entire target object along the route.
6. Try the direct route first, then a bounded graph search such as A* over valid support connections. The search runs in the existing worker. Bound visited nodes/triangle work and check cancellation between batches.
7. Shorten a resulting path only when a body sweep and support continuity remain valid. A straight shortcut across an open XZ gap must not cross a wall, void, or another floor.

When the work limit is reached, return incomplete-search/geometry-unavailable evidence. Do not call the destination unreachable merely because the bounded search did not finish, and do not return an unvalidated shortcut.

### D. Time the survivor route

For route segment `i`, retain start point `p_i`, end point, length, movement mode, estimated speed and elapsed prefix time `T_i`. A straight constant-speed segment has:

```text
duration_i = length_i / speed_i
S_i(tau) = p_i + v_i * tau
absolute elapsed time = T_i + tau
0 <= tau <= duration_i
```

Use path length rather than straight-line distance to the resource. Add observed/calibrated traversal time for actual vault/step/action edges. Preserve an uncertainty interval when turning, acceleration, terrain or action timing is not fixed.

The current `toward_speed` uses velocity projected toward the destination. That describes current motion, not guaranteed future speed after a turn. Do not promise immediate acceleration to an invented run speed. If no usable motion model exists, keep the result unavailable or explicitly estimated within supported conditions.

### E. Evaluate interception along every segment

For a simple constant-speed reachable-region model, let:

```text
K0 = killer position at the same time origin as the route
vk = supported killer speed in this model
R = established contact reach, if known
r = p_i - K0
c = vk*T_i + R

A = dot(v_i, v_i) - vk*vk
B = 2 * (dot(r, v_i) - vk*c)
C = dot(r, r) - c*c
```

Contact is potentially reachable where:

```text
A*tau*tau + B*tau + C <= 0
```

Intersect the solution with the segment interval. Handle constant/linear cases when `A` is numerically negligible, roots at endpoints, a negative discriminant, tangencies and non-finite values. Use numerically stable root evaluation. Numeric tolerances must be scale-aware and tested; they are not gameplay reach margins.

This equation assumes free movement under its stated speed model. A candidate contact still needs a legal killer route to that point on connected support surfaces. With obstacles, compare the earliest supported killer arrival `T_k(q)` against survivor time `T_s(q)` along the route. Include a verified reach volume when available. Do not claim safety from `R=0` when the real reach is unknown.

Evaluate the worst relevant killer, not just the one nearest the endpoint. A killer on another floor is neither automatically dangerous nor automatically irrelevant; require connected reachability. A slowed or stationary sample does not prove the killer will stay slow. Model bounds must state the movement assumptions.

For obstacle-constrained paths where the quadratic is only a broad phase, refine candidate intervals adaptively. A fixed set of sparse points can miss an intercept between samples. If a remaining interval cannot be bounded, retain uncertainty rather than declaring it safe.

### F. Rank without promising safety

Define estimated route margin as the minimum supported value of `T_k(q) - T_s(q)` over the route. If a contact interval exists before reaching the usable resource region, reject it as a winning route under that model.

Rank eligible routes by minimum margin, then travel time, then stable entity identity. Consider resource lifecycle and approach usability before scoring. Keep model uncertainty visible; an estimated advantage is not a guaranteed escape or pallet stun.

For selection stability, retain the previous route only while it remains valid and its score overlaps the new route within established uncertainty. Immediately remove it on invalid support, blocked path, used pallet, map change or stale state. Do not add a fixed debounce or a timer that delays a genuinely better/required visible update.

### G. File-level implementation map

| File | Required work |
| --- | --- |
| `__chase_geometry.rs` | Reuse triangle transforms/spatial indexing; add support connectivity or an appropriate cached navigation representation without another top-level source root |
| `__chase_route.rs` | Replace unanchored floor selection; expose validated path/support transitions instead of only a boolean direct route |
| `__chase_assist.rs` | Time the full path, evaluate interception along it, and rank with explicit model/uncertainty metadata |
| `__chase_worker.rs` | Retain latest-only requests and geometry reuse; add bounded search/cancellation checkpoints |
| `__chase_source.rs` | Validate the support, destination state and relevant geometry when accepting a completion |
| `__external_features.rs` | Publish only accepted current recommendations and specific unavailable reasons |
| `__external_render.rs` and current radar source | Present a world-space route/target using shared projection, including when the control menu is closed |

`Recommendation` currently contains a single destination and scalar times and derives `Copy`. A path-bearing result will need an owned/shared immutable path, such as the repository's `Arc` pattern, plus provenance. Update its consumers deliberately rather than squeezing a multi-segment route into one endpoint marker. Do not duplicate player projection.

### H. Deterministic regression matrix

| Fixture | Expected result |
| --- | --- |
| Lower corridor blocked, upper corridor clear at the same XZ | No upstairs route for a downstairs survivor |
| Connected staircase to upper resource | Valid route includes the actual transition |
| Resource around one wall | Indirect route considered when legal |
| Gap narrower than body | Rejected despite a clear center ray |
| Thin wall between sparse samples | Continuous sweep rejects the path |
| Low ceiling above otherwise valid floor | Body clearance rejects it |
| Resource's own mesh blocks the early route | No blanket target-geometry exemption |
| Lateral counterexample from this document | Contact found near 0.422244 s before endpoint |
| Same contact on segment two | Prefix elapsed time included correctly |
| Killer separated by a wall or different floor | Reachability checked before contact acceptance |
| Slower killer behind versus lateral killer | Different results under the same stated speed model |
| Used/replaced pallet while worker runs | Old completion rejected on next eligible frame |
| Airborne survivor without supported landing | No guessed start support |
| Geometry/search budget exhausted | Unknown/incomplete, not clear or unreachable |
| Frequent pose updates | Worker makes progress without publishing stale state |

### I. Live acceptance

Use a controlled chase with identifiable walls, floors and a usable pallet/window. Record the actual starting support, route geometry, both players' motion, suggested approach, interception estimate and the observed traversal. Repeat on stacked floors and around a wall, including a resource changing state during computation.

A rendered line or favorable ETA alone is insufficient. The route must correspond to legal world geometry and useful current advice under its declared assumptions. Run the complete display cadence gate from the shared contract. No successful chase or current cadence window is claimed by this packet.
