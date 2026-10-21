# Roblox model capture

This tool persistently copies one currently loaded Roblox `Model` and all of its 3D descendants. It combines read-only live transforms with geometry from the local Roblox cache and does not modify the client.

Run it from the repository root with a model name:

```powershell
pwsh -NoProfile -File tools/roblox_model_capture/__run.ps1 "Generator"
```

A plain selector is a case-insensitive exact model name. A selector containing `/` or `\` matches the end of the full instance path:

```powershell
pwsh -NoProfile -File tools/roblox_model_capture/__run.ps1 "Workspace/Map/Generator"
```

When multiple models match, use the zero-based `-Index` shown by the capture order. A fixed output directory can also be supplied:

```powershell
pwsh -NoProfile -File tools/roblox_model_capture/__run.ps1 "Generator" -Index 1 -Output outputs/roblox_models/generator
```

The command waits up to ten minutes for the selected model to appear with at least one 3D descendant. Use `-WaitSeconds 0` to fail immediately. Use `-KeepWork` only when the intermediate capture and cache-match JSON files are needed for diagnosis.

Each successful run contains:

- `model.obj`, the assembled persistent model
- `model.preview.png`, a solid-face preview
- `model.manifest.json`, source paths, part counts, geometry confidence, and unresolved meshes
- `geometry/*.mesh`, original matched Roblox cache payloads
- `geometry/*.obj`, decoded cache geometry

`bounds_exact`, `live_cache_shape`, and `shape_inferred` describe how a live `MeshPart` was associated with cached geometry. Native Roblox primitives are generated from their real primitive type. Unresolved mesh assets are recorded and omitted instead of being replaced with fake boxes. Fully transparent descendants are also omitted.

Requirements:

- a running `RobloxPlayerBeta.exe` session with the model loaded
- the repository's existing `apps/frontend` dependencies, including Three.js's Draco decoder
- Python with NumPy and Pillow
- Node.js
