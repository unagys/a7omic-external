# Mac and Windows development

Read [the project handoff](../../.agent/STATUS.md) before coding. Mac is the primary editor; Windows owns native compilation, tests, and desktop execution. The existing Windows dirty worktree is preserved.

## Daily commands

From the Mac checkout, with both machines awake on the LAN:

```sh
./dev sync
./dev check
./dev build
./dev test
./dev run
```

The launcher uses Python 3 and OpenSSH without additional Python packages. It scans both Syncthing folders, waits for two consecutive idle/complete snapshots, then invokes the Windows dispatcher. Compiler output streams to the Mac terminal and the native exit code returns unchanged. Sync errors, offline devices, or a timeout prevent the native command from starting. Finish saving files before running a command; do not edit the same owner on both machines during a build.

| Action | Windows command |
| --- | --- |
| `check` | `cargo check --lib --locked --manifest-path apps/desktop/Cargo.toml` |
| `build` | `cargo build --locked --manifest-path apps/desktop/Cargo.toml` |
| `test` | `cargo test --locked --manifest-path apps/desktop/Cargo.toml` |
| `run` | Existing `bun.cmd run app:dev`, through the logged-in Windows desktop session |

`build` is a native debug build. Packaged release/signing is a separate workflow. Tests may reproduce existing source failures; a working remote transport does not imply a green test suite. An existing desktop app is preserved: `run` reports it and returns 3 rather than starting a duplicate. Windows locks its executable while running, so close the app normally before a standalone `build` or full `test`; obtain the current session owner's approval before restarting their app. A new `run` requires the user to remain logged in to Windows and streams the interactive task log. Ctrl-C disconnects the caller; it does not guarantee that the desktop task stopped.

## Local configuration

Mac reads `~/.config/fatomic/dev.json` (override with `FATOMIC_DEV_CONFIG`). Keep it private and outside the repository. Its keys are:

```json
{
  "ssh_host": "<local SSH config alias>",
  "windows_dispatcher": "<absolute Windows-local dispatch.ps1 path>",
  "syncthing_config": "<absolute Mac Syncthing config.xml path>",
  "syncthing_url": "http://127.0.0.1:8384",
  "windows_device": "<paired device ID>",
  "folder_id": "fatomic-source",
  "sync_timeout_seconds": 180
}
```

The SSH alias keeps hostname, username, key path, and verified host-key settings in `~/.ssh/config`. Syncthing API keys are read from local XML; they are never passed in command arguments or committed. Windows keeps its dispatcher, command/tool paths, run task, logs, storage guard, and API configuration outside the synced source tree. Native commands reuse the Windows target and serialize through a local lock. Follow [the storage policy](../../MEMORY_MANAGEMENT.md) before heavy work.

## Sync and Git boundaries

Both devices use **Send & Receive**, source folder `fatomic-source`, filesystem watching, and periodic scans. Initial provisioning used Windows Send Only and Mac Receive Only; source completion and handoff documentation were verified before switching modes. Mac Syncthing starts at login through Homebrew; Windows starts at user logon. SSH remains an automatic Windows service. GUI/API listeners remain loopback-only; source transfer uses LAN TCP with public discovery, relays, and NAT traversal disabled.

Each root has a local `.stignore`; install identical policy on both devices because Syncthing does not transfer that file. The shared [policy template](source_sync.stignore) contains no machine settings. It excludes `.git` at every depth, dependencies, Cargo targets, `dist`, generated `build` directories, known caches/exports, and secrets. `apps/desktop/build` is explicitly included because it is Rust build-script source. Private test directories `apps/desktop/tests/unit/games/universal/engine/target` and `apps/desktop/tests/unit/games/bladeball/target` are explicitly included before the generic `target` rule. Preserve these exceptions when reseeding local policy. Source directories named `cache`, lockfiles, offsets, bundled resources, and `.env.example` remain synchronized. `.env` and `.env.local` remain Windows-local.

Git metadata, branches, staging, commits, and Git operations are independent. Mac history was bootstrapped once from a Windows Git bundle using fetch/read-tree without checkout or overwriting source. The Mac task branch starts at the same original HEAD; archived refs remain available in the local bootstrap namespace. Original Windows Git metadata and dirty work remain untouched. Use Mac as the primary commit owner. A branch checkout changes source files and therefore propagates through Syncthing: coordinate branch changes and avoid simultaneous Git operations that rewrite either source tree.

The existing repository tracks some excluded output/capture/cache files. On Mac only, absent excluded tracked paths use `skip-worktree` in its local index to prevent accidental deletion staging. The exact local list is retained with the bootstrap records; the Windows files remain present. This does not hide original source deletions. Revisit that list if output tracking changes; do not disable it blindly and stage all missing paths.

## Recovery and evidence

If source fails to converge, inspect the loopback Syncthing GUI, folder errors, conflicts, and LAN connectivity. Preserve conflict copies and compare them before resolving. Check both local ignore files after policy changes. Never use Receive Only revert or Send Only override on an established dirty peer.

Operational snapshots, the initial Windows dirty inventory, and the one-time Git bundle remain outside the repository on each machine. [STATUS.md](../../.agent/STATUS.md) records project knowledge and dated validation; operational identities and secrets stay local. Sync is replication, not a backup: preserve independent Git history and intentional archives before deleting source.
