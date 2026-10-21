# Universal Aim Settings Research

Accessed: 2026-09-11 (Asia/Bangkok)

## Scope

This review compares the settings exposed by current external aim tools. The latest pass focuses on the visible setting inventory in two Matcha External YouTube showcases, rather than their menu styling. The videos are third-party demonstrations, so they support only what is visible in the shown builds. They do not establish hidden algorithms, valid ranges, or factory defaults.

## Matcha showcase inventory

Two showcases recorded different builds but exposed the same small Aimbot surface:

| Area | Visible settings | Evidence |
| --- | --- | --- |
| Aimbot | Enabled and key, Team Check, Visible Check, Health Check, Sticky Aim, Distance, Sensitivity, Hit Part, Aim Type, Rage Method, Type, and Resolver | [Synaptic review at 1:00](https://www.youtube.com/watch?v=mu-MBztLT8w&t=60s), [PasteX showcase at 1:00](https://www.youtube.com/watch?v=vhrtRUxPBBk&t=60s) |
| Prediction | Enabled, X Division, Y Division, and Resolver | [Synaptic review at 1:50](https://www.youtube.com/watch?v=mu-MBztLT8w&t=110s), [PasteX showcase at 1:21](https://www.youtube.com/watch?v=vhrtRUxPBBk&t=81s) |
| Smoothness | Enabled, Smoothness X, Smoothness Y, and Resolver | [Synaptic review at 1:52](https://www.youtube.com/watch?v=mu-MBztLT8w&t=112s) |
| FOV | Enabled, Glow, Filled, Size, Style, colors, and Resolver | [Synaptic review at 2:00](https://www.youtube.com/watch?v=mu-MBztLT8w&t=120s), [PasteX showcase at 1:24](https://www.youtube.com/watch?v=vhrtRUxPBBk&t=84s) |

The supplied Matcha frame and both videos show `Sticky Aim` as one boolean setting. None shows stickiness strength, retention dwell, switch dwell, grace time, retention radius, angular speed, angular acceleration, or an easing selector.

Values such as `Distance 457/500`, `Sensitivity 0.40`, and `X/Y Division 1.00` are demonstrated configurations. Their units, ranges, and default status are not visible, so those raw numbers cannot be copied into A7OMIC safely.

## Other external contracts

There is no shared `Stickiness` scale across external tools:

| Product | Exposed target-lock settings | Verified range or unit | Source |
| --- | --- | --- | --- |
| Aimmy V2 | Sticky Aim and Sticky Aim Threshold | Threshold `0..100 px` | [Aim settings](https://github.com/Babyhamsta/Aimmy/blob/Aimmy-V2/Aimmy2/UISections/AimMenuControl.xaml.cs), [selector](https://github.com/Babyhamsta/Aimmy/blob/Aimmy-V2/Aimmy2/AILogic/StickyAimSelector.cs) |
| AI-Ming / PowerAim | Sticky radius, Target Tracking, Coast Frames, and Switch Frames | Radius `40..1200 px`; timing `1..20` processed frames | [Aim profile](https://github.com/fgilde/AI-Ming/blob/main/PowerAim/UILibrary/AimProfileEdit.xaml.cs), [documentation](https://github.com/fgilde/AI-Ming/blob/main/docs/features/aim-assist.md) |
| RN_AI | Smart Target Lock, Target Switch Delay, Lock Distance, and Reacquire Time | Delay `0..2000 ms`; distance `1..2000 px`; reacquire stored in seconds | [GUI source](https://github.com/ReksarGames/RN_AI/blob/master/core/gui.py), [configuration guide](https://github.com/ReksarGames/RN_AI/blob/master/docs/HELP_EN.md) |

These tools expose different mechanisms. A percentage, pixel radius, elapsed time, and processed-frame count are not interchangeable.

## A7OMIC decision

The previous A7OMIC Aimbot page exposed 35 labeled controls, excluding the compact binding actions. That inventory mixed ordinary choices with tuning for the lock scorer, dispatcher, FOV renderer, and prediction engine.

The primary page now exposes 18 labeled settings:

- General: Aim Type, Target Part, Distance, and Sensitivity.
- Targeting: Team Check, Visibility Check, Alive Check, and Sticky Aim.
- FOV: FOV, FOV Radius, and Show FOV.
- Smoothing: Smoothing, Smoothness X, and Smoothness Y.
- Prediction: Prediction, Auto Prediction, Prediction X, and Prediction Y.

The runtime still owns the omitted values and existing saved configurations retain them. The page no longer exposes Target Priority, the duplicate Closest Part toggle, Ignore Friends, FOV thickness and opacity, stickiness internals, angular limits, easing, low-level prediction compensation switches, or reacquisition internals.

`Auto Prediction` remains visible because it selects between A7OMIC's measured-latency path and manual X/Y values. `Show FOV` remains separate from `FOV` because one controls drawing and the other controls target eligibility.

Competitor names and copied configuration values must stay out of product UI and presets.
