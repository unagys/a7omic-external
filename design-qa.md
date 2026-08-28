# ESP controls and canvas design QA

## Evidence

- Source visual truth: the 709 x 604 ESP screenshot attached in the current conversation.
- Implementation screenshot: `D:\Downloads\fatomic\implementation-canvas-toggle.png`.
- Intended implementation viewport: 940 x 650 CSS pixels at device scale factor 1.
- Source pixels: 709 x 604.
- Implementation pixels: 940 x 650.
- Density normalization: unavailable because the native WebView capture returned a black frame.
- State: authenticated ESP panel with enabled and disabled toggles.

## Full-view comparison

The source image was available for direct inspection. The implementation could not be visually compared because this environment has no in-app browser surface and Windows `PrintWindow` returned a black WebView2 frame. A screen-copy attempt captured the foreground editor instead of the application surface.

## Focused-region comparison

Blocked for the same capture limitation. The relevant regions are the ESP toggle rows and the right and bottom workspace edges.

## Findings

- [P1] Visual comparison is unavailable.
  - Location: ESP panel and workspace canvas.
  - Evidence: the implementation capture is black and cannot show the rendered controls or frame.
  - Impact: toggle proportions and canvas gutters cannot be confirmed pixel-for-pixel against the source screenshot.
  - Fix: open the running native app and capture the authenticated ESP state with a browser or GPU-aware window capture surface.
- Automated DOM evidence confirms the native checkbox was replaced by the shared animated switch component.
- Automated DOM evidence confirms the canvas uses a full border, 20 px radius, overflow clipping, and 4 px right and bottom gutters.
- Fonts and typography: unchanged from the existing Inter-based application design.
- Spacing and layout rhythm: the requested 4 px right and bottom inset and full 20 px rounding are represented in the rendered class contract.
- Colors and visual tokens: the existing neutral dark palette and green active state are preserved.
- Image quality and asset fidelity: no image assets are involved in this change.
- Copy and content: unchanged.

## Comparison history

### Iteration 1

- Earlier findings: the ESP rows used the standard checkbox-based toggle, and the workspace canvas touched the right and bottom shell edges with only its top-left corner rounded.
- Fixes made: routed all standard toggle rows through the shared animated switch; changed the workspace to a full rounded border with right and bottom gutters.
- Post-fix evidence: 14 frontend tests passed, including switch semantics and the canvas class contract. Visual capture remains blocked.

## Verification

- `bun run test`: 14 tests passed.
- `bun run typecheck`: passed.
- `bun run build`: passed.
- Primary interaction tested: the Ability ESP switch updates its state and sends the native settings patch.
- Console errors: browser console unavailable.

## Follow-up polish

- Recheck the 52 x 24 custom switch proportions visually once a valid native capture is available.

final result: blocked

---

# Notification overlay design QA

## Evidence

- Source visual truth: `D:\Downloads\fatomic\.codex-temp\notification-qa\source-desktop-open.png`.
- Implementation screenshot: `D:\Downloads\fatomic\.codex-temp\notification-qa\implementation-desktop-open.png`.
- Combined focused comparison: `D:\Downloads\fatomic\.codex-temp\notification-qa\focused-comparison.png`.
- Source pixels: 1440 x 900 at device scale factor 1.
- Implementation pixels and CSS viewport: 1280 x 720 at device scale factor 1.
- Density normalization: both captures use 1 CSS pixel per image pixel; the comparison uses unscaled 300 x 230 and 310 x 230 crops.
- State: three open notification cards on a dark background.

## Full-view comparison

The implementation deliberately moves the stack from the reference demo's inset control position to 20 px from the screen's right edge and 16 px from the top because the requested target is the monitor, not the application canvas. The stack remains visible without clipping at the native 315 x 250 overlay size.

## Focused-region comparison

The combined comparison confirms the reference card geometry and surface treatment: 275 x 62 px cards, 100 px radius, 10 px stack gap, 10 px blur, 10% white glass fill, 32 px source orb, and matching two-line text alignment. A focused comparison is required because the surrounding source page is a demo and is not part of the requested product surface.

## Findings

- No actionable P0, P1, or P2 visual differences remain.
- Fonts and typography: Inter, 15/22 px title, 14/18 px metadata, and reference letter spacing match.
- Spacing and layout rhythm: card dimensions, internal padding, icon gap, stack gap, and pill radius match; monitor edge placement is the requested intentional deviation.
- Colors and visual tokens: the source `rgba(255,255,255,0.10)` glass, `#cccccc`, `#999999`, and `#666666` text hierarchy match.
- Image quality and asset fidelity: the implementation uses the original locally bundled orb asset from the reference, not a generated or code-drawn substitute.
- Copy and content: preview copy matches the source; runtime notifications replace it with real event title, description, and time.

## Comparison history

### Iteration 1

- Earlier finding: [P1] the web QA preview used the browser's white canvas, which hid the translucent glass surface and made visual comparison unreliable.
- Fix made: added a preview-only `#121212` canvas while keeping the native notification window transparent.
- Post-fix evidence: `D:\Downloads\fatomic\.codex-temp\notification-qa\focused-comparison.png` shows the source and implementation together with matching card surfaces.

## Verification

- Browser-rendered implementation captured at 1280 x 720, device scale factor 1.
- Primary states checked: three-card stack, native feature event rendering, CMD test payload rendering, and maximum-three queue behavior.
- Browser console warnings and errors: none.
- Frontend notification tests: 3 passed.
- Frontend typecheck and production build: passed.
- CMD parser and transport: both `a7mc notification "Title" "Description"` and `a7mc notification("Title", "Description")` produced the expected JSON payload and received an acknowledgement.

## Follow-up polish

- None required for visual fidelity.

final result: passed
