# DLSS 5 external feasibility research

**Research date:** 2026-09-14  
**Scope:** Windows, owner-controlled Roblox session, Fatomic capture-only architecture, no hook, no injection, no implementation.

## Verdict

A fully external, capture-only, no-hook/no-injection Roblox pipeline cannot honestly be called official DLSS 5. It can be a **DLSS-like external presentation pipeline**, but it cannot reproduce the DLSS 5 integration contract or recover the renderer data that a desktop capture has already discarded.

NVIDIA describes DLSS 5 as a final rendering stage inside an existing game pipeline. It consumes the engine-rendered frame and motion vectors, uses the engine frame's authored geometry, textures, lighting buffers and temporal state as its foundation, and runs locally on GeForce RTX 50 Tensor Cores. NVIDIA explicitly says that the quality of the result depends on the fidelity of those source inputs and that DLSS 5 extends, rather than replaces, the traditional rendering pipeline ([DLSS 5 announcement](https://www.nvidia.com/en-us/geforce/news/dlss5-breakthrough-in-visual-fidelity-for-games/), [DLSS 5 product description](https://www.nvidia.com/en-eu/geforce/news/dlss-5-3d-guided-neural-rendering/), [NVIDIA ADLR research](https://research.nvidia.com/labs/adlr/DLSS5/)).

The locally verified RTX 5070 is therefore a sufficient **GPU generation baseline**, not sufficient integration. Fatomic does not own Roblox's color buffer, depth, engine motion vectors, lighting buffers, semantic masks, or present call. The current backdrop path is also approximately 10 Hz (`100 ms` interval), while the supplied primary display is 2560x1440 at 479 Hz, or about 2.09 ms per display frame.

## What DLSS 5 actually requires

| Contract | Official description | Consequence for a capture-only client |
| --- | --- | --- |
| Source frame | The engine-rendered color frame is the foundation; NVIDIA also describes authored geometry, textures, lighting buffers, albedo, detailed lighting and surface normals as renderer-grounded information. | A final desktop image is too late and contains only the composed color result. It cannot restore discarded depth, material, normal, lighting or semantic information. |
| Motion and history | DLSS 5 is conditioned on engine motion vectors and carried temporal state. NVIDIA calls out a strict one-frame-in/one-frame-out path and temporal stability based on engine motion vectors. | Image-to-image optical flow can be an approximation, but it is not the engine's per-object motion vector field and cannot resolve every occlusion, disocclusion, transparency or UI case. |
| Pipeline position | DLSS 5 is the final rendering stage of the host game's graphics pipeline, before the host presents the result. | A separate overlay can add pixels, but it cannot rewrite Roblox's already-presented pixels. Replacing the whole image requires an opaque presentation window or another display path. |
| Integration | NVIDIA documents Streamline or the Unreal Engine 5 plugin as the developer integration route. Streamline sits between the game and render API and requires the application to identify resources and where the feature runs. | A process that only sees a captured desktop frame is outside that integration boundary. |
| Hardware | NVIDIA says DLSS 5 runs locally on a single GeForce RTX 50 Series GPU, up to 4K, using Tensor Cores. | The RTX 5070 clears this hardware-generation condition, but hardware does not create missing engine resources. |
| Controls | DLSS 5 exposes model selection, Structure/Tone Intensity, semantic AI masking and engine-level masks. | Those controls depend on game/engine cooperation. A screenshot-only client has no authoritative object/material mask to pass. |

The regular public Streamline DLSS guide makes the boundary concrete: `slInit` is called before DXGI/D3D initialization, the host supplies its device, and the host tags depth, motion vectors, render-resolution input color, final-resolution output color and (optionally) exposure for a frame ([Streamline DLSS guide](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.1/docs/ProgrammingGuideDLSS.md)). These are host-renderer resources, not handles that Windows capture can infer from a screenshot.

Streamline's manual-hooking guide also lists swap-chain and present hooks and requires `presentCommon()` every frame ([manual hooking guide](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.1/docs/ProgrammingGuideManualHooking.md)). Using that path against Roblox would be a hook/interposer integration, not a fully external pipeline.

## Public SDK status on 2026-09-14

DLSS 5 is now a shipped product feature in NBA 2K27 and GeForce NOW for GeForce RTX 50 GPUs ([NVIDIA availability announcement](https://www.nvidia.com/en-eu/geforce/news/dlss-5-3d-guided-neural-rendering/)). Public distribution is more limited than the game feature:

1. The official Streamline changelog for 2.14.0 says it added DLSS 3D-Guided Neural Rendering through a new `sl.dlss_nr` plugin ([official changelog](https://raw.githubusercontent.com/NVIDIA-RTX/Streamline/main/changelog.txt)).
2. Streamline 2.14.1 is publicly released ([official release](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.1)). I inspected its current public source tree and the Windows SDK ZIP manifest on 2026-09-14: the tree has the ordinary DLSS headers/guides, but no `sl_dlss_nr.h` or NR programming guide; the Windows package manifest had no `sl.dlss_nr.dll` or `nvngx_dlssnr.dll`.
3. The separate public NVIDIA DLSS SDK 310.9.1 release contains the normal DLSS, DLSSD and DLSSG SDK surface, but no DLSS NR artifact in its public tag/release ([DLSS 310.9.1 release](https://github.com/NVIDIA/DLSS/releases/tag/v310.9.1)).

This does not prove that NVIDIA's shipped game integration is impossible or that a future SDK cannot expose the feature. It does mean there is no confirmed public, drop-in DLSS 5 neural-rendering DLL/API that Fatomic can load against a captured Roblox image today. The normal public Streamline/DLSS SDK is not an external screen filter.

## Fatomic architecture versus the contract

| Needed by DLSS 5 / a host integration | Current Fatomic evidence | Gap |
| --- | --- | --- |
| GPU-resident source color at the renderer's post-processing point | [`glass.rs`](../../apps/desktop/src/platform/glass/mod.rs#L307) creates `DxgiDuplicationApi` in BGRA8 mode, crops the desktop frame and then calls [`copy_pixels`](../../apps/desktop/src/platform/glass/mod.rs#L341). | This is a composed desktop copy, not Roblox's source color resource. The current path copies to CPU memory and encodes a WebView backdrop. |
| Engine motion vectors, depth, exposure, lighting, normals and semantic/engine masks | No such Roblox render resources are exposed by the current capture path or overlay. | Nothing in a screenshot can recreate the authoritative per-object vectors or hidden surface data. Optical Flow can only estimate image-space motion. |
| Host swap chain / present boundary | [`overlay.rs`](../../apps/desktop/src/platform/overlay/mod.rs#L26) owns a separate `wgpu::Surface`; it acquires its own texture and calls [`texture.present()`](../../apps/desktop/src/platform/overlay/mod.rs#L205). | The WGPU surface is Fatomic's window, not Roblox's swap chain. A transparent overlay can add UI/geometry but cannot replace the underlying Roblox frame. |
| Full-rate capture and presentation | [`glass.rs`](../../apps/desktop/src/platform/glass/mod.rs#L32) defines a 100 ms interval, waits with that timeout and sleeps again at [`glass.rs`](../../apps/desktop/src/platform/glass/mod.rs#L329-L347). | This is about 10 Hz and unsuitable for a 479 Hz interactive image path. It also adds CPU copy, encoding and WebView handoff latency. |
| Capture exclusion / streamproof policy | Fatomic applies `WDA_EXCLUDEFROMCAPTURE` to its own top-level windows in [`streamproof/mod.rs`](../../apps/desktop/src/platform/streamproof.rs#L6-L44). | Windows display affinity protects or excludes the caller's own window. It does not grant access to Roblox's render target, create a second Roblox camera, or modify another process's pixels ([Microsoft `SetWindowDisplayAffinity`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)). |

The RTX 5070 and a high-refresh display make a future GPU path plausible, but they do not change these resource and presentation boundaries.

## Architecture matrix

| Path | Fully external? | DLSS 5 identity | Feasibility | Main limitation |
| --- | ---: | ---: | --- | --- |
| Roblox/engine-native Streamline integration | No, requires Roblox/engine cooperation | Yes, if NVIDIA's NR payload and the engine contract are available | Technically correct path, but not available to Fatomic without an authorized Roblox integration | Requires engine color/motion/depth/temporal data and host present integration |
| Current transparent Fatomic WGPU overlay | Yes | No | Already feasible for Fatomic UI and reconstructed external geometry | It only composites over Roblox; it cannot change the base frame or create DLSS 5 lighting |
| GPU capture -> NIS -> opaque borderless replacement window | Yes, without hooks | No; spatial only | Practical external prototype if capture and presentation are GPU-resident | Captured image is final/tone-mapped/composited; NIS has no depth or motion input and replacement adds frame age/input-window complexity |
| GPU capture -> Optical Flow -> custom temporal filter/model -> opaque replacement | Yes, without hooks | No; DLSS-like at most | Research prototype, not a product-equivalent DLSS 5 path | Flow is estimated from two images; camera motion, occlusion, particles, transparency and HUD can produce ghosts, tearing or swimming |
| Streamline interposer/manual hooks against Roblox | No | Potentially, if the target accepts it and a usable NR plugin is supplied | Outside the requested boundary and current Fatomic architecture | It is explicitly a swap-chain/present integration or hook path, not capture-only |

## Windows capture choices

* **DXGI Desktop Duplication** returns a frame-by-frame desktop image in a DXGI surface, always `DXGI_FORMAT_B8G8R8A8_UNORM`, with dirty/move rectangles and pointer metadata. It can be processed on the GPU, which is useful for a lower-latency replacement pipeline, but it remains the composed desktop image rather than Roblox's renderer resources ([Microsoft Desktop Duplication API](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api)).
* **Windows.Graphics.Capture** can capture a user-selected display or application window into a `Direct3D11CaptureFramePool` and D3D11 surface. It is a cleaner GPU-resident capture option than Fatomic's current CPU/WebView backdrop, but it still supplies captured frame surfaces, not engine motion vectors/depth/semantic buffers ([Microsoft screen capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture)).
* To replace Roblox's image, the processed result must be shown in an opaque borderless window, a separately controlled display/composition path, or a cooperative game render target. A transparent WGPU overlay cannot overwrite pixels behind itself. An opaque replacement also has to solve frame synchronization, cursor/HUD handling, focus/input routing and one-or-more-frame presentation age.

## External alternatives

### NVIDIA Image Scaling

NVIDIA Image Scaling SDK 1.0.3 is an MIT-licensed spatial scaler and sharpening implementation. Its documentation says it runs as post-processing after tone mapping and takes color textures through SRV/UAV resources; it has no depth, motion-vector or temporal-history contract ([NVIDIA Image Scaling SDK](https://github.com/NVIDIAGameWorks/NVIDIAImageScaling/blob/main/README.md)). It is the most realistic NVIDIA-branded external alternative for a captured image:

`capture color -> GPU texture copy -> NIS scaler/sharpen -> opaque replacement presentation`

That is useful for sharpening or upscaling a lower-resolution source. Capturing an already display-sized 2560x1440 desktop and then running NIS at 2560x1440 is sharpening, not DLSS-style performance scaling. NIS cannot add the engine-grounded lighting/material generation that defines DLSS 5.

### NVIDIA Optical Flow SDK

The Optical Flow SDK computes relative pixel motion between images and supports tracking or frame interpolation use cases ([NVIDIA Optical Flow SDK](https://developer.nvidia.com/optical-flow-sdk)). It can supply an image-space motion estimate for a custom temporal filter, but it does not provide Roblox's engine motion vectors, depth, albedo, normals, object IDs, semantic masks or carried DLSS 5 temporal state. A custom model would still have to be designed, trained and validated.

The expected failure cases are the normal screen-space limits: disocclusion has no newly visible source pixels, multiple objects can share an apparent pixel motion, camera and object motion can be ambiguous, and particles, transparency, UI, cursor and post-processing do not behave like opaque world geometry. Optical Flow therefore supports a **DLSS-like experiment**, not an official DLSS 5 implementation. Check the current SDK/driver support matrix before relying on Optical Flow for the local RTX 5070; the public overview explicitly lists Turing, Ampere, Ada and future NVIDIA architectures rather than promising every driver combination.

## Latency and image-quality limits

At 479 Hz, one display period is approximately 2.09 ms. A capture-only replacement cannot be earlier than the frame becoming available to the capture API, and then still needs GPU copy, NIS/custom inference and presentation. A one-frame pipeline can therefore start with roughly one frame of source age even before queueing, compositor and window scheduling. The existing 100 ms interval is two orders of magnitude slower than the display cadence and must not be used as gameplay evidence.

The larger limitation is information loss, not only milliseconds. Desktop capture sees the final composed color image. It cannot separate HUD/UI from world color unless another API or application-specific mask exists, and it cannot recover depth or hidden geometry after composition. A temporal algorithm that substitutes optical flow for engine vectors should be expected to fail first at occlusion boundaries, fast camera turns, thin geometry, transparency, particles and text. Streamline's own DLSS resource contract explains why: depth/motion/color resources have to be tagged with the right extent and lifetime, and the renderer must call into the present path every frame ([DLSS guide](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.1/docs/ProgrammingGuideDLSS.md), [manual hooking guide](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.1/docs/ProgrammingGuideManualHooking.md)).

## Recommendation

Do not label a capture-only result “DLSS 5.” The accurate product name would be **external neural upscale/temporal enhancement** or **DLSS-like capture presentation**.

If the project later chooses to prototype the external alternative, the defensible sequence is:

1. Replace the current CPU/WebView backdrop path with GPU-resident Windows.Graphics.Capture or DXGI duplication and a latest-frame-only handoff.
2. Present the processed result in a dedicated opaque borderless window; keep the existing transparent WGPU overlay as an optional separate overlay layer.
3. Add NIS first as a deterministic spatial baseline, then measure capture age, GPU copy, inference, present p50/p95 and dropped frames at the supplied 479 Hz display mode.
4. Treat Optical Flow and any custom temporal model as experimental, with explicit artifact tests for camera turns, occlusion, particles, transparency, HUD and cursor.
5. Revisit official DLSS 5 only if Roblox or another authorized engine boundary exposes the required render resources and NVIDIA publishes a usable `sl.dlss_nr`/DLSS 5 developer payload.

That prototype could be useful, but under the requested fully external/no-hook/no-injection constraint it remains a capture-and-representation system, not DLSS 5.

