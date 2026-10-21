# Martyrdom and Bounty detection research

Research date: 2026-09-27. This report separates current game observations, the documented Allusive behavior, and implementation proposals. Neither detector has verified active-state evidence yet.

## Findings

| Ability | Current game evidence | Documented detection behavior | Remaining evidence |
| --- | --- | --- | --- |
| Martyrdom | The replicated ability description identifies a passive effect triggered on death. It forces the ball toward the killer and applies a debuff. The effect catalog contains `Death`, `BallPrototype`, and `Victim`. | Stop Auto Parry while Martyrdom is detected. | The live clone path, relation to the real ball and victim, activation and recovery edges. |
| Bounty | The replicated description says the caster claims a player and gains stronger parries toward that player. It explicitly says disabled in Standoff. The effect catalog contains `Ui`, `Ui/Claimer`, and `UiClaimer`. | Change Auto Parry curve detection when the enemy's Bounty ability is detected. | Caster-to-target assignment, live marker ownership, removal/reassignment, and the curve adjustment itself. |

`CurrentlyEquippedAbility`, icon presence, and stored effect templates establish identity or availability, not activation. A stationary ball also does not distinguish Martyrdom from other abilities or an ordinary reset.

## Primary evidence from the current client

The read-only capture verified the configured process creation time, executable version, authorized account hash, and Blade Ball universe before reading. The observed universe was `4777817887`, and the place was `15234596844`. No game code, remote event, or downloaded script was executed.

The known catalog path from A7OMIC's Ability ESP reader resolved with valid direct parent ownership:

```text
DataModel
  ReplicatedStorage
    Misc
      DataAbilities
        Martyrdom [Configuration]
        Bounty [Configuration]
```

The catalog contained 64 direct children without truncation. Attribute string and boolean tags were calibrated from known live player/model/ball fields. Unrecognized types were left explicitly undecoded.

The current descriptions establish:

- Martyrdom is passive and triggers on the owner's death, then directs the ball toward the killer and debuffs that killer.
- Bounty strengthens parries directed toward the claimed player and is disabled in Standoff.
- Bounty's stored upgrade descriptions mention hit power, cooldown reduction, and additional coins for eliminating the bounty. They do not establish current executable timing values or upgrade availability. The observed catalog also has `NonUpgradable = true`.

The current icon IDs match the catalog: Martyrdom `15956418433`, Bounty `17676181458`. Icons must remain presentation metadata.

Evidence: [catalog capture](../../work/ability_detection_20260927/catalog_research.json).

## Exact effect templates recovered

A bounded one-shot discovery inspected the observed ReplicatedStorage branches, then only the two selected ability template trees. It did not add hierarchy scans to the native frame loop. The selected template/controller pass inspected 98 nodes.

```text
ReplicatedStorage/Misc/Bounty [Folder]
  Ui [BillboardGui]
    Icon [ImageLabel]
      Scale [UIScale]
    Claimer [TextLabel]
      Scale [UIScale]
  UiClaimer [BillboardGui]
    Icon [ImageLabel]
      Scale [UIScale]

ReplicatedStorage/Misc/MartyrdomEffects [Folder]
  Death [Actor]
    Head, HumanoidRootPart, limbs, Torso
  BallPrototype [Part]
    at2, at1, Attachment, Trail, emit, LightningConnection
    colorme and Smoke emitters
  Victim [Part]
    Attachment, colorme and Smoke emitters
```

These are persistent templates. Their existence does not turn a detector on. `Ui`, `Death`, and `Victim` are also generic names, so matching one name without class, ownership, and the observed child structure would be unreliable.

Two relevant modules are present at `ReplicatedStorage/Controllers/AbilityController` and `ReplicatedStorage/Controllers/VFXController`. Their `Loaded`, `Init`, and `Start` attributes report controller initialization, not ability activation. The offset file has zero bytecode offsets for ModuleScript, Script, and LocalScript. This research did not guess an executable layout or recover those controllers' implementation.

Evidence: [template capture](../../work/ability_detection_20260927/ability_templates_research.json), [parent discovery](../../work/ability_detection_20260927/ability_branches_research.json).

## Capture interpretation and mode

The existing persistent listener remained running throughout research. It samples at 5 Hz and writes signal deltas. This is an investigation recorder, not a native presentation or smoothness measurement.

The analyzed log contained 687 changes with Telekinesis equipped and 674 with Martyrdom equipped. Martyrdom had 96 transitions to alive and 96 to not observed alive. The latter can mean death, model removal, or another failed life/ownership check. They are not 96 independently confirmed Martyrdom activations.

No changed node in the analyzed log matched the recovered names `BallPrototype`, `Death`, `Victim`, `Ui`, `UiClaimer`, `Claimer`, or `LightningConnection`. No Bounty-equipped event had been recorded. This only describes the captured scope and interval.

Important recorder limits:

- It captures the selected actor's character and root, not every enemy or the killer's head GUI.
- Runtime capture includes direct children, not every nested descendant.
- Character attributes are not sampled after the actor fails the alive check. Ball and Runtime capture continue.
- Short effects may occur entirely between 5 Hz samples. Repeated sibling names can also collide in the recorder's path-keyed delta view.
- Consequently, missing markers do not prove that the game lacks a replicated detection signal.

The official Roblox asset details API identifies the captured place as **Blade Ball: Training Mode**. Workspace attributes showed `CurrentlySelectedMode = FFA`, but that label does not change the place identity. Research did not establish whether the current Training Mode executes Martyrdom's death effect. Successful Telekinesis or Freeze capture in that place does not prove support for Martyrdom.

Evidence: [capture analysis](../../work/ability_detection_20260927/martyrdom_bounty_capture_analysis.json), [official place receipt](../../work/ability_detection_20260927/place_research.json), [workspace attributes](../../work/ability_detection_20260927/mode_research.json). The place receipt comes from [Roblox asset details](https://economy.roblox.com/v2/assets/15234596844/details).

## Intended consumers

[Allusive Private External Auto Parry](https://docs.allusive.shop/allusive-private-external/auto-parry#detections) was read directly in the browser. It specifies a Martyrdom hold and a Bounty curve adjustment. It does not publish object paths, attributes, thresholds, or the exact hold interval. The [External page](https://docs.allusive.shop/allusive-external/auto-parry#detections) independently exposes the same two behaviors in indexed documentation.

Current A7OMIC source has a Martyrdom hold consumer in `combat/rules/guards.rs`, but no verified Martyrdom producer populates the active signal. Bounty must not become another unconditional hold. The previously removed Bounty stop condition is consistent with the documented curve-adjustment behavior, but removing that condition alone does not implement Bounty detection.

The earlier exact reference recovery found no Bounty gameplay consumer and folded Martyrdom with other options into a zero-speed curve branch. That reference is insufficient to implement an independent active-state detector. The current template discovery narrows the next capture targets but does not close the producer or decision gaps.

## Required controlled captures

### Martyrdom

1. Use ordinary FFA with more than two players, where the death effect is visibly active. Confirm the equipped owner before the event.
2. Record the owner before death, the lethal ball event, the death effect, its attack on the killer, and recovery. For local Auto Parry acceptance, the local player should survive and receive the effect from another owner.
3. Inspect the known real ball, Runtime, and the identified killer's character/root for clones matching the recovered structures. Establish each clone's exact active parent and identity before defining a cached path.
4. Determine whether `BallPrototype` is only VFX or participates in the real ball's lifecycle. Do not promote a visual Part into an accepted ball or weaken the `realBall` gate.
5. Tie protection to the verified relevant effect interval. Death alone, equipped identity, unrelated deaths, or zero velocity must not hold Auto Parry.
6. Verify clear behavior on effect removal, ball replacement, respawn, round change, target change, and disabled detection. Do not invent a charge duration or a recovery timer.

### Bounty

1. Use an ability-enabled round outside Standoff. Record the caster, marked player, baseline, selection, and removal or reassignment.
2. Inspect both identified characters and their head/root GUI ownership for live clones corresponding to `Ui/Claimer` and `UiClaimer`. Read any claimant label only after its live path and ownership are verified. Template names do not establish which clone belongs to caster versus target.
3. Establish a fresh caster-to-target assignment. Equipped Bounty without a claim must not imply a modified incoming path.
4. Capture parries toward the claimed player and toward an unclaimed player, including the relevant real ball's target and motion. Use those observations to specify and validate the curve consumer. No numerical curve correction is justified yet.
5. Test Standoff, target death/leave, reassignment, round reset, respawn, and ability disable or replacement. Only capture-confirmed conditions should be promoted to runtime rules.

Any resulting production reader should reuse the shared player identities and motion snapshots. Resolve only enabled detectors' known paths on bounded discovery workers, cache direct ownership, and invalidate replaced or detached objects. Disabled detectors must perform no discovery. Focused read-count tests and the repository's attached live cadence gate remain required for runtime traversal changes.

## Search scope and conclusion

GitHub code searches and direct file reads covered selected public Blade Ball sources, including Fsploit's open source script, Helioso's source, Luagives' source, and Bink's Auto Parry source. Those inspected files contained no Martyrdom or Bounty implementation. A search hit in `Minhnhatz/TestFile3/BladeBallSource.lua.txt` concerned unrelated Blox Fruits bounty logic and was rejected. Searches for the newly recovered template names did not produce a usable gameplay consumer. No downloaded source was executed.

The useful result is a verified passive trigger, a verified Bounty Standoff restriction, the exact current template structures, and a concrete capture specification. The missing part is the live clone and lifecycle contract. Both detectors must remain visibly unverified until that evidence and the resulting native consumers are validated.

Only research documentation and small read-only evidence artifacts were added during this research phase. No native process was restarted, no build was run, and the persistent listener was not stopped.

## Subsequent source implementation

After this research, the user requested implementation before testing. A provisional worker producer now matches the recovered Bounty GUI structure under the local character or its Head/HumanoidRootPart, with the template's `BOUNTY` label text. A separate producer matches the recovered Martyrdom projectile structure at `Runtime/BallPrototype`. These are candidate live clone paths, not paths proven by an active gameplay capture.

Bounty changes the curve observation to prefer measured motion. It does not become an unconditional Auto Parry stop. Martyrdom feeds the existing hold consumer. Both controls use canonical native settings and explicitly say gameplay validation is pending. Cached ownership and structure, scope generations, bounded missing retries, and short sample expiry prevent detached or stale proofs from being reused.

Tests and native acceptance remain deferred as requested. The running application has not been rebuilt. The exact check results and current limitations are retained in [the validation record](../../work/ability_detection_20260927/validation.md).
