# Blade Ball Anti-Curve Detection

Anti-Curve uses the existing `auto_parry.dot_protection` setting. Normal and External2 share `auto_parry/__curve.rs`; Auto Curve remains a separate camera feature. No settings migration is required.

## Evidence and state

The tracker consumes unprojected ball-to-player position and relative velocity. It prefers trusted reported velocity or the latest measured motion segment; command velocity is not used to manufacture a physical turn. Position differences provide a fallback when measured velocity is unavailable.

The state belongs to a ball and target. A ball/target change, invalid or incoherent sample, reversed clock, or motion gap longer than 250 ms resets derivative history. Player-model changes also reset the containing Auto Parry engine.

Unchanged position and velocity are duplicate observations. They retain the previous turn evidence and age from the last distinct sample; repeated polling does not make data fresh or erase curvature. Samples older than 80 ms cannot authorize a physical deadline override.

A missing velocity with unchanged position is also a duplicate observation. It cannot clear a previous curve rejection or restart its freshness clock. An explicit zero velocity remains a distinct stop observation. A physical ray whose predicted impact has already elapsed since the last distinct sample cannot bypass rejection; current observed body contact retains its existing exception.

Angular speed uses `atan2(|previous_direction × direction|, previous_direction · direction) / dt` in radians per second. Directional approach and angular speed are smoothed with an exponential filter using elapsed seconds and a 32 ms time constant. This is a measurement filter, not an input delay or polling interval. No timer, sleep, queue, or minimum waiting period is introduced.

Curve classification uses separate entry and exit thresholds. Rejection distinguishes sideways/outbound motion from a curve already returning toward the player. A bounded approach forecast identifies turns away whose projected miss exceeds the collision envelope. A curved trajectory is not automatically a rejected trajectory.

The tracker keeps one sample and fixed-size filter state, with no per-sample collections or allocations. The target string retains capacity and is rewritten only when identity changes.

## Decision integration

Rejection is checked after timing readiness and before queuing an Auto Parry intent. Being inside the source trigger radius or reaching the preferred timing window does not itself bypass Anti-Curve.

Exceptions include current observed body contact, a fresh inbound physical ray reaching the body within the selected send deadline, and the existing External2 return deadline supported by coherent command direction, actual motion history, bounded observation age, and both world and player-relative checks. The command exception preserves recorded returns whose visual replication still shows the preceding outbound leg. It does not apply to the sparse-motion path.

A measured incoming curve can also release the hold before its tangent intersects the body. The close-contact case uses the remaining impact time and distance, rather than requiring 300 studs/s of closing speed. It stays within both the selected send deadline and the existing 140 ms near-contact envelope, requires fresh curve and motion samples, and requires actual inward world motion. Player movement toward an outward ball cannot establish this exception. The existing high-speed exception remains available for more distant incoming curves.

A speed jump with matching position and reported-velocity evidence immediately replaces the slower travel average even when the measured tangent is oblique. If reported velocity lags, two consistent physical travel segments can establish the new speed. An isolated unconfirmed position spike retains its existing bound.

The existing target, alive, real-ball, generation, cooldown, input ownership and fresh dispatch checks remain in force. Disabling Dot Protection removes this rejection gate without disabling those checks. Auto Spam and ability input ownership are unchanged.

## Diagnostics and acceptance

Ball telemetry includes `curve_dot`, `curve_detected`, `curve_rejected`, `curve_override`, `curve_turn_rate` (rad/s), and `curve_sample_age_ms`. The existing `approach_dot` retains its reported-source meaning for Auto Spam and legacy ball stats; the new relative-motion dot is separate. `curve_override` records an allowed exception at the curve gate, not a sent input or server acknowledgement. Older telemetry without the new fields remains deserializable.

Regression coverage includes straight inbound motion, duplicate/stale replicas, 3D curves, directional jitter, clock/identity changes, invalid numbers, sampling-rate invariance, sparse dispatch integration, disabled settings, and the existing recorded turn/return fixtures.

Passing synthetic or replay tests and a detector microbenchmark do not establish a live win rate or a market ranking. Live acceptance still requires an identified active target, focused gameplay, input/server outcomes, and the repository's display-cadence measurements.
