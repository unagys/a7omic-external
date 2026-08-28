# Repository Agent Instructions

## Language

Everything written to the repository must be in English, including source code, comments, strings, tests, and documentation.

## Project layout

This repository contains one Northstar landing page. Keep reusable UI separate from page composition:

```text
src/
  components/
  landing/
  lib/
```

* Put reusable visual components in `components`.
* Put Northstar page composition in `landing`.
* Put navigation data, types, and helpers in `lib`.
* Do not add page-name namespace folders for this project.

## Naming

* Use lowercase `snake_case` for folders and source filenames.
* Prefix feature and component source files with two underscores, for example `__hero.tsx` and `__navigation.ts`.
* Prefix exported React components with `__` and keep the remainder PascalCase, for example `__NorthstarHero`.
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
function ____handle_request() {}
function _load_config() {}
function ___setup_nav() {}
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

## Animation

* Always use Motion/Framer Motion through `motion/react` for every animation and transition, including shared-layout selection indicators.
* Do not implement animations with CSS keyframes, CSS transitions, or another animation library.

## Runtime cadence contract

This contract applies to every native ESP, game profile, overlay preview, animation loop, and control/presentation pipeline.

* Target the highest refresh rate among all active displays. Re-enumerate display modes while attached so a refresh-rate or monitor change cannot leave a stale cadence.
* Schedule every visible ESP presentation at that full refresh target. Derive the frame interval from the detected rate; fixed `16ms`, `8ms`, or `4ms` presentation throttles are invalid.
* Use one shared player projection and presentation contract across profiles. Profile code supplies profile-specific data and labels. Blade Ball keeps only its username and ability pills while using the same projection, player snapshot, and presentation path as Universal.
* Sample motion for every tracked player as one latest-state generation. Round-robin player sampling is invalid because it divides per-player update rate by player count.
* Keep process scans, motion reads, asset discovery, avatar pose reads, mesh parsing, and other blocking work off the control and presentation hot paths. Use bounded latest-only workers and replace stale requests or frames instead of queueing them.
* A build or configured target rate is not smoothness evidence. Validate a focused, attached, active profile against the highest detected display for at least 10 seconds and record `refresh_hz`, `present_fps`, present p50/p95, render p95, control p95, maintenance p95, snapshot age, and dropped-frame delta.
* The live cadence gate is red when rounded `present_fps` is below rounded `refresh_hz`, present p50 exceeds the frame budget by more than `1us`, present p95 exceeds `1.10x` the frame budget, any hot-path p95 exceeds the frame budget, or dropped frames increase during the validation window. A lower target requires the user's explicit approval.

## Change discipline

* Match existing patterns before introducing a new one.
* Keep reusable components independent from Northstar copy and data; pass page-specific values through props.
* Run `bun run typecheck` and `bun run build` after source changes.


---

## Imported coding and quality rules

These rules were explicitly supplied by the user. Apply them where they fit this repository; the Fatomic-specific rules above remain authoritative when the two sets conflict.

## Language

Everything written to the repository must be in English, including source code, comments, strings, tests, and documentation.

Do not introduce Indonesian text into repository files unless the user explicitly requests Indonesian user-facing content.

## Project identity and precedence

This repository contains MacNook, a native macOS notch utility built with SwiftUI and AppKit.

The Swift/macOS UI, motion, material, accessibility, geometry, and verif ication rules in the `macOS hardware-notch design language` section override inherited web, React, Tailwind, and `motion/react` guidance for the native app target.

Do not add React, Tailwind, browser animation APIs, or web-only accessibility patterns to `Sources/MacNook`.

Web-specific rules in this file apply only if a separate web or installer target is introduced and clearly placed outside the native app target.

## Project layout

Keep reusable native UI separate from feature composition and platform services:

```text
Sources/MacNook/
  components/
  landing/
  lib/
  Resources/

Tests/macnook_tests/
```

* Put reusable SwiftUI and AppKit visual components in `components`.
* Put notch home, queue, and feature composition in `landing`.
* Put media, display, accessibility, geometry, and platform integration code in `lib`.
* Put bundled icons and other source-managed assets in `Resources`.
* Put focused behavior and geometry tests in `Tests/macnook_tests`.
* Keep the structure shallow and match existing source placement before adding a new folder.
* Do not create a folder for one tiny file unless the grouping genuinely clarifies ownership.

## Naming

* Use lowercase `snake_case` for folders and source filenames.
* Prefix feature and component source files with two underscores, for example `__hero.tsx` and `__navigation.ts`.
* Prefix exported React components with `__` and keep the remainder PascalCase, for example `__NorthstarHero`.
* Use module-level `__double_underscore` prefixes for constants.
* All regular function names must be lowercase.
* Prefer lowercase `snake_case` for functions, for example `load_config`, `get_user`, `handle_click`, and `__render_dock`.
* Never use PascalCase or camelCase for regular function names.
* React components are the exception and may use PascalCase as described above.
* Custom React Hooks must keep React's `useSomething` naming convention.
* TypeScript types and interfaces may use PascalCase.
* Do not rename framework or library APIs to match repository naming rules.
* Match the naming style already used in the surrounding code.

Do not use AI-looking, over-engineered, or unnecessarily descriptive names.

Name functions based on what they actually do.

Keep names short, obvious, and natural.

Do not invent abstractions or fancy names just to make simple code sound more professional.

Avoid unnecessary words such as:

* `Safe`
* `Secure`
* `Protected`
* `Enhanced`
* `Advanced`
* `Manager`
* `Processor`
* `Handler`
* `Wrapper`
* `Utility`
* `Helper`

unless the word describes a real distinction in the code.

Slightly informal internal names are fine when they naturally fit the codebase.

Do not turn simple concepts into enterprise-sounding names.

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

Rule of thumb:

If a function name looks like it was generated to make simple code sound smarter or more sophisticated than it is, simplify it.

## Imports and exports

* Prefer named exports for components and helpers.
* Use `import type` for type-only imports.
* Remove unused imports.
* Keep imports readable and consistent with surrounding files.
* Do not create barrel files only to shorten imports.
* Do not introduce circular dependencies.
* Do not re-export half the repository through one `index.ts`.

## TypeScript

* Keep TypeScript strict.
* Do not use `any` unless there is genuinely no reasonable alternative.
* Do not use `@ts-ignore` or `@ts-nocheck` to silence errors.
* Do not weaken compiler settings to make broken code pass.
* Prefer proper narrowing over unsafe casts.
* Keep types close to where they are used.
* Move a type into `lib` only when multiple modules genuinely share it.
* Prefer literal unions for simple finite variants.
* Avoid unnecessary generics.
* Do not create large type systems for simple UI data.

Good:

```ts
type ButtonVariant =
  | "primary"
  | "secondary"
  | "ghost";
```

Avoid turning basic component props into a complicated abstraction.

## React

* Use function components.
* Keep components focused and readable.
* Keep state close to the component that owns it.
* Do not add global state for simple local interactions.
* Do not store values in state when they can be derived directly from existing props or state.
* Use Effects only when synchronizing with something outside React or when an actual side effect is required.
* Do not add `useMemo` or `useCallback` everywhere by default.
* Do not create a custom Hook for one trivial local use.
* Do not define reusable React components inside other React components.
* Do not call React components as normal functions.
* Prefer props and React state over direct DOM manipulation.
* Use refs only when direct DOM access is actually needed.
* Clean up event listeners, observers, and subscriptions.
* Use stable keys for rendered lists.
* Do not use an array index as a key when items can move, disappear, or animate.

Do not split every visual element into a separate component.

Extract a component when it:

* is reused
* has its own state
* has meaningful animation behavior
* has multiple real variants
* has a clear independent visual responsibility
* makes the parent significantly easier to read

Do not create files such as:

```text
__hero_title.tsx
__hero_description.tsx
__hero_button_wrapper.tsx
__hero_icon_container.tsx
```

unless those elements genuinely need to exist independently.

## Reusable components

Keep reusable components independent from Northstar-specific copy and data.

Pass page-specific values through props.

Good:

```tsx
<__SectionHeading
  eyebrow = "Workflow"
  title   = "One workspace for every model"
/>
```

Avoid hardcoding page-specific content inside a component intended to be reused.

Do not create generic components with a huge number of configuration props.

Do not wrap a native HTML element unless the wrapper adds real styling consistency, behavior, or reuse.

Keep APIs simple.

## Formatting

* Align `:` fields in multiline types and objects, and align `=` signs in multiline declarations and JSX props.
* Leave one blank line immediately after every function's opening `{`.
* Leave one blank line immediately before every function's closing `}`.
* Leave one blank line immediately after `return (`.
* Leave one blank line immediately before its closing `);`.
* Leave one blank line inside multiline constant objects and arrays, above the first item and below the last item.
* Keep one blank line between function declarations.
* Keep formatting consistent with surrounding files.
* Do not reformat unrelated code.
* Do not collapse readable multiline code into dense one-liners.

Example:

```ts
const __items = [

  "one",
  "two",
  "three",

] as const;
```

Use this shape for style constants:

```ts
const __styles = {

  __desktop_dock: "...",
  __mobile_dock:  "...",

} as const;
```

Example component:

```tsx
/**BEGIN northstar hero */
export function __NorthstarHero() {

  function handle_click() {

    console.log("clicked");

  }

  return (

    <section className = "relative">
      <button
        type      = "button"
        onClick   = {handle_click}
        className = "rounded-full px-4 py-2"
      >
        Open
      </button>
    </section>

  );

}
```

## Export markers

Use one-line lowercase `/**BEGIN ... */` markers above exported functions.

Good:

```ts
/**BEGIN northstar hero */
export function __NorthstarHero() {}
```

```ts
/**BEGIN navigation */
export function get_navigation() {}
```

Do not add these markers above:

* local functions
* constants
* types
* imports
* anonymous callbacks

Do not use separator-style comments.

Bad:

```ts
// ========================
// COMPONENTS
// ========================
```

## Comment style

### Core rule

Comments can sound like a developer running on fumes.

Keep them short, honest, and human.

Explain why, not what.

If the code is obvious, write no comment.

### When comments are required

Add a comment when the code carries lifecycle, ownership, or constraint context that is not obvious from the implementation.

At minimum, annotate:

* archived code that is intentionally retained for rollback or reference
* unused code kept temporarily, including why it stays and when it can be removed
* deprecated APIs, migration shims, and compatibility branches
* hacks or workarounds for browser, platform, vendor, or tooling behavior
* temporary flags, feature gates, and TODOs that still need a concrete follow-up
* non-obvious accessibility, performance, security, or data-integrity constraints
* code that looks removable but must stay because another system depends on it

Good:

```ts
// archived: kept for rollback until the new route ships
// unused: retained for the v2 import path; remove after migration
// deprecated: use __load_project instead; remove after the route migration
// hack: Safari drops this event unless the listener stays passive
```

Rules:

* write the reason or status, not a line-by-line narration
* make TODO and FIXME comments concrete; include the condition or follow-up when it matters
* delete stale comments when the archived, unused, deprecated, or temporary state is gone
* do not add comments just to make a file look professional
* do not invent justification after the fact
* keep comments concise, specific, and human; no AI-slop filler

### Never

* Do not explain obvious code.
* Do not write tutorial comments.
* Do not narrate each line.
* Do not sound like ChatGPT.
* Do not over-document.
* Do not write corporate comments.
* Do not add comments just to make a file look documented.
* Never use verbose `/** @description ... @param ... @returns ... */` blocks for ordinary code.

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
* future-me messages

Understandable is enough.

Do not polish the life out of it.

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

Optional slang, use sparingly:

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

Do not force profanity into every comment.

One weird comment every few hundred lines feels human.

A file where every other comment says `fuck` feels generated.

### Final rule

If the code is obvious, write no comment.

If the code is confusing, write the comment you would leave for your future self at 2 AM.

## Tailwind CSS

Use Tailwind CSS utility classes for:

* layout
* spacing
* sizing
* typography
* colors
* borders
* shadows
* responsive behavior
* hover states
* focus states
* disabled states

Keep styling close to the component.

Do not add:

* component CSS files
* CSS modules
* styled-components
* Emotion
* ad hoc `<style>` blocks
* static inline `style` props

unless the existing codebase already requires one of them.

Keep `src/index.css` limited to:

* the Tailwind import
* shared theme tokens
* font declarations
* small global resets
* browser fixes that genuinely need global CSS

Do not put component-specific styling in `index.css`.

Prefer shared Tailwind theme tokens over repeated arbitrary values.

Good:

```text
bg-background
bg-surface
text-foreground
text-muted
border-border
rounded-card
```

Avoid repeating values like:

```text
bg-[#0c0c0d]
text-[#f4f4f5]
border-white/[0.08]
rounded-[23px]
```

when they are part of the recurring design system.

Use arbitrary values when the value is genuinely one-off.

Do not create a global token for every random pixel value.

## Tailwind class names

Tailwind class names must remain statically detectable.

Bad:

```tsx
<div className = {`bg-${color}-500`} />
```

Bad:

```tsx
<div className = {`text-${active ? "white" : "gray"}-500`} />
```

Use complete class strings instead.

Good:

```ts
const __variants = {

  primary:   "bg-white text-black",
  secondary: "border border-white/10 bg-white/5 text-white",

} as const;
```

Do not dynamically construct Tailwind prefixes or suffixes.

Keep finite visual variants in static maps.

## Tailwind class organization

Keep long class strings readable.

Use roughly this order:

1. positioning
2. layout
3. sizing
4. spacing
5. typography
6. colors and borders
7. visual effects
8. interaction states
9. responsive variants

Do not waste time reordering unrelated existing class strings purely for aesthetics.

Do not move every `className` into a constant.

Keep short, one-off class strings inline.

Use style constants when:

* the class group is reused
* variants share a large base style
* the class string obscures the JSX structure
* related states need to stay consistent

## Tailwind state styling

Tailwind may handle immediate static states such as:

```text
hover:
focus:
focus-visible:
disabled:
aria-expanded:
```

Tailwind must not be used for timed animation.

Do not use Tailwind utilities such as:

```text
transition
transition-all
transition-colors
transition-transform
duration-*
delay-*
ease-*
animate-*
scroll-smooth
```

for animated behavior.

Timed motion belongs to Motion.

## Animation

Always use Motion through:

```ts
import {
  AnimatePresence,
  MotionConfig,
  motion,
} from "motion/react";
```

Do not use another animation library unless the existing project already depends on one for a required feature.

Do not implement animation with:

* CSS keyframes
* CSS transition rules
* Tailwind transition utilities
* Tailwind animation utilities
* `setTimeout`
* `setInterval`

when Motion can handle the animation directly.

Use Motion for:

* entrances
* exits
* hover feedback
* tap feedback
* animated focus feedback
* layout changes
* shared layout indicators
* menu presence
* modal presence
* accordion expansion
* scroll-triggered entrances

## Motion configuration

Wrap the application in `MotionConfig`.

Use:

```tsx
<MotionConfig reducedMotion = "user">
  <__NorthstarLanding />
</MotionConfig>
```

Respect the user's reduced-motion preference.

Important content must never depend on animation completing.

When reduced motion is enabled:

* remove unnecessary large movement
* remove parallax
* remove continuous decorative movement
* avoid large scale effects
* keep content immediately available

## Motion quality

Prefer animating:

* `opacity`
* `x`
* `y`
* `scale`
* `rotate`

Avoid expensive full-screen animation when a cheaper transform achieves the same visual result.

Do not animate everything because Motion is available.

Do not automatically add:

* magnetic buttons
* custom cursors
* character-by-character text reveals
* excessive stagger
* parallax everywhere
* constant floating elements
* bounce on every interaction

Keep motion intentional.

Microinteractions should feel quick.

Do not use slow one-second hover animations.

Reuse a small motion vocabulary instead of inventing different spring settings in every component.

## AnimatePresence

Use `AnimatePresence` for elements leaving the React tree.

Good:

```tsx
<AnimatePresence>
  {is_open ? (
    <motion.div key = "navigation" />
  ) : null}
</AnimatePresence>
```

Do not mount `AnimatePresence` inside the condition it needs to observe.

Animated children must have stable keys.

## Layout animation

Use `layout` when React layout changes position or size.

Use `layoutId` for genuinely shared visual elements such as:

* active navigation indicators
* selected tab backgrounds
* moving highlights

Do not manually calculate positions when Motion layout animation already solves the problem cleanly.

## Responsive design

Build mobile-first.

Base classes should represent the smallest layout.

Use responsive variants only when the layout actually changes.

Keep layouts usable around:

```text
320px
375px
768px
1024px
1440px
```

Do not design only for one desktop screenshot.

Avoid:

* horizontal page overflow
* fixed heights around dynamic text
* duplicated full mobile and desktop pages
* hiding overflow just to conceal broken positioning
* hiding important content on small screens
* decorative elements affecting document flow

Prefer:

* content-driven height
* consistent horizontal padding
* readable content widths
* natural grid collapse
* wrapping text and buttons
* decorative elements with `pointer-events-none`
* hiding decoration when it harms smaller layouts

## Accessibility

Use semantic HTML whenever possible.

Prefer:

```text
header
nav
main
section
article
footer
button
a
ul
li
```

over generic `div` elements when semantics exist.

Use:

* `<button>` for actions
* `<a>` for navigation

Do not use clickable `div` elements as buttons.

Buttons that do not submit forms must use:

```tsx
type = "button"
```

Keep keyboard interaction working.

Do not remove focus outlines without providing a visible replacement.

Use visible `focus-visible` states.

Icon-only buttons need an accessible label.

Example:

```tsx
<button
  type       = "button"
  aria-label = "Open navigation"
>
  <__MenuIcon aria-hidden = "true" />
</button>
```

For expandable navigation, use appropriate state attributes such as:

```tsx
aria-expanded = {is_open}
aria-controls = "mobile-navigation"
```

Prefer native HTML semantics over adding unnecessary ARIA.

Do not add redundant roles.

## Assets

Keep source-managed assets organized and imported through the module graph when practical.

Use clear filenames.

Prefer:

* SVG for suitable vector graphics
* optimized raster formats for photographic imagery
* stable aspect ratios for visible media

Do not:

* hotlink random external images
* upscale obviously low-resolution assets
* distort logos
* fake partner logos
* mix unrelated icon styles
* add emoji as UI icons when the project already has proper icons

Use the project's existing icon source before adding another icon package.

Decorative images should use an empty alt value when appropriate.

Meaningful images need useful alt text.

Do not put important text inside an image when it can be real HTML.

## Visual direction

The user's brief, supplied references, and existing repository are the source of truth.

Do not automatically "improve" the design by adding common SaaS patterns.

Empty space can be intentional.

Do not add visual elements just to make a section feel busier.

## macOS hardware-notch design language

The primary interface should feel like a restrained native macOS utility growing directly from the MacBook hardware notch.

This direction is macOS-only.

Do not introduce iOS Dynamic Island geometry, floating phone-island spacing, touch-first behavior, or mobile safe-area rules.

Use iOS Dynamic Island only as a reference for motion continuity, state choreography, and interruption quality.

For native notch surfaces, this section takes precedence over the repository's web animation and `motion/react` guidance.

Use SwiftUI and AppKit APIs for presentation and motion.

Do not copy Apple assets, claim the interface is an Apple system feature, or reproduce a reference blindly when the current Mac display geometry needs a different solution.

### Apple-style contract

"Apple-style" means continuity, physical coherence, clear hierarchy, immediate feedback, and restraint.

It does not mean adding bounce, blur, glass, scale, or stagger to every element.

Use the following priority order when rules compete:

1. preserve the physical top-center notch anchor
2. preserve a single continuous shell and correct interaction state
3. keep the active content readable and immediately useful
4. preserve position and velocity when an animation is interrupted or retargeted
5. add polish only when it clarifies cause, hierarchy, or spatial continuity

The shell may have a small, well-damped overshoot because it represents one physical surface changing size.

Text, timers, progress, artwork data refreshes, and routine queue updates must not bounce merely to look animated.

Use Dynamic Island as a motion-quality reference, not as a geometry template.

The finished result must still read as a native Mac utility attached to real MacBook display geometry.

### Core model

Treat the notch surface as one adaptive object with a small set of meaningful states:

* collapsed: only the most important status or entry point
* compact: one live activity with minimal supporting context
* expanded: focused controls or detail for the active task

The shell, content, and interaction state must feel like one component.

Do not compose the notch surface from unrelated floating cards.

Do not open a generic popover underneath a fake notch.

The shell should grow, contract, and reorganize while preserving visual continuity.

Each state must have one obvious primary purpose.

Do not fill the expanded state merely because more space is available.

### Hardware attachment

* attach the shell to the top edge with no accidental gap
* let the top silhouette visually continue the physical black bezel
* suppress or flatten hidden top curvature where the shell meets the display edge
* keep the lower contour custom, smooth, and visually anchored to the camera housing
* center against the active display and measured notch geometry, not nearby window content
* derive placement from public `NSScreen` safe-area and auxiliary-top-area information
* account for display changes instead of assuming the built-in display stays active

Do not fake hardware attachment with an ordinary rounded rectangle placed near the top.

Do not use a fixed MacBook-model lookup table when the system exposes current display geometry.

### Geometry

Use one continuous silhouette per state.

The outer shape is the strongest visual cue and must be treated as product geometry, not generic card styling.

* prefer smooth continuous curves over a stock pill or rounded rectangle
* use state-specific width, height, and corner treatment
* keep the collapsed state dense and optically centered
* preserve stable anchor points during expansion so the notch surface does not appear to drift
* align icons, artwork, labels, and controls optically rather than relying only on equal numeric spacing
* use clipping deliberately so content never leaks outside a morphing shell

Treat every rounded MacNook surface as an iOS-style continuous corner with the
visual equivalent of Figma's 60% corner smoothing.

* use SwiftUI's `.continuous` corner style for rounded rectangles and capsules
* keep the fill, clip, stroke, material mask, and `contentShape` on the exact same continuous shape
* use a shared custom `Shape` when the native primitive cannot match the 60% smoothed reference
* do not confuse 60% corner smoothing with a corner radius equal to 60% of the view size
* keep true circles and ellipses geometrically circular; this rule applies to rounded corners, not oval signals
* reject default circular-corner rounded rectangles when they read as boxy beside continuous system surfaces

The upper and lower corners may require different curvature because the top edge is visually part of the bezel.

Use a custom `Shape` or path when a stock rounded rectangle cannot produce the correct continuous contour.

Avoid stacking several nested rounded containers inside the shell.

Use internal grouping, spacing, and contrast before introducing another visible shape.

### Color and material

The primary shell is black-first.

Use opaque black or near-black at the hardware-attached top so it reads as an extension of the bezel or camera cutout.

When the shell is expanded, its lower region may become native Liquid Glass while remaining part of the same silhouette.

The intended composition is one persistent shell: black at the top, progressively clearer toward the bottom, with real system lensing beneath the content.

* use high-contrast white for primary information
* use restrained neutral gray for secondary information
* use color only for meaningful live state, media artwork, progress, warning, or confirmation
* keep borders extremely subtle and only where they clarify an edge
* keep shadows soft, dark, and close to the shell
* keep content contrast independent from the glass so legibility does not depend on a lucky desktop background
* apply native glass after the shell's appearance modifiers, as required by SwiftUI's effect ordering
* use a separate black dimming or gradient layer when clear glass needs legibility; do not weaken the glass effect itself with opacity

Use the native SwiftUI Liquid Glass API on supported macOS versions.

For the current expanded notch direction, prefer `.clear` glass plus an independent black-to-clear dimming layer over `.regular` glass when `.regular` reads as frosted material.

Do not fake Liquid Glass with plain transparency, `NSVisualEffectView`, a static backdrop blur, a translucent gray fill, bloom, or a screenshot shader.

Do not reduce the glass layer's opacity, clip it with a second competing shell, or place a fake blur layer above it.

Use `GlassEffectContainer` only when multiple independent glass shapes genuinely need to blend or morph together.

A single persistent notch shell does not need a container, `glassEffectID`, or a matched-glass hierarchy transition.

The glass shape must use the same animated silhouette and bounds as the visible shell.

Do not animate a separate lower glass card underneath a black top frame.

Render one full-shell glass surface, then place the black-to-clear dimming treatment inside that same clipped silhouette so there is no doubled border, seam, or competing corner radius.

The collapsed state should read as solid black; suppress the visible lower glass treatment until the shell begins opening without replacing the shell view.

Avoid unnecessary `drawingGroup`, `compositingGroup`, repeated masks, and nested glass effects around the shell because they can change capture behavior and create fake-looking blur.

Do not turn the primary shell into a bright translucent card or frosted panel.

Do not use glass on every child.

Do not use a white card, colorful gradient, glow, or bloom as the default expanded state.

### Content hierarchy

Use system-like density and short labels.

The default compact composition should usually contain:

1. one leading signal such as artwork, an app glyph, or a status indicator
2. one primary line such as title, action, or current activity
3. one secondary line or trailing value only when it adds useful context
4. one immediate action only when it is safe and obvious

Truncate gracefully before allowing a compact state to become wide and noisy.

Do not put full navigation, long marketing copy, multiple badges, or several equal-priority actions in the compact state.

Use native system typography and restrained weights.

Prefer tabular numerals for timers, counters, and live values.

Keep icons simple, monochrome by default, and from one consistent icon family.

Do not use emoji as system icons.

### Native UI foundation

Prefer system components, system typography, SF Symbols, semantic colors, native focus behavior, and macOS accessibility APIs before drawing custom replacements.

Custom styling is justified when the notch silhouette or compact spatial constraint requires it, not merely to make a standard control look novel.

Use optical alignment for asymmetric symbols and artwork.

Keep icon stroke weight, label weight, and control emphasis coherent within one state.

The expanded player should preserve this hierarchy:

1. current media identity
2. playback position and remaining time
3. primary transport controls
4. queue or output route as secondary actions
5. contextual detail only when it earns the added height

Do not give queue, output, playback, and dismissal equal visual weight.

Do not wrap every action in a visible rounded rectangle.

Use a visible container only for selection, grouping, current route, or a genuinely larger hit region.

Keep labels concise and avoid decorative subtitles that duplicate the title.

When a control is icon-only, provide an accessibility label that describes the action and current state.

### Expanded height and scrolling

Derive the expanded maximum height from the active screen's visible geometry, safe-area insets, and reserved top hardware area.

Do not use one fixed expanded height for every display.

Let the primary player remain stable and place overflow content such as a long queue in a bounded native `ScrollView`.

When scrollable content continues beyond the viewport:

* show a restrained top or bottom shadow only where more content exists
* combine the shadow with a short transparent edge fade so rows do not end against a hard crop
* update the fades from the real scroll position
* remove the top fade at the first row and the bottom fade at the last row
* keep scroll indicators native unless the reference explicitly removes them

The fade belongs to the scroll viewport, not each row.

Do not blur the row content to fake an edge fade.

Queue reordering must preserve row identity and animate neighboring rows with layout motion rather than rebuilding the entire list.

### Motion behavior

Motion should communicate that the same physical surface is changing state.

The geometry remains MacBook-notch-specific, but the animation should have the continuity, responsiveness, and live-activity choreography associated with iOS Dynamic Island.

Use native SwiftUI motion:

* use `withAnimation` for explicit event-driven state changes
* use `.animation(_:value:)` only when a view should follow one clearly named state value
* use a shared `.spring`, `.snappy`, or `.smooth` profile according to the interaction instead of component-local timing guesses
* use `matchedGeometryEffect` only when one persistent element visibly travels between two real layouts
* use an `Animatable` shape when the shell path itself must interpolate
* use `contentTransition` for supported text or numeric changes that benefit from continuity
* use `PhaseAnimator` or `KeyframeAnimator` only for a deliberate multi-stage event such as success or attention
* keep AppKit panel frame changes synchronized with the SwiftUI state transaction
* animate from the current notch geometry rather than from an unrelated screen origin
* preserve velocity when a running animation is retargeted or reversed
* use native `blurReplace` for discrete content replacement when the deployment target supports it
* prefer geometry, transform, opacity, mask, clip, and native transition effects over manually animated blur radii
* let the shell create enough room before dense content becomes fully visible
* reverse the same spatial logic on close
* allow an interrupted animation to retarget from its current presentation instead of jumping through a stale state

Do not use one animation API merely because it is newer.

Choose the API that expresses the visual relationship:

* `spring`: physical shell resize, drag release, press release, and interrupted geometry changes
* `snappy`: direct selection changes and compact control feedback
* `smooth`: nonphysical content replacement with no overshoot
* `blurReplace`: mutually exclusive content entering and leaving one stable slot
* `numericText`: elapsed time, remaining time, counts, and other numeric continuity
* `matchedGeometryEffect`: a genuinely shared element that changes position or size

Do not combine `blurReplace`, matched geometry, manual opacity, manual blur, and scale on the same element unless a recorded reference proves the combination is necessary.

### Motion state model

Represent the presentation with one explicit state model rather than several unrelated booleans.

The model should distinguish at least:

* idle
* compact activity
* expanded activity
* transient confirmation or warning
* dismissing

Keep activity content separate from presentation state so live data can update without restarting the whole entrance animation.

Every state transition must declare:

* target shell geometry
* persistent elements
* outgoing elements
* incoming elements
* focus and interaction ownership

Do not allow impossible combinations such as idle and expanded content being interactive at the same time.

Do not scatter open, close, and activity-swap animation logic across individual child views.

### Shared motion profiles

Use one shared native motion vocabulary across all notch states.

Keep the profiles in one motion definition instead of inventing springs inside components.

The following values are MacNook project defaults, not claims about private Apple constants:

```swift
enum __Motion {

    static let shell_open  = Animation.spring(
        response:        0.42,
        dampingFraction: 0.72,
        blendDuration:   0.14
    )

    static let shell_close = Animation.spring(
        response:        0.34,
        dampingFraction: 0.80,
        blendDuration:   0.12
    )

    static let content_swap = Animation.spring(
        response:        0.34,
        dampingFraction: 0.82,
        blendDuration:   0.10
    )

    static let press_in = Animation.spring(
        response:        0.16,
        dampingFraction: 0.88,
        blendDuration:   0.04
    )

    static let press_out = Animation.spring(
        response:        0.26,
        dampingFraction: 0.72,
        blendDuration:   0.08
    )

    static let hover = Animation.spring(
        response:        0.28,
        dampingFraction: 0.76,
        blendDuration:   0.08
    )

}
```

Treat these as a coherent starting vocabulary and tune only from recorded runtime evidence.

The default motion matrix is:

| Interaction | Profile | Bounce rule | Content rule |
| --- | --- | --- | --- |
| collapsed to expanded shell | `shell_open` | one subtle settle only | content is already mounted in its stable slot |
| expanded to collapsed shell | `shell_close` | tighter than open | outgoing detail disappears inside the shell |
| compact/full content replacement | `content_swap` + native `blurReplace(.downUp)` when available, otherwise the shared `blur_swap` fallback | one quiet settle | outgoing and incoming content share one aligned slot |
| hover emphasis | `hover` | barely perceptible | shell, artwork, and signal react as one hierarchy |
| press down | `press_in` | none | scale only enough to acknowledge contact |
| press release | `press_out` | one restrained recovery | never cross the real hardware-notch bounds |
| queue reorder or drag release | interactive spring | proportional to gesture velocity | neighboring rows move continuously |
| timer, progress, and metadata tick | no shell animation | none | update only the changed value |

Expansion may use a small amount of overshoot, but the top-center hardware anchor never moves.

Collapse and cancellation are more damped so the surface returns to rest cleanly.

Blend velocity when switching targets so a reversal preserves momentum without overshooting the bezel anchor.

Do not use `.bouncy` as a global default.

Reserve visibly bouncy motion for a rare, user-triggered celebratory event that has an explicit design reference.

Do not use cartoon bounce, repeated wobble, long fades, large zooms, or unrelated child animations.

Do not run separate unrelated animations for width, height, radius, text, icons, artwork, and every child.

### Shell choreography

The top-center hardware anchor must remain visually fixed through every transition.

The shell should expand primarily downward and then outward from the notch.

Horizontal and vertical growth may overlap, but they must read as one continuous morph.

Do not scale the entire shell bitmap because that also stretches text, icons, and artwork.

Animate the shell geometry and lay content inside the changing bounds.

Keep the black mask authoritative during the morph so content appears to emerge from within the notch instead of fading over the desktop.

When AppKit owns the window:

* calculate the target panel frame from the same geometry model used by SwiftUI
* preserve the panel's top-center anchor while resizing
* drive the AppKit frame and SwiftUI geometry from the same named `Animation` value when supported
* prefer `NSAnimationContext.animate(_:changes:completion:)` when bridging that SwiftUI animation into AppKit
* avoid a second independent AppKit easing curve on top of the SwiftUI spring
* retarget from the presentation frame so repeated clicks do not restart from a stale model frame
* update the hit region with the visible presentation state
* disable implicit animation during initial placement, display changes, and geometry measurement

### Persistent shell and content replacement

The notch must be one persistent shell view whose width, height, lower curvature, material, and hit region animate in place.

Do not render one compact frame and a second expanded frame on top of it.

Do not use `AnyTransition` to replace the entire shell.

Keep the compact and expanded content branches inside one full-shell content slot:

* both branches must receive the same maximum shell bounds
* the slot must stay centered on the hardware notch
* the slot's alignment must be explicit rather than inherited from whichever branch is wider
* mutually exclusive branches should use stable keys and native `blurReplace(.downUp)` when the active SDK exposes it
* when the active SDK does not expose `blurReplace`, use one shared asymmetric modifier transition with a small blur, opacity, and vertical offset; do not recreate the fallback inside each component
* the outgoing branch must remain present long enough for the incoming branch to replace it without an empty middle frame
* the shell owns clipping; child content must not create a second visible frame

The content transition must originate from the shared slot, not from the right edge, the widest child, or the AppKit window origin.

If a transition appears biased left or right, inspect the content slot's proposed size and alignment before changing spring constants.

Use one state mutation to retarget shell geometry and content identity.

Do not first widen an empty shell and mount content in a later timer or completion callback.

Do not add manual blur on top of native `blurReplace` or stack more blur above the shared fallback.

Do not blur the entire shell during open or close.

Do not give the same compact/full content swap a simultaneous matched-geometry transition.

Use matched geometry only for a specific persistent child whose identity genuinely survives the layout change, with exactly one source at a time.

### State choreography

Idle to compact activity:

* widen the lower shell contour from the center while keeping the top edge attached
* reveal leading and trailing signals from inside the black mask
* keep the first status readable before secondary metadata appears
* avoid a full-screen notification entrance or detached toast motion

Compact activity to expanded activity:

* begin shell growth and content replacement in the same state transaction
* let clipping and transition progress reveal dense controls as usable room appears; never leave an empty expanded frame
* preserve artwork, icon, progress, or another clear activity identity with `matchedGeometryEffect` when it truly changes position
* move persistent elements along short curved or direct paths; do not teleport them between layouts
* keep secondary controls mounted in the destination slot and let the shell mask them until enough space exists
* make the expanded layout feel uncovered by the shell rather than mounted underneath it

Expanded activity to compact activity:

* remove focus from controls that are leaving
* retract secondary controls into the mask first
* keep the persistent activity identity visible while geometry collapses
* settle into the exact compact geometry without a final alignment snap

Compact activity to idle:

* retract leading and trailing content toward their nearest shell edge or mask boundary
* fade content before it would become visibly clipped
* collapse the lower contour back into the hardware notch without leaving a seam

Activity to activity:

* keep the shell mounted
* retarget its width and height instead of collapsing to idle between activities
* preserve any genuinely shared element
* replace discrete artwork and labels with native blur replacement or a short crossfade from the same aligned slot
* coalesce rapid updates so stale activities do not animate one by one

Transient confirmation or warning:

* preserve the current shell when possible
* replace only the relevant icon, text, or accent
* use one short emphasis motion, then return or dismiss
* never celebrate routine background updates with a large bounce

### Content choreography

The shell leads and the content follows by a small amount.

Do not hide this relationship behind arbitrary timer chains.

Use SwiftUI transactions, phases, or state-derived progress when a transition truly needs staging.

Keep choreography subtle:

* primary identity persists whenever possible
* secondary text may use a short masked fade and small vertical offset
* numeric values may use `.numericText()` content transitions
* icons sharing one slot should crossfade with slight scale, not rotate through unrelated positions
* artwork should keep its aspect ratio and must not visibly squash during shell resize
* progress should continue from its current value instead of replaying from zero

Use stable matched-geometry identifiers and let exactly one element own `isSource: true` for each identity.

Keep destination overlap intentional and as short as the transition requires.

Do not mount duplicate matched-geometry sources during compact and expanded overlap.

Do not delay important text until the end of a decorative animation.

### Interruption and priority

All animation must be interruptible.

Clicking while a hover dwell is pending must cancel the dwell and open immediately.

Leaving the hover target must cancel only the pending dwell, not an already committed open transition.

If the user closes during expansion, reverse from the current visual state rather than finishing expansion first.

If a higher-priority activity arrives:

* preserve the current shell presentation as the new animation start
* replace the activity content according to priority
* retarget geometry once
* restore keyboard focus deliberately

Queue only events that must be seen.

Coalesce repeated progress, timer, volume, and media metadata updates.

Do not animate every data tick.

### Continuous live updates

Live values should feel active without making the whole notch restless.

* update progress and timers in place
* animate only the changed value or indicator
* keep shell geometry stable unless the content class actually changes
* use `TimelineView` or the owning system publisher for time-based values instead of a custom display-link loop
* pause decorative continuous motion when the notch is idle or occluded

Do not replay the compact entrance when only a title, elapsed time, volume, or progress value changes.

Do not run permanent shimmer, pulse, or breathing motion as proof that an activity is live.

### Animation sequencing constraints

Do not use `DispatchQueue`, `Timer`, or sleep calls as animation clocks.

Delays are acceptable only for real interaction behavior such as a cancellable hover dwell, not for manually sequencing frames.

Do not depend on completion handlers to make essential state correct.

The final model state must be correct even when the animation is disabled, interrupted, or skipped by the system.

Read `accessibilityReduceMotion` from the SwiftUI environment.

When reduced motion is requested:

* remove bounce, overshoot, large spatial travel, parallax, and depth simulation
* keep the top anchor and final geometry correct
* replace shared-element travel and `blurReplace` with a short opacity crossfade, normally 120 to 180 milliseconds
* do not animate content into or out of blur
* tighten or remove scale changes that could read as depth motion
* keep content immediately readable and interactive
* preserve the same state priority and dismissal behavior

### Motion acceptance gate

Inspect motion in the running app, not only in SwiftUI previews or static screenshots.

For release-facing visual work, launch the same built `.app` or `.dmg` artifact the user will run and confirm that no older process remains active.

For every changed transition, verify:

* the start, midpoint, settle, interruption, reverse, and reduced-motion result
* rapid open-close-open input before either animation settles
* a content change while opening and while closing
* no white flash, transparent seam, mask leak, or detached content
* no empty full-size shell between compact and expanded content
* no duplicate shell edge, doubled corner, or temporary second frame
* no text, artwork, icon, or progress-bar stretching
* no final-frame geometry snap
* no duplicate matched-geometry source warning or identity collision
* stable top-center attachment while the panel changes size
* no left- or right-biased content origin during native blur replacement
* correct hit testing and focus during and after the transition
* smooth repeated switching between at least two activity types

Record the transition and inspect representative frames near 25, 50, and 75 percent progress when the midpoint cannot be judged reliably at full speed.

Test with live Spotify and Apple Music metadata, long titles, missing artwork, and queue changes so data replacement does not accidentally replay the shell entrance.

Reject the result if only the endpoints look correct.

Reject the result if the shell behaves like a resized popover instead of one physical notch surface.

### Interaction behavior

The whole collapsed shell may be the primary expansion target when that behavior is unambiguous.

* click should respond immediately
* hover may reveal emphasis or begin a deliberate dwell interaction, but essential behavior must not depend on hover
* leaving a dwell target must cancel the pending action
* keyboard focus and VoiceOver labels must remain clear against the black shell
* expanded content must use native controls and predictable focus order
* escape and outside dismissal should work when the expanded state behaves like a transient surface

Do not hide important actions behind a hover-only gesture.

Do not make the entire expanded shell draggable or clickable when it contains real controls.

### Hover, press, and control feedback

Every interactive element must acknowledge hover, press, focus, activation, disabled state, and cancellation when those states apply.

Feedback must follow the component hierarchy:

* hovering the collapsed notch may slightly expand the shell, artwork, and live signal together
* pressing the collapsed notch may compress the visible shell and its leading/trailing content together
* individual controls inside the expanded shell animate themselves, not the entire shell
* pressing empty expanded-shell space must not trigger a control animation or reopen the panel

Press feedback should begin immediately and settle with the shared `press_out` spring on release.

Use a restrained scale change, normally about `0.97` to `0.99`, plus subtle highlight or luminance feedback when needed.

The pressed shell must never shrink through, reveal, or detach from the real hardware notch.

Hover is slower and quieter than press.

Do not add a hover bounce loop, cursor-following distortion, magnetic movement, or continuous breathing.

Use native `Button`, `Toggle`, `Slider`, `Menu`, `ScrollView`, and focus behavior when their semantics match the interaction.

Use SF Symbols from one coherent weight and rendering mode.

Do not use emoji, mixed icon families, or custom icons that imitate Apple-owned marks.

### Text and live-content motion

Keep typography on the system font unless an explicit product asset requires otherwise.

Use weight, size, opacity, and spacing to express hierarchy before adding another surface.

For overflowing media titles:

* preserve the full title rather than replacing it permanently with an ellipsis
* use a stationary edge fade on the clipped side
* begin marquee movement only after a short readable pause
* move with a smooth constant-speed phase, pause at the far edge, and return smoothly
* show fades on both edges while content is away from either boundary
* stop the marquee when the title fits, the panel closes, the app becomes inactive, or Reduce Motion is enabled
* reset cleanly when the track identity changes

Do not bounce marquee text.

Use `.numericText()` for elapsed time and other changing numbers when supported.

Progress bars must move monotonically with playback data and must not spring past their actual value.

Artwork changes may use one native blur replacement or restrained crossfade.

Do not flip, squash, or rotate artwork unless an explicit supplied reference requires it.

### Display adaptation

Prioritize content instead of shrinking it uniformly.

On constrained Mac displays:

* remove secondary metadata before reducing legibility
* keep the leading signal and primary status stable
* move secondary actions into the expanded state
* prevent long text from changing the shell's anchor or colliding with the display safe area

On larger Mac displays, retain compact density.

Do not turn the notch surface into a full-width toolbar merely because space exists.

### Prohibited visual shortcuts

Do not use:

* a generic pill with content abruptly swapped inside it
* a black navbar labeled as a notch
* detached cards below the shell for every expanded state
* multiple simultaneous live activities without a clear priority
* excessive inner capsules, borders, separators, or badges
* permanent blur, glow, shimmer, or floating decoration
* fake camera lenses, sensors, or Apple branding as decoration
* iOS Dynamic Island spacing or phone-specific interaction patterns
* one fixed pixel geometry for every Mac display and safe-area configuration

### Visual acceptance gate

For notch changes, inspect real rendered states rather than relying on source review or a production build alone.

At minimum, verify:

* collapsed, compact, expanded, and closing states
* the built-in notched display at its current scale and at least one alternate macOS display configuration
* long text, missing artwork, active progress, and empty state
* click, keyboard, hover, VoiceOver labels, and interrupted open/close motion
* reduced-motion behavior
* continuous shell geometry with no flash, gap, clipping leak, or layout jump
* no collision with the menu bar, safe area, or active screen edge

Reject the result if it reads as a generic floating card, SaaS popover, black rounded navbar, or a collection of nested pills.

### Primary Apple references

Treat current Apple documentation and shipped platform behavior as the authority for native APIs.

Use these references before inventing motion, material, or accessibility behavior:

* [Human Interface Guidelines: Motion](https://developer.apple.com/design/human-interface-guidelines/motion)
* [Human Interface Guidelines: Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)
* [Human Interface Guidelines: Design principles](https://developer.apple.com/design/human-interface-guidelines/design-principles)
* [Human Interface Guidelines: Feedback](https://developer.apple.com/design/human-interface-guidelines/feedback)
* [Animate with springs](https://developer.apple.com/videos/play/wwdc2023/10158/)
* [Explore SwiftUI animation](https://developer.apple.com/videos/play/wwdc2023/10156/)
* [Enhance your UI animations and transitions](https://developer.apple.com/videos/play/wwdc2024/10145/)
* [SwiftUI Animation](https://developer.apple.com/documentation/swiftui/animation)
* [SwiftUI Spring](https://developer.apple.com/documentation/swiftui/spring)
* [Blur replace transition](https://developer.apple.com/documentation/swiftui/transition/blurreplace(_:))
* [Applying Liquid Glass to custom views](https://developer.apple.com/documentation/swiftui/applying-liquid-glass-to-custom-views)
* [Glass](https://developer.apple.com/documentation/swiftui/glass)
* [GlassEffectContainer](https://developer.apple.com/documentation/swiftui/glasseffectcontainer)
* [Meet Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/)
* [NSScreen](https://developer.apple.com/documentation/appkit/nsscreen)
* [Reduced Motion evaluation criteria](https://developer.apple.com/help/app-store-connect/manage-app-accessibility/reduced-motion-evaluation-criteria)

Do not treat the numeric project defaults in this file as private Apple values.

When an API or platform behavior changes, update the implementation and this guidance together using first-party evidence.

## Anti-AI-slop

Do not automatically add:

* purple-blue gradients
* random gradient text
* glowing orbs
* blurry blobs
* dot grids
* star backgrounds
* glassmorphism
* excessive backdrop blur
* bento grids
* floating dashboard cards
* fake terminal windows
* fake analytics charts
* fake notifications
* floating badges
* logo marquees
* testimonial carousels
* FAQ sections
* pricing sections
* fake review stars
* fake company logos
* trust badges
* decorative browser chrome
* custom cursors
* scroll progress indicators
* unnecessary parallax
* random grain overlays

unless the design or user actually calls for them.

Do not turn every piece of content into a card.

Do not put `rounded-3xl` on everything.

Do not put a border around every section.

Do not put a shadow around every container.

Do not use `backdrop-blur` as a substitute for hierarchy.

Do not add decorative UI that communicates nothing.

## Copy style

Do not write generic AI marketing copy.

Avoid phrases such as:

```text
revolutionize your workflow
unlock your potential
elevate your experience
supercharge your productivity
seamlessly integrate
next-generation platform
built for the future
transform the way you work
all-in-one solution
powerful and intuitive
designed to empower
experience the difference
innovation at your fingertips
```

Prefer direct product-specific language.

Bad:

```text
Revolutionize your workflow with our powerful next-generation platform.
```

Better:

```text
Use Claude, OpenAI, and Copilot in one shared workspace.
```

Do not invent:

* testimonials
* customer names
* usage numbers
* revenue metrics
* pricing
* company logos
* security certifications
* integrations
* fake social proof

unless the user provides or explicitly requests them.

Do not add fake urgency.

Avoid generic CTA copy like:

```text
Join the revolution
The future starts here
Unlock your potential
```

when a simpler product-specific action works better.

## Design fidelity

When working from a screenshot or design reference:

* match hierarchy
* match spacing
* match typography scale
* match alignment
* match content width
* match image crop
* match section rhythm
* match contrast
* match border radius
* match responsive behavior

Do not redesign while claiming to reproduce the reference.

Do not replace unusual design decisions with generic defaults simply because they look unconventional.

Do not add missing sections based on assumptions.

Do not change supplied copy unless requested.

## Performance

Keep the implementation simple.

* Do not add large dependencies for tiny behavior.
* Do not create unnecessary React providers.
* Do not duplicate state.
* Do not memoize everything.
* Do not dynamically import tiny components just to appear optimized.
* Avoid unnecessary full-screen blur and filter effects.
* Avoid permanent `will-change`.
* Clean up listeners and observers.
* Prefer CSS layout over JavaScript measurement.
* Remove dead code.
* Remove unused imports.
* Remove abandoned variants.
* Do not leave debugging `console.log` calls in completed work unless they are intentionally needed.

## Same-page navigation

Use normal anchors for landing-page section navigation.

Example:

```tsx
<a href = "#features">
  Features
</a>
```

```tsx
<section id = "features">
```

Do not introduce routing just to move between sections of the same landing page.

If a sticky header would cover the destination, use an appropriate scroll-margin utility on the target section.

## Change discipline

* Match existing patterns before introducing new dependencies, architecture, or tooling.
* Add new infrastructure only when it is actually needed for the task.
* Prefer the simplest solution that fits the current codebase.
* Do not over-engineer simple frontend work.
* Keep changes scoped to the user's request.
* Preserve unrelated user code.
* Do not rename unrelated files.
* Do not reformat unrelated files.
* Do not rewrite working components purely for personal preference.
* Do not add abstractions before there is a real use for them.
* Do not create helpers that merely rename a native API.
* Do not create wrappers that only forward props.
* Do not create a design system for one button.
* Do not add dependencies without checking whether the repository already solves the same problem.
* Do not modify build configuration without a concrete reason.
* Do not weaken TypeScript settings to suppress errors.
* Do not leave commented-out old implementations.
* Do not leave duplicate old and new components.
* Do not leave placeholder TODOs when the requested work can be completed now.

## Verification

Keep verification proportional to the change. Do not automatically run the full check suite after every edit.

* Skip `typecheck`, `build`, and `lint` for documentation-only, instruction-only, comment-only, or asset-only changes that cannot affect compiled code or tooling.
* Run `bun run typecheck` when TypeScript, TSX, shared types, dependencies, or type-related configuration changes.
* Run `bun run build` when changes can affect the production bundle, runtime integration, entry points, dependencies, or build configuration.
* Run `bun run lint` when source changes could violate lint rules or when lint is specifically relevant to the task.
* Batch related edits and run each needed command once near the end. Rerun a command only after fixing a failure that could affect it.
* If a command is skipped, do not imply that it passed. Briefly report which checks were run and which relevant checks were skipped.

If relevant tests exist and the changed behavior needs them, run those tests.

Do not claim a command passed unless it was actually run.

When a check fails:

1. Read the actual error.
2. Fix the root cause.
3. Run the failed command again.
4. Do not suppress the error just to make the check green.

For visual changes, verify:

* desktop layout
* tablet layout
* mobile layout
* no horizontal overflow
* no clipped text
* no broken image
* navigation behavior
* hover states
* focus states
* keyboard interaction
* reduced-motion behavior
* browser console errors
* React warnings

## Final standard

The final implementation should:

* match the requested design
* fit the existing codebase
* stay readable
* stay responsive
* remain accessible
* use Tailwind for styling
* use Motion for timed animation
* avoid unnecessary dependencies
* avoid unnecessary abstractions
* avoid generic AI design filler
* avoid fake marketing content
* pass type checking when the change affects typed source or configuration
* pass the production build when the change affects build output or runtime integration

The result should feel intentionally designed and normally written.

It should not look like an agent tried to prove how much architecture, animation, abstraction, or marketing copy it could generate.
