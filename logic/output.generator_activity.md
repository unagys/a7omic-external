# Generator activity and recent progress

Status: local source review and proposed observation logic, September 7, 2026. No runtime change, compiled regression, or live gameplay acceptance is claimed.

## Current evidence

- `src-tauri/src/services/world/__generator_trend.rs` compares the endpoints of a 500 ms window, retains the previous trend between comparisons, and resets on invalid progress, a changed maximum, clock reversal, or an inter-sample gap greater than 1,000 ms. These constants describe the current estimator, not game mechanics.
- `src-tauri/src/services/world/world_service.rs` keeps samples by entity address and generation, removes disappeared generators, and uses the observation timestamp for trend updates.
- `src-tauri/src/games/violence_district/__world_values.rs` reads `PlayersRepairingCount`, `kickcount`, and `ProgressPaused` independently. Missing or invalid values remain absent. The attribute progress branch assumes a maximum of 100; the value-object branch requires a maximum field.
- `src-tauri/src/games/violence_district/__generator_activity.rs` renders rising, falling, or steady without identifying the interval. Missing counts display `?`.

## Distinguish net change from individual events

An endpoint comparison measures net progress over its interval. It cannot establish that progress never fell, that repairers stayed present, or that a kick occurred.

Deterministic counterexample for the current comparison rule:

| Observation time | Progress out of 100 | Meaning supported by samples |
| --- | --- | --- |
| 1,000 ms | 40 | Baseline only |
| 1,250 ms | 35 | A decrease was observed |
| 1,500 ms | 42 | Net change since baseline is +2 despite the decrease |

The current endpoint rule returns rising at 1,500 ms. That is correct as a net trend, but insufficient as a damage-event detector. Likewise, after a rising window closes, an unchanged next sample retains rising until the next comparison; the label describes recent history rather than instantaneous activity.

## Proposed method

1. Keep the existing net trend, with the interval available to presentation. Use wording such as `recently rising` if the surface implies current activity. Do not add presentation throttling or a separate dashboard.
2. Separately compare each newly observed progress value with the previous comparable sample. Record a decrease as an observed progress decrease, with its timestamp and magnitude. Do not call it a kick unless an independently verified kick signal establishes that event.
3. Track the source field, units, maximum, and entity generation with the baseline. Reset comparisons after a source/scale change even when the numeric maximum happens to match. Attribute-to-value fallback is not automatically proof of continuity.
4. Apply only a measured numeric tolerance if the actual source exhibits quantization or jitter. Do not invent a percentage threshold that silently hides real decreases. Without calibration, describe numeric differences as observations rather than confirmed gameplay events.
5. Keep worker count, pause state, kick count, and progress trend independent. Rising with zero observed workers can reflect different read times or another mechanic. Do not overwrite either observation to manufacture agreement.
6. Missing data, stale samples, role/map changes, disappearance, and replacement must invalidate dependent history. Re-present the latest valid snapshot at display cadence; sample history belongs off the rendering path.

## Focused acceptance cases

| Case | Required result |
| --- | --- |
| 40 -> 35 -> 42 within one window | Recent net rise and an observed decrease can coexist |
| Rising window followed by unchanged samples | Historical label stays explicit; no inferred active repairer |
| Progress decreases, kick field unavailable | Decrease observed; kick cause unknown |
| Kick count increases while net progress rises | Preserve both observations; do not discard the kick-count change |
| Attribute/value source switches with the same maximum | New comparison baseline unless equivalence was established |
| Missing, stale, changed-scale, or replacement sample | No event spanning the discontinuity |
| Tiny oscillation near one progress value | No invented tolerance or confirmed gameplay-event claim |

Live validation still needs current field semantics, read timing, progress units, and controlled repair/damage observations. This packet supplies an estimator contract, not verification that those game signals are authoritative.
