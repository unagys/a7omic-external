# Frontend source layout

This directory is the root package's React frontend. The active V2 application remains in `v2_ui_beta/src` and is maintained separately.

```text
src/
  main.tsx                     Browser and notification entry point
  vite-env.d.ts                Vite asset declarations
  assets/
    branding/                  Application logo
    images/                    Backgrounds, avatars, notification artwork
    icons/                     SVG icons and original icon collections
  components/
    controls/                  Inputs, selectors, sliders, toggles
    feedback/                  Dialogs, notifications, status indicators
    icons/                     Typed icon renderer
    navigation/                Shared sidebar
    settings/                  Reusable setting rows and feature controls
  landing/
    __app.tsx                  Application composition and state
    __app.test.tsx             Application integration tests
    debug/                     Design playground and workspace inspection
    features/
      configs/                 Saved configuration panel and tests
      fastflags/               FastFlag controls
      game_selector/           Profile selection
      login/                   Authentication page
      misc/                    Miscellaneous settings panel
      player_mods/             Player modifier controls
      settings/                Settings page composition
      visuals/                 Visual settings panel
    profiles/
      bladeball/               Blade Ball panels
      universal/               Universal panels
      violence_district/       Violence District panels
  lib/                         Shared API, navigation data, DTOs and types
  styles/                      Global stylesheet, theme and typography
  test/                        Shared test environment setup
```

## Placement rules

- Keep reusable UI in `components`; pass feature-specific values through props.
- Put profile-specific panels in `landing/profiles/<profile>` and application features in `landing/features/<feature>`.
- Keep tests beside the source they exercise. Reserve `test` for shared test setup.
- Keep shared contracts and API access in `lib`. Do not add generic `utils` folders for feature-local code.
- Import source modules directly. Do not add barrel files solely to hide the folder structure.
- Keep source filenames in lowercase snake_case with the existing `__` component and feature prefix. Preserve supplied icon collection filenames.
- Run `bun.cmd run typecheck`, `bun.cmd run test`, and `bun.cmd run build` from the repository root, subject to `MEMORY_MANAGEMENT.md`.
