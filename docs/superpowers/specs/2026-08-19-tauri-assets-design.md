# Tauri asset loading repair

## Goal

Restore the existing Fatomic interface exactly as designed by ensuring every icon and the Inter Variable font load in the packaged Tauri application. This change must not alter feature logic, layout, colors, spacing, or copy.

## Diagnosis

The packaged interface currently shows broken-image placeholders and empty icon slots. Vite inlines small SVG imports as `data:image/svg+xml` URLs, while the Tauri content security policy only permits resources from the application origin. The generated font declarations also use root-relative `/assets/...` URLs, which are less reliable under the packaged Tauri protocol than relative application URLs.

## Design

- Set Vite's production base to `./` so generated resource URLs remain relative to the packaged application document.
- Set Vite's asset inline limit to zero so imported SVG files are emitted as hashed files instead of data URLs.
- Declare explicit CSP directives for locally packaged images and fonts. Do not permit remote hosts or broadly enable data URLs.
- Keep the current icon component API and icon artwork unchanged.
- Keep Inter Variable as the global interface font and retain the existing fallback stack.

## Verification

- Confirm the production bundle emits SVG and WOFF2 files and does not contain icon data URLs.
- Run `bun run test`, `bun run typecheck`, and `bun run build`.
- Rebuild the Tauri release application.
- Inspect the native window with Streamproof disabled and confirm toolbar, breadcrumb, sidebar, action icons, and Inter typography render correctly.
- Re-enable Streamproof after visual verification.

## Safety and scope

The change affects only packaged frontend resource delivery. Auto Parry, Humanizer, Auto Curve, Ball Stats, Workspace diagnostics, process attachment, and input behavior remain untouched.
