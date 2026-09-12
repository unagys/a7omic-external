# Slider Design QA

**Source visual truth path**

- User-provided slider reference in this task.
- Live matching reference used for the comparison capture: `https://www.sonaui.com/docs/fluid-slider`.

**Implementation screenshot path**

- Codex in-app browser capture of `http://localhost:1120/?game=vd`, Violence District > Combat, captured in the active task on 2026-09-12 at 00:05 ICT.
- Codex in-app browser focused capture of `http://localhost:1120/work/__slider_qa.html`, captured after the value-handle refinement on 2026-09-12.

**Viewport and normalization**

- Source capture: 1280 x 720 px, 1280 x 720 CSS px, device scale factor 1.
- Implementation capture: 1367 x 1040 px, 1367 x 1040 CSS px, device scale factor 1.
- Focused source control: 576 x 48 CSS px.
- Focused implementation control: 218 x 32 CSS px.
- The implementation intentionally keeps the existing compact Settings row width and density. The comparison normalized the control by proportion and visual structure rather than forcing the source demo's standalone width.

**State**

- Dark theme.
- Source: single-value fluid slider.
- Implementation: enabled Violence District single-value sliders in normal and inline-edit states, plus the Blade Ball two-thumb multiplier range.
- The reference and latest inline-edit implementation captures were emitted together in one comparison pass.

**Full-view comparison evidence**

- The redesigned slider fits the existing settings cards without changing row height, sidebar geometry, or modal width.
- The control keeps the source's filled rounded surface, vertical white thumb, and right-aligned numeric readout.
- The source label inside the fill is intentionally omitted per the product requirement. The existing Settings row label remains outside the control.

**Focused region comparison evidence**

- Typography: the readout uses the existing Inter Variable UI family, 13 px semibold tabular numerals, and remains legible at the compact size.
- Spacing and layout: the control is 218 x 32 px with a 10 px radius. The thumb is 18 x 3 px, stops 7 px inside either outer edge, and sits another 7 px before the filled value edge.
- Colors and tokens: the track uses the existing settings tertiary token, the fill uses neutral white at 14% opacity, and the thumb is white. This preserves the source's neutral treatment within A7OMIC's dark palette.
- Image quality and assets: no image assets are used or approximated for this control.
- Copy and content: only the numeric value and unit are inside the slider. Labels and descriptions remain in the Settings row. Range values use a single `lower – upper` readout. Units remain visible during custom entry.
- Focus treatment: slider and inline editor focus do not add a blue outline or stroke. Native text selection remains visible while editing.
- Accessibility and interaction: native range inputs retain their accessible labels. Double-clicking the value selects an inline text field; Enter and blur apply a clamped value, while Escape cancels. Dragging directly from the value text changes both single and range sliders.
- Browser console: no errors were present on the isolated slider QA page. Only Vite connection and React development messages were logged.

**Findings**

- No actionable P0, P1, or P2 differences remain.

**Comparison history**

- Initial P2: the vertical white thumb could sit directly on the outer edge at minimum or maximum, clipping its shape and hiding the rounded end cap.
- Fix: map the visual thumb and fill endpoint to a 7 px inset while retaining the native range value and hit area.
- Post-fix evidence: at the 1000-stud maximum, the thumb remains aligned with the filled region and the right rounded cap is visibly preserved. Mid-range and low-range sliders retain the same proportional mapping.
- Second P2: keyboard focus added a blue ring around the whole slider, and the numeric readout could not accept an exact typed value.
- Fix: remove the slider focus ring and convert the readout into a no-stroke inline editor on double-click. Keep the unit visible beside the selected numeric text.
- Post-fix evidence: the rendered edit state shows selected numeric text with no surrounding blue stroke. Enter commits the typed value, Escape exits without changing it, and the ordinary slider remains draggable.
- Third P2: the value button sat above the transparent range input, so a pointer starting on the numeric text could not drag the slider.
- Fix: give the value button a 3 px drag threshold and feed pointer movement back through the same clamped slider mapping. Keep a stationary double-click reserved for inline editing.
- Post-fix evidence: browser drag from the `34%` text changed the single value to `67%`; drag from the range text changed the upper value from `80%` to `92%`; double-click still opened the selected `34` editor.
- Fourth P2: the white thumb sat exactly on the filled value edge and was taller than the requested visual.
- Fix: extend the filled value 7 px past each thumb and reduce the thumb from 22 px to 18 px high for both slider variants.
- Post-fix evidence: browser geometry measured an 18 px thumb and 5.5 px of visible fill after its right edge, accounting for the centered 3 px thumb width. The latest capture shows the marker fully inside the value area.

**Implementation checklist**

- [x] Shared Settings/game slider uses the compact fluid treatment.
- [x] Numeric value stays inside the control without an inner label.
- [x] Single-value and two-thumb range variants share the same visual language.
- [x] Minimum and maximum thumb positions preserve both rounded end caps.
- [x] Focus adds no slider stroke.
- [x] White thumbs sit inside the filled value area with a short trailing inset.
- [x] White thumbs use the shorter 18 px height.
- [x] Dragging can begin directly on the numeric value text.
- [x] Double-clicking the value opens a same-position custom value editor.
- [x] Enter, blur, and Escape behavior work for single and range values.
- [x] Profile/Home slider implementation remains unchanged.
- [x] Typecheck and focused component tests pass.

**Follow-up polish**

- No remaining P3 recommendation is required for this scope.

final result: passed
