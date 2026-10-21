# Matcha LuaVM compatibility

Status: the complete public GitBook surface is registered and covered by source tests. This is not a claim that every third-party script works in every live game.

## Contract source

`docs/assets/__matcha_luavm_contract.json` records all 32 pages from the public Matcha GitBook index at commit `e154ad3de61dc206a1757586c2ec942fbec74688` of `xtvoo/matcha-docs`. The contract includes every documented console, global, input, memory, filesystem, and miscellaneous function, the documented standard libraries, 16 Roblox-like classes, three data types, six memory types, and every Drawing constructor, type, property, font, and removal method.

`matcha_gitbook_contract_is_registered_end_to_end` fails if a documented global, class, member, data type, memory type, library, or Drawing token has no runtime registration. A7OMIC also supplies extensions used by reviewed scripts, including CFrame, Ray, UDim, UDim2, RaycastParams, UI controls, HTTP request tables, JSON globals, GC refresh, local module loading, and a first-party input monitor.

## Execution model

The runtime uses `mlua 0.12.1 / Luau` as an external emulator. Scripts execute in a sandboxed host VM and interact with a target-bound, read-back-checked model of the current Roblox process. They are not injected into Roblox and do not gain native access to Roblox's private execution context.

Each run has isolated globals, callbacks, UI controls, drawings, cancellation state, target generation, output capacity, and host-call accounting. The scheduler is cooperative, frame driven, and bounded against tight loops and sustained VM slices. Losing the exact target, changing profile, cancelling the run, logging out, or shutting down closes run-owned controls and drawings.

The source and `loadstring` limit is 1 MiB, memory is limited to 32 MiB per run, runtime is capped at the configured maximum, and concurrent runs are bounded. Output, descendants, host calls, clipboard data, HTTP bodies, files, workspace totals, path depth, path length, and directory listings each have independent limits.

## Capability gates

Safe mode is the default. One-run unsafe access is required for HTTP, clipboard access, input injection, instance writes, FastFlag writes, GC access, and raw target memory. The target HWND, PID, process start, client version, executable hash where required, module range, committed private pages, generation, and current game session are revalidated by the relevant capability before a host-side effect.

Workspace write and workspace delete are separate one-run permissions. Unsafe mode alone cannot mutate the workspace, and workspace permission does not unlock input, HTTP, target memory, FastFlags, GC, process execution, environment variables, registry access, or system files.

## Filesystem boundary

The production root comes from the Windows Known Folder API and is exactly `Documents/A7OMIC/workspace`. Script paths must be relative. Absolute, rooted, parent-traversal, device, alternate-data-stream, control-character, overlong, overdeep, executable, and unsupported-extension paths are rejected.

Reads, writes, lists, folder creation, and deletion stay under held directory handles. Reparse points, symlinks, junctions, pre-existing hard links, recursive deletion, workspace-root deletion, and non-empty folder deletion are unavailable. File writes use copy-on-write temporary files and an atomic handle-relative rename through the held parent directory, so a hard link introduced after validation cannot redirect an in-place write into an outside file. Final handles are checked against the exact canonical workspace root before use.

The per-file limit is 1 MiB, the workspace total is 16 MiB, the entry limit is 4,096, and one listing returns at most 512 entries. Allowed file extensions are limited to script, text, configuration, data, and log formats used by the documented API.

## HTTP boundary

HTTP is unsafe-mode only. Requests allow only HTTP and HTTPS, disable system proxies and automatic redirects, resolve and pin DNS results, reject credentials and local host suffixes, and reject every response when any resolved address is local or reserved. IPv4 private, loopback, link-local, carrier-grade NAT, benchmarking, documentation, multicast, unspecified, and reserved ranges are blocked. IPv4-mapped or compatible IPv6, unique-local, link-local, site-local, NAT64, 6to4, Teredo, documentation, multicast, loopback, and unspecified IPv6 ranges are blocked.

Redirects are limited to four. Cross-origin redirects drop authorization and cookie headers and cannot forward request bodies. Request headers, request bodies, response headers, and response bodies are bounded; the response body limit is 2 MiB.

## Implemented compatibility

- code loading, environment access, Base64, notifications, projection, hashing, script enumeration, bytecode access, and the built-in decompiler;
- keyboard, mouse, focus, clipboard, and Roblox input-routing calls behind run permissions;
- bounded workspace file and module operations;
- HTTP GET, POST, request tables, and JSON encode/decode;
- Roblox-like DataModel, Workspace, Players, Player, Instance, BasePart, Humanoid, Camera, GUI, mesh, mouse, input, and value wrappers;
- Vector2, Vector3, Color3, CFrame, Ray, UDim, UDim2, raycasting, and model bounds;
- Square, Line, Circle, Text, Triangle, Quad, and Image Drawing objects on the native overlay;
- tabs, sections, pages, toggles, keybinds, integer and float sliders, combo boxes, buttons, text inputs, labels, tips, spacing, and color controls in the V2 LuaVM Controls page;
- version-bound FastFlag reads and writes with reserved-feature isolation and rollback;
- bounded `getgc`, `setgc`, `applygc`, and `refreshgc` scanning, scalar mutation, readback, and rollback against the verified Roblox Lua-state layout;
- opt-in raw memory reads and writes limited to the verified Roblox process and committed private memory.

## Deliberate boundaries

Native Roblox signals, native simulation phases, `RemoteEvent:FireServer`, `RemoteFunction:InvokeServer`, Roblox-side thread identity, and arbitrary internal engine calls are unavailable to an external emulator. Parent writes, string writes that require allocation, instance-pointer property writes, and attribute creation or deletion are also unavailable. Attribute reads fail closed on client versions without a verified layout.

`setrobloxinput` gates script-generated input but does not suppress the user's physical keyboard or mouse input from reaching Roblox. Compatibility for protected, paid, private, or dependency-incomplete scripts cannot be established without readable authorized source. A registration test establishes that the public name exists; feature-specific tests and live receipts are still required to establish each behavior.

## Reviewed source fixtures

| Source | Bytes | SHA-256 | Result |
| --- | ---: | --- | --- |
| ERLC/ER:LC | 75,898 | `f6d5fee25a9272b5147936d6b533f1e5bb81a58e1a6d01cfeafb792d5da8b5a3` | Compiles without execution. Game-specific GC and gameplay behavior still need a controlled live test. |
| Artoria Jailbreak decompile | 281,886 | `48106daf992f13e1d8331f9d3376f92ee3dcccbe85ea366cfde1d310ba2490bfc` | Rejected at line 3177 with Luau's `Out of local registers ... exceeded limit 200`. The flattened decompile exceeds Luau's per-function compiler limit before any A7OMIC API is called. |
| INS UI | 290,159 | `7f884ce6e86a019da785ad6b5e91bd2f430ba391d4a2ee45824f8dc6b317256f` | Compiles and passes the fabricated render, callback, page, config, and cleanup workflow. |

`reviewed_sources_compile_without_execution` accepts only explicitly supplied local paths and never runs them. `reviewed_invalid_source_matches_luau_register_limit` prevents an invalid flattened decompile from being misreported as a missing sandbox feature. `reviewed_ui_renders_with_fabricated_services` executes the reviewed UI dependency against canned HTTP, in-memory files, fabricated input/game state, and the native Drawing frame.

## Validation snapshot

The current test executable passes 61 external-LuaVM tests with zero failures and three explicit reviewed-source fixtures ignored in the default run. Nine player-modifier tests pass. Separate explicit gates compile ERLC and INS UI, match the exact Jailbreak register-limit rejection, and render the INS fixture successfully. The filesystem suite includes workspace replacement, directory-link, pre-existing hard-link, post-validation hard-link race, write/delete independence, root escape, and cleanup coverage.

On the verified `biixiann` target at generation `e5d5ed3b-eef0-4faf-b693-f25f7a59c81a`, the public INS UI run `42daa931-bc1d-471d-8a73-ae9f8b31d518` rendered through the live native bridge and was cancelled with its drawings and controls removed. The first-party control run `7029e634-e42d-40db-973d-492ed435337a` completed successfully and rejected a stale page control.

The same live target passed a safe-default filesystem run (`54de5127-7b9c-4a18-91dc-d9fe0c1fc66a`), a scoped write/delete run (`69fba6ca-713d-4f87-8cda-5e8f6a454f9c`), and a link-boundary run (`206726f7-ccda-4736-b861-71db60e7cb57`). The probe rejected absolute, drive-relative, parent-traversal, UNC, device, alternate-data-stream, reserved-name, executable, hard-link, and junction access. It also verified that native file/process libraries and unsafe `os`/`debug` functions are absent, and that `loadfile`, `dofile`, and `require` cannot bypass the workspace path rules. Outside files were unchanged, every fixture was restored, and no active run remained. These receipts validate the tested host, UI, and filesystem paths, not every third-party game action.
