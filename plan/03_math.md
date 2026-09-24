# 03 - Mathematical specification

[Back to index](README.md)

All models below are proposed engineering models or direct mathematical derivations. They are not official Blade Ball formulas. Game-specific acceptance geometry, input semantics, effect timing, and parameter bounds require the calibration procedures in chapter 07. A numeric example is a synthetic fixture unless explicitly identified as measured evidence.

## 1. Units, clocks, and notation

Use seconds for internal mathematical durations, studs for positions, studs/second for velocities, studs/second squared for accelerations, and radians for angles. Convert milliseconds only at typed configuration/telemetry boundaries. Use f64 for estimation and interval calculations; convert to existing f32 rendering types only at the presentation boundary after finite/range checks.

Use integer monotonic timestamps for persisted event offsets relative to a recording start. Do not cast absolute epoch-sized timestamps into f32. For local durations use checked `Instant` operations or the existing measured-clock abstraction; QPC is a local time basis, not a synchronized server clock. See [Microsoft clock semantics](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps) and [Rust Instant](https://doc.rust-lang.org/std/time/struct.Instant.html).

| Symbol | Definition |
| --- | --- |
| t0 | Current decision time in a local monotonic clock |
| p_b, v_b, a_b | Ball position, velocity, acceleration estimated at t0 |
| p_l, v_l, a_l | Local collision-reference position, velocity, acceleration at t0 |
| r = p_b - p_l | Relative position, ball minus local |
| u = v_b - v_l | Relative velocity |
| a = a_b - a_l | Relative acceleration |
| R | Chosen combined collision radius, not automatically parry acceptance radius |
| P | State covariance under the stated estimator assumptions |
| I = [I_lo, I_hi] | Plausible time-to-impact interval measured from t0 |
| D = [D_lo, D_hi] | Remaining send-to-effective-action delay interval |
| W_min | Validated lower bound of an effective action window under its adapter |
| s | Proposed delay from t0 until the application sends the input |
| U | Unknown recipient/model bucket |

Absent values are optional/unknown. Reject NaN and infinity in measured inputs; an explicitly represented unbounded interval is a separate type, not an accidental infinity inside a vector. Reversed timestamps are invalid observations, not zero-duration motion.

## 2. Observation age is not read age

If a source observation corresponds to an estimated local-time interval [tau_lo, tau_hi], its age at t0 is:

```text
age in [max(0, t0 - tau_hi), max(0, t0 - tau_lo)]
```

The read duration supplies additional uncertainty but does not reveal network replication age. If source-time semantics are unavailable, use a calibrated age envelope and mark its provenance; do not invent a source timestamp from the newest polling timestamp.

There are two consistent approaches:

- **Current-state approach, preferred:** propagate the observed state and uncertainty to t0; estimate I from that current state; D contains only remaining outbound/action latency.
- **Observation-origin approach:** estimate contact from the original observation time and subtract the already elapsed age exactly once before computing the remaining schedule.

Do not propagate the position to now and then add the same observation age to the required lead a second time.

## 3. Motion initialization and a lightweight filter

### 3.1 Distinct usable observations

Fit motion only from usable source observations. A new polling iteration is not necessarily a new motion observation. When a source revision exists, use it with entity identity. Otherwise record uncertainty about repeated values and only increase the independent-sample count when the lineage supports it.

For an initialization window, let tau_i = t_i - t_ref, with finite positive reliability weights w_i. A constant-velocity weighted least-squares initialization in each spatial dimension is:

```text
mean_t = sum(w_i * tau_i) / sum(w_i)
mean_p = sum(w_i * p_i) / sum(w_i)
den = sum(w_i * (tau_i - mean_t)^2)
v_hat = sum(w_i * (tau_i - mean_t) * (p_i - mean_p)) / den
p_hat_at_ref = mean_p - v_hat * mean_t
```

Require a nondegenerate time span and a numerically nonzero denominator. At least two distinct observations are needed for this fit; two samples do not establish reliable acceleration. A trusted velocity observation may support an explicitly labeled cold-start estimate when position history is absent. Otherwise remain `motion_unavailable` rather than assigning zero speed.

Use a bounded window within one motion epoch. Do not fit across a confirmed bounce, release, teleport, or retarget discontinuity.

### 3.2 Constant-velocity state-space model

For state x = [p_x, p_y, p_z, v_x, v_y, v_z]^T and interval h:

```text
F(h) = [[I3, h*I3], [0, I3]]
H = [I3, 0]
x_pred = F*x
P_pred = F*P*F^T + Q(h)
Q(h) = q * [[h^3/3 * I3, h^2/2 * I3],
            [h^2/2 * I3, h * I3]]
```

Here q is the spectral density of the chosen continuous white-acceleration disturbance model, with units studs^2/second^3. It is fitted from residuals, not inferred from the feature name. This Q is not interchangeable with the discrete constant-acceleration `h^4/4` model without changing the disturbance assumptions.

For observation z and position-noise covariance R_z:

```text
y = z - H*x_pred
S = H*P_pred*H^T + R_z
K = P_pred*H^T*solve(S, I)
x_new = x_pred + K*y
P_new = (I-KH)*P_pred*(I-KH)^T + K*R_z*K^T
```

Implement solves with a numerically checked factorization rather than explicitly inverting matrices. Symmetrize covariance and check it remains positive semidefinite within numeric tolerance. A failed factorization produces a degraded estimate, not a panic on the input worker.

Approximate timing noise can contribute `v*v^T * sigma_t^2` to observation covariance when the local linearization is justified. Do not treat this approximation as a calibrated confidence guarantee.

### 3.3 Innovation gating and regime changes

Use normalized innovation:

```text
nis = y^T * solve(S, y)
```

A high NIS may indicate a bad observation or a real maneuver. Do not discard all large innovations and thereby smooth away a fast return. Classify the context first: known event/ability transition starts a new motion epoch; conflicting/torn samples are rejected; an unexplained large residual widens model uncertainty and triggers reacquisition.

The NIS threshold is fitted with labeled maneuver and corrupted-read cases. A threshold copied from an ideal Gaussian table is not sufficient for replicated gameplay observations.

### 3.4 Velocity sources and correlation

Observed displacement, reported velocity, and command velocity may share the same underlying simulation or replication source. Do not count them as three independent confirmations or multiply their likelihoods blindly.

Version one selects or cross-checks trusted sources using their lineage and residual history. Command velocity is a model input or candidate motion signal, not future authoritative target truth. A disagreement is a visible state requiring wider uncertainty or a new segment.

If estimate fusion is later needed with unknown cross-correlation, covariance intersection is one conservative candidate under consistent-estimate assumptions:

```text
P_ci^-1 = omega*P1^-1 + (1-omega)*P2^-1
x_ci = P_ci * (omega*P1^-1*x1 + (1-omega)*P2^-1*x2)
0 <= omega <= 1
```

Choose omega by a bounded search and test consistency. This optional extension is not required to ship the initial system.

## 4. Relative motion and closing speed

For d = ||r|| > epsilon:

```text
closing_speed c = -(r dot u) / d
alignment = c / ||u||, when ||u|| > epsilon
```

Positive c means approaching local; negative c means separating. Close distance alone does not prove inbound motion, and inbound motion alone does not prove local is the eligible target.

The closest point under constant velocity over horizon H_t is:

```text
t_closest = clamp(-(r dot u)/(u dot u), 0, H_t)
d_closest = ||r + u*t_closest||
```

When `u dot u` is numerically zero, closest distance is current distance. This is useful for near-miss reasoning, not a complete homing-ball predictor.

If relative state is built from two correlated estimates:

```text
P_relative = P_ball + P_local - P_ball_local - P_local_ball
```

Simply adding covariances assumes zero cross-covariance. When cross-correlation is unavailable, label that approximation and calibrate its coverage; do not advertise it as a rigorous bound.

## 5. Constant-velocity sphere contact

With a spherical broad-phase geometry, contact occurs when:

```text
||r + u*t||^2 = R^2
A = u dot u
B = 2*(r dot u)
C = r dot r - R^2
A*t^2 + B*t + C = 0
```

Rules:

- `C <= 0`: already inside the selected geometry; return zero-time contact, with spawn/target/action guards still required.
- `A` numerically zero and `C > 0`: no contact under this model.
- Discriminant `Delta = B^2 - 4*A*C` materially negative: no intersection.
- Tiny negative Delta attributable to floating-point error may be clamped to zero using a scale-relative tolerance; do not clamp a genuine miss into a hit.
- Choose the smallest nonnegative root inside the horizon.

For stable roots:

```text
q_root = -0.5 * (B + copysign(sqrt(Delta), B))
t1 = q_root / A
t2 = C / q_root
```

If `q_root` is numerically zero, handle the double-root case directly with `-B/(2*A)`. Root calculations use f64 and a numeric policy based on coordinate scale.

**Synthetic examples:** r=(20,0,0), u=(-100,0,0), R=5 gives 0.15 seconds. If local moves toward the ball at 20 studs/second, relative u becomes (-120,0,0), giving 0.125 seconds. At r=(20,6,0), the same horizontal velocity misses a radius-5 sphere. At r=(20,5,0), it is tangent at 0.2 seconds.

## 6. Collider shapes and the meaning of contact

Keep three geometries distinct:

1. Body/ball collision geometry used to estimate impact.
2. A conservative uncertainty expansion used to avoid missing possible intersections.
3. Actual game parry eligibility/acceptance geometry, supplied by a validated adapter.

A character root part is not automatically the game hitbox. A sphere that contains an OBB is a broad phase, not proof of narrow-phase contact.

For an OBB with center c, orthonormal rotation Q, and half-extents h, transform the ball center and velocity into local coordinates:

```text
r_local = Q^T*(p_b - c)
u_local = Q^T*(v_b - v_c)
```

A slab ray test against half-extents `h + ball_radius` is conservative for sphere-versus-box contact: it includes rounded-corner regions that are not part of the exact Minkowski shape. Use it only as a broad phase unless the conservative error is explicitly accepted by the calibrated threat model. An exact sphere/OBB narrow phase requires distance-to-box over time or face/edge/corner candidate tests.

For a point x in OBB coordinates, squared distance to the box is:

```text
d_box^2(x) = sum(max(abs(x_j) - h_j, 0)^2)
```

Sphere contact is `d_box^2(x(t)) <= ball_radius^2`. Bound and bracket the earliest such time on piecewise face/edge/corner intervals; do not assume the expanded-box entry time is exact.

Invalid orientation or collider dimensions select a clearly labeled calibrated fallback, never arbitrary exact-looking geometry.

## 7. Curves, acceleration, and continuous collision

A local constant-acceleration approximation is:

```text
r(t) = r + u*t + 0.5*a*t^2
```

For sphere contact its polynomial is:

```text
f(t) = 0.25*(a dot a)*t^4
     + (u dot a)*t^3
     + (u dot u + r dot a)*t^2
     + 2*(r dot u)*t
     + (r dot r - R^2)
```

Do not use an unconstrained constant-acceleration fit over long future horizons. Local acceleration is an approximation, and homing/abilities can change the law.

The implementation should use bounded continuous-collision intervals rather than a fragile general quartic closed form. A chord over a segment of width h has a position-deviation bound `a_max*h^2/8` when a valid acceleration norm bound exists throughout that segment. Sweep the chord against geometry expanded by that bound. If the expanded sweep misses, the bounded trajectory cannot contact in that segment. If it intersects, subdivide or classify the interval as possible contact; an expanded hit is not proof of actual contact.

Do not test only segment endpoints: a fast ball can enter and leave a collider between them. Do not rely only on an endpoint sign change: a tangent or double crossing can be missed. Cap subdivisions and total work. Exhaustion produces an uncertain contact interval, not a fabricated exact TTI.

Useful descriptive metrics are:

```text
a_perp = a - v*(a dot v)/(v dot v)
turn_rate = ||a_perp|| / ||v||
curvature = ||v cross a|| / ||v||^3
```

They require nonzero speed and sufficiently supported acceleration. They describe observed motion; they do not establish the game's actual curve controller.

### Homing model

A conditional homing model may use an empirically bounded turn rate toward a candidate player. Its parameters must be identified in authorized tests and reset on game-build drift. Without a validated turn-rate envelope, do not reject a future local threat only because a straight ray currently misses.

Keep straight, maneuvering, held, released, and discontinuous regimes distinct. Initially, use bounded model sets rather than pretending one smoothed trajectory is always correct.

## 8. Uncertainty tubes and impact intervals

For deterministic norm bounds at t0, a simple propagated position-error bound is:

```text
b(t) = epsilon_p + epsilon_v*t + 0.5*epsilon_a*t^2
```

This bound requires that the stated acceleration error bound holds across the horizon. Under a covariance approximation, a candidate spherical envelope is `k*sqrt(lambda_max(P_position(t)))`; its coverage depends on the distribution and calibration. A number such as k=3 is not a universal 99.7% multidimensional gameplay guarantee.

Compute **possible contact** against expanded geometry and **robust contact** only if the modeled uncertainty set supports that claim. Across bounded plausible models m, retain their earliest contact ranges:

```text
I_lo = earliest plausible contact over supported models
I_hi = latest contact among the retained contacting cases
```

If some plausible cases miss entirely, keep a `no_contact` branch or contact probability; do not discard those models and report certainty. If possible contact extends beyond the modeling horizon, report an open/unbounded interval and refrain from deriving a false precise schedule.

The probability of local targeting and the probability/timing of contact conditional on that target are different quantities.

## 9. Next-recipient priors without pretending to read choices

For sender i and recipient j, keep decayed counts from confirmed observed transitions:

```text
rho = 2^(-elapsed / half_life)
n_ij <- rho*n_ij
n_i_observed_recipient <- n_i_observed_recipient + evidence_weight
prior_ij = (n_ij + alpha_ij) / sum_k(n_ik + alpha_ik)
```

Use positive smoothing mass and include unknown/other. The half-life and prior strength are tuning parameters evaluated on held-out sessions, not game constants. Ambiguous or inferred choices must not be fed back as confirmed labels. Remove impossible current-lifecycle recipients but do not remove unknown mass to inflate local confidence.

The prior affects preparation priority only. It does not authorize a shot while the current target remains somebody else.

## 10. Candidate likelihoods and confidence

When evaluating an unresolved **current** recipient after a supported transition, candidate j may be scored using trajectory residuals to a validated candidate-specific model:

```text
score_j = log(prior_j) - 0.5*e_j^T*solve(S_j, e_j) - 0.5*log(det(S_j))
p_j = exp(score_j - max_score) / sum_k(exp(score_k - max_score))
```

This is a model-based probability only under its assumptions. If the residual model is uncalibrated, expose a score, not a probability. Use one feature block per independent evidence family or model their joint covariance; avoid naive multiplication of correlated target, command, and derived-velocity evidence.

Always include U with a nonzero model allowance. Track:

```text
entropy = -sum_j(p_j * log(p_j))
normalized_entropy = entropy / log(candidate_count)
margin = p_top - p_second
```

Handle a one-candidate set separately; it does not prove that unobserved candidates do not exist. Close, collinear players may be observationally indistinguishable. A high geometric alignment to local must not hide comparable alignment to a different player.

Fresh coherent observed target=other is a veto for the ordinary local-target gate, not a small negative term in this score. Delayed-target inference is a separate calibrated policy described in chapter 04.

Evaluate probability calibration with held-out labels:

```text
brier = mean(sum_j((p_j - indicator(actual=j))^2))
log_loss = mean(-log(max(p_actual, epsilon)))
```

Group evaluation by sender, distance, game build, latency regime, and unseen-session split. Fit confidence outside the hot path.

## 11. Remaining latency budget

Let D cover the delay from submitting at local send time until the action becomes effective under a validated adapter. Candidate components include operating-system dispatch, client input consumption, outbound network transport, server queue/processing, and action startup. Some may overlap; do not blindly sum overlapping estimates.

The [Roblox diagnostics documentation](https://create.roblox.com/docs/performance-optimization/identify) distinguishes network round-trip ping from data ping, which also includes replication queues and retransmissions. Neither is automatically a measured one-way action delay. RTT/2 is a labeled symmetric-path assumption; it is not a universal fact.

Prefer a directly measured end-to-end D interval in an authorized instrumented target. If only component bounds are available, use nonoverlapping terms. Marginal quantiles cannot simply be added and called an end-to-end quantile. For per-component upper-bound failure probabilities alpha_i:

```text
P(all component upper bounds hold) >= 1 - sum_i(alpha_i)
```

This union bound does not require independence, but may be conservative. Direct joint measurements are preferable when available.

A successful bounce observed later includes response/reproduction latency and potentially the ball's physical waiting time; it is not a direct D measurement. Do not calibrate D by blindly using `bounce_observed_at - input_sent_at`.

## 12. Derive the feasible send interval

Assume the validated adapter has a window-style action: if sent after delay s, the action becomes effective after remaining delay D and lasts at least W_min. For actual impact I:

```text
s + D <= I <= s + D + W
```

For all combinations inside bounded intervals I=[I_lo,I_hi], D=[D_lo,D_hi], and W>=W_min, it is sufficient and necessary under this interval model that:

```text
s <= I_lo - D_hi
s >= I_hi - D_lo - W_min

send_lo = max(0, I_hi - D_lo - W_min)
send_hi = I_lo - D_hi
```

Add any independently established local-input-readiness lower bound to `send_lo`. Do not assume a client will buffer a key pressed during cooldown until the server becomes ready. Readiness semantics belong to the adapter.

If `send_lo > send_hi` or `send_hi < 0`, there is no robust feasible schedule under these bounds. Report `window_empty` or `deadline_missed`. Do not clamp an impossible schedule to zero and call it safe. Any last-resort action must be a separately labeled best-effort policy, not a guarantee and not a bypass of fresh-other-target evidence.

Coverage of this conclusion is conditional on all model bounds being correct. Intervals estimated from marginal quantiles yield a statistical coverage claim with an explicit combined error budget, not a deterministic guarantee.

**Synthetic fixture:** I=[110,130] ms, D=[20,30] ms, W_min=80 ms yields send interval [30,80] ms. Sending immediately can expire too early in a plausible case. Sending after 80 ms can start too late in another plausible case. These numbers are not Blade Ball's window.

If the real action uses a different rule, such as an instantaneous proximity test, use an adapter-specific acceptance predicate `accept(send_time, world_state)` and derive its feasible set. Do not force every ability or parry implementation into the window model.

## 13. Choose a time inside the interval

A simple deterministic baseline is:

```text
send_time = send_lo + beta*(send_hi - send_lo)
0 <= beta <= 1
```

Beta=0.5 is a neutral synthetic baseline, not a proven optimal game setting. Earlier valid placement may provide more room against unexpected delay; later placement may provide more time for target evidence. Select beta by a held-out tradeoff study within a supported regime.

For optional timing variation, sample a bounded zero-mean offset once per threat, then clamp the chosen time to the current feasible interval. Do not resample every tick. Shrink variation to zero as interval width shrinks. A changed interval or new evidence can move or revoke the plan; never continue using a stale randomly selected deadline.

Waiting for the earliest legal time is semantic scheduling, not artificial reaction delay. Once an action is eligible and chosen to send now, add no decorative sleep, debounce, or cosmetic delay.

## 14. Risk-aware last-opportunity decision

For an experimental unresolved-target policy, let p be calibrated probability that local is threatened, q the calibrated probability that the proposed action succeeds conditional on a real threat, C_f the cost of a false action, and C_m the cost of a miss. In a simplified last-opportunity model:

```text
loss_fire = (1-p)*C_f + p*(1-q)*C_m
loss_wait = p*C_m
fire is favored only when p*q*C_m > (1-p)*C_f
```

This model assumes waiting loses the opportunity and ignores later actions; it is not a general optimal-control proof. Earlier in the window, observing another sample may be preferable. Use it only to expose the tradeoff, never to invent calibrated p or q from an untrained heuristic score. Strict production mode does not require this experimental policy.

## 15. Camera motion mathematics

Presentation control must be separate from threat timing. For a voluntary camera turn from angle theta0 to theta1 over duration T, use a quintic normalized profile:

```text
z = clamp(elapsed/T, 0, 1)
ease(z) = 10*z^3 - 15*z^4 + 6*z^5
theta = theta0 + shortest_angle(theta1-theta0)*ease(z)
```

This profile has zero endpoint velocity and acceleration. Its maximum normalized velocity is 1.875, so a velocity cap omega_max requires `T >= 1.875*abs(delta_theta)/omega_max`. Also check acceleration against the analytic second derivative or a conservative bound. If camera motion cannot complete without endangering the action deadline, skip it. Cancel on manual takeover; never force an inverse motion that fights subsequent user input.

This is a presentation proposal, not a mechanism for evading detection.

## 16. Statistics and falsifiable success criteria

For zero failures in n independent, stationary Bernoulli trials, a one-sided confidence upper bound at confidence 1-alpha is:

```text
p_failure_upper = 1 - alpha^(1/n)
```

For n=10,000 and alpha=0.05, the bound is about 0.00029953, or 0.029953% failure per trial, not zero. Real rallies can be correlated and distributions can change; report session-clustered intervals and scenario coverage rather than treating every adjacent frame as an independent trial.

Report contact-model error, interval coverage, false-target action rate, duplicate-primary rate, deadline misses, submission uncertainty, observed outcomes, and actual match results separately. No single CPS or accuracy slider substitutes for these measurements.
