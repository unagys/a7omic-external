# 05 - Ability behavior and streamer experience

[Back to index](README.md)

## 1. Scope and evidence

The baseline exposes named settings for Dribble, Bounty, aerodynamic slash, Telekinesis, Freeze, Martyrdom, Phantom, Singularity, Pulse, and Slashes of Fury. Their names alone do not specify exact game semantics. Chapter 01 records the inspected implementation evidence and missing signal assignments.

The system must support effects through an adapter contract, not through a growing list of global booleans that all mean `do nothing`. The procedures below are implementation-ready behavior rules, while actual game bindings and timing bounds must be validated per supported build. Never invent a memory location, replicated attribute, remote event, or ability rule to make a support table look complete.

## 2. Effect observation contract

```text
effect_observation:
    ability_id
    ability_session
    binding_version
    source_lineage
    owner: optional<player_key>
    affected_ball: optional<ball_key>
    affected_players: bounded_set<player_key>
    phase: inactive | candidate | entering | active | releasing | recovering | unknown
    support: verified_binding | heuristic | unsupported
    observed_at, source_time_interval, expires_at
    parameter_values_with_units
    permitted_actions
    blocked_actions
    motion_model_override: optional<model_id>
```

`unknown` is different from `inactive`. `equipped` is different from `activated`. A keyboard press is evidence of user intent, not proof that the ability activated. A cooldown value alone does not prove an active effect's full lifetime.

An effect on another player must not block local input unless a validated global or ball-scoped rule applies. Scope by current lifecycle identities, not by a remembered display name.

## 3. Adapter capability contract

Each supported adapter supplies:

- how its observed fields are obtained through the existing authorized reader;
- which fields are mandatory and how stale/conflicting data is represented;
- semantic scope and phase-transition evidence;
- which action channels it permits or blocks in each phase;
- any supported acceptance predicate/window model and its calibration ID;
- release/reacquisition behavior;
- bounded timeout handling;
- tests for false activation, missing data, rapid phase changes, and unrelated players;
- a tested build/domain envelope and a visible effective support status.

The initial implementation should use one cohesive effect owner with a typed adapter registry. Do not create one new file for each tiny flag or read helper. Effects may share a phase implementation only when their actual semantics and evidence requirements match.

## 4. Generic effect state machine

```text
inactive -> candidate -> entering -> active -> releasing -> recovering -> inactive
                    \-> inactive
any phase -> unknown on contradictory or expired required evidence
unknown -> reacquire -> a supported phase
```

A candidate or weak heuristic must not indefinitely suppress normal defense. It can increase observation effort or mark uncertainty. A confirmed, scoped phase may block incompatible actions. When its evidence expires, transition to unknown/reacquire rather than silently declaring inactive or retaining a permanent hold.

For an unknown effect that could invalidate primary-parry semantics, disable only the dependent automatic action and expose the reason. For a suspected unrelated effect, preserve supported normal defense. This distinction prevents both reckless unblock and global over-suppression.

No fixed timeout proves an effect ended. A timeout limits how long the system trusts old evidence; it starts reacquisition.

## 5. Dribble/return-aware handoff

The implementation should distinguish five facts: activation intent, supported activation evidence, outbound/held phase, supported release/turn, and a new local incoming threat.

Recommended behavior:

1. Record activation intent without assuming success.
2. On supported takeover evidence, bind an ability session to the current ball and character. Increment `policy_epoch` for affected actions.
3. Revoke incompatible unsent primary/curve proposals. Preserve the ledger of already-submitted actions.
4. Continue global rally tracking during takeover. Do not freeze the entire engine or stop reading target changes.
5. On supported release/turn evidence, begin a new motion epoch. Discard pre-effect velocity/acceleration fits.
6. Qualify the next threat from current target/evidence, regardless of who receives the released ball.
7. If release goes to another player, return to global watching/preparation without firing.
8. If release becomes a supported local threat, immediately run the common acceptance/timing path without an artificial handoff delay.

A kinematic outbound movement alone is not enough to attribute a Dribble activation, and a new target label alone is not enough to create another input if it describes an existing handled event.

## 6. Slashes of Fury lifecycle and charging

Retain the baseline's useful explicit phase concept, but map it into the shared action model:

| Logical phase | Required behavior |
| --- | --- |
| Idle | Normal defense, no charge tokens |
| Armed/candidate | Observe activation/capture; do not start unlimited repeats from an equipped name |
| Charging | Scoped repeated-input actions only under verified charge semantics |
| Releasing | Cancel all remaining charge proposals immediately |
| Reacquiring | New motion segment, fresh target/effect checks, no old catch-up inputs |
| Normal | Common primary threat path resumes when its conditions hold |

A charge counter must be bound to the current ability session, ball, owner, and source lineage. Reject unrelated UI labels, stale values from a previous activation, impossible regressions without a reset event, and conflicting candidates. Counter parsing success is not semantic validation.

The baseline contains values such as a terminal count of 35 and an RPS cap of 500. Preserve these as **legacy implementation values** during migration, not verified universal rules. The supported adapter profile must establish the actual counter transition and input semantics for its build before relying on them.

### Charge-step ledger

If a validated counter advances per accepted press, a logical charge step may use `(ability_session, counter_revision, action_step)` as its deduplication token. Do not send repeated terminal presses merely because the same displayed count was read multiple times.

If the counter is missing, use only a separately validated fallback. An absent counter is not permission to maximize CPS. If the profile has no fallback evidence, mark charge assistance unavailable while retaining whatever normal defense remains semantically supported.

### Handoff transaction

When release evidence is recognized:

```text
revoke charge permits
clear repeat debt
close ability-session charge scheduling
preserve already-submitted receipts
start new motion epoch
refresh target and effect scope
qualify current local threat
publish one new effective phase
```

Do not mark the released ball as local simply because local activated the ability. Do not let an old charge worker continue sending while auto-parry resumes.

## 7. Other named detectors: method and validation matrix

The entries below define how to implement support without claiming undocumented mechanics from the names.

| Setting | Required method | Safe behavior without a verified binding |
| --- | --- | --- |
| Bounty | Identify an actual scoped activation/mark and establish whether it affects target eligibility, motion, or neither; compare matched active/inactive traces | Report unsupported; do not treat a default false value as tested detection |
| Telekinesis | Establish actual hold/control/release semantics from scoped observations; if held motion is confirmed, use a held regime and explicit release transition | Distinguish suspected hold from stale replication; do not project old velocity indefinitely |
| Freeze | Confirm freeze through a supported effect source plus freshness; track local/ball scope and release separately | Stationary samples alone remain ambiguous; no confident freeze declaration |
| Martyrdom | Identify the actual lifecycle event and resulting ball/effect behavior, with death attribution kept separate from mere roster disappearance | Do not fire or hold solely because any player disappeared/died |
| Aerodynamic slash | Bind the existing detector to the current ball/effect scope and verify trajectory influence and expiry | Keep as heuristic/shadow until its effect-to-action mapping is tested |
| Phantom | Validate exact supported response semantics; separate any ability response from unrelated player movement | Disable unvalidated automatic response; never infer a universal teleport remedy |
| Singularity | Verify active scope, motion discontinuity, and release conditions through the existing reader | Treat conflicting or stale evidence explicitly, not as an eternal hold |
| Pulse | Confirm that the nearby effect actually affects the local action or ball; proximity alone is not scope | Warn/observe without a global primary block on weak evidence |

For each row, collect positive activation, inactive control, same-looking unrelated effect, stale-data, release, and chained-effect cases. Implement a deterministic adapter fake before connecting a live binding. The release gate is the same regardless of the ability's name.

## 8. Held and released motion

For a verified held ball, do not continue free-flight propagation using the last outbound velocity. Track a bounded held-position model and uncertainty. A moving local player may still change relative geometry; held does not automatically imply invulnerability or eligibility.

Release creates a new segment. A trustworthy new velocity may support an immediate cold-start estimate; otherwise use the bounded cold-start policy. Do not require an arbitrary multi-frame wait when a validated event already gives sufficient information, and do not assume a stale velocity became fresh at release.

If an ability changes the action acceptance rule, switch to that adapter's acceptance model, not merely a larger lead multiplier.

## 9. Defensive ability rescue

Automatic ability use is supported only when the exact equipped ability, input binding, readiness, effect scope, and expected response are known. Avoid a universal hard-coded Q action.

Model rescue as an explicit proposal with its own resource and acceptance rule. If it replaces a primary action, record the relationship. If a compound rescue-then-parry sequence is supported, its second action depends on observed/validated first-action semantics and a still-feasible deadline. Do not send both indiscriminately.

An unavailable rescue does not justify skipping ledger or target guards. Expose `rescue_unavailable` rather than reporting a fallback that was never executed.

## 10. Humanization and camera comfort

Streamer mode must retain the same target, timing, and deduplication invariants as aggressive mode. Humanization is not intentional failure or detector evasion.

Recommended defaults:

- user retains movement and aiming control;
- optional curve activation is explicit and cancelable;
- camera does not follow every speculative recipient;
- no camera restoration fights subsequent manual input;
- optional timing variation is zero until its interval-constrained policy is calibrated;
- overlays present only useful state, with no debug flood;
- rare-state notifications do not repeatedly interrupt gameplay.

For the quintic profile in chapter 03, the exact maximum normalized acceleration is `10*sqrt(3)/3` and maximum normalized jerk magnitude is 60. With angle delta, desired angular-velocity, acceleration, and jerk caps:

```text
T >= 1.875*abs(delta)/omega_max
T >= sqrt((10*sqrt(3)/3)*abs(delta)/alpha_max)
T >= cbrt(60*abs(delta)/jerk_max)
```

Choose the maximum required T. When the available time is shorter, omit the optional camera action rather than delaying defense. Handle yaw wrapping with the shortest permitted angle and clamp pitch to supported limits. Evaluate whether mouse-delta quantization violates the caps; do not assume a smooth mathematical angle guarantees smooth discrete input.

## 11. Preset contract

| Preset | Target/action policy | Presentation | Experimental behavior |
| --- | --- | --- | --- |
| Streamer | Strict validated core; manual override | Minimal HUD, bounded optional curves | Off by default |
| Aggressive | Same invariants; validated rapid-exchange and ability support | Optional richer feedback | Only explicit supported opt-in, never silent |
| Lab | Shadow comparisons and diagnostic fixtures | Detailed decision timeline | Visible, isolated from the production input writer |

Presets are versioned bundles of supported settings. They are not separate independently maintained engines. Changing a preset increments `policy_epoch` and revalidates unsent work.

## 12. Product-completeness features

Add a capability page with requested/effective mode, tested build, unavailable reason, and last self-test. Add configuration conflict detection for shared keybinds and incompatible owners. Add a session report separating actual results, suspected causes, and unconfirmed outcomes. Add a clip bookmark timestamp that does not require continuous UI work. Preserve a known-good profile and rollback.

Capture exclusion, where supported by the existing application, remains a best-effort privacy/presentation feature. [Microsoft's API documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) does not make it a universal capture-protection guarantee. Do not describe streamer mode as account-safe or undetectable.
