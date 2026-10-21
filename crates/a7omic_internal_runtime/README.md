# A7OMIC native DLL runtime

This crate builds `a7omic_internal_runtime.dll` on Windows. It provides a real
loadable DLL with a versioned native lifecycle API. The initial runtime has no
game integrations, threads, callbacks, hooks, or VM access. It starts only when
its explicit start export is called outside the Windows loader lock.

## API

The shared Rust contract lives in `a7omic_internal_protocol`. C and C++ callers
can use [the matching header](../a7omic_internal_protocol/include/a7omic_internal.h).
Use the default C structure packing and the platform system calling convention.

| Export | Behavior |
| --- | --- |
| `a7omic_internal_abi()` | Returns ABI version 1 before structure-returning calls. |
| `a7omic_internal_start(version)` | Rejects incompatible versions and duplicate starts. Returns an owned, nonzero session on success. |
| `a7omic_internal_status()` | Returns ABI, structure size, current process ID, state, session, and capabilities. |
| `a7omic_internal_stop(session)` | Stops the current owned session. Rejects stale or zero sessions. A repeated stop for the current session succeeds. |

All exports are synchronous. Callers must retain the DLL reference until every
call has returned, stop their session before unloading, and prevent concurrent
calls while releasing the final DLL reference. Session numbers advance on every
successful start and reset only after a complete unload. Game availability stays
zero. A poisoned lifecycle lock returns an error instead of unwinding across FFI.

There is no custom `DllMain`. Runtime setup and cleanup happen through explicit
exports, consistent with [Microsoft's DLL guidance](https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-best-practices).
Future workers must be joined in explicit shutdown before unloading, outside the
loader lock.

## Build and validation

Run from the repository root on Windows after the storage, owner, and source-sync
checks in `MEMORY_MANAGEMENT.md` and `.agent/STATUS.md`. Reuse the existing output:

```powershell
cargo build --locked --manifest-path crates/a7omic_internal_runtime/Cargo.toml --target-dir apps/desktop/target
cargo test --locked --manifest-path crates/a7omic_internal_runtime/Cargo.toml --target-dir apps/desktop/target
cargo run --locked --manifest-path apps/internal_tauri/Cargo.toml --target-dir apps/desktop/target -- --dll-check apps/desktop/target/debug/a7omic_internal_runtime.dll
```

`--dll-check` explicitly loads the selected trusted DLL into the check process.
It negotiates the ABI and exercises start, status, invalid requests, stop,
restart, unload, and reload three times. It exits without starting Tauri's event
loop. Load errors, missing exports, incompatible ABI, or failed lifecycle checks
return exit code 1. The selected DLL and host must use matching architectures.

This verifies host-local loading and the native API only. There is no remote
injector, cross-process IPC, panel integration, Roblox integration, or gameplay
acceptance. Loading this DLL in the Tauri check process does not establish an
internal Roblox session.
