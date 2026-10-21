# Roblox humanoid 3D overlay research

## Conclusion

The current wall-glow approach is not a 3D humanoid renderer. It projects each body part to a screen-space bounding rectangle and fills that rectangle. Making those rectangles rounder, thicker, or more numerous cannot produce the target's real silhouette.

There are two materially different deliverables:

1. **Feasible MVP — 3D body-part proxy:** read every rendered R6/R15 part's position, rotation, and size; render oriented 3D cuboids, capsules, or cached canonical body-part meshes through the same camera matrix; and gate the result with reconstructed scene occlusion. This is genuinely 3D and follows the pose, but it is only an approximation of custom avatar contours.
2. **Exact avatar reproduction — full mesh/deformation replica:** acquire every body and accessory triangle mesh, reproduce its scale and current transform, perform bone-weighted skinning, and reproduce layered-clothing cage deformation and hidden-surface removal. This is a much larger avatar-runtime replica and is not reliably achievable for arbitrary Marketplace avatars through Roblox's documented export APIs.

For an **occluded-only** glow, true per-pixel correctness also requires the wall/scene depth seen by the Roblox camera. A separate WGPU overlay owns a separate render target and depth attachment; it cannot compare fragments against Roblox's depth merely because both windows overlap. The external renderer must either reconstruct and render the relevant scene geometry into its own depth buffer, receive an authorized in-engine visibility/depth signal, or accept ray/OBB approximations. WebGPU defines depth testing against the render pass's own `depthStencilAttachment`, and WGPU likewise requires an explicit texture view for that attachment ([WebGPU depth/stencil state](https://gpuweb.github.io/gpuweb/#depth-stencil-state), [WGPU `RenderPassDepthStencilAttachment`](https://docs.rs/wgpu/latest/wgpu/struct.RenderPassDepthStencilAttachment.html)).

## What "full humanoid 3D" means

### R6 and R15 geometry

Roblox's R15 avatar is made from 15 rendered mesh body parts: head; upper/lower torso; upper/lower arms and hands; and upper/lower legs and feet. Roblox exposes the same canonical list in `BodyPartR15` ([Character bodies](https://create.roblox.com/docs/avatar/character-bodies), [`BodyPartR15`](https://create.roblox.com/docs/reference/engine/enums/BodyPartR15)). R6 uses the coarser Head, Torso, Left/Right Arm, and Left/Right Leg layout. `HumanoidRootPart` is useful as a root transform/targeting reference but should not be drawn as body geometry.

Every `BasePart` supplies `CFrame` and `Size`; `CFrame` contains both world position and orientation, and CFrame composition is ordered matrix composition ([`BasePart`](https://create.roblox.com/docs/reference/engine/classes/BasePart), [`CFrame`](https://create.roblox.com/docs/reference/engine/datatypes/CFrame)). Consequently, a body-part MVP needs the full rotation matrix for each part, not only its center position and axis-aligned size.

For ordinary rigid segmented avatars, reading each part's final world `CFrame` every frame is sufficient to place that part; the overlay does not need to replay the animation. If the implementation instead reconstructs child transforms from the joint graph, a Motor6D uses `Part0`, `Part1`, `C0`, `C1`, and the animated `Transform`. The conventional relation is:

```text
world_part1 = world_part0 * C0 * Transform * inverse(C1)
```

Roblox documents `Motor6D.Transform` as the current animation offset and recommends it over editing C0/C1 ([`Motor6D.Transform`](https://create.roblox.com/docs/reference/engine/classes/Motor6D/Transform), [`JointInstance`](https://create.roblox.com/docs/reference/engine/classes/JointInstance)). This cannot be implemented as Motor6D-only code: the Avatar Joint Upgrade uses `AnimationConstraint` for R15 player rigs in upgraded experiences, and its `Transform` is the corresponding animated offset ([`AnimationConstraint`](https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint)).

### MeshPart geometry

A custom body contour comes from `MeshPart`, not its bounding box. `MeshPart` is a `BasePart` backed by mesh content, while `TriangleMeshPart.MeshSize` reports the source mesh dimensions ([`MeshPart`](https://create.roblox.com/docs/reference/engine/classes/MeshPart), [`TriangleMeshPart`](https://create.roblox.com/docs/reference/engine/classes/TriangleMeshPart)). An external mesh renderer therefore needs, at minimum:

- vertex positions and triangle indices;
- the part's current world `CFrame`;
- scale derived from the live `Size` relative to the source `MeshSize`;
- the primitive type for non-mesh Parts (block, ball, cylinder, wedge, or corner wedge);
- a cache keyed by mesh content/version so geometry is not downloaded or decoded every frame.

Textures and materials are unnecessary for a flat wall-glow mask. They become necessary only if the desired overlay must reproduce the avatar's normal visible appearance.

Roblox's `EditableMesh` API shows the geometry data an exact renderer would require: vertices, faces, positions, bone IDs, and bone weights are separately queryable ([`EditableMesh`](https://create.roblox.com/docs/reference/engine/classes/EditableMesh)). It also demonstrates the main limitation: loading existing mesh content is permission-gated to assets owned by or explicitly shared with the relevant game/user/group, and published games require Mesh/Image API eligibility. This is not a documented universal geometry-export path for arbitrary target avatars.

### Skinned meshes and current pose

For skinned geometry, a part-level CFrame is not enough. Each vertex can reference multiple bones with weights, and the rendered position depends on the bind-pose bone transforms plus the current animated bone transforms. `EditableMesh` exposes bind-pose bone CFrames and per-vertex bone IDs/weights; `Bone.TransformedWorldCFrame` represents the current animated bone transform in world space ([`EditableMesh`](https://create.roblox.com/docs/reference/engine/classes/EditableMesh), [`Bone`](https://create.roblox.com/docs/reference/engine/classes/Bone)). Roblox explicitly marks bone animation transforms as not replicated, so exact live skinning requires access to the target client's evaluated bone state, not merely a profile outfit or animation asset.

The practical external implementation is linear-blend skinning in a WGPU vertex shader using cached bind matrices, live bone matrices, and vertex weights. This is an implementation inference from the documented geometry data, not a promise that it reproduces every internal Roblox deformation nuance.

### Accessories and layered clothing

Rigid accessories are tractable: Roblox describes them as a mesh plus an attachment, and they do not deform. Their live Handle/MeshPart world transform can be rendered like another rigid mesh ([Rigid accessories](https://create.roblox.com/docs/art/accessories), [`Attachment.WorldCFrame`](https://create.roblox.com/docs/reference/engine/classes/Attachment)).

Layered clothing is substantially harder. Roblox describes layered accessories as meshes that stretch around the body according to rigging and cage meshes. `WrapLayer` uses inner/outer cage topology and UV correspondence to deform clothing, supports layer order and binding offsets, and can receive skinning generated at runtime by Automatic Skinning Transfer ([Layered accessories](https://create.roblox.com/docs/avatar/layered-accessories), [`WrapLayer`](https://create.roblox.com/docs/reference/engine/classes/WrapLayer), [Automatic Skinning Transfer](https://create.roblox.com/docs/avatar/automatic-skinning-transfer)). `BaseWrap` also references engine-generated hidden-surface-removal data, which is Roblox-security protected ([`BaseWrap`](https://create.roblox.com/docs/reference/engine/classes/BaseWrap)).

Therefore, mesh asset IDs plus static cage assets are insufficient to guarantee the exact currently deformed clothing silhouette. Exact parity would require the post-deformation vertex state or a faithful reimplementation of Roblox's cage, autoskin, layer-order, and hidden-surface-removal pipeline.

## Occluded-only glow

Roblox's in-engine `Highlight` is the visual reference: it provides a solid fill and outline around the actual adorned geometry. Its documented depth modes are `AlwaysOnTop`, which remains visible through intervening objects, and `Occluded`, which hides behind intervening objects ([`Highlight`](https://create.roblox.com/docs/reference/engine/classes/Highlight)). There is no documented inverse "occluded portions only" mode. The requested effect is conceptually:

```text
occluded_mask = full_target_mask - visible_target_mask
glow          = blur_or_dilate(occluded_mask)
output        = occluded_mask * fill + glow
```

### Correct per-pixel external path

1. Build the same camera view-projection transform and viewport used by Roblox. Roblox documents camera `CFrame`, vertical `FieldOfView`, viewport size, and `WorldToViewportPoint`; the repository already reads a combined 4x4 projection matrix ([`Camera`](https://create.roblox.com/docs/reference/engine/classes/Camera)).
2. Render the relevant opaque scene geometry into an overlay-owned depth texture.
3. Render target avatar triangles into an occluded mask only where target depth is behind scene depth.
4. Blur/dilate that mask in one or two offscreen passes, then composite the glow and solid fill onto the transparent overlay.
5. Do not add the target itself to the scene-occluder depth pass.

This produces no glow when there is no wall and only the hidden fragments glow during partial cover. It also preserves the real triangle silhouette if exact target meshes are available.

The result is only as accurate as the replicated scene depth. Terrain, CSG, MeshParts, transparency, `CanQuery = false`, streamed-out geometry, and engine-specific render rules can diverge from a box-only scene model. Roblox itself warns that raycasts can miss streamed-out objects and visual impostors, and `CanQuery = false` excludes a part from normal raycasts ([Raycasting](https://create.roblox.com/docs/workspace/raycasting)).

### Approximate external path

If full scene depth is out of scope, sample multiple rays from the camera to points on each body part and draw the 3D avatar proxy only when all required core samples are blocked. Roblox provides the analogous in-engine operations through `Camera:GetPartsObscuringTarget()` and `WorldRoot:Raycast()` ([`Camera:GetPartsObscuringTarget`](https://create.roblox.com/docs/reference/engine/classes/Camera#GetPartsObscuringTarget), [`WorldRoot:Raycast`](https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast)). This can remove the "always glowing" bug when the samples and occluder rules are correct, but it is whole-part/whole-target classification, not per-pixel wall clipping.

## Repository gap analysis

The current repository is structurally a 2D overlay:

- `PlayerSnapshot` stores part centers and sizes but no per-part rotation, primitive type, mesh content ID, `MeshSize`, accessory list, bones, or skin weights (`src-tauri/src/services/players/player_types.rs`).
- `occlusion_glow.rs` converts each part to a screen-space min/max pair and emits `FilledRect` commands.
- `DrawCommand` contains text and 2D primitives only (`src-tauri/src/shared/frame.rs`).
- `OverlayRenderer` tessellates those commands through egui, clears a transparent color surface, and explicitly uses `depth_stencil_attachment: None` (`src-tauri/src/platform/overlay/mod.rs`).
- Visibility is center-ray classification against replicated world OBBs. It is useful as an MVP gate, but cannot generate an exact partially occluded silhouette.

That means the fix is not another change inside the existing rectangle helper. A real 3D path requires a separate mesh batch and WGPU render pipeline.

## Recommended staged implementation

### Stage 1 — true 3D OBB/body-part MVP

- Add each body part's live rotation matrix and primitive type to the reader snapshot.
- Preserve the existing R6/R15 part-name discovery and ignore `HumanoidRootPart` in the visible mesh.
- Add a native `MeshInstance` frame batch containing model matrix, primitive/proxy mesh key, and glow color.
- Add a dedicated WGPU 3D pipeline with vertex/index buffers and an overlay-owned depth texture; keep egui for labels, box, health, and line.
- Render block/cylinder/sphere primitives according to actual Part shape. For `MeshPart`, begin with a neutral capsule or canonical R6/R15 proxy, clearly labeled approximate.
- Gate the mask using multi-sample part visibility. Unknown or stale visibility must produce no wall glow.

This stage is the right immediate answer to "not skeleton and not boxes": it is posed 3D geometry, but it must not be advertised as the target's exact avatar.

### Stage 2 — authorized exact rigid meshes

- For owner-controlled test assets, build an offline mesh cache from authorized glTF/FBX or supported Asset Delivery content.
- Use asset content/version as the cache key and retain vertices/indices only for the flat silhouette path.
- Support rigid body MeshParts and rigid accessory MeshParts with live model matrices.

Roblox's Open Cloud Asset Delivery endpoints retrieve assets by ID using API-key or OAuth authentication, while Roblox recommends supported authenticated Open Cloud endpoints over legacy APIs ([Assets API](https://create.roblox.com/docs/cloud/reference/features/assets), [Open Cloud](https://create.roblox.com/docs/cloud)). This should be used only for assets the user is authorized to access.

### Stage 3 — skinning and exact occlusion

- Add bone hierarchy, bind pose, vertex bone IDs/weights, and live transformed bone matrices.
- Skin vertices on the GPU.
- Add a scene-depth prepass from actual primitives/meshes and generate the per-pixel occluded mask.
- Add separable blur/dilation for glow radius and intensity.

### Stage 4 — layered clothing only if exact runtime data exists

Do not promise exact layered-clothing silhouettes from Marketplace asset IDs. Roblox Studio's glTF exporter supports meshes, rigging, skinning, cages, and FACS only when the user has export permission; it explicitly cannot export Avatar Marketplace assets and warns that layered clothing may not deform correctly outside Roblox ([3D glTF export](https://create.roblox.com/docs/art/modeling/gltf-export)). Treat exact layered clothing as unsupported unless an authorized in-engine/test bridge supplies already deformed geometry.

## Product recommendation

Keep the setting surface simple:

- **Wall Check** — enable occluded-only rendering.
- **Wall Glow Color** — fill/glow color.
- **Glow Strength** — optional combined radius/intensity control.

Do not expose "Photon" or a geometry-mode selector. Internally, use the best available geometry tier (exact mesh, canonical proxy, then primitive proxy) and expose capability/status only for diagnostics. Most importantly, fail closed: when scene visibility is unknown, stale, or unsupported, draw no wall glow rather than leaving it permanently visible.
