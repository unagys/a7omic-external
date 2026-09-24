# DLSS 5, Lossless Scaling, and external depth-stack research

**Research date:** 2026-09-15  
**Scope:** owner-controlled RobloxPlayerBeta on Windows, RTX 5070, 2560x1440 at 479 Hz. No Roblox hook, injection, memory read/write, patching, or bypass guidance.

## Identification: “Lossless Proxy”

**Confidence: high, approximately 95%.** The exact public project matching the phrase and the proposed Lossless Scaling dependency is [FrankBarretta/LosslessProxy](https://github.com/FrankBarretta/LosslessProxy). Its README calls it an unofficial add-on manager and transparent DLL proxy for Lossless Scaling. It renames the original `Lossless.dll`, forwards Lossless exports, and loads add-ons through hooks in the Lossless Scaling process. Its public SDK exposes host logging/configuration and, in the current source, borrowed D3D11 device/context access plus compute `Dispatch` and shader/resource hooks ([host interface](https://raw.githubusercontent.com/FrankBarretta/LosslessProxy/main/LosslessProxy/sdk/include/lsproxy/ihost.h), [add-on exports](https://raw.githubusercontent.com/FrankBarretta/LosslessProxy/main/LosslessProxy/sdk/include/lsproxy/addon_exports.h)).

It is **not** a Roblox capture bridge. I found no public frame-surface, depth, motion-vector, semantic-mask, neural-model, or IPC contract in that repository. The proxy runs in `LosslessScaling.exe`; it does not recover Roblox renderer resources and does not make a desktop capture equivalent to an engine render target.

Do not confuse it with:

- [Lossless Scaling](https://store.steampowered.com/app/993090/Lossless_Scaling/), the official THS product.
- [LSP-Windowed](https://github.com/FrankBarretta/LSP-Windowed), a separate unofficial add-on that hooks DXGI monitor enumeration and presents a virtual monitor to Lossless Scaling.
- [dlss5-anywhere](https://github.com/Won-Cafe/dlss5-anywhere), a community guide/scripts repository that names LosslessProxy and LSP-Windowed as dependencies. It is not the proxy and is not NVIDIA software.

The LosslessProxy repository itself disclaims affiliation, endorsement, and support by Lossless Scaling and warns that use may conflict with the product's terms or license. Treat it as reverse-engineered community software, not an official Lossless Scaling developer interface.

## Official Lossless Scaling boundary

The [official product page](https://losslessscaling.com/) and [Steam listing](https://store.steampowered.com/app/993090/Lossless_Scaling/) describe windowed/borderless scaling and proprietary ML frame generation (LSFG), with LS1, FSR, NIS, integer, Anime4K, and other scaling modes. The official [developer announcement for the DXGI capture API](https://steamcommunity.com/app/993090/discussions/0/4209246056405471570/) describes an internal capture path that ties Lossless Scaling to the game framerate. The [official news archive](https://losslessscaling.com/news/) describes LSFG multipliers, Flow/Resolution Scale, UI detection, and queue targets.

Those are product features, not a supported public plug-in ABI. As of this date I found no official Lossless Scaling SDK that lets an external program submit arbitrary color/depth/motion resources or intercept a Roblox render target. `LosslessProxy` is the public project that uses the word “proxy,” but it is unofficial and its ABI is for add-ons inside Lossless Scaling, not a capture/proxy service for arbitrary render data.

For LSFG, queue target `0` is the unbuffered, lowest-latency mode, while higher queue targets trade more stability for additional buffering. LSFG 3's official examples show high multipliers such as roughly `60 x 8 = 480`, but this is frame interpolation and pacing guidance, not DLSS 5 neural rendering or a guarantee that a particular RTX 5070 setup can sustain 479 Hz.

## Proposed external block diagram

```text
RobloxPlayerBeta (unchanged)
  -> Windows.Graphics.Capture or DXGI Desktop Duplication
       -> composed GPU frame + timestamp (normally BGRA8; no engine depth/motion/semantic data)
       -> latest-frame-only GPU handoff
            -> monocular 2D depth estimate
            -> image segmentation and heuristic HUD/cursor mask
            -> NVIDIA Optical Flow or another image-space flow estimate
            -> temporal history and reprojection
            -> custom neural relighting/material synthesis
            -> optional LSFG or custom frame generation
       -> opaque borderless replacement presenter
            + optional transparent Fatomic overlay as a separate layer

LosslessScaling.exe (optional, separate branch)
  -> unofficial LosslessProxy -> Lossless_original.dll + add-ons
       (D3D11/shader/Dispatch hooks inside Lossless Scaling; no public Roblox resource bridge)
```

Windows capture can provide a GPU surface and a frame timestamp. [Windows.Graphics.Capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) supplies application/display frames through a D3D11 frame pool. [DXGI Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) supplies a desktop image surface, normally `DXGI_FORMAT_B8G8R8A8_UNORM`, with dirty/move and pointer metadata. Both see the final composed image. A transparent overlay can add pixels but cannot replace Roblox's already-presented base image, so full-frame processing needs an opaque replacement window or a cooperative render target.

## Input/output comparison

| Stage | What an external stack can produce | DLSS 5 / native-renderer requirement | Assessment |
| --- | --- | --- | --- |
| WGC/DXGI capture | Composed color surface and timing | Engine color at the intended render stage, plus renderer-owned resources | Feasible capture input, but too late and information-poor for parity |
| LosslessProxy | Lossless-process D3D11 device/context, Dispatch callbacks, and shader/resource interception | Host device, tagged resources, and feature evaluation at the game's present boundary | Add-on ABI only; no public depth, motion, or capture-frame bridge |
| Monocular 2D depth | Relative/ambiguous depth inferred from pixels | Authoritative engine depth and hidden-surface geometry | Useful heuristic for reprojection/occlusion, not ground truth |
| Segmentation and HUD masking | Pixel/object classes inferred from the final image | HUD-less color plus application/semantic masks and UI handling | Helpful approximation; text, transparency, particles, and UI remain ambiguous |
| Optical Flow | Image-space motion between frames; NVIDIA Optical Flow can be used as a hardware-assisted estimate ([SDK](https://developer.nvidia.com/optical-flow-sdk)) | Engine per-object motion vectors with correct frame state and semantics | Viable external experiment, but fails at disocclusion, occlusion, camera turns, and mixed/UI pixels |
| Temporal history | Reprojected prior images and confidence heuristics | Engine frame index, motion, depth, valid resource lifetime, and temporal state at present | Can reduce noise or ghosting, but cannot recreate missing samples or authoritative motion |
| Neural relighting/material generation | Predicted lighting/material detail from color, estimated depth, flow, masks, and history | DLSS 5's proprietary 3D-guided model grounded in geometry, albedo, detailed lighting, normals, textures, and artist intent | Research-only approximation. No public model/weights/API establishes equivalence |
| LSFG or custom frame generation | Intermediate frames from image history/flow | DLSS 5 3D-Guided NR is a final one-frame-in/one-frame-out rendering stage, not interchangeable with external interpolation | May improve perceived smoothness, but chaining generators can multiply artifacts and latency |
| Presentation | Processed image in an opaque replacement window | Native final stage before the game's own swap-chain present | Technically possible externally, but adds capture age, focus/input/cursor/HUD synchronization, and compositor risk |

## NVIDIA DLSS 5 and public SDK status

NVIDIA's [DLSS 5 announcement](https://www.nvidia.com/en-eu/geforce/news/dlss-5-3d-guided-neural-rendering/) says 3D-Guided Neural Rendering uses the engine-rendered frame as its foundation, including artist-authored geometry, textures, and lighting buffers. NVIDIA describes color and engine motion vectors, recognition of albedo, detailed lighting and surface normals, deterministic temporal behavior, a strict one-frame-in/one-frame-out path, millisecond execution, and integration through Streamline or the UE5 plugin. NVIDIA says DLSS 5 shipped in NBA 2K27 and GeForce NOW for RTX 50 GPUs.

The public [Streamline DLSS-G guide](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.1/docs/ProgrammingGuideDLSS_G.md) makes the general integration boundary concrete: the host tags depth, motion vectors, render-resolution input color, final-resolution output color, per-frame constants, and valid lifetimes before the host's present path. That is renderer cooperation, not a screenshot filter.

The [Streamline 2.14.0 changelog](https://raw.githubusercontent.com/NVIDIA-RTX/Streamline/main/changelog.txt) names a new `sl.dlss_nr` plug-in for 3D-Guided Neural Rendering. I inspected the current public [2.14.1 release](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.1), its source tree, and the public Windows package manifest on 2026-09-15. They contain ordinary DLSS/DLSS-G surfaces but no confirmed `sl.dlss_nr.dll`, `sl_dlss_nr.h`, NR programming guide, or equivalent drop-in runtime. The public [DLSS 310.9.1 release](https://github.com/NVIDIA/DLSS/releases/tag/v310.9.1) likewise exposes the normal DLSS/DLSSD/DLSSG SDK surface, not a confirmed NR package. This does not rule out closed or game-shipped NVIDIA components. It means there is no confirmed public drop-in DLSS 5 neural-rendering API for an arbitrary captured Roblox image.

## Feasibility and anti-cheat matrix

| Mechanism | External to Roblox? | Practical result | DLSS 5 parity | Roblox/client-integrity surface |
| --- | ---: | --- | ---: | --- |
| Stock Lossless Scaling with WGC/DXGI and LSFG | Yes | Windowed/borderless scaling and interpolation | No | Lower client-modification exposure when Roblox is never opened or modified; no Roblox allowlist or ban guarantee |
| LosslessProxy add-on ABI | Yes to Roblox, in-process to Lossless Scaling | LS add-on, D3D11/shader/Dispatch access | No | Modifies the Lossless Scaling process through an unofficial reverse-engineered proxy; product ToS/license and support risk; not a Roblox safety exemption |
| LSP-Windowed | Yes to Roblox, in-process to Lossless Scaling | Virtual-monitor/windowing compatibility | No | Undocumented DXGI behavior in Lossless Scaling; higher app/support uncertainty; not a Roblox allowlist |
| WGC/DXGI -> NIS/LS1 -> opaque presenter | Yes | Deterministic spatial scaling/sharpening baseline | No | No Roblox code access, but third-party presentation can still be unsupported or treated as interference |
| Capture -> 2D depth + masks + Optical Flow + temporal model | Yes | Research-grade screen-space enhancement | No | Lower client-modification exposure, but output that reveals hidden objects or supplies an unfair advantage can still be cheating under Roblox policy |
| Capture -> custom relighting/material model | Yes | Experimental neural post-process | No | Same lower process-modification boundary, with the same policy and unfair-advantage uncertainty |
| Roblox render hook, DLL injection, memory access, or Streamline interposer | No | Potential native resource access | Potentially, if authorized and an NR payload exists | High modified-client risk and outside this scope. No implementation or evasion guidance |

Roblox's [official modified-client announcement](https://devforum.roblox.com/t/an-update-on-automated-action-against-modified-clients/3640609) includes official-client runtime modification by external tools in its definition and warns of enforcement up to termination. The [Community Standards](https://about.roblox.com/en-au/community-standards) also prohibit cheating. A zero-process-access capture path is materially lower risk at the client-integrity boundary, not guaranteed safe or approved.

## Latency at 2560x1440, 479 Hz, RTX 5070

The display budget is `1000 / 479 = 2.0877 ms` per output frame. Capture cannot expose a frame before Roblox and the compositor have produced it. Even an unbuffered path still has source availability, capture synchronization, GPU copy/inference, and present work. Missing one refresh interval adds about 2.09 ms of age. LSFG queue target `0` minimizes intentional buffering, while queue targets `1` and `2` trade latency for stability.

There is no credible public measurement for this exact RTX 5070 stack. NIS-only or simple flow experiments may fit a 479 Hz budget only with a fully GPU-resident path and favorable content. Full-resolution depth estimation, segmentation, flow, temporal reprojection, and neural relighting are multiple synchronized passes. Sustained 479 Hz with DLSS5-like relighting is therefore unverified and unlikely to be a defensible claim without a focused benchmark. NVIDIA's reported RTX 5070 figure of up to 260 FPS at 1440p in NBA 2K27 is game-specific DLSS 5 throughput, not latency evidence for this external pipeline.

Measure capture age, GPU copy, each model pass, present p50/p95, dropped frames, and artifact cases at the attached display. Do not infer smoothness from a build, a running Roblox process, or an idle screenshot.

## Blunt verdict

**Lossless Scaling + LosslessProxy + 2D depth can be a useful external post-process/frame-generation prototype. It cannot provide exact DLSS 5 behavior for RobloxPlayerBeta.** LosslessProxy is not a magic capture interface. A desktop image has already discarded the engine geometry, depth, motion vectors, lighting/material buffers, semantic masks, temporal state, and native present boundary that DLSS 5 relies on. Optical Flow, monocular depth, segmentation, history, and learned relighting can approximate selected effects, with visible failure cases and extra latency, but 100% parity requires authorized renderer integration and a usable NVIDIA NR payload. The defensible safe scope is capture-only, no Roblox process access, no unfair-advantage features, and measured external presentation. Call the result **external neural post-processing** or **DLSS-like capture presentation**, never DLSS 5.
