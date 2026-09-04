# Blade Ball 994 method recovery

## Scope

This note records the static behavior recovered from the user-owned
`Roblox_External_UNIQUEID_994.exe`. The file was inspected as PE32+ data and
decompiled from the retained Ghidra project. It was never executed or uploaded.

The original input and the retained analysis copy both have SHA-256
`AD13DBAFEFB921AC52F40C1667C722FF96468221EDB1470B2A361F44E2DEB839` and a
file size of 15,343,616 bytes.

Static equivalence does not establish native input delivery or gameplay
acceptance. Those claims require the configured application and an attached
Blade Ball session.

## Recovered behavior

### Manual Spam

`FUN_14026DC80` truncates the configured CPS to an integer, divides
`1_000_000` by that value, and truncates the microsecond interval. The recovered
UI range is 20 through 1000 CPS. Its worker uses Windows priority value `0x0f`,
which is `THREAD_PRIORITY_TIME_CRITICAL`, and refreshes its configured interval
on the recovered 500 ms boundary.

The host implementation is in
[`manual.rs`](../src-tauri/src/games/bladeball/auto_parry/manual.rs). It uses a
dedicated latest-command worker, the same interval formula, the recovered
priority, and complete F-key or left-mouse pulses through the shared input
owner.

Primary retained evidence:

- [`manual_interval.txt`](../work/bb994_method/manual_interval.txt)
- [`manual_activation.txt`](../work/bb994_method/manual_activation.txt)
- [`key_state_tick.txt`](../work/bb994_method/key_state_tick.txt)

### Auto Spam counter

The reference compares the full ordered normal-ball child list with the prior
list. A changed list resets the counter. Newly observed locally targeted balls
increment it. At most one decrement is applied when 500 ms has elapsed, and the
decay timestamp is then replaced with the current time. The initial timestamp
is seeded by the reference CRT initializer rather than by the first combat
scan.

The host implementation is in
[`spam.rs`](../src-tauri/src/games/bladeball/auto_parry/spam.rs). Application
startup initializes the shared process clock before runtime construction so the
counter epoch is not first-use lazy.

Primary retained evidence:

- [`spam_counter.txt`](../work/bb994_method/spam_counter.txt)
- [`counter_initializer.txt`](../work/bb994_method/counter_initializer.txt)
- [`crt_initializers.txt`](../work/bb994_method/crt_initializers.txt)

### Auto Spam dynamic distance

The exact helper at `FUN_140268480` computes:

```text
speed_distance = speed / min_distance_speed_divisor
speed_distance = min_distance if min_distance <= speed_distance else speed_distance
base = speed_distance + ping_adjustment

if peer_distance <= base and ball_distance <= base:
    speed_scale = speed / max_speed_divisor
    speed_scale = 5 if 5 <= speed_scale else speed_scale
    dot = -1 if dot <= -1 else 0 if 0 <= dot else dot
    result = base - (5 - speed_scale) * dot
else:
    result = 0
```

The ordered comparisons matter at the recovered zero-divisor endpoints. They
preserve the reference's unordered NaN fallthrough instead of applying Rust
`min` semantics. The ping adjustment is prepared by the caller before this
helper.

Primary retained evidence:

- [`dynamic_distance.c`](../work/bb994_method/dynamic_distance.c)
- [`max_spam_distance_refs.txt`](../work/bb994_method/max_spam_distance_refs.txt)

### Nearest Alive player

The selector reads direct children of `Workspace/Alive`, skips the exact local
player name, requires `HumanoidRootPart`, and retains the first minimum-distance
candidate. It reads `Pulsed` from the selected character. The retained
`COMISS`/`JBE` branch rejects unordered distance candidates, including NaN,
without discarding an earlier valid candidate.

The host implementation is in
[`nearest.rs`](../src-tauri/src/games/bladeball/auto_parry/nearest.rs) and is
consumed in the same completed reader generation as the selected ball.

Primary retained evidence:

- [`nearest_player.txt`](../work/bb994_method/nearest_player.txt)
- [`max_spam_distance_refs.txt`](../work/bb994_method/max_spam_distance_refs.txt)

### Triggerbot and Ability Triggerbot

The reference reaction helper at `0x14026C5D0` returns the truncated fixed
delay when randomization is disabled. When enabled, it orders the two bounds
and scales a `0..32767` random sample across that inclusive floating-point
range before truncation. The recovered UI range is 0 through 1000 ms. The
minimum-speed control range is 0 through 100.

Both trigger paths select the first locally targeted real ball from the normal
container before the training container. Ordinary Triggerbot sends the
configured F-key or mouse pulse. Ability Triggerbot sends a Q-key pulse. Each
path owns its latch and pending reaction delay. The shared singularity setting
is a final fail-closed gate.

Primary retained evidence:

- [`trigger_reaction.txt`](../work/bb994_method/trigger_reaction.txt)
- [`trigger_selector.txt`](../work/bb994_method/trigger_selector.txt)
- [`activation_state_range_refs.txt`](../work/bb994_method/activation_state_range_refs.txt)

### Dribble and Bounty boundary

The retained constructor, configuration visitors, UI callbacks, complete
`FUN_1401CA7E0` body, boolean-value users, and direct xrefs prove configuration
labels and activation-state storage. They do not prove a gameplay reader,
remote signal, or decision consumer for Dribble or Bounty.

The contiguous activation-state range `0x140E72F00..0x140E72F60` was checked for
direct references. The four relevant activation values are written by the
shared activation/notification tick, with no recovered gameplay read. The
host therefore keeps these controls visibly unavailable and rejects unknown
detector patch fields instead of silently accepting a no-op setting.

Primary retained evidence:

- [`activation_state_range_refs.txt`](../work/bb994_method/activation_state_range_refs.txt)
- [`remaining_1ca7e0.c`](../work/bb994_method/remaining_1ca7e0.c)
- [`bool_value_users.txt`](../work/bb994_method/bool_value_users.txt)
- [`config_jump_slots.md`](../work/bb994_method/config_jump_slots.md)
- [`spam_dribble_widget_disasm.txt`](../work/bb994_method/spam_dribble_widget_disasm.txt)
- [`trigger_dribble_widget_disasm.txt`](../work/bb994_method/trigger_dribble_widget_disasm.txt)

## Acceptance boundary

The retained artifacts support source-level reconstruction only. Completion
still requires focused Rust and frontend gates, configured native application
startup, an eligible attached Blade Ball session, observed input/gameplay
effects, rollback and no-held-input checks, and the full-refresh cadence gate.
