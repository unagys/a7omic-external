# Archived game profiles v1

This snapshot preserves the Blade Ball and Violence District implementations before their rewrite.

Included:

- the complete Rust game domains under `src-tauri/src/games`;
- their runtime session adapters and Violence District key/settings modules;
- the legacy root frontend panels and the integration files needed to trace their wiring.

Intentionally excluded:

- `v2_ui_beta` and every V2 UI source;
- Universal V2 runtime and UI sources;
- generated build output, dependencies, logs, screenshots, and binaries.

The active source files remain in place for now. This is deliberate: the legacy profiles are tightly wired into shared settings, configuration, and runtime code, so moving them out before the rewrite has replacement entry points would break the current build. `MANIFEST.sha256` records the archived snapshot and can be used to verify it later.
