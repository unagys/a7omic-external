# Development Storage Management

## Scope

This policy applies during development, builds, dependency installation, testing, and local runtime validation. Despite the filename, it manages disk storage rather than RAM or agent conversation memory. Do not trim process working sets or modify agent memories as a storage remedy.

The user authorizes proactive cleanup of verified disposable, inactive caches and generated temporary output under this policy, including outside this repository when storage is critical. Comprehensive cleanup means inspecting the PC broadly and removing eligible waste, not deleting everything large. Explicit session restrictions take precedence.

## Preflight and thresholds

1. Resolve the actual repository root, inspect the branch and working-tree state, and preserve existing edits and untracked files.
2. Measure free and total bytes on the Windows system volume and all volumes used by the checkout, effective Cargo target, package caches, temporary files, and planned output. Resolve environment variables and tool configuration instead of assuming drive letters or hardcoding project paths.
3. Inspect active development process ownership before starting another build or considering cleanup. Include Cargo, rustc, Rust Analyzer, proc-macro servers, Tauri, Bun, Node, and other agents using the same directories.
4. Estimate additional disk demand from comparable builds or measured artifact sizes. Account for temporary compiler/linker output and concurrent work. If the estimate is unknown, use a bounded check first and monitor growth rather than treating the minimum floor as sufficient.

Use the most restrictive state among the system and development volumes:

| State | Condition | Required action |
| --- | --- | --- |
| Ready | At least 30 GiB free on each relevant volume, with estimated additional demand leaving that floor intact | Proceed with the scoped operation and monitor growth. |
| Constrained | Below 30 GiB free, or insufficient headroom for the planned operation | Defer new disk-heavy work, inspect the largest relevant consumers, and clean eligible inactive artifacts. |
| Critical | Below 10 GiB free, or an actual disk-full error such as `ENOSPC` or Windows error 112 | Immediately enter PC-wide recovery. Do not repeatedly retry builds. |

These are project operating limits, not Windows requirements. A critical unrelated local volume also triggers recovery for that volume. Recheck after heavy operations, between cleanup batches, and before resuming work. Never bypass a launcher storage guard or silently lower these thresholds.

## Prevent development growth

* Reuse the existing configured target and task-owned development session. Do not create duplicate checkouts, per-command targets, or extra dev servers for convenience.
* Resolve the effective Cargo target from environment and configuration. Do not redirect a shared target, change global cache paths, or move user data merely to bypass a space check.
* Serialize builds that write to the same target. Check other agents and background Rust Analyzer work before launching or cleaning.
* Prefer scoped checks relevant to the edit. Do not run native or frontend builds for documentation-only edits.
* Keep temporary task files in `work/` or one task-scoped OS temporary directory. Retain required evidence and user-facing artifacts.
* Investigate repeated artifact growth, duplicate inactive targets, stale compiler temporary files, and oversized logs. Make build-profile or retention changes only within the implementation task's scope and verify their effect.
* Do not repeatedly clean and rebuild the same active target. Reclaiming its cache can increase the next build's peak storage demand.

## Mandatory PC-wide recovery

When storage is critical, do not stop at reporting that the disk is full. Perform the following workflow within the standing authorization:

1. Defer new heavy writes. Gracefully stop only task-owned writers when needed and after verifying ownership. Do not terminate another agent's build, the user's apps, shared services, or Codex.
2. Inventory all accessible local fixed volumes, free space, and large consumers. Prioritize the constrained volumes. Use bounded read-only scans, skip inaccessible paths, and do not follow junctions, symlinks, or mounted volumes during recursion. Report scan gaps instead of claiming complete coverage.
3. Inspect development targets across known projects and worktrees, application cache locations, stale compiler temporary directories, and other temporary output. Large personal or system folders may be measured but are not cleanup candidates by default.
4. Create a concrete allowlist before deletion. Record each resolved path, measured size, owning application/project, why it is regenerable, evidence that it is inactive, and the intended cleanup operation. Keep this small record in the task workspace or tool output if writing a file is impractical.
5. Clean eligible candidates in measured batches, starting with the largest low-risk candidates on the constrained volumes. No additional permission is needed for candidates satisfying every requirement below. Do not broaden deletion scope because one candidate is locked or inaccessible.
6. Remeasure free space after each batch. Continue inspecting eligible locations until the floor and planned-operation headroom are restored or no authorized candidates remain. Finish by reporting coverage across the inventoried volumes, including skipped locations.
7. If further recovery needs protected data deletion or another excluded action, present the exact path/category, expected benefit, and consequence for approval. Continue useful lightweight work while waiting. Do not treat elapsed time as permission.

## Eligible cleanup and required checks

All candidates must be positively identified as disposable and reproducible. A name such as `temp`, `cache`, or `target`, a file's age, or an ignored Git status alone is insufficient.

* **Build output:** inactive generated artifacts with a verified manifest/configuration and resolved output directory. Confirm no active app, compiler, analyzer, or other agent uses them. Prefer the owning tool's scoped cleanup command, previewing its target first when supported. For Cargo, use the verified manifest and effective target, never an unexamined root-level clean.
* **Temporary output:** abandoned task or compiler scratch files whose provenance and inactivity are known. For shared temporary directories, require at least 48 hours without modification as an additional filter. Delete exact allowlisted entries, never the entire temporary root.
* **Application/package caches:** documented regenerable cache entries with no active owner and no required offline-only content. Use a supported cleanup operation when its scope is known. Exclude profiles, credentials, databases, installed dependencies, and session state.

Immediately before every deletion, resolve the absolute target again and verify that it is strictly inside the intended allowlisted directory, never a drive root, home directory, repository root, or cache root containing mixed data. Use path-component-aware containment checks. Reject reparse points in the target, its ancestors, and recursive entries, and recheck ownership. If scope or ownership is uncertain, skip the candidate.

Inspect Git tracked, staged, modified, and untracked content in project candidates. Never delete tracked files or infer that untracked files are junk. Do not use broad `git clean`, `git reset`, or `git restore` as storage tools.

On Windows, keep deletion within one shell and use literal paths. Do not generate deletion strings for another shell, use blanket recursive wildcards, force through access errors, or change permissions to remove locked files. Record partial failures and continue with independent eligible candidates.

## Protected data and actions requiring separate authorization

* Personal documents, Desktop/Downloads contents, photos, videos, recordings, Medal clips, game saves, archives, backups, and Recycle Bin contents.
* Repository source, `.git`, dirty or untracked work, entire worktrees, release artifacts, exports, captures, and retained investigation evidence.
* Codex installation, sessions, settings, credentials, memories, worktrees, and active temporary data. Preserve browser profiles, authentication state, application databases, and other user data as well.
* Installed apps and games, dependency installations, Rust toolchains, and caches containing unique or unavailable dependencies/assets.
* Windows system directories and component stores, restore points, pagefile, hibernation files, Defender data, and Windows Update state. Do not disable hibernation, protection, or services to reclaim space under this policy.
* WSL/Docker virtual disks, volumes, images, and databases. Do not run global prune or reset commands.
* Network, cloud-synced, and removable storage. Local cleanup authorization does not authorize remote deletion or deletion propagated through sync.

Do not restart shared services or stop unrelated processes to make a candidate deletable. If a protected action has already been explicitly authorized in the session, respect its exact scope without asking again.

## Verification and handoff

* Compare before/after free bytes for each affected volume and report the net change in GiB. Folder estimates are not verified reclaimed space, and concurrent writers can change the net result.
* Report what was removed, what was skipped and why, scan gaps, and whether the development floor and required headroom are restored.
* Verify that source changes and user files remain intact. Do not attribute another agent's concurrent edits to cleanup.
* Resume the original task only when its storage needs fit. Re-run an operation that failed from disk exhaustion once recovery is verified, and report any remaining failure honestly.
* Mention retained temporary records or artifacts when relevant. Never describe a documentation update, configured threshold, or successful cleanup command as proof of live storage recovery.
