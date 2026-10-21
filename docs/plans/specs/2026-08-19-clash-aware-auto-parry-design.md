# Clash-Aware Auto Parry Design

## Objective

Prevent missed parries during fast Blade Ball clashes without making normal parries fire too early or turning every attack into uncontrolled input spam.

## Design

The engine will track character lifecycle, attack lifecycle, and input lifecycle separately. Death or respawn clears only cached character and attack state; persisted accuracy and humanizer settings remain unchanged.

An attack is identified by the real ball and a physical pass generation. Target is evidence, not attack identity. After firing, the pass remains locked until two confirmed outgoing or distance-increasing observations are followed by confirmed incoming motion. Target flicker and a one-frame velocity dip never re-arm the same pass.

High-speed decisions use position-derived stable path speed, radial closing velocity, and swept time-to-contact against the local character's `Colliders/Parry` volume. `AssemblyLinearVelocity` is corroborating evidence only. A close emergency path activates at or inside nine studs when the local player is the exact target unless outgoing motion has remained confirmed for at least 30 milliseconds. Every physical pass still produces at most one input.

The balanced-close timing profile targets roughly 12-18 studs for normal motion, 16-24 studs for fast motion, and 24-32 studs for sustained extreme motion. Speed-band caps are guards, not the primary trigger. Humanizer remains a stable distance offset rolled once per physical pass.

Keyboard and mouse presses will no longer block the 4 ms reader loop while waiting to release. The down event is sent immediately, the release is queued, and the next engine ticks flush it after the configured hold duration. Shutdown releases any pending input.

The external hot path stays bounded and lightweight. It directly enumerates `Workspace/Balls`, reads the cached local character, root, and optional parry collider, and maintains a short fixed-capacity motion history. Full Workspace scans, profile aggregation, and recording analysis never run in the parry loop.

Recording runs the same decision engine in shadow mode while input is forcibly disabled. Telemetry records stable speed, radial closing speed, swept contact time, trigger distance, physical pass generation, and the would-fire decision. Learning filters wrong-target, outgoing, panic-repeat, and death-ending clicks before producing an observational profile. Training bots and ability evidence are read from `Workspace/Alive`, not only the Players service.

## Safety and Failure Behavior

Input remains gated to the focused Roblox window. Invalid pointers, non-finite physics values, inactive characters, other targets, or missing real balls fail closed. Input failures retain a separate backoff and are not cleared by a new attack epoch.

## Verification

Tests cover noisy closing velocity without re-arm, target flicker without re-arm, confirmed outgoing-to-incoming re-arm, one input per physical pass, non-blocking press/release, death and respawn state resets, settings persistence, position-derived motion under velocity spikes, close timing, shadow decisions, learned-profile filtering, and no emergency input for an outgoing or other-target ball.
