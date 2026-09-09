# Character cache snapshot

This package combines a read-only live character snapshot with payloads copied from the Roblox cache that existed during capture. `character.cache.manifest.json` records how every saved cache payload was matched. `content_sha256` is exact; geometry matches retain the model exporter's stated confidence and are not silently upgraded to exact.

Use `recreate_avatar.lua` in Roblox Studio to recreate the account avatar from the captured catalog description. The live hierarchy remains in `model.snapshot.json`, assembled geometry is in `model.obj`, and original cache wrappers plus extracted payloads are under `cache_payloads/`.
