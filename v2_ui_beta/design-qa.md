# Settings modal design QA

Status: passed

Reference: https://www.boardui.com/components/settings-modal

## Comparison

- Reference viewport: 1280 x 720, dark mode, General page selected.
- Prototype viewport: 1280 x 720, dark mode, General page selected.
- Reference capture: `qa/boardui-settings-general-final-1280.jpg`
- Prototype capture: `qa/fatomic-settings-general-final-1280.jpg`
- Side-by-side crop: `qa/settings-general-final-comparison.jpg`
- User viewport capture: `qa/fatomic-settings-general-user-viewport-final.jpg`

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
- Product copy and artwork remain Fatomic-specific by design; the component geometry and interaction system follow the reference.
- `bun run typecheck` and `bun run build` pass.

---

# Notification stack design QA

Status: passed

Reference: https://notifications.framer.website/

## Comparison

- Reference viewport: 1280 x 720, notification list expanded.
- Prototype viewport: 1280 x 720, notification preview expanded.
- Reference capture: `qa/reference_notifications_desktop_open.png`
- Prototype capture: `qa/implementation_notifications_desktop_1280x720.png`
- Focused side-by-side comparison: `qa/notifications_comparison_1280x720.png`
- Mobile reference: `qa/reference_notifications_mobile_open.png`
- Mobile prototype: `qa/implementation_notifications_mobile_390x844.png`
- Toggle open state: `qa/implementation_notifications_toggle_open.png`
- Toggle closed state: `qa/implementation_notifications_toggle_closed.png`
- Mobile toggle states: `qa/implementation_notifications_toggle_mobile_open.png` and `qa/implementation_notifications_toggle_mobile_closed.png`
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
