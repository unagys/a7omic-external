# Settings modal design QA

Status: passed

Reference: https://www.boardui.com/components/settings-modal

## Comparison

- Reference viewport: 1280 x 720, dark mode, General page selected.
- Prototype viewport: 1280 x 720, dark mode, General page selected.
- Reference capture: `apps/frontend/qa/boardui-settings-general-final-1280.jpg`
- Prototype capture: `apps/frontend/qa/a7omic-settings-general-final-1280.jpg`
- Side-by-side crop: `apps/frontend/qa/settings-general-final-comparison.jpg`
- User viewport capture: `apps/frontend/qa/a7omic-settings-general-user-viewport-final.jpg`

## Verified states

- General page geometry, plan card, setting rows, toggles, and select trigger.
- Profile page fields, account rows, device identifier, and account actions.
- Tools page scopes, authentication row, service list, and empty team state.
- Storage upload target, filters, search, table selection, and row actions.
- Portaled select menu, option selection, outside press dismissal, and scroll reset.
- Close button, backdrop dismissal, dock navigation, and reduced-motion behavior.

## Final findings

- The modal matches the reference 871 x 614 frame, 274 px sidebar, 597 px content pane, fixed header, independent scroll body, 24 px radius, and semantic dark tokens.
- Section spacing, row heights, typography, borders, controls, and icon family were aligned to the reference measurements.
- Product copy and artwork remain A7OMIC-specific by design; the component geometry and interaction system follow the reference.
- `bun run typecheck` and `bun run build` pass.

---

# Notification stack design QA

Status: passed

Reference: https://notifications.framer.website/

## Comparison

- Reference viewport: 1280 x 720, notification list expanded.
- Prototype viewport: 1280 x 720, notification preview expanded.
- Reference capture: `apps/frontend/qa/reference_notifications_desktop_open.png`
- Prototype capture: `apps/frontend/qa/implementation_notifications_desktop_1280x720.png`
- Focused side-by-side comparison: `apps/frontend/qa/notifications_comparison_1280x720.png`
- Mobile reference: `apps/frontend/qa/reference_notifications_mobile_open.png`
- Mobile prototype: `apps/frontend/qa/implementation_notifications_mobile_390x844.png`
- Toggle open state: `apps/frontend/qa/implementation_notifications_toggle_open.png`
- Toggle closed state: `apps/frontend/qa/implementation_notifications_toggle_closed.png`
- Mobile toggle states: `apps/frontend/qa/implementation_notifications_toggle_mobile_open.png` and `apps/frontend/qa/implementation_notifications_toggle_mobile_closed.png`
- Density normalization: 1 CSS pixel per captured image pixel.

## Verified states

- Staggered spring entrance from a collapsed, rotated stack into three settled rows.
- Reversible trigger interaction with bottom-first close choreography and staggered reopen choreography.
- Solid default surface, hover surface, press feedback, dismiss exit, and remaining-row reflow.
- Responsive top-right anchoring with a 20 px window inset at 1280 x 720 and 390 x 844.
- Screen-reader live region, expanded state, and descriptive open, close, and dismiss labels.

## Final findings

- Each notification matches the reference 275 x 62 geometry, 10 px row gap, 100 px radius, 32 px artwork, and 10 px 16 px 10 px 15 px padding.
- Inter typography, line heights, letter spacing, text hierarchy, orb artwork, and right-aligned timestamp match the measured reference.
- The prototype uses an opaque `#292929` surface and opaque `#494949` hover surface because the user explicitly requested no transparency.
- The trigger stays anchored to the window's top-right corner while the stack expands directly below it.
- Product-specific copy replaces the reference placeholder copy without changing the component geometry.
- No actionable P0, P1, or P2 visual differences remain in the focused comparison.
- `bun run typecheck`, `bun run build`, and `git diff --check` pass.

---

# FFlags table redesign design QA

Source visual truth path: https://www.boardui.com/components/table

Implementation screenshot path: http://localhost:1111/ (captured in the in-app browser during this QA pass)

Viewport: 1441 x 1040 CSS pixels at device pixel ratio 1, dark mode.

State: FFlags selected, first page, 12 configured flags, no active filters, empty search.

## Full-view comparison evidence

- The BoardUI source and A7OMIC implementation were captured together at the same viewport and dark-mode state.
- Both use the same rounded table shell, dark semantic surfaces, 38 px filters, 45 px header, 59 px rows, subtle separators, search treatment, and bordered pagination controls.
- The A7OMIC version keeps the product-specific settings frame, FFlag fields, export action, and compact five-row page size required by the available modal height.

## Focused region comparison evidence

- The table shells were measured directly in the browser. The source shell was 567 px wide; the implementation shell was 523 px wide inside the existing A7OMIC content pane.
- Typography, spacing, controls, table header, rows, and pagination remained readable in the full-view captures, so no additional raster crop was needed.
- Source and implementation pixel density were already normalized at one captured pixel per CSS pixel.

## Interaction checks

- Search reduced the result set to the matching FFlag and reset pagination.
- Pagination moved between result pages and updated the visible rows.
- Type filtering reduced the table to numeric FFlags.
- The configuration Refresh action routed its backend failure to one A7OMIC notification instead of rendering the old inline warning.
- The Notifications settings item was absent from the live sidebar.
- Browser console errors checked: none.
- `bun.cmd run typecheck`, `bun.cmd run build`, 22 focused tests, and `git diff --check` passed.

## Comparison history

- Iteration 1 found that the first implementation used 32 px filters and 52 px rows while BoardUI used 38 px filters and 59 px rows.
- The filters, search field, and row height were aligned to the source measurements, and the page size was reduced from six rows to five to keep pagination visible inside the existing modal.
- The post-fix side-by-side browser capture showed no remaining actionable P0, P1, or P2 differences. Product copy, columns, and the five-row page size are intentional A7OMIC constraints.

## Findings

- No actionable P0, P1, or P2 visual differences remain.
- Fonts and typography: Inter, 14 px toolbar and row text, 20 px line height, and medium weights match the source treatment.
- Spacing and layout rhythm: shell padding, control heights, header height, row height, borders, radii, and pagination rhythm match the measured source while fitting the narrower settings pane.
- Colors and visual tokens: the implementation uses the existing A7OMIC settings tokens, which already map to the BoardUI dark Lab values.
- Image quality and asset fidelity: the FFlags table has no raster imagery; existing Remix icons are retained for product actions.
- Copy and content: BoardUI customer data is intentionally replaced with live A7OMIC FFlag names, types, values, filters, and counts.

final result: passed
