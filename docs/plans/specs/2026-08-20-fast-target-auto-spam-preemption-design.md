# Fast Target and Auto Spam Preemption Design

## Problem

The running build can observe a Blade Ball target transition late because it keeps a cached `target` attribute entry for up to 250 ms. During that stale interval, Auto Spam can act as if the ball still targets another player. A completed Auto Spam pulse can then mark the current physical generation as already handled and prevent Auto Parry from owning the same generation when the local target finally appears.

Recorded deaths also show committed generations surviving until impact and successful Windows input dispatch occurring more than 200 ms before death. Windows accepting an input is not proof that Blade Ball accepted the parry.

## Scope

This change only covers target observation, Auto Parry ownership, and Auto Spam clash coordination. It does not add ability detection, change the UI layout, or use ball color as a decision signal.

## Target Observation

- Keep the cached ball instance, primitive, and attribute metadata.
- Re-resolve the `target` attribute entry at most every 2 ms while combat is active instead of waiting for the 250 ms general cache validation.
- Read target before and after the physics snapshot. If either the entry address or value changes, immediately retry one bounded snapshot in the same tick.
- Publish only a stable target value. A transition that remains inconsistent after the retry fails closed for that tick.
- Track target observation age, entry changes, and transition retries in telemetry.
- Exact player-name equality remains authoritative. Ball color is telemetry-only until a live calibration proves it stable across skins and effects.

## Combat Ownership

- Auto Parry always owns a ready local-target deadline ahead of Auto Spam.
- `last_auto_spam_generation` may deduplicate Auto Spam rescue work, but it must never block Auto Parry ownership.
- When a stable local target appears, pause the Auto Spam accumulator immediately and discard its queued pulse debt.
- An Auto Spam pulse does not consume, commit, or suppress the Auto Parry physical generation.
- Triggerbot and manual input retain their existing explicit priorities; this change only removes accidental Auto Spam interference.

## Extreme-Speed Safety

- A stable local-target transition is evaluated against the current position, command velocity, latest position-derived segment, and swept geometry in the same tick. It does not wait for the robust history window to fill.
- The fastest position-proven inbound candidate can shorten the deadline immediately. Unverified raw velocity cannot create an early action by itself.
- Current or swept contact and the latency hard deadline always preempt Auto Spam, Dot Protection, and humanizer preference.
- Humanizer may choose an earlier preferred point only while the prediction still has measured safety slack. It cannot delay an extreme-speed deadline.
- During a close rebound, Auto Spam interruption and Auto Parry ownership transfer must complete within one combat-loop cycle. No queued Auto Spam pulse may run after that transfer.
- If the target becomes stable only after the ball has crossed the predicted deadline, dispatch one fail-safe Auto Parry attempt immediately and record `late_target_transition` instead of waiting for another motion sample.

## Clash Spam

- Auto Spam uses a separate interruptible clash-burst state rather than treating the physical pass as permanently consumed after one pulse.
- A burst requires a live player, a valid real ball, a stable snapshot, verified close-player geometry, and either confirmed clash motion or a recently accepted Auto Parry action.
- The burst may continue while the ball is outbound or targets another player inside the clash window.
- The burst stops immediately when the target becomes local, the ball leaves the clash window, focus/input becomes invalid, or the physical generation changes without valid reentry evidence.
- Outside a verified clash burst, one physical pass still produces at most one Auto Parry action.

## Diagnostics

Add target observation source, target age, target entry change count, transition retry count, spam phase, spam stop reason, and combat ownership reason to native telemetry and recorder output. The fields remain diagnostic and do not add a new UI panel.

## Verification

- Unit-test stale attribute entry replacement and same-tick transition retry.
- Unit-test that target-other to target-local preempts Auto Spam even after a completed spam pulse in the same generation.
- Unit-test that Auto Spam cannot consume or suppress an Auto Parry intent.
- Unit-test bounded clash bursts, immediate local-target interruption, focus/death interruption, and generation changes.
- Unit-test extreme positional jumps, a fast same-ball rebound, local-target acquisition after the hard deadline, and Auto Spam interruption within one loop cycle.
- Replay local recordings and require no Auto Parry suppression caused by Auto Spam.
- Run Rust tests, Clippy with warnings denied, frontend test/typecheck/build, and an isolated release build.
- Replace the currently running old release only after the new release passes all checks. Do not launch a development build.

## Acceptance

- Stable target transitions are observable within one hot-loop cycle plus the bounded same-tick retry, rather than the 250 ms cache window.
- Auto Parry is never blocked because Auto Spam already acted in the same generation.
- Auto Spam remains usable during verified close clashes but is immediately interruptible by a local-target deadline.
- Every eligible extreme-speed local-target path dispatches before swept contact, or is explicitly diagnosed as a late target transition.
- No new double Auto Parry action is introduced.
- Every ownership decision is explainable from recorded target and spam state.
