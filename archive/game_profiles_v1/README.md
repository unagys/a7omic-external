# Archived game profiles v1

This snapshot preserves the retired Blade Ball and Violence District implementations before their rewrite.

Included:

- the complete Rust game domains under `src-tauri/src/games`;
- their runtime session adapters and Violence District key/settings modules;
- the legacy root frontend panels and the integration files needed to trace their wiring; the complete retired UI and build configuration also live in `../ui_v1`.

Intentionally excluded:

- `v2_ui_beta` and every active V2 UI source;
- Universal V2 runtime and UI sources;
- generated build output, dependencies, logs, screenshots, and binaries.

Blade Ball Ability ESP is not retired. Its active V2 implementation lives under `../../src-tauri/src/games/bladeball/ability_esp` and `../../v2_ui_beta/src/landing/__bladeball_visuals.tsx`; the archived copy here exists only because the retired profile depended on it.

The active product must not import this archive. `MANIFEST.sha256` records the original snapshot and can be used to verify it later.
