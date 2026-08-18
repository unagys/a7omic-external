# Repository Agent Instructions

## Language

Everything written to the repository must be in English, including source code, comments, strings, tests, and documentation.

## Project layout

This repository contains the Atomic desktop interface in a custom Tauri shell. Keep reusable UI separate from application composition:

```text
src/
  components/
  landing/
  lib/
```

* Put reusable visual components in `components`.
* Put Atomic application and screen composition in `landing`.
* Put navigation data, types, and helpers in `lib`.
* Keep a feature in one file until it genuinely needs a folder. The existing `landing/features` boundary is allowed for multi-file flows.

## Naming

* Use lowercase `snake_case` for folders and source filenames.
* Prefix feature and component source files with two underscores, for example `__hero.tsx` and `__navigation.ts`.
* Prefix exported React components with `__` and keep the remainder PascalCase, for example `__AtomicPanel`.
* Use module-level `__double_underscore` prefixes for constants.
* All function names must be lowercase.
* Prefer lowercase `snake_case` for functions, for example `load_config`, `get_user`, `handle_click`, and `__render_dock`.
* Never use PascalCase or camelCase for regular function names.
* React components are the exception and may use PascalCase as described above.
* Do not use AI-looking, over-engineered, or unnecessarily descriptive names.
* Name functions based on what they actually do. Keep names short, obvious, and natural.
* Match the naming style already used in the surrounding code.
* Do not invent abstractions or fancy names just to make simple code sound more professional.
* Avoid unnecessary words such as `Safe`, `Secure`, `Protected`, `Enhanced`, `Advanced`, `Manager`, `Processor`, `Handler`, `Wrapper`, `Utility`, or `Helper` unless the word describes a real distinction in the code.
* Slightly informal internal names are fine when they naturally fit the codebase.
* Do not turn simple concepts into enterprise-sounding names.

Bad:

```ts
function __SafeCallback() {}
function processValidatedUserRequest() {}
function initializeAdvancedConfiguration() {}
function createSecureNavigationHandler() {}
function executeProtectedStateUpdate() {}
```

Good:

```ts
function __callback() {}
function handle_request() {}
function load_config() {}
function setup_nav() {}
function update_state() {}
```

Rule of thumb: if a function name looks like it was generated to make simple code sound smarter or more sophisticated than it is, simplify it.

## Formatting

* Align `=` signs in multiline declarations and JSX props.
* Leave one blank line immediately after every function's opening `{` and immediately before its closing `}`.
* Leave one blank line immediately after `return (` and immediately before its closing `);`.
* Leave one blank line inside multiline constant objects and arrays, above the first item and below the last item.
* Keep one blank line between function declarations.
* Use one-line lowercase `/**BEGIN ... */` markers above exported functions.
* Keep new comments lowercase, short, blunt, and English-only. See "Comment style (unfiltered dev mode)" for tone guidance.
* Skip filler, slurs, and jokes that make the code harder to maintain. Mild profanity is fine when it fits naturally.
* Do not use separator-style comments.

## Comment style (unfiltered dev mode)

### Core rule

Comments can sound like a developer running on fumes.

Keep them short, honest, and human.

Explain why, not what.

### Never

* Do not explain obvious code.
* Do not write tutorial comments.
* Do not sound like ChatGPT.
* Do not over-document.
* Do not write corporate comments.
* Never use verbose `/** @description ... @param ... @returns ... */` blocks. Leave a short lowercase comment instead.

Bad:

```ts
// calculate the total price.
```

```ts
// loop through the array.
```

```ts
// return the result.
```

### Personality

Comments may contain:

* sarcasm
* frustration
* jokes
* mild profanity
* self-notes
* "future me" messages

Understandable is enough. Do not polish the life out of it.

Examples:

```ts
// fuck this API

// why the hell does this work

// don't touch this shit

// future me, good luck

// this is cursed

// somehow this fixes it

// no idea why this works

// blame safari

// windows being windows

// thanks apple

// thanks chrome

// backend moment

// legacy garbage

// cursed but stable

// ugly as fuck

// this ain't pretty

// not worth rewriting

// todo: unfuck this

// fixme: race condition from hell

// hack: third-party bullshit

// yes... this is intentional

// trust me bro

// please don't optimize this

// if you remove this, everything dies

// one more edge case...

// another edge case...

// this api lies

// don't ask

// ask backend

// ask god

// welcome to hell

// survived another refactor

// todo: kill this later

// temporary... probably forever

// tech debt++
```

### Optional slang

Use sparingly:

```ts
// bruh

// bro...

// lmao

// tf?

// wtf

// ffs

// yikes

// rip

// gg

// welp
```

### Avoid

Do not force profanity into every comment. Use it only when it feels natural.

A codebase with one funny comment every few hundred lines feels human. A codebase where every comment says "fuck" feels generated.

### Final rule

If the code is obvious, write no comment.

If the code is confusing, write the comment you would leave for your future self at 2 AM.

Use this shape for style constants:

```ts
const __styles = {

  __desktop_dock: "...",

} as const;
```

## Styling

* Use Tailwind CSS utility classes for all layout, spacing, typography, color, responsive behavior, and component states.
* Keep `src/styles.css` limited to Tailwind imports, shared `@theme` tokens, and small global resets. Keep shared token files under `src/styles`. Do not add component stylesheets, CSS modules, styled-components, inline `style` props, or ad hoc `<style>` blocks.
* Prefer shared Tailwind theme tokens over repeated arbitrary values. Use an arbitrary value only when the design value is genuinely one-off.
* Tailwind handles static states such as `hover`, `focus`, and `disabled`; it must not be used to create timed motion.

## Design handoff

These rules are the tool-independent design contract for future sessions. They apply even when the developer is on Windows or does not have the same Codex skills, MCP servers, browser tooling, or local memory that produced the current interface.

### Source of truth

* Read the existing implementation before designing. Start with `src/landing/__design_playground.tsx`, the reusable controls in `src/components`, `src/landing/__app.tsx`, and `src/landing/features/login/__login_page.tsx`.
* Treat the current source and a running build as more authoritative than generated `dist` files, screenshots from an older revision, or remembered design advice.
* Missing design skills or MCP tools are not a reason to substitute a different design system. Use normal file search, browser developer tools, screenshots, and the rules in this document.
* This is an evolution of an existing product, not a greenfield redesign. Preserve approved composition, interaction patterns, copy tone, and brand assets unless the user explicitly asks for an overhaul.
* Before a visual change, state the design read in one sentence: what surface is changing, who uses it, and whether the change preserves or replaces the current pattern.

### Product character

* Read Atomic as a premium, compact desktop utility: dark, calm, precise, tactile, and fast. It should feel native-adjacent without copying a stock component library.
* The application shell is deliberately macOS-inspired. A Windows development host must not silently replace the traffic-light controls, titlebar composition, iconography, spacing, or surface language with Fluent UI or Windows chrome.
* Do not add another design system such as Fluent, Material, shadcn, or a default component theme unless an explicit product decision replaces the current custom system.
* Avoid generic AI styling: purple mesh gradients, neon glows, excessive glass, gradient headings, oversized marketing type, decorative status dots, equal card grids, and animation added only to look impressive.

### Visual system

* Keep the main application dark. Use the existing near-black neutral ladder: shell around `rgb(31 32 34)`, canvas around `rgb(25 26 27)`, grouped surfaces around `#242526`, and controls around `#2c2c2e`.
* Mint is the single application accent. Existing values around `#20c99b`, `#35d7b3`, and `#3be0bc` communicate active, selected, or positive state. Do not introduce a competing accent inside the application.
* Cobalt and soft blue belong to the login and onboarding artwork. Red is destructive or error, amber is warning or key-capture state, and the red/yellow/green circles are reserved for window controls. Semantic colors must not become decoration.
* Prefer off-white text over pure white and layered charcoal over pure black. Preserve the current hierarchy: bright heading, medium label, muted description, quiet metadata.
* Use Inter Variable for this product. The compact neutral typography is intentional; do not swap fonts just to make a screen look redesigned.
* Follow the established type ramp in product screens: approximately `28/34` for page headings, `13/17` for row labels, `11` for descriptions and compact controls, `12/16` for section labels, and `9-10` for metadata. Use `tabular-nums` for values that change.
* Keep copy short, literal, sentence case, and useful. Product screens are not marketing pages. Do not add fake precision, cute filler, poetic labels, or enterprise-sounding descriptions.
* Preserve the radius hierarchy: about `24px` for the app shell, `20px` for the main canvas, `14-16px` for groups and dialogs, `9-11px` for controls, and full pills only for toggles, round actions, and traffic lights.
* Nested corners must be concentric. The outer radius should equal the inner radius plus the visible padding between them.
* Use low-alpha structural borders, restrained inset highlights, and layered background-tinted shadows. Blur belongs on the outer shell, modal backdrops, and floating notices, not every row or control.
* Cards and borders must communicate grouping, elevation, or state. Prefer spacing and one shared group surface over wrapping every setting in its own card.

### Authentication visual contract

* Keep authentication visually distinct from the utility shell: an editorial portrait card over atmospheric artwork, not a generic centered form dialog.
* Preserve the portrait card proportions and hierarchy: roughly `0.64` aspect ratio, up to `680px` tall, `42px` radius, brand at the top, and the current action at the bottom.
* The native login uses soft white and cobalt artwork. The web preview may use the warm pixelated landscape as the outer stage, but the inner card remains the blue-white Atomic composition.
* Keep authentication copy large and sparse. Each stage should have one clear message, one primary action, and only the secondary controls needed to continue or go back.

### Layout and density

* Design first for the configured `1180x760` Tauri window, then verify the `720x560` minimum. Also inspect the existing compact breakpoint near `850px`.
* Preserve the shell geometry unless the task targets it: `52px` titlebar, `232px` expanded sidebar, inset main canvas, and centered content near `82%` width with a `760px` maximum.
* Keep dense controls visually compact, normally `28-32px` tall, while providing a larger non-overlapping pointer target when space allows. Never shrink text, focus rings, or click targets merely to fit more rows.
* Setting rows use a consistent information pattern: label and one short explanation on the left, one aligned control cluster on the right.
* Long labels and values must truncate or wrap deliberately. Test realistic long text and Windows font rendering; do not rely on macOS metrics.
* The shell stays fixed while the active canvas owns scrolling. Do not introduce page-level horizontal scrolling or nested vertical scrollers without a clear interaction reason.

### Components and icons

* Build a reusable control in `src/components` before duplicating it in a screen. Page-specific values and copy are props, not component internals.
* Add or update reusable control examples in `src/landing/__design_playground.tsx` so later developers can inspect the component's normal, hover, active, focus, disabled, open, and error behavior in one place.
* Reuse `__Icon` and the established icon assets. Keep one optical weight and one visual family on a surface; do not mix unrelated icon libraries, emojis, or hand-drawn paths.
* Align icons optically, not only mathematically. Match icon weight to nearby text and use one recolorable asset for state changes when the source asset supports it.
* Keep buttons and controls fully specified for hover, focus-visible, active, disabled, selected, open, loading, and error states when those states are relevant.

### Interaction and motion

* Every animation must communicate feedback, hierarchy, spatial relationship, or a state change. If it only looks cool, remove it.
* High-frequency actions such as sidebar navigation, keyboard shortcuts, and repeated toggles should feel instant or finish within about `150ms`. Popovers and selects should normally finish within `150-200ms`; canvas changes within `200-240ms`; the deliberate login fade may reach about `380ms`.
* Reuse a small motion vocabulary. The existing `[0.4, 0, 0.2, 1]` curve is the default for compact state changes. Use a stronger ease-out only for a clear entrance or exit; do not invent a different curve in every component.
* Press feedback should usually scale to `0.96-0.985`. Never animate an entrance from `scale: 0`, and never use exaggerated bounce in this product.
* Keep routine movement short: normally `4-14px`. Exits should be slightly faster and quieter than entrances.
* Animate `transform`, `opacity`, color, and small filters when possible. Avoid animating layout properties; the established sidebar width transition is an intentional exception and must be tested for interruption and resize behavior.
* Popovers should visually originate from their trigger. Centered dialogs stay centered. Use `AnimatePresence initial={false}` unless a first-load entrance is explicitly part of the experience.
* Do not animate keyboard-initiated actions just because the pointer version animates. Keyboard operation must remain immediate.
* Keep the root `MotionConfig reducedMotion="user"`. Reduced motion must remove travel, parallax, and decorative movement while preserving clear static state feedback.

### Accessibility and behavior

* All interactive elements require an accessible name and visible focus state. Use correct state attributes such as `aria-current`, `aria-pressed`, `aria-checked`, `aria-expanded`, and `aria-selected`.
* Menus, selects, key capture, dialogs, and popovers must support keyboard use, Escape to cancel or close, outside-click behavior where appropriate, and sensible focus restoration.
* Do not communicate state through color or motion alone. Pair it with copy, an icon, a control position, or an ARIA state.
* Maintain WCAG AA contrast for text, controls, placeholders, and focus indicators. Destructive and disabled states still need readable labels.
* Use inline errors for form problems, contextual notices for transient results, and skeletons shaped like final content for meaningful loading states. Do not rely on a generic spinner for every wait.
* Support both `Control` and `Meta` shortcuts when the command is intended to work on Windows and macOS.

### Design verification

* Verify visual work in the browser preview and in the native Tauri window when the change touches window chrome, transparency, dragging, resize behavior, or native commands.
* On Windows, verify the actual Tauri build before claiming Windows parity. A Vite browser preview alone does not prove WebView2 rendering, transparent-window behavior, native drag regions, or window controls.
* Inspect at `1180x760`, `720x560`, and one intermediate width. Check for clipped copy, accidental wrapping, horizontal overflow, incorrect scroll ownership, and popovers escaping the window.
* Walk the relevant interaction states manually: hover, focus, active, disabled, selected, open, close, Escape, outside click, loading, empty, and error.
* Review motion at reduced speed when timing or easing changed. Check interruption by reversing or repeating the action before the animation finishes.
* Capture before and after screenshots for material visual changes. Compare the exact same window size and state.
* If a platform, viewport, interaction, or native state was not tested, say so plainly. Do not infer visual completion from typecheck or build output.

## Animation

* Always use Motion.dev through `motion/react` for every animation and transition, including route entrances, hover and tap feedback, shared-layout indicators, and presence changes.
* Wrap the application in `MotionConfig` with `reducedMotion="user"` so user accessibility preferences are respected.
* Do not implement animation with CSS keyframes, CSS `transition-*` utilities, `scroll-behavior: smooth`, timers, or another animation library.

## Change discipline

* Match existing patterns before introducing a new one.
* Keep reusable components independent from Atomic copy and data; pass screen-specific values through props.
* Run `bun run typecheck` and `bun run build` after source changes.
* Run `bun run test` when behavior, state, keyboard interaction, or reusable controls change.
* Run `bun run app:build` when Tauri configuration, native commands, window behavior, or release packaging changes and the required native toolchain is available.
