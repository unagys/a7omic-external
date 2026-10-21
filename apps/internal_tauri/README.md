# A7OMIC internal backend

This package is a separate Tauri host for the internal backend. It does not
depend on `apps/desktop`, start the external runtime, or share its application
identifier. It currently runs without a window or frontend assets.

The `internal_status` Tauri command reports backend identity and availability.
The same status is available from the executable with `--status`, which prints
JSON and exits without starting the Tauri event loop. `--dll-check <path>` runs
the native DLL lifecycle check in the local host process and prints a JSON
receipt. Unknown or incomplete arguments exit with code 2.

## Native commands

Run from the repository root on Windows after the storage and native-owner
checks described in `MEMORY_MANAGEMENT.md` and `.agent/STATUS.md`. Reuse the
existing desktop Cargo output rather than creating a second dependency cache:

```powershell
cargo check --locked --manifest-path apps/internal_tauri/Cargo.toml --target-dir apps/desktop/target
cargo run --locked --manifest-path apps/internal_tauri/Cargo.toml --target-dir apps/desktop/target -- --status
cargo run --locked --manifest-path apps/internal_tauri/Cargo.toml --target-dir apps/desktop/target -- --dll-check apps/desktop/target/debug/a7omic_internal_runtime.dll
cargo run --locked --manifest-path apps/internal_tauri/Cargo.toml --target-dir apps/desktop/target
```

The last command starts a headless event loop and remains running until stopped
with Ctrl-C. It is a backend scaffold, not a complete internal game client.

## Integration boundary

- `builder()` registers the backend commands for a future internal control panel.
- No window is created and no frontend permissions are granted yet. The existing
  external panel uses external commands and is not connected to this host.
- The [native DLL runtime](../../crates/a7omic_internal_runtime/README.md) exposes
  a versioned start/status/stop ABI. The explicit CLI check calls it locally and
  unloads it before exiting. Select only a trusted, matching-architecture DLL.
- Cross-process communication, injection, game features, and runtime discovery
  are not implemented. `internal_status` stays disconnected because no persistent
  target session is attached. A local lifecycle receipt does not change that.
- The Tauri host is an executable. The native DLL has its own explicit lifecycle
  and does not start a WebView or Tauri event loop. Cross-process transport is
  a separate integration step.
