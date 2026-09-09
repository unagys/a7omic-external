# World overlay depth and outline research

## Conclusion

Two independent root causes were reproduced and fixed.

First, the live Roblox projection is reversed Z. A read-only live probe projected points five and fifty studs along the current camera forward vector. Their normalized depths were `0.01999902` and `0.0019989826`, respectively, proving that the nearer point has the larger depth value. The old forward-Z clear and comparison family inverted every visibility decision.

Second, the outline pass drew expanded back faces directly into the final color target without masking the original target silhouette. A closed-mesh GPU regression with no wall reproduced the reported symptom: the center pixel became opaque white `[255, 255, 255, 255]`. The visible interior was outline-shell color, not legitimate occluded fill.

The correction uses the reversed-Z family and an explicit stencil silhouette cutout. Scene depth clears to `0.0` and keeps the nearest surface with `GreaterEqual`; hidden target fill uses `Less`; visible outline uses `GreaterEqual`. An unexpanded target mask writes stencil, and the expanded shell only draws where that stencil is absent. The same closed-mesh regression now leaves the center transparent while preserving the exterior outline ring.

## Required depth semantics

WebGPU normalized device depth is always in `[0, 1]`, with `z_ndc = clip.z / clip.w`. The specification explicitly says that whether `0` or `1` is the near plane is application-defined by the projection matrix, clear value, and comparison function. A WGSL vertex `@builtin(position)` is clip-space output, and this renderer passes the source matrix through without a depth-range or reversed-Z conversion ([WebGPU coordinate systems](https://www.w3.org/TR/webgpu/#coordinate-systems), [WGSL `position` builtin](https://www.w3.org/TR/WGSL/#position-builtin)).

`LoadOp::Clear(1.0)` sets every depth texel to `1.0` at render-pass start. `StoreOp::Discard` only controls preservation after the pass; it does not discard depth between the depth, outline, and fill draws inside this pass ([WebGPU render-pass creation](https://www.w3.org/TR/webgpu/#dom-gpucommandencoder-beginrenderpass), [depth clear value](https://www.w3.org/TR/webgpu/#dom-gpurenderpassdepthstencilattachment-depthclearvalue)).

In the pinned `wgpu 25` API, `LessEqual` passes when the new fragment depth is less than or equal to the existing attachment value, while `Greater` passes when the new depth is greater ([wgpu v25.0.2 `CompareFunction`](https://github.com/gfx-rs/wgpu/blob/v25.0.2/wgpu-types/src/lib.rs#L4666-L4708), [WebGPU compare functions](https://www.w3.org/TR/webgpu/#enumdef-gpucomparefunction)). Therefore the complete comparison families are:

| Projection convention | Clear | Scene nearest-depth write | Occluded target | Visible target or outline |
| --- | ---: | --- | --- | --- |
| Forward Z, `0 = near` | `1.0` | `LessEqual` | `Greater` | `LessEqual` |
| Reversed Z, `1 = near` | `0.0` | `GreaterEqual` | `Less` | `GreaterEqual` |

The pre-fix code used the full forward-Z row: clear `1.0`, scene `LessEqual`, fill `Greater`, and outline `LessEqual`. The live probe disproved that assumption, so the renderer now uses the reversed-Z row.

With `unclipped_depth: false`, depth clipping remains enabled. WebGPU clip/NDC depth is `0 <= z_ndc <= 1`; a source projection that emits OpenGL-style `[-1, 1]` depth needs an explicit conversion before use ([WebGPU depth clipping](https://www.w3.org/TR/webgpu/#depth-clipping), [wgpu v25.0.2 `PrimitiveState`](https://github.com/gfx-rs/wgpu/blob/v25.0.2/wgpu-types/src/lib.rs#L1696-L1755)).

## Active code audit and ranked risks

1. **Resolved: the outline had no silhouette cutout.** The outline pipeline uses `cull_mode = Some(Face::Front)` and expands vertices in clip-space XY. `Face::Front` means front-facing polygons are discarded, not rendered. Rendering the expanded back-face shell is valid only when the original silhouette is also present as depth, stencil, or a mask. The renderer now writes the unexpanded target silhouette into stencil and rejects outline fragments inside it. WebGPU defines front-facing classification from configured winding and culls the selected orientation before later fragment operations ([WebGPU primitive state](https://www.w3.org/TR/webgpu/#dictdef-gpuprimitivestate), [polygon rasterization](https://www.w3.org/TR/webgpu/#polygon-rasterization)).

2. **High, conditional: any target geometry left in scene depth self-occludes.** The renderer uploads every `DepthMesh` into one undifferentiated scene prepass, then draws every target batch. It has no target identity or exclusion check. If a closed generator is present in both sets, its nearest face enters depth and its farther back faces pass the fill pipeline's `Greater` test. Because fill culling is `None`, those back faces blend into the visible silhouette. Exclusion upstream must be verified with the exact live part addresses; the renderer cannot enforce it.

3. **Resolved: the live projection is reversed Z.** The shader forwards `scene.view_projection * world` unchanged. The live near/far probe established the comparison direction, and the GPU fixture now models reversed Z instead of assuming an identity-projected forward-Z scene.

4. **Medium: target fill rasterizes both sides and can blend more than once.** `cull_mode = None` is appropriate for thin or inconsistently wound wall depth, because no wall orientation is discarded. It is not normally appropriate for translucent fill of a closed target. Multiple target surfaces at one pixel can pass and premultiplied-alpha blend repeatedly. The nearest target surface should be isolated before classification, or a trusted back-face cull should be used for closed meshes.

5. **Medium: outline culling depends on winding and transform parity.** `front_face = Ccw` classifies triangles in framebuffer winding. Mirrored model transforms or inconsistent indices swap the effective face, so `Face::Front` can remove the wrong shell. The wall prepass avoids this by culling neither face, but the outline does not ([wgpu v25.0.2 front face and cull types](https://github.com/gfx-rs/wgpu/blob/v25.0.2/wgpu-types/src/lib.rs#L1645-L1679)).

6. **Low for the full-fill symptom: depth bias is zero.** `DepthBiasState::default()` means constant, slope, and clamp are zero. That can expose coplanar flicker or a one-pixel boundary disagreement, but it does not explain a stable full visible fill by itself. For `Depth32Float`, precision and constant bias are depth-dependent rather than a fixed world-space epsilon; the WebGPU bias formula uses the primitive's depth exponent plus slope, and `wgpu` describes the constant as basic units of the depth format ([WebGPU biased fragment depth](https://www.w3.org/TR/webgpu/#biased-fragment-depth), [wgpu v25.0.2 `DepthBiasState`](https://github.com/gfx-rs/wgpu/blob/v25.0.2/wgpu-types/src/lib.rs#L4371-L4387)). Bias should only be tuned after the depth convention and masks are correct.

## Correct rendering paths

The robust path uses explicit offscreen masks:

1. Render scene-only occluders into a depth texture. Exclude every highlighted target by stable identity, not approximate bounds or names.
2. Render the nearest target surface once into target depth or a target silhouette mask. Do not alpha-blend front and back target layers.
3. Classify target pixels against scene depth with the verified forward- or reversed-Z truth table. Write only hidden pixels into the occluded-fill mask.
4. Build a visible-target mask, dilate it by the requested outline width, and subtract the undilated silhouette. This produces an outline ring without painting the target interior.
5. Composite the occluded fill and visible outline once into the transparent overlay.

The current implementation takes the stencil alternative: `Depth24PlusStencil8` stores scene depth and the target silhouette in one attachment. A shader-sampled comparison/mask path remains an option if later rendering needs independent masks or post-processing.

## Minimum regression evidence

The acceptance test must use a closed generator mesh and the live camera matrix, not only an identity-projected quad. Read back or capture at least these cases with distinct fill and outline colors:

- unobstructed center: transparent overlay alpha;
- unobstructed exterior edge: outline color present;
- fully occluded center: fill color present;
- partial wall: fill only on hidden target pixels and outline only on visible silhouette pixels;
- target accidentally inserted into scene depth: explicitly rejected or visually unchanged;
- two known points on one camera ray: log `clip.z / clip.w` and prove which is nearer before selecting the comparison family.

The first live diagnostic should distinguish which pass wrote the reported interior. If it is outline color, risk 1 is already reproduced. If it is fill color, inspect self-depth membership first, then verify the live depth convention.
