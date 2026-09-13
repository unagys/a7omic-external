# 3D preview models

All bundled 3D preview assets live under this directory. `avatars` contains frozen
player scene bundles and retained OBJ captures. `violence_district` contains the
world model assets used by the Violence District preview carousel. They do not
require a running game or the user's asset cache.

The Generator scene contains captured live transforms, full-detail resident or
asset-id-cached geometry, verified first-LOD geometry from the same Roblox cache
batch, and the referenced official SurfaceAppearance texture assets. The Pallet
scene contains all ten asset-id-cached meshes with their original UVs and its
matched full-resolution Roblox texture. Each manifest records the proof and hashes
used for every mesh and texture. The window is exact live primitive geometry. The
exit-gate model is the exact lever assembly used by the native ESP. The dropped
pallet preview reuses the Pallet scene with a fixed local rotation.

The hook OBJ is representative geometry whose manifest retains its unresolved
count. The hatch is representative procedural geometry because no hatch was
spawned in the verified session. These assets must not be presented as exact
captures.

Capture entry point: `world_observer::__model_export::export_live_vd_models`
(an ignored native test). Task-specific capture evidence and builders remain under
`work/__avatar_preview_fix` and `work/__vd_exact_preview`.
