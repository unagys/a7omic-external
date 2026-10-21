# Blade Ball combat timing

## Humanizer

The existing Humanizer settings choose one nonnegative distance offset per ball generation. That choice remains stable across repeated observations. It does not add a timer, intentionally miss a parry, change the selected input device, or submit a second input.

The timing envelope adds a 60 ms anticipation baseline and converts the selected distance into an additional early time cushion using the measured closing speed. The baseline keeps Humanizer from collapsing into only a few milliseconds at higher speeds. It is a heuristic inside the existing acceptance window, not a measured model of human reaction time. Total lead remains capped at 250 ms. The existing pressure allowance takes priority over the discretionary portion of that cushion. Within the remaining window, pressure retains at least half of the requested cushion instead of erasing small offsets. Speed, acceleration, stale replication, uncertain motion, clash, and lag-ball state still contribute to pressure. Humanizer never shifts the base deadline later.

Normal and External2 both use the cushion in their actual send deadline. External2 keeps its accuracy scaling and the existing preferred-window cap. Normal keeps its source-range and trajectory gates. Both measured-motion and sparse-motion paths publish the actual deadline through `send_deadline_ms`.

Humanization does not bypass Anti-Curve, target identity, cooldown, generation ownership, or final input validation. The configured Humanizer enable state and distance range are unchanged.

## Auto Spam

A ready Auto Parry or validated close-target preparry owns the first automatic input ahead of Auto Spam, including when a CPS slot is already due. Manual input priority and ability guards remain in effect. A preparry candidate is evaluated before automatic owner selection and is retained through final target/context revalidation instead of being discarded when spam is active.

External2's validated cursor preparry also sends one pulse immediately rather than waiting for a future CPS slot. A new validated close exchange uses this first-pulse rule even when no earlier cursor prediction was available and standalone preparry is disabled. A pending primary or submitted standalone preparry is not prepared again. This pulse starts the selected spam cadence; repeated updates cannot send another preparry for that turn or replay accumulated clicks. Both synchronous and worker-completed receipts identify the first pulse as preparry, and incomplete submissions leave the turn unconsumed.

Ordinary spam commits its scheduler slot only after a completed input pulse. Normal now preserves an unsent slot for the next eligible update, matching External2. Current focus, owner, target, and range validation still apply on that update. There is no queued key-down or replay of missed pulses.

The existing close-pair handoff and its bounded continuation remain in place. Repeated input cannot renew the original handoff deadline. A newly selected opponent can recognize a verified local physical departure without waiting for a local target edge that already passed. Third-party departures do not establish that pair.

When pair distance increases beyond physical overlap, External2 stops ordinary repeated spam even if the ball is fast and the configured spam range still contains both players. Duplicate spacing samples and an expired velocity estimate cannot reopen that departed exchange. The hold clears when the pair approaches again or its identity/lifecycle resets. Fresh incoming contact or a physically proven incoming deadline retains its defensive path. Outbound preparry candidates are not armed while spacing is held.

After an opponent switch, a physically confirmed incoming return attributed to that selected opponent can establish the new exchange immediately. An outgoing local ball or a return attributed to the previous opponent cannot establish it.

Cursor spam pauses while Anti-Curve rejects the trajectory without a physical override. The selected opponent remains available so a confirmed return can resume the same exchange. A paired return with independently verified inward motion, a bounded impact time, and no predicted miss can resume spam even when the curve classifier still holds the previous turn.

External2 cursor spam also accepts the fresh close-curve override already established by Auto Parry. This prevents its stricter legacy approach-dot and straight-ray checks from rejecting the same imminent return a second time. The ball must still belong to the selected pair, move inward in world and player-relative space, remain fresh and coherent, and reach the selected deadline within the existing near-contact window. Outward, stale, and third-party returns do not qualify.

A fresh, fast close-pair exchange can retain its bounded spam window when both the ball and opponent remain inside the contact limits. Valid reported speed is required. The exception does not mark the trajectory safe for ordinary parry, bypass SoF handoff, extend the original window, or follow the ball beyond the contact range.

SoF charging retains its separate bounded scheduler and submission accounting. Releasing the ball stops charging, but ordinary parry and spam wait for physical return evidence. A target-label change or a close opponent alone cannot release that hold. A physically confirmed close return can hand control back before target replication catches up. Return evidence must include inward world motion and sufficient inward relative alignment. Predominantly vertical or sideways motion and the player chasing an outgoing ball do not release the hold.

Elapsed handoff time also cannot substitute for physical return evidence. Ball/session resets still clear the hold, and a fresh ability trigger can start a new SoF cycle.

The release worker waits for its first notification before taking input ownership. Starting an idle worker no longer races a first no-hold pulse for the ownership lock. Held-input releases still use the existing deadline and wake mechanism. Combo tests explicitly cover a busy attempt without advancing the mouse/keyboard sequence.

## Command and physical motion

The measured-motion command override preserves existing fast-return handling when command and reported speeds are comparable. When command speed exceeds three times reported physical speed, it additionally requires an inward reported trajectory intersecting the current collision geometry within the return window. This prevents lingering high-speed ability commands from overriding a slow outward curve. The threshold matches the existing full speed-mismatch pressure boundary.

A command cannot force a return while both observed and reported world velocities point strongly outward, regardless of command speed. Both outward radial components must exceed 5 studs/s and reach 75% of their velocity magnitude. Body contact and actual physical returns remain separately covered. Nine captured outward trajectories have engine-level dispatch regressions. The older fast-turn replay previously treated an inward command as sufficient return evidence even while physical motion stayed outward; it now requires that conflicting segment to remain held.

After a terminal SoF counter, both physical sources moving outward by more than 5 studs/s block ordinary parry even during an oblique curve. The cached terminal state survives a hidden counter label and resets with the existing ball/session/counter lifecycle. A predicted target return cannot bypass this check. Five additional captured SoF trajectories cover both visible and hidden counter labels.

When both physical sources instead show inward world motion and at least 35% inward relative alignment, the physical-turn guard yields to the existing timing calculation. It does not require entry into the hard emergency window before Humanizer can consider the return. Recognizing the return still does not send an input before the calculated deadline. Captured return and distant-return controls cover both sides of this boundary.

## Evidence boundary

Regression coverage exercises the actual Normal and External2 intent and dispatch paths, measured and sparse motion, one-input-per-generation behavior, busy-input retries, velocity dropouts, expired curve-ray overrides, rejected outbound curves, new opponent selection, and SoF release/return handoff. The large Humanizer offset also has an actual-dispatch regression requiring a meaningfully earlier distance in all four mode/motion combinations. Synthetic observations and local input receipts do not establish server acceptance, live win rate, or native display cadence.
