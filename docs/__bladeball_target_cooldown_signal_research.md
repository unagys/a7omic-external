# Blade Ball target cooldown signal research

## Scope

This note audits only checked-in or locally provided source, documentation, and tests. It does not use a live process, process-memory scan, third-party binary, or runtime heap inspection. The supplied `archive/external_cpp/External/lua.luau` is treated as a consumer-side observation, not as the authoritative game/server implementation.

## Conclusion

The repository does not currently contain an authoritative, externally observable target ability-cooldown signal. It also does not contain an exact target block-cooldown end signal for normal play.

The only concrete block-cooldown detector in the local sources reads `LocalPlayer.PlayerGui.Hotbar.Block.UIGradient.Offset.Y` and classifies values below `0.4` as active. Both the supplied Luau and the retired Rust implementation scope that path to the local player, so it cannot establish an enemy's readiness (`archive/external_cpp/External/lua.luau:5228-5233`, `archive/game_profiles_v1/src-tauri/src/games/bladeball/auto_parry/types_helpers.rs:3-10`, `archive/game_profiles_v1/src-tauri/src/games/bladeball/auto_parry/types.rs:345-378`). The repository's own design calls this UI edge a local acknowledgement proxy rather than proof of server parry acceptance (`docs/superpowers/specs/2026-08-22-external2-minimum-death-recovery-design.md:65-85`, `docs/superpowers/specs/2026-08-22-external2-minimum-death-recovery-design.md:121-128`).

The current Ability ESP cooldown code is an optimistic attribute-name heuristic. With no relevant target attribute, it assumes an alive target can parry and an alive target with an ability can use it. Therefore it cannot support a claim of accurate target cooldown detection (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:93-118`, `src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:189-243`).

## Evidence classes

- **Repository behavior:** authoritative for what A7OMIC currently reads and renders.
- **Supplied Luau behavior:** evidence that the supplied consumer expects a name or UI shape; it does not prove who writes the state, whether it is server-authoritative, or whether it replicates to other clients.
- **Synthetic test:** proves the Rust reader handles fabricated bytes as coded; it does not prove that the game publishes those attributes.
- **Inference:** a possible implementation path that is not established by the available sources.

## Current ESP data path

The roster scan excludes the local player, reads each remaining Player and Character, then stores `equipped_ability`, `ability_ready`, and `parry_ready` in that target's snapshot (`src-tauri/src/runtime/session/player_cache/player_cache_store.rs:291-341`, `src-tauri/src/runtime/session/player_cache/player_cache_store.rs:342-370`). This prevents local Guardian Angel or local cooldown state from being substituted for a target.

The readiness scan runs on the roster cadence of 50 ms, not on the display-refresh presentation cadence (`src-tauri/src/services/players.rs:1-9`, `src-tauri/src/runtime/presentation.rs:109-160`). Even with an authoritative Boolean, the visible edge can lag by up to one requested roster interval plus scan/render time, and a transient edge shorter than the polling interval can be missed.

### Ability identity and icon metadata

| Signal | Current meaning | Evidence quality |
| --- | --- | --- |
| Target Player `EquippedAbility` | First-choice ability name. Empty values are ignored. | The supplied Luau uses exactly this attribute for its target label (`archive/external_cpp/External/lua.luau:5711-5726`). |
| Target Player `CurrentlyEquippedAbility` | Fallback ability name if `EquippedAbility` is absent or empty. | Repository convention only; the supplied Luau does not corroborate it (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:35-54`). |
| `ReplicatedStorage/Misc/DataAbilities/*` attributes `Name` and `Icon` | Ability-name-to-icon metadata catalog. | Repository convention only; no cooldown state is read from this catalog (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:56-90`). |

Ability identity does not imply ability readiness. Possessing an equipped ability is only the current code's optimistic starting condition.

## Exact target attributes currently recognized

Attribute names are normalized by removing non-alphanumeric characters and lowercasing them. For example, `Ability_Cooldown` normalizes to `abilitycooldown` (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:245-251`). The reader enumerates both the target Player and target Character; it never consults LocalPlayer in this path (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:93-118`).

### Ability blockers

The current code hides the ability icon when any of these matched Boolean attributes is `true`:

- `AbilityCooldown`
- `AbilityOnCooldown`
- `InAbilityCooldown`
- `AbilityDisabled`
- `DisableAbility`
- `AbilityBlocked`
- `NoAbility`
- any normalized name containing `ability` and ending in `cooldown`

It also hides the icon when `AbilityReady`, `AbilityAvailable`, or `CanUseAbility` is present and reads as `false` (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:193-205`, `src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:219-237`).

None of those ability-cooldown names appears in the supplied Luau as target cooldown state. `AbilityCooldown` and `CanUseAbility` are created only by the Rust `FakeProcess` tests, so those tests establish decoder behavior, not a game protocol (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader_tests.rs:22-113`, `src-tauri/src/games/bladeball/ability_esp/ability_esp_reader_tests.rs:178-202`, `src-tauri/src/games/bladeball/ability_esp/ability_esp_reader_tests.rs:246-268`).

### Parry blockers

The current code hides the shield when any of these matched Boolean attributes is `true`:

- `Stunned`
- `DoNotParry`
- `ChargingAdrenaline`
- `InLobbyParryCooldown`
- `ParryCooldown`
- `BlockCooldown`
- `ParryDisabled`
- `BlockDisabled`
- `NoParry`
- any normalized name containing `parry` or `block` and ending in `cooldown`

It also hides the shield when `ParryReady`, `ParryAvailable`, `CanParry`, or `CanBlock` is present and reads as `false` (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:206-239`).

Only a subset has supporting consumer-side semantics in the supplied Luau:

| Signal | Supplied Luau semantics | Limitation |
| --- | --- | --- |
| Character `Stunned == true` | `CheckIfLegitParry` returns false. | A general action blocker, not a normal block-cooldown timer (`archive/external_cpp/External/lua.luau:4336-4342`). |
| Character `DoNotParry == true` | `CheckIfLegitParry` returns false. | A general blocker; source does not identify its writer or replication authority (`archive/external_cpp/External/lua.luau:4343-4348`). |
| Character `ChargingAdrenaline == true` | Blocks parry only while `player.Upgrades["Qi-Charge"].Value < 2`. | The Rust ESP ignores the Qi-Charge exception and will hide the shield unconditionally, so it is not source-equivalent (`archive/external_cpp/External/lua.luau:4347-4348`). |
| Player `LobbyParry == true` and `InLobbyParryCooldown == true` | `CheckIfLegitParry` returns false. | The Rust ESP treats `InLobbyParryCooldown` alone as a blocker, so it is not source-equivalent (`archive/external_cpp/External/lua.luau:4343-4354`). |
| Player `LobbyTraining == true` | Allows the dead-folder training context. | Context only, not cooldown (`archive/external_cpp/External/lua.luau:4343-4345`). |

`ParryCooldown` and `CanParry` are synthetic test inputs, not names corroborated by the supplied Luau (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader_tests.rs:178-202`, `src-tauri/src/games/bladeball/ability_esp/ability_esp_reader_tests.rs:246-268`).

The supplied Luau also requires ordinary characters to be parented under `Workspace.Alive`, with explicit lobby/training exceptions (`archive/external_cpp/External/lua.luau:4343-4345`). The Rust ESP passes only `health > 0.0` as its `alive` input, so its base readiness condition is not equivalent to the supplied source (`src-tauri/src/runtime/session/player_cache/player_cache_store.rs:329-340`).

## Why the current readiness result is optimistic

`read_target_readiness` starts with:

```text
ability = has_equipped_ability && alive
parry   = alive
```

It returns unknown/false only if reading the attribute-name list fails on both the target Player and Character. A successful empty attribute list counts as a successful read and preserves both optimistic defaults (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:100-117`, `src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:189-243`). Consequently, "no cooldown signal" is currently interpreted as "ready," not "unknown."

Matched attributes are also assumed to be Booleans. `attribute_bool` reads one raw byte at the attribute value offset and performs no type check (`src-tauri/src/platform/roblox.rs:154-160`); the repository's Explorer likewise reports attribute values as `Value type unavailable` (`src-tauri/src/diagnostics/explorer/properties.rs:87-94`). A numeric cooldown deadline or duration is not interpreted as a timestamp; if its name matches, its first byte can be misclassified as a Boolean. On a failed blocker-value read, the code substitutes `false`, which leaves the optimistic icon visible (`src-tauri/src/games/bladeball/ability_esp/ability_esp_reader.rs:230-239`).

## The local UI cooldown source

The supplied Luau's cooldown protection reads only:

```text
LocalPlayer.PlayerGui.Hotbar.Block.UIGradient.Offset.Y < 0.4
```

When that condition is true, it fires the local `ReplicatedStorage.Remotes.AbilityButtonPress` signal as a rescue path (`archive/external_cpp/External/lua.luau:5228-5233`). The retired Rust External 2 implementation mirrors the same layout: `find_hotbar` begins from the passed local Player, resolves `PlayerGui/Hotbar/Block/UIGradient`, reads the Y component, and applies the same `< 0.4` threshold (`archive/game_profiles_v1/src-tauri/src/games/bladeball/auto_parry/types_helpers.rs:3-34`, `archive/game_profiles_v1/src-tauri/src/games/bladeball/auto_parry/types.rs:345-378`).

This source is useful for local input acknowledgement only. It is not a target Player or Character property and cannot be reused for an enemy without inventing a target UI path that the repository does not contain.

## Event observations are not cooldown state

The supplied Luau listens to `ReplicatedStorage.Remotes.ParrySuccessAll.OnClientEvent`. It compares argument 4 with `LocalPlayer.Name` and records a timestamp when another player parries (`archive/external_cpp/External/lua.luau:7658-7677`). This is evidence of a parry-success observation and actor identity in that consumer. It does not expose a ready Boolean, cooldown duration, cooldown deadline, rejection, reset, or ability-specific cooldown modification. The stored `lastOtherParryTimestamp` is not consumed elsewhere in the supplied file (`archive/external_cpp/External/lua.luau:4237-4240`, `archive/external_cpp/External/lua.luau:7658-7677`).

`ReplicatedStorage.Remotes.ParrySuccess.OnClientEvent` increments short-lived local animation/visualizer counters without an actor or cooldown end (`archive/external_cpp/External/lua.luau:7759-7775`). `ReplicatedStorage.Remotes.ParrySuccessClient.Event` is handled as a local connection (`archive/external_cpp/External/lua.luau:7737-7756`). None is an authoritative target readiness snapshot in the available source.

Deriving `target_ready = now - last_success >= fixed_duration` would therefore be an inference. It would be wrong when cooldown duration changes with mode, ability, upgrade, server rule, or an unobserved attempt/reset.

## Ability cooldown observability

No checked-in Rust reader or supplied Luau path exposes a target ability cooldown Boolean, numeric deadline, timeline entry, or cooldown-end event. The only supplied Ability ESP reads `player:GetAttribute("EquippedAbility")` (`archive/external_cpp/External/lua.luau:5711-5726`). The retired External 2 code can read the local hotbar Ability image and visibility, but not its cooldown, and it is explicitly parameterized with `local_player` (`archive/game_profiles_v1/src-tauri/src/games/bladeball/auto_parry/types_helpers.rs:13-30`, `archive/game_profiles_v1/src-tauri/src/games/bladeball/auto_parry/types.rs:345-378`).

The repository has no checked-in definition or reader for `AbilityTimelineHandler` or `AbilityTimeline`. Therefore target ability cooldown is **not externally observable from the currently mapped sources**. It would become observable only if the owner-controlled server/test harness replicates an authoritative state or deadline, or if an authorized in-engine bridge publishes it.

## Static script and bytecode boundary

The active Rust offset manifest sets `ModuleScript.ByteCode`, `LocalScript.ByteCode`, and `Script.ByteCode` to `0`, so the current reader has no configured bytecode location (`src-tauri/offsets/__offsets.json:32-40`, `src-tauri/offsets/__offsets.json:516-529`).

The untracked legacy header lists nonzero bytecode offsets (`archive/external_cpp/External/src/sdk/offsets.h:277-280`, `archive/external_cpp/External/src/sdk/offsets.h:339-343`, `archive/external_cpp/External/src/sdk/offsets.h:445-448`), but other surrounding offsets differ from the active manifest; for example its Lighting offsets do not match the active values (`archive/external_cpp/External/src/sdk/offsets.h:252-274`, `src-tauri/offsets/__offsets.json:400-422`). A repository-wide source search finds no bytecode reader or decompressor that consumes those legacy constants. They are stale, unvalidated constants, not an implemented signal path.

Even a validated static ModuleScript bytecode decoder would only map static names, formulas, and event wiring. A target's live cooldown table, closure upvalues, scheduled task state, or current timeline entry is runtime state. Static bytecode alone cannot provide that live value. Treating a discovered script name as current target readiness would remain an inference.

## Accuracy verdict

| Requirement | Current evidence | Verdict |
| --- | --- | --- |
| Target ability identity | Target `EquippedAbility`; fallback `CurrentlyEquippedAbility`. | Plausible, with only `EquippedAbility` corroborated by supplied Luau. |
| Exact ability icon | `DataAbilities` `Name`/`Icon` metadata. | Mapped by repository code; independent of cooldown. |
| Target general parry blockers | Some target Character/Player attributes. | Partially corroborated, but two source conditions are implemented incorrectly. |
| Target normal parry cooldown | Only local Block UIGradient is concretely mapped. | Not available. |
| Target ability cooldown | No target Boolean/deadline/timeline/end event in available sources. | Not available. |
| Unknown-state behavior | Alive/equipped defaults to ready. | Fail-open; unsuitable for an accuracy claim. |

## Required authoritative contract

For accurate status icons in the owner-controlled test environment, the server or test harness must publish target-owned state, for example:

- `EquippedAbility: string`
- `AbilityReady: bool`
- `ParryReady: bool`
- a monotonically increasing state revision or server timestamp so stale snapshots can be rejected

Those Booleans must change when the server accepts an action and when the authoritative cooldown or blocker ends. If a visible timer is required, publish typed server-time deadlines as well and add a typed numeric reader; the current raw Boolean reader is insufficient.

The ESP should then be tri-state and fail closed:

- `ready`: show the corresponding icon;
- `cooldown/unavailable`: hide it;
- `unknown/stale/read failure`: hide it and record a diagnostic reason.

Acceptance requires an owner-controlled server test that drives each target through `ready -> cooldown -> ready`, covers death, respawn, stun, lobby, Qi-Charge, ability swap, and stale/missed updates, and proves that LocalPlayer state never changes another target's result. Without that authoritative producer or an equivalent authorized bridge, a 100% accurate target cooldown claim is not supportable from this repository.
