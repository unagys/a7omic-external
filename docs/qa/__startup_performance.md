# Startup performance review, 2026-10-01

The retained patch reduces unnecessary Blade Ball player discovery, motion sampling, camera reads, and GPU buffer acquisition waits. Native development checks passed. Full-refresh smoothness and production acceptance remain open.

## Retained changes and review

- `runtime/gameplay.rs` determines player demand from effective combat activity, Ability ESP, recording, menu visibility, player ESP, staff detection, ranked tracking, and player-dependent ball statistics. FPS and ping alone do not request players. Universal and Violence District keep their existing shared player pipeline.
- `runtime/presentation/update.rs` gates player requests and result polling without gating rendering or presentation. Enabling a consumer resumes asynchronous discovery and motion sampling.
- `runtime/session/player_cache/cache/workers.rs` rejects requests while inactive. Activation changes advance the mailbox epoch and discard pending work/results; an old in-flight completion cannot publish after pause or resume. `cache.rs` clears the shared roster, local identity/motion state, ranked names, and cursor target when sampling stops.
- `runtime/session/bladeball_adapter.rs` skips camera reads for non-projected metric frames. Player ESP, debug targeting, and the parry visualizer still read the current matrix and preserve read failures. Effective combat consumers still use the existing cursor-selection path.
- `runtime/session/engine/observations.rs` avoids fallback player-name traversal when ranked tracking is disabled.
- `platform/overlay/setup.rs` requests frame latency 2 only for Mailbox; Immediate and Fifo remain at 1. Mailbox retains latest-frame replacement while allowing CPU/GPU overlap. Display cadence, presentation workers, and display topology handling are unchanged. See the pinned [wgpu 25 configuration contract](https://github.com/gfx-rs/wgpu/blob/v25.0.2/wgpu-types/src/lib.rs) and [DX12 implementation](https://github.com/gfx-rs/wgpu/blob/v25.0.2/wgpu-hal/src/dx12/mod.rs).
- `games/violence_district/runtime.rs` explicitly rejects future input timestamps before duration conversion. Windows-native validation reproduced a future nanosecond timestamp being rounded to a zero duration; the existing regression now passes.

Review covered the active module maps, gameplay/presentation callers, projected-frame consumers, mailbox publication/reset locking, shared roster reset fencing, and profile changes. No additional defect was found in the retained patch. Authentication, foreground checks, input ownership guards, and release validation remain unchanged. These owners are shared production source; a release build has not been verified.

The experimental increase in the display-clock thread priority did not improve the capture consistently and was removed. `runtime/presentation/cadence.rs` matches its pre-task copy.

## Native validation

Mac source synchronized through `./dev`; commands ran on Windows using task-specific wrappers for the user-approved storage exception. Those wrappers serialized native work, required at least 12 GiB on C and 40 GiB on the development volume, and bounded execution to 15 minutes. Early wrappers requested an empty compiler-cache environment variable through PowerShell; an interim raw log later showed Kache attempting its corrupt database and falling back without cache. The latest wrappers set an explicit empty `RUSTC_WRAPPER` in the child process environment. The ordinary dispatcher and its storage policy were not modified.

| Check | Result |
| --- | --- |
| `cargo check --lib --locked --manifest-path apps/desktop/Cargo.toml` | Exit 0; 101 warnings |
| `cargo clippy --lib --locked --manifest-path apps/desktop/Cargo.toml` | Exit 0; complete raw diagnostics inspected; 140 warnings, none on the 13 retained owners |
| `cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml runtime::` | 178 passed, 6 ignored, 1,274 filtered out |
| `cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml platform::overlay::paint::tests` | 2 passed, 1,456 filtered out |
| Canonical code-style no-write check | All 13 retained Rust owners passed |
| `cargo check --release --lib --locked --manifest-path apps/desktop/Cargo.toml` | Blocked by release build configuration; required release/build identity, artifact binding hash, and server pin unavailable |

Five new focused regressions cover effective player demand, shared-pipeline retention, disabled worker retries and stale completions, camera-read elimination, and projected-frame failures/overflow. The full integration suite and frontend build were not run; frontend source was not changed. No release identity or pin was invented, and no security guard was bypassed.

## Focused startup captures

The three captures below used the same settings hash, menu closed, the Blade Ball profile, and a highest detected display refresh of 480 Hz. Only FPS/ping display was enabled; the capture did not activate gameplay features or send game input. The temporary selected profile was restored. The user initially requested code review only. A later active SOF capture is recorded separately below.

| Metric | Before | Player-demand patch | Retained Mailbox patch |
| --- | ---: | ---: | ---: |
| Capture duration, seconds | 15.229 | 15.228 | 15.254 |
| Focused samples / total | 55 / 58 | 58 / 58 | 58 / 58 |
| Last reported present FPS | 412.317 | 369.834 | 479.879 |
| Present p50 / p95, microseconds | 2,323 / 4,261 | 2,591 / 5,018 | 2,050 / 2,710 |
| Render p95, microseconds | 13 | 11 | 11 |
| Presentation-worker render p95, microseconds | 4,256 | 5,014 | 1,898 |
| GPU acquire p95, microseconds | 3,550 | 4,260 | 1,081 |
| Control p95, microseconds | 240 | 204 | 223 |
| Maintenance p95, microseconds | 55 | 23 | 25 |
| Dropped-frame delta | 482 | 761 | 29 |
| Process CPU, percent of one core | 78.789 | 49.246 | 62.580 |
| Roster / motion CPU, percent of one core | 17.338 / 9.336 | 0 / 0 | 0 / 0 |
| Player snapshot age | Unavailable | Unavailable | Unavailable |

FPS and percentiles are the final reported rolling telemetry, with 512 samples for timings; they are not percentiles aggregated across the entire capture. CPU and dropped-frame deltas cover the capture interval. The world-age field was zero with no world generation and cannot substitute for player snapshot age. The first capture lost focus briefly. Game scene and other application load were not controlled, so differences in Roblox FPS do not establish a causal improvement in game FPS.

The player workers were idle after gating. Increasing presentation throughput raised total CPU relative to the intermediate patch. The retained Mailbox capture reduced measured acquisition waits and dropped-frame count, but the 480 Hz cadence gate remains red: the 2,083.333 microsecond frame budget allows a present p95 of at most 2,291.667 microseconds, while the observed value was 2,710, and dropped frames increased by 29. No stable-FPS or completed spam-regression claim follows.

The rejected priority experiment reported 477.022 present FPS, present p50/p95 of 2,058/2,601 microseconds, and 45 additional dropped frames. It is excluded from the retained-patch results.

Raw capture, native command, cleanup, and owner-hash receipts are retained under `/tmp/a7omic-perf-01a0f53c` on Mac and the task-owned `work/perf_startup_20261001_01a0f53c` directory on Windows. Mac deep cleanup reclaimed a measured net 88.146 GiB and restored source synchronization; its separate report records the allowlists and storage boundaries.

## SOF focus-loss capture and input guard follow-up

The user reported that triggering SOF and focusing another application could freeze all of Roblox, including for roughly 30 seconds after returning. The controlled pre-guard capture ran for 45.243 seconds with SOF configured at 500 KPS, the Blade Ball profile active, and the menu initially closed. It retained one app session and an unchanged settings hash with no concurrent compiler. Of 142 performance samples, 123 were focused. The trace recorded 10,069 events with no trace drops; 1,620 combat samples observed active SOF, and counters from 0 through 20 were observed. The temporary trace setting was restored.

Roblox FPS fell to approximately 36-50 and then zero during an observed SOF charge, including while Roblox was focused. Spam stopped on focus loss, and accepted keyboard down/up counts were balanced. This recording establishes a severe SOF performance regression; it does not establish a held-key cause or reproduce the reported 30-second freeze after returning.

| Pre-guard capture metric | Observed result |
| --- | ---: |
| Highest detected refresh | 480 Hz |
| Final focused present FPS | 478.089 |
| Final focused present p50 / p95 | 2,081 / 2,479 microseconds |
| Final focused render p95 | 7 microseconds |
| Final focused control / maintenance p95 | 482 / 25 microseconds |
| Maximum reported focused control p95 | 6,452 microseconds |
| Dropped-frame delta over the entire capture | 82 |
| Player snapshot age | Unavailable |

These are reported rolling telemetry, not percentiles aggregated across the entire recording. The full-refresh cadence gate remains red. During one slow SOF period, ball reads and dispatch revalidation consumed several milliseconds; there is no verified causal fix for that slowdown in this follow-up.

The user then requested an input service guard. The existing shared Blade Ball `ball/input.rs` worker now forwards a latched cancellation guard to `auto_parry/input_platform.rs`, checks it around dispatch, and schedules release on cancellation without waiting for another control tick. A revoked job cannot become valid when focus quickly returns. Repeated idle cancellation consumes the remembered release request once. The native sink checks the guard before authorized insertion and releases its actual owned controls on cancellation or dispatch failure. Release remains available after focus or authentication is revoked. Guard callbacks stay outside the authorization lock because they may read application state. Existing native release ownership, failed-release retry, and shutdown cleanup remain in use.

Native verification of the guard patch:

- Locked library check: exit 0, 101 warnings.
- Locked library Clippy: exit 0, 140 warnings.
- Canonical no-write style check and cross-machine hashes: all four edited Rust owners passed.
- Input-filtered unit suite: 176 passed, 3 failed, 3 ignored, 1,289 filtered out. All 15 tests in the two edited test owners passed, including five new regressions for mid-dispatch focus loss, sticky cancellation, immediate cancel cleanup, release without authentication, and releasing a newly acquired hold.
- The three failing CPS/preparry assertions are `cps_spam_tracks_its_first_input_until_the_physical_response`, `preparry_after_departure_owns_a_new_generation_even_when_input_is_busy`, and `preparry_owns_a_due_cps_slot_without_a_second_input_on_the_same_update`. They replace the service with `FakeInput` through `InputDispatcher::with_sink`, bypassing the modified worker and native sink. No assertion or engine behavior was changed to hide them. This was the last broader input-suite result; it has not been rerun after subsequent concurrent source changes.
- The automatic Windows watcher loaded a binary newer than both edited production owners. The post-guard capture below showed that releasing held controls alone did not fix the freeze.

During automatic rebuilds, system-drive space again fell below 10 GiB. Scoped inactive `fatomic_lib` compiler-cache cleanup reclaimed a measured net 15.169 GiB, leaving 22.538 GiB immediately after cleanup. One corrupt cache entry was skipped by the cache owner's purge command. Active targets, source, application sessions, other cache owners, and the shared cache database/daemon were preserved. Validation continued under the existing task-specific storage exception. Production build configuration remains unavailable.

## Render-stall input gate

The first input-guard retest ran for 45.091 seconds: 120 samples, 116 focused, 11,671 trace events, no trace drops, one app session, unchanged settings, and no concurrent compiler. The trace setting was restored and the task-owned logger removed. SOF was actually active, with counters through 35. Later in the recording, Roblox FPS stayed zero for roughly the final 13 seconds, counter 5 stopped progressing, and the service continued sending approximately 400-500 keyboard pulses per second. Mouse presses/releases in the Blade Ball native sink were zero in both recordings. The user confirmed the freeze and clarified that moving the mouse could appear to activate a button accidentally; no particular UI button has been identified.

The final rolling overlay telemetry was 479.947 present FPS at 480 Hz, present p50/p95 2,078/2,318 microseconds, render p95 6 microseconds, control p95 6,161 microseconds, and maintenance p95 3,020 microseconds. Dropped frames increased by 69. This remained a red cadence gate and a failed freeze retest.

Source inspection traced Roblox FPS to the existing render-engine frame counter and its 400 ms measurement window. A measured zero means no rendered frames; unavailable measurements remain `None`. Combat latency calculations deliberately substitute 60 FPS when that measurement cannot supply a useful frame budget. This fallback previously left input enabled during a verified render stall.

`runtime/gameplay.rs` now rejects combat input and spam deadlines when the actual measurement is zero or invalid, with trace reason `target_not_rendering`. It uses the existing sample and cancellation/release path. Missing telemetry preserves existing behavior, positive low FPS remains eligible, and a later positive measurement allows input again. Rendering, presentation cadence, and measurement cadence are unchanged. The gate limits input during a verified stall; it is not evidence that the underlying mouse-related trigger has been fixed.

- Locked native library check: exit 0, 101 warnings.
- Locked native library Clippy: exit 0, 140 warnings.
- Runtime unit suite: 180 passed, 6 ignored, 1,287 filtered out.
- Canonical no-write style check: both additional Rust owners passed.
- The Windows watcher loaded a binary newer than the render-stall gate. The post-gate capture completed, but did not observe active SOF or the render-stall phase; its limits are recorded below.

The seven edited guard owners and all capture stages have separate hashes, before copies, command receipts, and trace files under the task's local evidence directories. No commit, push, release configuration change, or frame cap was performed.

## Hover and pointer ownership audit

After the user reported that mouse hover still froze Roblox, the user requested a deeper investigation without further manual retests. Review continued using the existing captures and active source; no new gameplay input was generated for that investigation.

Two concrete source defects were found and changed:

- `app/windows/visibility.rs` called the global `ClipCursor(NULL)` cleanup when hover made an A7OMIC hit region interactive. This could remove cursor confinement owned by foreground Roblox without an explicit menu-open action. Hover now changes hit testing only. The existing explicit shell-open cursor release remains. Microsoft documents cursor confinement as a [shared Windows resource](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-clipcursor).
- `runtime/run/worker.rs` derives menu focus from the foreground application, while the V2 panel can appear without activation. In `runtime/gameplay.rs`, the queued input guard checked `menu_open` only in Assist mode. Other combat modes could therefore continue dispatching while the no-activate panel was open. Combat now checks menu visibility before scheduling input and again inside the dispatch guard for every combat mode. Trace reason `menu_open` distinguishes visibility from focus. A focused regression covers closing and reopening the gate with both available and missing FPS telemetry.

The mouse-hook audit followed the active Universal module map. Its callback passes mouse motion through, ignores injected events, and uses bounded nonblocking button publication; it contains no hover click injection or deliberate blocking wait. The frontend hit-region collector also rejects frames inside `aria-hidden=true` containers, including the closed shell. These observations do not rule out external hooks or a renderer/input interaction inside Roblox.

In the recorded render-stall interval, Windows `Process.Responding` remained true while the measured Roblox frame counter stopped. The Blade Ball native sink recorded no mouse presses/releases in the two SOF recordings. Those counters cover that sink, not all possible input producers. Balanced down/up counts and successful `SendInput` return values establish insertion into the Windows input stream; they do not establish consumption by Roblox. See the [native SendInput contract](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput).

### Latest capture limits

The capture after the render-stall gate ran for 39.826 seconds and ended at its 96 MiB trace bound. All 134 performance samples were focused, one app session and unchanged settings were retained, no compiler was active, 12,091 trace events were written with zero trace drops, and tracing was restored off. However, none of its 11,829 combat samples observed active SOF, every input gate was `allowed`, and sampled Roblox FPS stayed positive (minimum 233.358). The user reported continued freezing, but this recording did not observe the failing phase. It cannot validate the render-stall gate or establish that the later hover/menu changes fix the freeze.

The sampled screen cursor coordinate stayed constant and no sampled physical mouse button was down. Screen-position polling cannot exclude relative mouse motion or clicks between samples. The final native sink snapshot contained 66 keyboard downs, 65 ups, and one owned timed keyboard hold; it is not evidence of a permanently stuck key. No native mouse events were recorded.

Final rolling native telemetry was 480.527 present FPS at 480 Hz, present p50/p95 2,077/2,504 microseconds, render p95 7, control p95 587, maintenance p95 25, and 23 additional dropped frames. Player snapshot age was unavailable. The cadence gate remains red and this is not a comparable SOF before/after benchmark.

### Verification and remaining boundary

Latest native verification after the hover/menu changes:

| Check | Result |
| --- | --- |
| Locked library check | Exit 0; 101 warnings |
| Locked library Clippy | Exit 0; 140 warnings; complete RTK rule list retained, full expanded diagnostics not generated for this run |
| Runtime unit suite | 181 passed, 6 ignored, 1,290 filtered out |
| Native window unit suite | 22 passed, 1,455 filtered out |
| Canonical no-write style check | All three latest edited owners passed; hashes of the other four guard owners remain unchanged from their passing checks |
| Mac/Windows source comparison | All seven guard-owner SHA-256 hashes match |
| Existing Windows development app | One instance; its executable and process start are newer than all four guard production owners |
| Cleanup of capture instrumentation | No retained task-owned SOF logger tasks; runtime tracing off; no active compiler |

An interim window-test attempt hit private-access error E0624 in an independently edited Cursor Clash test. Concurrent source work resolved that compilation error before the successful suites above; this task did not edit that test or widen production visibility. The broader input suite's earlier three failures have not been rerun, so its current result remains unavailable. Production validation remains blocked by unavailable release identity, artifact binding hash, and server pin.

The final read-only verification recorded 14.150 GiB free on C and 165.894 GiB on D. Native work used the existing task-specific storage exception. These results validate compilation and the listed unit boundaries, not the reported hover-triggered game behavior.

The hover-related cursor interference and menu-visibility guard hole are source-confirmed. The cause of the entire Roblox render stall has not been confirmed: no Roblox render-thread stack, wait chain, or GPU-failure evidence from the actual hover-triggered freeze is available. No further manual test was requested. The frame cap, configured spam rate, authentication requirements, and release configuration were not weakened.

## Global mouse-hook lifecycle follow-up

The next investigation found an additional concrete defect in `games/universal/engine/mouse_hook.rs`. Reading events, draining errors, or disarming called the singleton initializer, which installed `WH_MOUSE_LL` even when Universal input was inactive. Blade Ball's profile cleanup reached those calls. The prior live process had a thread named `universal-mouse-hook` despite selecting Blade Ball.

An isolated cold-process regression failed against the original owner with `inactive cleanup installed the global mouse hook`. Inactive calls now leave the singleton cold. An actual arm request for a valid target starts the existing worker; that worker installs or removes its owned hook according to the latest activation generation. Wake messages are coalesced, installation failures are retained per generation, and the control path does not wait for the worker. The worker creates its queue before publishing its thread ID, handles negative `GetMessageW` results, and retains callback state for the process lifetime. See Microsoft's [low-level mouse callback](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc), [thread-message queue](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-postthreadmessagew), and [hook removal](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-unhookwindowshookex) contracts.

Two focused regressions under `tests/unit/games/universal/engine/mouse_hook_tests.rs` cover inactive cleanup/read calls without initialization, real native install/remove/reinstall, and 100 rapid activation changes ending disabled. The native worker test uses a null target to prevent interception. No gameplay input is generated by those tests.

| Latest native command | Result |
| --- | --- |
| `cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml games::universal::` | 144 passed, 2 ignored, 1,333 filtered out |
| `cargo check --lib --locked --manifest-path apps/desktop/Cargo.toml` | Exit 0; 101 warnings |
| `cargo clippy --lib --locked --manifest-path apps/desktop/Cargo.toml` | Exit 0; 140 warnings; expanded diagnostics inspected, none on the hook owner |
| `cargo build --bin fatomic --no-default-features --locked --manifest-path apps/desktop/Cargo.toml` | Exit 0; 101 warnings |
| Canonical code-style check | Both hook owners passed; formatter pilot and two-pass idempotence passed |
| Mac/Windows source comparison | All nine guard/hook owner SHA-256 hashes match; the previous seven owners did not change in this follow-up |

The existing development task was launched through `./dev run` after its prior app and Vite instances had ended. The resulting development app was newer than all five guard/hook production owners and attached to the same verified Roblox process. No `universal-mouse-hook` thread was found in its four subsequent Blade Ball probes. This establishes the inactive-hook correction; it does not establish the cause of the reported render stall.

### Agent-run hover captures

No manual retest was requested. Four bounded, task-owned interactive probes moved the pointer over the game client. They temporarily closed the A7OMIC menu and enabled tracing, stopped active movement on focus/ownership changes or physical mouse input, and restored their owned trace state. A game-client-only HUD screenshot confirmed that the sampled ability label displayed `7`; the reader deliberately parses the label text rather than assuming that its instance name `Q` is the binding.

| Metric | Hover only | Immediate key pair | HUD ability click | Held scan-code key |
| --- | ---: | ---: | ---: | ---: |
| Sample window, seconds | 35.246 | 42.242 | 44.979 | 44.724 |
| Performance samples | 88 | 108 | 115 | 117 |
| Focused samples | 88 | 108 | 103 | 104 |
| Pointer sweep moves | 88 | 108 | 98 | 53 |
| Minimum sampled Roblox FPS | 231.241 | 216.002 | 94.343 | 84.512 |
| Sampled zero-FPS values | 0 | 0 | 0 | 0 |
| Final rolling present FPS at 480 Hz | 480.053 | 476.242 | 255.495 | 478.167 |
| Present p50 / p95, microseconds | 2,074 / 2,475 | 2,059 / 2,898 | 2,433 / 8,589 | 2,062 / 2,615 |
| Render p95, microseconds | 7 | 8 | 11 | 10 |
| Control p95, microseconds | 596 | 616 | 517 | 4,973 |
| Maintenance p95, microseconds | 399 | 31 | 39 | 42 |
| Dropped-frame delta | 51 | 246 | 1,545 | 484 |

The first two probes ended at the 96 MiB trace bound. The first probe sent no ability input because its harness initially interpreted the ready flag as a remaining duration; source review corrected that mistake before the subsequent probes. The second inserted a single virtual-key down/up pair for key 55. The third inserted one guarded 30 ms click on the visibly verified ability button. The fourth inserted one separate scan-code down/up pair with a 50 ms hold and owned release in `finally`. Successful insertion is not proof of game consumption. The latter two probes stopped pointer movement when focus/menu ownership changed, continued passive observation to the time bound, and preserved the changed menu state. Settings revision remained unchanged.

The hover-only, immediate-pair, and click probes recorded no active SOF. The held-key trace recorded 112 combat events with the SOF active flag spanning 253 ms and one triggered event, but no non-null charge counter. It did not capture the sustained counter progression or render stall seen in the earlier failing recordings. None of these windows is a comparable reproduction of the original freeze. Player snapshot age was unavailable in all four windows. Each window failed the full-refresh cadence gate; the higher FPS in an individual sample cannot establish smoothness or a causal improvement.

The probes recorded a baseline native wait chain for the Roblox GUI thread and were prepared to collect named render/scheduler and busy-thread chains on a measured render stall. No stall occurred, so no failure-time chain was collected. A one-node running baseline cannot rule out waits on unsupported synchronization primitives. A scoped GPU/system-event inspection and targeted current player-log scan found no matching failure evidence in the inspected records; neither substitutes for a failure-time stack or GPU trace. No debugger or dump utility was installed.

Capture scripts, command receipts, the cold-test failure, HUD pixels, source before copies, and per-stage traces remain in the task evidence directories. Temporary capture tasks were removed, tracing returned off, and the development app remains running. Final native verification recorded 18.378 GiB on C and 166.780 GiB on D; native work continued under the existing task-specific exception. The broad input suite's earlier three failures were not rerun, and production validation remains blocked by the missing release identity, artifact binding hash, and server pin. The reported hover/SOF freeze remains unresolved.


## Pointer gate and sustained SOF capture

The shared native input boundary now checks that the foreground window, pointer root window, and client coordinates belong to the same target. Title-bar and exclusive right/bottom edge coordinates are rejected. Native lookup failures close the gate. Mouse output, keyboard pulses, combat scheduling, and deferred combat dispatch reuse that check. Deferred dispatch still checks settings revision, menu visibility, verified process identity, profile, and session state. The check is read-only; it does not activate a window or change cursor confinement. It cannot distinguish Roblox-drawn buttons from the rest of the game client.

Two focused regressions cover a foreign pointer window despite a matching foreground window and the game-client boundary. The native commands after this batch returned:

| Check | Result |
| --- | --- |
| Locked shared input unit suite | 26 passed; 1,455 filtered out |
| Locked runtime unit suite | 181 passed; 6 ignored; 1,294 filtered out |
| `./dev check` | Exit 0; 101 warnings |
| Locked library Clippy | Exit 0; 140 warnings; all nine complete diagnostic blocks touching the reviewed owners were inspected and refer to retained code |
| Locked debug application build | Exit 0; 101 warnings |
| Canonical no-write check and two-pass formatter preview | All six reviewed owners passed |
| Mac/Windows source comparison | All 14 combined guard, hook, and pointer-owner hashes matched |

The existing machine-local interactive launcher also had a log-sharing failure: its append writer conflicted with the monitor's read sharing mode and ended the development session during reload. The task-local writer now keeps an append stream open with read/write sharing, flushes each line, and disposes it on completion. The monitor uses compatible sharing and detaches after one healthy application startup. Original/new launcher bytes and hashes were retained outside source. `./dev run` acknowledged one new application, with a binary newer than all six guard production owners. Startup acknowledgement does not establish the entire application lifecycle.

An isolated native benchmark compiled the exact production cursor owner with the existing Windows bindings and pinned toolchain. In the interactive desktop, 10,000 of 10,000 checks passed in 79 ms; p50/p95/p99 were 4.1/14.0/114.9 microseconds, with a 1,329.6 microsecond maximum. It generated no game input or pointer motion. This measures a focused game-client case, not every foreign window or a frozen GUI. A separate read-only desktop probe found active-window tracking and tracking z-order disabled.

The next agent-operated hover recording finally observed sustained SOF: 1,610 active combat events spanning 5.379 seconds and a charge counter progressing from 0 to 35. It inserted one guarded ability scan-code down/up pair with a 50 ms hold, performed 40 pointer sweeps, and yielded pointer ownership when focus/menu/session or independently moved cursor conditions changed. It never forced foreground. No manual retest was requested.

| Metric | After pointer gate |
| --- | ---: |
| Observation span / performance samples | 44.838 seconds / 115 |
| Focused samples | 100 |
| Minimum sampled Roblox FPS / zero-FPS samples | 84.536 / 0 |
| Final rolling present FPS / detected display | 480.056 / 480 Hz |
| Present p50 / p95 | 2,063 / 2,527 microseconds |
| Render / control / maintenance p95 | 10 / 254 / 30 microseconds |
| Dropped-frame delta | 379 |
| Final sampled GPU / Roblox CPU | 76% / 8.239% |

The 30-second render stall did not occur in this window. This is useful sustained-SOF evidence, but does not establish that every reported hover/focus condition is fixed. The cadence gate remains red. Player snapshot age remains unavailable; world generation zero does not establish fresh data. No `pointer_outside_target` gate occurred, so the foreign-window case was not exercised live. The GUI wait chain was one running node without a cycle at baseline; no failure-time chain was collected. The inactive Universal hook thread remained absent.

Trace state was restored off, the temporary probe task was removed, settings revision stayed zero, and later menu state was preserved. Captures, raw logs, exact source before copies, launcher copies, and benchmark evidence remain task-local. At a later read-only checkpoint, C had 13.896 GiB and D 166.694 GiB free. Native validation used the previously authorized task exception with bounded storage monitoring. The broader input suite's earlier three failures remain unverified; production validation still lacks release identity, artifact binding hash, and server pin.

Further read-only inspection confirmed that FPS and ping indicators are enabled in the current session. Therefore its 480 Hz overlay is not an empty-frame case. One GPU engine snapshot attributed 64% utilization to Roblox and 4% to A7OMIC on the same 3D engine; that single sample is not an integrated GPU benchmark. In the retained sustained-SOF trace, allowed combat updates had p95 719 microseconds, while menu-open updates had p95 5,394 microseconds. The latter includes ball and cooldown reads and different game states, so it does not isolate menu visibility as the cause. A bounded menu-visibility comparison follows without probe-generated game input.


### Menu comparison, clock hypothesis, and isolated failures

A probe-generated-input-free open/closed/open menu comparison completed three approximately 15-second stages, with 30 samples each, an unchanged verified target/profile/settings revision, and no forced foreground. The two enabled FPS/ping indicators remained visible. Median sampled game FPS after each stage's first five seconds was 393.503 / 395.871 / 398.368. The corresponding median A7OMIC CPU was 1.390% / 3.101% / 1.508%; combat input eligibility also changes with menu visibility. These observations do not support blaming menu visibility alone for the prior slowdown. No sampled zero FPS occurred. All three cadence windows remained red: final present p95 was 2,515 / 2,505 / 2,529 microseconds, and dropped-frame deltas were 156 / 27 / 11. Snapshot age remained unavailable. The original menu state was retained and the probe task was removed.

Source inspection and native readback found the dedicated `fatomic-vblank` worker at normal thread priority while the presentation worker requests highest priority. Two bounded normal/highest/normal diagnostic comparisons were attempted. The first stopped after an 18.023-second normal-priority window because focus/menu/session state changed; the second completed 19.562 seconds at normal and only 2.573 seconds at highest before the same ownership guard stopped it. Both restored the original thread priority, closed the owned handle, removed the task, and sent no game input. The highest-priority window is below the ten-second acceptance requirement and cannot justify a scheduler patch. No production scheduling change was made. Microsoft's [thread priority API](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setthreadpriority) distinguishes thread priority from process priority and requires checking native call success.

The three earlier spam failures were rerun individually against the existing native library-test executable, without recompilation. A preflight found no Rust source under the desktop source/tests or shared crates newer than that executable. Each exact fake-sink test still returned 101:

| Test | Observed / expected |
| --- | --- |
| `cps_spam_tracks_its_first_input_until_the_physical_response` | `idle` / `input_unconfirmed` |
| `preparry_after_departure_owns_a_new_generation_even_when_input_is_busy` | Generation 94 / 95 |
| `preparry_owns_a_due_cps_slot_without_a_second_input_on_the_same_update` | `cursor_spacing_hold` / `cursor_preparry` |

Complete stdout/stderr was retained. No assertions were weakened or fixtures changed. These failures prevent claiming that the broad input boundary passes; their causal relation to the live hover stall is unknown. Native input and runtime suites listed above remain separate evidence. The freeze cause, strict native cadence acceptance, and production configuration remain unresolved. The final isolated-test preflight measured 13.686 GiB free on C.
