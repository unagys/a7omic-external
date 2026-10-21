# Avatar visuals implementation status

## Current candidate

The active V2 panel has a Universal > Visuals > Avatar page. Headless is an
experimental, default-off setting at `universal.avatar_visuals.headless`.
Korblox and Avatar Changer are explicitly unavailable. Neither is represented
by an invisible leg or an overlay preview.

The Headless candidate writes the head's versioned `LocalTransparencyModifier`
to `1.0`. It does not change primitive size, collision flags, meshes, account
appearance, or target identity checks. A confirmed scalar write is not proof
that the native renderer consumes the change.

Head discovery runs on the existing roster worker with bounded retries and a
256-child limit. The supported candidate requires a local character directly
parented to Workspace, with a direct `Head` child of class Part or MeshPart.
Cached reads validate the player, character, parent, class descriptor, name
container, and primitive. Disabled Headless and other profiles do not request
head discovery.

Original visibility is retained for restore. Replaced or detached objects are
discarded. Game changes are preserved instead of being repeatedly overwritten.
Failed apply/restore transfers retain the original value, including recognized
partial byte transfers. Restore errors participate in the existing cleanup
error path. Avatar status is published through the canonical app snapshot.

## Verification on 2026-09-27

- V2 typecheck passed on the final checked workspace state.
- 37 targeted UI tests passed, covering controls, canonical status snapshots,
  settings patches, navigation, and existing visual pages.
- 13 Rust tests passed through `work/avatar_visuals/__check.py` and the generated
  mock-memory harness. The harness includes the current feature owner and
  source-derived scalar I/O, process traits, and SDK name/class reads. It uses
  fabricated memory and simplified error/DTO dependencies. It is not a complete
  native crate compilation or a Windows process integration test.
- Modified Rust files parsed successfully through rustfmt without rewriting
  unrelated source. The scoped Git whitespace check passed.
- Production frontend build, native Cargo validation, native appearance,
  respawn in an attached application, and the required 10-second cadence gate
  remain unverified. C: had 19.86 GiB free and D: had 12.41 GiB free at the last
  measurement, below the 30 GiB development floor. The observed official Roblox
  executable is excluded by the repository's existing target guard.

## Next acceptance gate

Build with adequate storage, then validate Headless in a permitted test target:
visible appearance, disable/restore, camera changes, respawn, profile switch,
detach, and native cadence metrics. Establish a renderer-consumed mesh refresh
path before enabling exact Korblox or avatar replacement. Face decals and
accessories have not been verified to disappear with this candidate.
