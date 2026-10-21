# Blood trace observation research

Status: unresolved object schema. Do not implement blood classification from these publisher claims alone.

## Evidence checked

- [Rak publisher listing](https://scriptblox.com/script/CURE-Violence-District-Rak-Hub-or-Auto-Parry-and-Advanced-ESP-225192) advertises Blood Effect ESP.
- Its [public raw loader](https://rawscripts.net/raw/CURE-Violence-District-Rak-Hub-or-Auto-Parry-and-Advanced-ESP-225192) references `https://www.rak-hub.xyz/vd.lua`.
- On September 7, 2026, the web reader could not open that payload. A separate ordinary HTTP read returned HTTP 403 Forbidden. No script was executed and no authentication or access restriction was bypassed.
- The inspected [pinned Neko source](https://github.com/nyatoru/sdfkjsdjfghsdfhsdjfgsdjkfskfjskdfhkjdsfhkdjsfhksdhfkisd/blob/e0c4d3e6294b62da58681b6232809159b231acc4/Neko_HubGui/LogicFunction.lua) contained no text matches for blood, bleed, flask, ammo, reload, poison, or corrupt. This is a bounded textual result, not proof that every source or game mechanic lacks those features.
- The three previously inspected local FIKO, BOLONG, and VdLigit payloads did not establish a blood object identity/lifetime contract. Broad GitHub searches returned unrelated matches and supplied no additional usable schema.

## Required observation contract

Before producing a blood marker, establish the actual current object's class, name, ancestry, spatial representation, and lifecycle through a readable source or controlled observation. Preserve map identity and object generation. An existing trace at discovery has an unknown creation time unless the game exposes one.

Keep `first_seen_at` separate from a game-owned creation timestamp. Time since first observation is a lower bound on age, not the trace's true age. Do not refresh creation time whenever position or appearance is reread.

Unknown owner must remain unknown. Proximity to a player, red appearance, an arbitrary object name, or a publisher's ESP label does not establish identity or ownership. A historical trace must never become a live player target or current player position.

## Next useful evidence

Obtain a readable publisher implementation or observe controlled trace appearance, persistence, fading, disappearance, and map replacement. Compare against unrelated red particles and decorative decals. Record pre-existing traces separately from traces first observed during creation.

Until those observations establish the schema, retain this requirement as research pending. HTTP 403 is a source-access limitation, not evidence that external blood observation is impossible.
