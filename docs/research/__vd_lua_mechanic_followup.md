# Violence District Lua implementation follow-up

Reviewed September 7, 2026. Requested method: inspect actual public VD Lua implementations, without depending on the user's killer inventory. This is source analysis; no Lua payload was executed. Public scripts establish their own behavior, not successful current game outcomes.

## Source receipts

- `work/vd_ligit_pinned_sep7.lua`: [VdLigit at ccb978f9c34c6e68212a5148cd5129d93dfa34ce](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua). GitHub connector retrieval of `main` and this revision returned identical content during this pass: 3234 lines. There is no newer implementation in that retrieved main file.
- `work/vd_bolong_pinned_sep7.lua`: [BOLONG at eb10a53b4cf892244b536d607e204e94ee6da263](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua). Its retained text contains fused identifiers and split tokens. Interpret apparent operations cautiously; it is not a validated executable payload.
- `work/vd_fiko_pinned_sep7.lua`: [FIKO at 61549f8a7b22fea8432da65e0720cbe3da29608a](https://github.com/DVXsys/FIKO-HUB.lua/blob/61549f8a7b22fea8432da65e0720cbe3da29608a/VIOLENCE%20DISTRICT). The bounded Cure/flask/pestilence search found no corresponding implementation in this file.

## Cure: actual dispatch and missing prediction

[VdLigit 3158–3176](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L3158-L3176) intercepts outgoing `FireServer` calls by a name containing `ThrowFlask`. It treats argument two as the origin and substitutes a unit direction toward the cached target into argument one. It then submits two arguments. There is no gravity, target-velocity lead, impact geometry or splash-radius calculation in this branch. The neighboring Veil branch separately calls a spear solver; that solver must not be attributed to Cure.

[Target selection 372–405](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L372-L405) chooses a living character part near the mouse projection. `isSpectator()` checks the local player, not the candidate. The function does not establish candidate survivor eligibility or line of sight. [The cache loop 3073–3090](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L3073-L3090) refreshes periodically. Copying that loop would violate this repository's latest-state presentation contract.

Concrete engineering consequence: `ThrowFlask` is an exact dispatch-discovery lead. It is not an equipped-item alias, replicated origin field, readiness signal, or calibrated trajectory. The current `__cure_predictor.rs` takes independently sourced velocity, gravity and radius; this Lua branch does not supply them. Do not replace that solver with the script's straight direction and call the predictor complete. A useful next source must expose the throw-producing code or client-visible projectile construction, rather than another remote-argument hook.

## Anti-blind: existing effect versus impending threat

[VdLigit 1972–1983](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L1972-L1983) reads local `SelectedKiller`, locates `PlayerGui/<selected killer>/Blind`, then hides it. This is a concrete post-effect GUI path. It does not observe an incoming flashlight cone, expose accumulated exposure, or turn the camera before blindness.

[BOLONG 194–259](https://github.com/pozzi300-droid/BOLONG-HUB/blob/eb10a53b4cf892244b536d607e204e94ee6da263/scripts/ViolenceDistrict.lua#L194-L259) attempts to suppress the true argument to `Remotes/Items/Flashlight/GotBlinded` and hides GUI objects named `Blind`. Its periodic loop and VM hooks are not an external prevention mechanism. An observed `Blind` node can support effect classification, but must not be represented as D06 Anti-blind turn completion.

## SCP: concrete discovery, not combat eligibility

[VdLigit 1995–2052](https://github.com/mm3xwqi/s/blob/ccb978f9c34c6e68212a5148cd5129d93dfa34ce/VdLigit.lua#L1995-L2052) searches Workspace descendant Models matching numbered SCP names, resolves a visible part and creates a Highlight. It removes cached highlights when the model leaves. The 1–8 range is a script filter, not an official spawn cap. This code does not read health, owner, infection, allegiance or targetability.

The current `__npc_read.rs` already implements this discovery lead with ancestry, generation and player-exclusion checks. Adding those names again would not advance V11 zombie targeting. BOLONG's `Slasher-mob`/`Hidden-mob` names belong to mobile controls, as recorded in the source findings, and must not be added as NPC aliases.

## Integration decisions

| Requirement | Useful source result | Current implementation decision |
| --- | --- | --- |
| A06 Cure flask | Exact `ThrowFlask` dispatch and argument assumptions; no ballistic model. | Keep predictor inputs explicit. Research throw construction and replicated launch/effect state. |
| D06 Anti-blind turn | Exact selected-killer Blind GUI path; suppression rather than avoidance. | Do not substitute visual hiding for the accepted turn-away response. |
| V10 SCP ESP | Model discovery and removal conditions. | Existing native observer covers this source lead; inspect a richer Lua implementation before adding aliases. |
| V11 SCP targeting | No owner/hostility/health decision in the inspected SCP block. | No automatic combat activation from model names. |
| K07/K08/K09 | Separate Stalker/Hidden review. | See [killer source review](__vd_killer_public_research.md). |

The next research pass should prioritize readable ability-producing scripts and richer NPC logic. Search results without an inspected payload do not change implementation status. The user's owned killers are not a prerequisite for this research.
