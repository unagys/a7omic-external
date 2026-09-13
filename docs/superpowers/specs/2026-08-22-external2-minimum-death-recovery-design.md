# External 2 Minimum-Death Recovery

## Objective

Reduce engine-attributable Blade Ball deaths while preserving the recovered External 2 target selection, distance formula, focused native input, and pass ownership. The selected design is a hybrid: source parity remains the behavioral base, but timing randomization, local input acknowledgement, and Auto Spam handoff are made generation-stable and failure-aware.

The implementation must not claim that a Windows input receipt proves server acceptance. It must also report, rather than hide, returns that cannot be defended because the current Q ability is not a deflect.

## Evidence baseline

The selected recording ran for 24,962,599 ms and contained 2,721,252 samples, 98,076 input events, and 486 heuristic local-death events without recorder errors.

The final live decision before those deaths was:

- `cooldown_no_deflect_ability`: 190;
- `curve_hold`: 127;
- `fired`: 127;
- `no_ball`: 24;
- `clash_spam`: 16;
- `input_blocked`: 1;
- `source_tracking`: 1.

For 126 of the 127 `curve_hold` deaths, the ball was already inside the calculated source trigger distance. This is a direct regression from the existing source-parity rule that curve protection may hold only outside the final parry distance.

For 331 deaths with the block cooldown active at impact, the preceding F dispatch happened at a median estimated TTI of 108.19 ms and the death followed at a median of 748 ms. The active Bounty ability was not a deflect, so neither repeated F pulses nor a Bounty Q press could provide a second valid block during that server-enforced cooldown.

The remaining `fired` group proves only that Windows accepted the configured down/up pair. It does not prove that Roblox opened the block window or that the server accepted a parry.

## Scope and boundaries

This design changes only External 2 Auto Parry decision timing, one bounded unconfirmed-input retry, Auto Spam eligibility, related telemetry, and regression coverage.

It preserves:

- `realBall` and exact local-target identity;
- the recovered External 2 speed, ping, and minimum-distance formula;
- the focused-window `keybd_event` F and Q pulse shape;
- one primary Auto Parry action per physical generation;
- the current arbiter priority, with Auto Parry ahead of Auto Spam;
- read-only target memory for combat decisions;
- the Bounty Q deny rule.

It does not introduce injection, Luau execution, remote invocation, cooldown memory writes, ability switching, movement automation, or a claim of zero deaths with a non-deflect Q loadout.

## Curve deadline precedence

Curve protection is allowed to hold only while the ball remains outside the current External 2 source distance. Once `distance <= source_trigger_distance`, the distance deadline wins and the engine queues the current generation even when curve evidence remains active.

The temporary ready-curve override and its regression test are removed. Both the insufficient-history path and the full motion-estimate path use the same rule:

```text
curve_hold = dot_protection && curved && !source_ready
```

Close-contact behavior remains inside the existing curve tracker. There is no second timing gate after `source_ready` becomes true.

## Generation-stable random multiplier

When randomized curve multiplier is enabled, one value is sampled from the validated minimum and maximum when a physical generation is armed. That value remains unchanged through repeated polls, curve holds, focus deferral, input acknowledgement, and the one allowed retry.

A target edge or proven outbound-to-inbound return starts a new generation and samples the next value. Repeated identical target polls never reroll it. Disabling randomization uses the configured fixed curve multiplier.

This deliberately replaces per-tick randomization. Per-tick sampling biases the first threshold crossing toward the configured maximum because the hot loop gets many independent chances to roll a large distance.

## Local input acknowledgement and retry

A successful Windows input receipt commits the primary attempt but starts an unconfirmed state. The existing Block `UIGradient` cooldown read is the local acknowledgement proxy:

- cooldown becomes active: mark the F attempt locally acknowledged and never retry that generation;
- cooldown remains inactive: the primary attempt is still unconfirmed;
- target, character, focus, menu, snapshot, or inbound evidence becomes invalid: cancel recovery without input;
- the ball becomes outbound or a new physical generation begins: clear the unconfirmed state.

After 35 ms, exactly one retry may rearm the same physical generation when all of these remain true:

- exact local target and live local character;
- coherent snapshot and focused Roblox window;
- no active block cooldown;
- finite inbound closing motion with the committed distance reduced by the existing bounded 12 percent evidence rule;
- contact is current, estimated TTI is at most 170 ms, or the ball crossed the existing recovery band;
- no retry has already been used for this generation.

The retry uses the same External 2 F down/up pair. It does not increment the physical pass generation and it cannot recurse into another retry. Telemetry distinguishes `input_unconfirmed`, `input_retry_ready`, `input_retry_fired`, and `input_retry_exhausted` from a normal first `fired` result.

The 35 ms wait covers multiple active polling iterations and approximately two 60 Hz UI frames without delaying until the recorded median fatal TTI. The cooldown edge still cancels the retry immediately.

## Cooldown and Q ability behavior

When the source distance is ready while block cooldown is active, the engine evaluates the active Q slot:

- known Bounty image, empty slot, or unreadable slot: emit `cooldown_no_deflect_ability` and send no Q;
- another visible active ability: preserve the recovered External 2 Q pulse behavior;
- cooldown clears before contact: return to the normal F path.

This state is a loadout boundary, not an input-dispatch failure. Repeated F pulses cannot bypass the acknowledged block cooldown. Live zero-death acceptance therefore requires a Q ability that actually supplies a defensive deflect or protection action.

## Auto Spam handoff

Auto Spam cannot be used as an emergency substitute for an acknowledged block cooldown. Its pulses are suppressed while `block_cooldown_active` is true.

After an Auto Parry F dispatch, Auto Spam waits until the primary attempt or its bounded retry is locally acknowledged. It cannot preempt the retry and cannot turn an unconfirmed F into a large pulse batch. If the retry is exhausted without acknowledgement, Auto Spam stays suppressed for the remainder of that inbound generation. Existing source distance, recent-pass counter, nearest-player checks, configured RPS, and complete down/up accounting remain unchanged after this gate opens.

The combat state reports `spam_waiting_for_parry_ack` or `spam_blocked_by_cooldown` instead of claiming an armed spam path that cannot be accepted.

## State and telemetry

`AutoParryEngine` owns generation-local fields for:

- the stable External 2 multiplier;
- pending local acknowledgement;
- primary dispatch time and sequence;
- whether the one retry was consumed;
- the latest acknowledgement result.

Reset, detach, character death, target replacement, and physical generation changes clear these fields. Saved settings remain unchanged.

`BallTelemetryDto` exposes the acknowledgement state and stable multiplier. `CombatStateDto` exposes the Auto Spam suppression reason. Recorder classification continues to label its conclusions as heuristic and retains the original input sequence for audit.

No string allocation is added to the per-poll math path beyond existing bounded telemetry decisions.

## Failure behavior

- Invalid or stale process reads fail closed without consuming the generation.
- A Windows input failure uses the existing bounded dispatcher backoff and does not masquerade as an unconfirmed success.
- A local cooldown edge is acknowledgement that the client processed the block action, not proof of server parry acceptance.
- A retry that receives no cooldown edge is exhausted after one attempt and remains visible in telemetry.
- Bounty or another non-deflect loadout is never represented as recoverable by F spam.
- Auto Spam cannot dispatch while the block cooldown is active or while Auto Parry acknowledgement is unresolved.

## Verification

Unit tests must cover:

- a ready External 2 source distance overrides curve hold in both estimator branches;
- a randomized multiplier remains stable for one generation and changes only on a valid next generation;
- an active cooldown edge cancels the retry;
- no cooldown edge plus valid inbound evidence permits exactly one retry after 35 ms;
- invalid focus, target, snapshot, outbound motion, or a consumed retry prevents recovery;
- Auto Spam waits for Auto Parry acknowledgement and stops during block cooldown;
- Bounty never sends Q;
- a visible non-Bounty ability preserves the External 2 Q route;
- action sequence and telemetry labels remain coherent for primary, retry, and suppressed spam decisions.

Offline verification requires:

```text
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo build
bun.cmd run test
bun.cmd run typecheck
bun.cmd run build
```

Historical replay of the selected session must prove:

- zero `curve_hold` decisions after `source_ready` becomes true;
- no more than one retry for a physical generation;
- zero Auto Spam dispatches during an active block cooldown;
- every unconfirmed F either becomes acknowledged, consumes its one retry, or records an explicit cancellation reason;
- no invalid-context input and no duplicated generation from identical target polls.

Live acceptance is a separate user-approved run. With Bounty equipped, acceptance is limited to eliminating engine-attributable curve, duplicate, and unconfirmed-input failures; cooldown deaths remain an explicit loadout limitation. With a verified defensive Q ability equipped, run at least 100 local inbound generations, including 30 returns below 120 ms TTI and 20 passes above 420 studs/s, before describing the behavior as live reliable.

## Superseded behavior

This design supersedes only these current behaviors:

- holding a curved ball after the External 2 source distance is ready;
- rerolling the randomized multiplier on every hot-loop poll;
- disabling all unconfirmed-input recovery in External 2 mode;
- allowing Auto Spam to pulse while block cooldown or Auto Parry acknowledgement prevents a meaningful handoff.

All other External 2 migration behavior remains governed by the existing source-parity and end-to-end migration specifications.
