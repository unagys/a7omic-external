# Stream proof capture matrix

Use a non-sensitive authorized test scene. Verify both the menu and a visible overlay primitive. Record the exact application version and capture method because OBS behavior differs between methods and versions.

Native preflight passed on 2026-08-18: an owned top-level Win32 test window successfully round-tripped `WDA_EXCLUDEFROMCAPTURE` (`0x00000011`) and `WDA_NONE` (`0x00000000`) through `SetWindowDisplayAffinity` and `GetWindowDisplayAffinity`. This validates the implementation path, not any recorder-specific capture result.

| Capture path | Stream proof off | Stream proof on | Status | Notes |
| --- | --- | --- | --- | --- |
| OBS Display Capture | Pending | Pending | Manual run required | Test the active display on every GPU path in use. |
| OBS Window Capture: Windows Graphics Capture | Pending | Pending | Manual run required | Select both the game and Fatomic menu separately. |
| OBS Window Capture: BitBlt | Pending | Pending | Manual run required | Mark unsupported if excluded windows remain visible. |
| OBS Game Capture: third-party overlays off | Pending | Pending | Manual run required | Test the exact game-capture hook mode. |
| OBS Game Capture: third-party overlays on | Pending | Pending | Manual run required | Repeat with each third-party overlay actually used. |
| Snipping Tool | Pending | Pending | Manual run required | Test rectangle and full-window snips. |
| Print Screen | Pending | Pending | Manual run required | Test the configured Windows screenshot behavior. |
| Xbox Game Bar | Pending | Pending | Manual run required | Test screenshot and recording separately. |

## Pass criteria

- Off: the menu and overlay are visible in the capture.
- On: both are absent for that exact capture method.
- The Fatomic diagnostics must report `Excluded` and affinity `0x00000011` for both windows before testing.
- Any method that still captures either window is recorded as unsupported. Do not generalize a pass to another method.
