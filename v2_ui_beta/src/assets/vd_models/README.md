# Violence District preview models

These untextured OBJ meshes are bundled by Vite for the A7OMIC preview carousel.
They do not require a running game or the user's asset cache.

The sibling manifests record each capture from the verified live Violence District
session. Native transforms and resident asset geometry were exported without
substituting missing remote meshes. The killer's standard `SpecialMesh` head uses
`content/avatar/heads/head.mesh` from the same installed client, with its captured
scale. The capture helper bounds that head lookup to the observed client version
and `MeshType` value. The dropped pallet preview rotates the captured pallet.

The current bundle contains survivor, killer, pallet, and exit-gate interaction
geometry. Generator and hook captures remain incomplete and are excluded from the
carousel. The exit-gate model is the lever assembly used by the native ESP.

Capture entry point: `world_observer::__model_export::export_live_vd_models`
(an ignored native test). Temporary captures remain under `work/vd_model_capture`.
