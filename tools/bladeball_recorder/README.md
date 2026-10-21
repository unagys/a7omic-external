# Manual Blade Ball recorder

This standalone Python collector records client-replicated gameplay using read-only process access. It does not launch Fatomic, an overlay, Cargo, or Tauri. It does not send inputs or modify Roblox memory.

## Collection

- Local gameplay key transitions while the verified Roblox process is foreground and the local character is alive in the arena. These represent input intent, including possible menu/chat interactions, not accepted actions. Short taps between polls may be missed.
- Ball position, physical and commanded velocity, target, previous sender (`from`), and available attributes.
- Local camera pose and character movement for later curve analysis.
- Every living arena player's movement, equipped ability, observed parry flags/counts, ability timestamps, cooldowns, and other decoded attributes. Living training actors under `Workspace.Alive` are included too.
- Local Block/Ability cooldown gradient values, capture intervals, read duration/failures, foreground gaps, and queue drops.

The requested collection rates are 250 Hz for local inputs, 125 Hz for ball/camera/local motion and existing action fields, 62.5 Hz for all actor motion, and about 10 Hz for full attribute snapshots. `status.json` reports actual rates. Actor discovery runs every 0.5 seconds and attribute discovery refreshes after one second. Newly created attributes may therefore be detected later than existing ones. Each world sample has a start timestamp and read duration because reads across actors are not atomic.

Schema 2 records actor gameplay only when the character is a direct child of the verified `Workspace.Alive` folder and its current Humanoid has positive, readable health. Life checks run before and after each actor read, including fast samples. Unknown life state pauses collection for that actor. Local death or leaving the arena also pauses local input, camera, cooldown, and latency collection while living opponents and ball telemetry continue. Only pause/resume boundary metadata is retained for paused actors. Keys held through a pause or character replacement are ignored until released, preventing fabricated presses on respawn. The ten-hour session deadline continues while actors are paused. Earlier schema 1 segments retain their original lobby/dead-player observations.

Schema 3 additionally records:

- Ball size on each sample; body and observed `Colliders/Parry` size/pose on full samples. These replicated part dimensions are not a verified server acceptance radius. Missing parts remain unknown.
- Bounded direct-child inventories of living models, their roots, and real balls. Membership is checked on full samples. Cached name/class age is explicit. Object presence is evidence, not a confirmed ability-use label. Deeper descendants are not scanned.
- Roblox render FPS from the version-matched `VisualEngine.FrameCounter`, using a window of at least 400 ms and resetting on invalid counter jumps or local pause. This is not monitor refresh or recorder sample rate.
- Explicit unknown ping, plus an unverified raw read from the repository's `StatsItem.Value` offset. The live probe produced an invalid value, so it is never promoted to milliseconds or used for timing corrections.
- Per-sample read counters/failures, interval, queue-drop count, and input poll start/end timestamps. These describe client observation timing, not exact physical input or server event timestamps.
- Local-relative distance and closing speed, velocity turn angle, and a linear time-to-center descriptor. This descriptor does not account for collider contact, curvature, or future ability changes and must not be used as a confirmed parry deadline.
- Minimal actor life boundaries distinguishing observed zero health, leaving the arena, and unavailable identity/health. Dead actors still have no gameplay samples.
- Observed living-player count and a two-player flag. Actual round IDs and mode names remain unknown unless separately annotated. Target consistency across a ball read is recorded so ambiguous transition samples can be excluded during labeling.

Continuous raw capture retains context before and after both successful and unsuccessful input attempts. It does not filter for successful outcomes or automatically train behavior. A downstream dataset must deduplicate attempts, account for replication and sampling gaps, and validate outcome labels before learning from them. Earlier segments are preserved with their original schemas; the new fields are not backfilled with invented values.

Ability activation is inferred later from the available timestamps, flags, effects, and trajectory. Equipped ability alone is not activation evidence. Other players' physical key presses and camera poses are not available. `Parrying`, `parried`, and server-replicated counters are retained as observations without declaring server acceptance, wins, or intentional curves. Unsupported attribute types remain unknown. Network ping is not inferred from the unverified `input_latency_raw` field.

No video, audio, or chat messages are captured. Player and target names become stable session aliases. Data stays in the local recording directory.

## Start

### Focused ability evidence

Use the existing verified session config to record a bounded observation window:

```powershell
python -B -m tools.bladeball_recorder.__ability --config work/your_session/config.json --output work/your_session/freeze_baseline.jsonl --ability Freeze --phase baseline --seconds 10
```

Repeat with separate output files and `--phase active` while the selected actor triggers the ability, then `--phase recovery` after its effect ends. The supported labels are `Bounty`, `Telekinesis`, `Freeze`, and `Martyrdom`. Use `--actor` with a session alias to observe another caster. `--include-runtime` additionally observes direct Runtime effects.

The labels describe the user's capture phase. They do not establish ability activation. Equipped ability also remains separate from activation evidence. Every capture verifies the exact process, executable version, account, and game identity. It observes at most 96 nodes per sample, limits each child list to 32 recorded entries, samples at most five times per second, and caps output at 8 MiB plus its small session header. Missing Runtime discovery retries are bounded. Ball evidence continues when the selected actor dies so Martyrdom effects can be investigated. Existing output files are never overwritten.

Run the command from the repository root. This collector is an offline investigation tool and does not change the application's presentation cadence or send gameplay inputs.

For successive user-triggered abilities, add `--listen` with a fresh output filename. The listener follows the observed equipped ability and logs changes in attributes and effect identities rather than every motion sample. It continues until explicitly stopped, keeps a sibling `.status.json` file with its process ID and current observation, and pauses if the verified target becomes unavailable. It never attaches to a replacement process automatically. The event log is capped at 64 MiB. At that limit, observation continues in the status file. `--ability` and `--phase` remain capture labels and do not determine which ability is considered active.

### Gameplay recorder

Python 3.11 or newer, Windows x64, and the repository's matching Roblox offsets are required. Use a task-owned directory under `work/` with `config.json` containing:

```json
{
  "pid": 1234,
  "creation_filetime": 1234567890,
  "identity_file": "work/verified_session/account_identity.json",
  "duration_seconds": 36000,
  "disk_floor_gib": 5,
  "max_gib": 20
}
```

The identity receipt must already contain the authorized `run_id` and SHA-256 of `run_id:UserId`. Do not silently select a process by executable name. The collector verifies process creation time, executable version, account hash, and the observed Blade Ball universe before recording. It stops when that Roblox process exits, and pauses world collection when the verified game is unavailable. It does not attach to replacement processes automatically.

```powershell
python -B tools/__bladeball_recorder.py --config work/your_session/config.json --probe
python -B tools/__bladeball_recorder.py --config work/your_session/config.json
```

For a hidden background launch, use `Start-Process -WindowStyle Hidden` and redirect stdout/stderr into the session directory. A new session directory must not already contain telemetry. `planned_end_utc` and `continued_from` support an explicitly linked continuation while retaining the original deadline.

## Files and stop

`manifest.json` records source hashes, target verification, timing origins, and limitations. `status.json` is atomically replaced every two seconds. `telemetry_*.jsonl.gz` rotates every five minutes or 64 MiB. Gzip members are closed and synced each second so earlier members survive an interrupted final write. The queue is bounded at 2,048 records. Queue drops and writer failures are explicit. Disk limits and the ten-hour deadline stop collection gracefully.

Create `stop.request` in the active segment directory to stop and drain the recorder. Do not kill Roblox to stop recording.

```powershell
'Stop requested' | Set-Content work/your_session/stop.request
```

Audit one segment with:

```powershell
python -B tools/__bladeball_recording_audit.py work/your_session --output work/your_session/audit.json
python -B tools/bladeball_recorder/__tests.py
```

The audit reader streams concatenated gzip members and reports incomplete tails. Its direction-change counters are trajectory observations, not a measure of intentional curve skill. Combine segment clocks from their manifests before comparing local input with an action recorded in another segment.
