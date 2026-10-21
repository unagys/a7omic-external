# Blade Ball ability input protection

This note records the evidence boundary for the local ability transaction guard. The checkout
contains unrelated work, so this implementation keeps the existing Auto Parry, combat, input,
and trace paths and only blocks their shared input owner while a proven ability owns the ball.

## Active path

The observed path is:

`local ability attribute + Hotbar key/cooldown -> reducer -> combat guards -> existing input owner`

The reducer lives in `apps/desktop/src/games/bladeball/auto_parry/dribble.rs`. The filename and
stored `dribble_mode` field remain for configuration compatibility. Runtime behavior ignores that
legacy field because input protection is an always-on combat invariant, not a user option.

## Evidence matrix

| Data | Status | Source or boundary |
| --- | --- | --- |
| Equipped local ability | Available | `EquippedAbility` or `CurrentlyEquippedAbility` on the local player |
| Physical ability key | Available | Current Hotbar ability key label plus Windows key state while input is allowed |
| Accepted ability input | Available | Hotbar ability cooldown edge |
| Ball identity and lifecycle | Available | Ball address plus engine-owned generation |
| Ball position and target | Available | Current consistent ball snapshot |
| Position-derived motion | Available | Distinct timestamped ball and local-position samples |
| Ability policy | Available for named entries | Exact normalized equipped-ability name matched against the reviewed policy table |
| Generic active-effect marker | Unavailable | Cooldown state is not treated as the ability's full active duration |
| Server acknowledgement | Unavailable | Local input/cooldown evidence is not presented as a server event |

## Policy table

`SelfDeflect` blocks normal parry input for Raging Deflection, Raging Deflect, Calming
Deflection, Rapture, Ninja Dash, Telekinesis, Aerodynamic Slash, Flash Counter, Dragon Spirit,
Bunny Leap, Slash of Duality, and Fracture.

`BallControl` blocks normal parry input for Dribble, Infinity, Forcefield, Singularity, and
Slashes of Fury.

All other named abilities are `Passthrough`. This is deliberate. Freeze stops the ball until it
is parried, Pull makes the ball target the local player, Death Slash requires its own parry timing,
Titan changes the regular parry hitbox, and Qi Charge changes regular parry strength. Suppressing
the normal input for those abilities would create a miss.

An unknown or empty ability name is also passthrough in practice. The runtime never guesses that
an arbitrary Q input is a self-deflect ability.

## Runtime behavior

The named policy is always active while the combat engine can send input. Old `Off`, `Monitor`,
and `Protect` values remain readable so older settings files and patches still deserialize, but
they no longer weaken the shared input guard.

For a protected ability, a ready physical key edge creates the immediate hold before F can be
dispatched. A cooldown edge also confirms an accepted protected ability. Auto Parry, Auto Spam,
Triggerbot, and Ability Triggerbot all read the same `ability_takeover_active` state, so a second
feature cannot inject a conflicting parry.

The transaction follows the same ball through its outward and return motion. It releases on a
proven return, focus/input loss, player or ball identity change, equipped-ability change, invalid
configuration, or a bounded timeout. One-shot self-deflect abilities use a 3 second ceiling.
Ball-control abilities use a 10 second ceiling, matching the longest currently reviewed active
window without treating the entire cooldown as active time.

Telemetry adds the equipped ability name, policy, active state, and reason. Legacy Dribble fields
are retained. `dribble_active` is now true only for an actual Dribble transaction, so its old
meaning is not silently expanded to every ability.

## Verification boundary

Unit coverage proves the named policy split, unknown-name passthrough, abilities that still need a
normal parry, pending and confirmed takeover, bounded release, same-ball return, and the shared
combat guard across all automatic input owners. These tests do not prove live game markers or win
rate. Each protected ability still needs a live manual transaction to validate its current game
animation and timing.
