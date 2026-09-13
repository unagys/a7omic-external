# A7OMIC External intro

Editable Remotion composition, 1920 × 1080, 60 fps, 12 seconds. Original synthesized sound bed included; no external media requests at render time.

Brand assets come from the active V2 UI: the original logo, Inter, charcoal `#0b0d13`, mint `#3be0bc`, and blue `#4e8cff`.

From this directory:

```powershell
bun.cmd install
bun.cmd run studio
bun.cmd run typecheck
bun.cmd run build
bun.cmd run render
```

The video is written to `../../outputs/a7omic_intro/a7omic_external.mp4`. Build output and review stills live in `../../work/a7omic_intro/`. To regenerate the original audio, run `node __sound.mjs`.

The sequence reveals the logo (0–3s), introduces the wordmark (3–7s), then holds the final brand lockup (7.5–11.5s) before fading out. Edit `__root.tsx` to adjust the copy, colors, framing, or timing.

Motion components and easing use `motion/react`. For deterministic offline video rendering, their styles are sampled from the Remotion frame clock. The 60 fps export is a media format choice, not an application render-loop change.

Rendering follows the [Remotion CLI documentation](https://www.remotion.dev/docs/cli/render). A local browser can be selected with `--browser-executable` when running the render script.
