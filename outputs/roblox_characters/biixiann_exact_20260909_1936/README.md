# Character cache snapshot

This package combines a read-only live character snapshot with payloads copied from the Roblox cache that existed during capture. `character.cache.manifest.json` records the initial cache matches. `model.manifest.json` additionally records the exact cached shirt, pants, and face payloads, the installed Roblox compositor meshes used to bake the classic clothes, and the neutral R15 attachment pose. `exact_resident` geometry was read from Roblox's current typed mesh cache and identity-checked by asset ID before and after each read.

Use `recreate_avatar.lua` in Roblox Studio to recreate the account avatar from the captured catalog description. The live hierarchy remains in `model.snapshot.json`, neutral assembled geometry is in `model.obj`, and original cache wrappers plus extracted payloads are under `cache_payloads/`. `model.preview.png` renders the final textured front and back views.
