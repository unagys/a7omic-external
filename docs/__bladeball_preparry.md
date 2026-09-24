# Situational Preparry

## Behavior

`auto_parry.preparry_enabled` is opt-in and defaults to `false` for existing and new settings. It proposes one Auto Parry input for a fast ball approaching its actual nearby target, without requiring a cursor target or Auto Spam. Kill Pre Parry remains a separate feature.

The initial limits are 8 studs between players, at least 250 studs/second of measured ball motion, and observations no older than 50 ms. These are heuristic starting limits, not measured server acceptance parameters. Two distinct positions must support the reported direction and speed. Duplicate samples, position jumps, curves, missing geometry, unresolved cooldown, and special abilities suppress speculative input.

The evaluator projects the ball, local character, and target onto a common time reference. It uses the existing swept geometry calculation for contact with the target and a hypothetical direct return. It waits when another return observation should fit. Otherwise, both legs must fit inside the existing latency-aware Auto Parry deadline. The speculative urgent deadline does not add Humanizer variation. Confirmed Auto Parry retains its normal Humanizer policy.

## Ownership

Preparry uses the existing Auto Parry key, input type, mode, and InputDispatcher. Final validation revisits cached local character, cooldown, and real-ball identities. It does not discover a new target or scan the roster from the process on the dispatch path.

The shared ledger distinguishes speculative reservations from confirmed threat tokens and binds a submitted preparry to the subsequent local return. A partial or opaque input failure remains consumed. A busy or cancelled-before-send attempt is uncommitted. Submitted attempts survive policy changes, focus loss, missing reads, and late target labels.

While the anticipated exchange is consumed, Auto Parry, Triggerbot, Kill Pre Parry, and Auto Spam cannot submit a second primary input. A new observed physical departure, ball lifecycle, or local character permits another encounter. Manual input remains under user control. A wrong prediction is recorded as an input used, not retried or converted to spam.

## Telemetry

Combat telemetry publishes `preparry_reason`, `preparry_target`, `preparry_contact_ms`, `preparry_return_ms`, and `preparry_submitted`. Existing input receipt and ledger fields distinguish inserted input from an unknown outcome. Ball target labels remain unchanged. These fields do not claim that the server accepted a parry.

## Acceptance

Source regression coverage includes measured motion, unrelated ball origins, moving targets, rejection gates, deadline pressure, both input modes/types, final-send cancellation, ledger binding, and rearm behavior. Run the scoped Blade Ball and settings suites plus frontend tests, typecheck, and build.

Gameplay acceptance remains pending until a controlled comparison records at least 30 fast close-range encounters with Preparry disabled and 30 enabled. Record early attempts, actual returns, wrong predictions, late parries, cooldown deaths, and duplicate inputs. Require zero duplicate submissions and no increase in observed failures in the comparison. Separately record the repository's full native cadence metrics for at least 10 seconds. Keep the default off until that evidence exists.

## Source validation on 2026-09-22

- The final shared serialized Blade Ball suite passed 532 tests, with 3 live-only tests ignored, including all 10 Preparry regressions, after splitting the new module below the repository's 400-line limit. The settings suite passed 29 tests, including opt-in migration and persistence. Evidence is retained in `work/combat_refine_20260922_01a0c800/candidate_suite.log` and `followup_settings.log`.
- Frontend typecheck and 16 targeted combat/settings tests passed. The full frontend suite passed 493 tests and failed one unrelated Universal contract-fixture comparison (`opacity`, `thickness`, `ignore_friends`, and `fire_chance`). Those files were not changed by this feature.
- Shared Clippy completed with warnings. Preparry's visibility and nested-if warnings were corrected afterward. Broader repository baseline warnings remain outside this feature.
- No Preparry gameplay or cadence acceptance has been recorded. A frontend production build remains pending while system storage is below the repository floor. Source checks and local input receipts must not be reported as server acceptance or win-rate evidence.
