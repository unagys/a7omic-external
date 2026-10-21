# Blade Ball sword model and effect capture

## Boundary

Development capture on 2026-10-12 used the user-authorized Potassium client PID 28096 in universe 4777817887. Captures read already loaded source modules, existing event connections, and the loaded sword catalog. A pure native codec decoded retained bytes for an independent oracle. No equip function, parry input, callback hook, certificate change, client restart, or visual mutation was used. Potassium and captured Luau are development evidence only; the delivered A7OMIC path must remain external.

The shared asset proxy and client trust lifecycle are owned by the `Tentukan UI Avatar Changer` chat. Blade Ball owns the Rust resource adapter and packed-model decoder. Neither Blade Ball owner starts a proxy or constructs a native sword.

## Verified data and scripts

The loaded collection cache contains 2,858 sword metadata entries. Prince Blade currently specifies `SwordType=Single`, `AnimationType=Prince`, `SlashName=PrinceSlash`, and icon `16288256686`. This is fresh metadata, not a fresh export of every model or every dependency. Its model was absent from the captured instance cache.

Current `SwordsController` selects animation collections from sword metadata and handles `ParrySuccess` by invoking its parry animation path. Current `VFXController` is primarily the explosion path; its name alone does not establish ownership of sword slash effects. Discovery observed one `ParrySuccessAll` connection, but its function was unavailable to the source capture. The active slash callback and `PrinceSlash` template remain unresolved. Historical archive hooks do not prove current callback ownership.

The current resolver deserializes a packed definition, clones referenced carry instances, parents the resulting model, applies physics overrides, and caches it. That native construction is separate from asset resource replacement. Replacing a mesh or image response cannot itself add attachments, emitters, welds, or a slash controller.

[Fleasion's upstream documentation](https://github.com/fleasion/Fleasion#how-it-works) describes local HTTPS asset response replacement. That supports the resource transport approach. From the captured Blade Ball resolver, the remaining inference is that a complete sword also needs its replicated definition and native construction path; CDN replacement alone has not demonstrated those requirements.

## Legacy decoder regression

Current `roblox-buff-dyn` source and independent native execution both establish:

| Tag | Native value | Legacy Python value |
| --- | --- | --- |
| 1 | false | true |
| 2 | true | false |

The retained Prince `model.bin` SHA-256 is `9cec079a4ac89dd68878812d13abbb34ecac0ce9958006de9d7677a49e8ab453`. Its complete file is 10,241 bytes, of which 7,269 contain the root value; the remaining bytes are zero-filled allocation capacity. The captured encoder returns buffer capacity rather than a cursor-sized slice. Historical JSON files remain untouched and must not be treated as authoritative boolean values.

Correctly decoded Prince flags include `Beam.FaceCamera=true`, both emitter `LockedToPart=true`, `Massless=true`, and collision/query/touch flags false. The `KatanaMesh` node has `IsRaw=true` and intentionally omits `ClassName`: its identity comes from a carried instance clone. Missing properties represent inherited defaults; they must not be synthesized as false or zero.

Packed CFrame values are six little-endian f32 values: XYZ position, then XYZ Euler angles in radians. They are not twelve matrix components. The Rust decoder preserves these values directly. It also preserves Vector3, NumberRange, color and number sequences, enum values, buffers, and reference strings. Unsupported tags, non-finite floats, duplicate dictionary keys, truncated inputs, nonzero trailing data, and excessive size/depth/count fail closed. It is a verified subset of the captured codec, not a claim to support every Roblox type or every sword.

## Retained Prince model

The retained definition has 27 nodes: two models, five mesh parts, two parts, four attachments, seven welds, two emitters, one beam, one trail, one point light, one string value, and one raw carry reference.

The beam references attachment IDs `9` and `A`; the trail references the same endpoints in reverse order. Their Y positions are approximately -0.8776183 and 3.3907983. Two further attachments on `sord` have Y positions approximately 2.6037483 and -1.5936623. The two emitters are `Cubes` on `vfx2` and `Smoke` on `fxc`. These objects and their curves are part of the definition; slash activation and animation behavior also depend on scripts and separate assets.

| Asset ID | Role | Retained blob |
| --- | --- | --- |
| 443853663 | raw carry mesh | absent |
| 443853675 | raw carry texture | absent |
| 4537255327 | beam texture | absent |
| 7216979807 | cubes texture | present |
| 13712007292 | smoke texture | present |
| 14897294556 | model mesh | present |
| 14901204417 | model mesh | present |
| 14901204540 | model mesh | present |
| 14911535488 | blade mesh | present |
| 14911535565 | blade texture | present |
| 16288256686 | catalog icon | absent |

Zero in the trail texture property is not a downloadable asset ID. Seven of these eleven IDs have retained blobs. This table excludes unresolved separate slash and animation dependencies and is not full asset coverage.

## Evidence and validation

Task evidence is retained under `work/bladeball_sword_effects_20261012/evidence/`. The native oracle is `prince_codec_oracle.json`; original historical raw bytes and JSON receipts remain intact.

| Source | SHA-256 |
| --- | --- |
| `current_tagged_codec.luau` | `e9eca1849f91c8e7456e4e4aed77fc030098a74b12bf10e8dbe0dcc9b02f22f8` |
| `current_roblox_codec.luau` | `622bbd7da3d4e98017282967932dcf79800a61c8431eaa4af60ab3cc63524320` |
| `current_swords_controller.luau` | `972931af4b6df9a792c546391df627d00fe225df9dcde608994a496ce7161a10` |

Run the adapter and decoder suites together, including retained-capture tests, after coordinating the Cargo slot:

```powershell
cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml games::bladeball::skin_changer:: -- --test-threads=1
cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml games::bladeball::skin_changer::model::tests::captured_prince_flags_match_the_native_decoder -- --ignored --exact --test-threads=1
cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml games::bladeball::skin_changer::tests::captured_prince_payloads_match_the_rust_transport -- --ignored --exact --test-threads=1
```

Before the external fetch owner was added, an include-ignored run passed all 18 adapter/decoder tests, including both retained-capture cases, in 0.06 seconds. After adding the fetch owner, the ordinary suite passed 20 tests with three intentionally ignored capture cases in 0.04 seconds. The unchanged retained adapter/decoder cases keep their prior independent results. The network capture is separate and must not be enabled implicitly by a generic include-ignored command.

The model oracle test compares all captured explicit boolean flags, raw carry semantics, attachment positions, node count, raw hash, and parsed byte count. Rust tests validate data interpretation and transport payloads. They do not validate renderer registration, native mounts, VFX timing, animation playback, display cadence, or isolation from an independent observer. Those remain required before exposing a complete skin changer.

## External dependency acquisition

`skin_changer/assets.rs` uses the documented [Asset Delivery v2 endpoint](https://create.roblox.com/docs/cloud/reference/domains/assetdelivery). It has no credential, Player, proxy, cache, or game-method dependency. It bounds metadata to 64 KiB and payloads to 4 MiB, disables automatic redirects and proxy use, checks HTTPS CDN authority, and returns a SHA-256 for downloaded bytes. It is worker-only loading code, not a polling path or UI getter.

The first explicit Rust capture of missing Prince IDs `443853663`, `443853675`, `4537255327`, and `16288256686` failed before any blob was written; its receipts are under `work/bladeball_sword_effects_20261012/prince_dependencies_external_a/`. A read-only schema probe of `4537255327` confirmed that HTTP 200 contains an error envelope with code 401 and the message `Authentication required to access Asset.` The parser now reports this as `FetchError::Delivery(401)` and never treats that envelope as asset bytes. Unit coverage includes both that real envelope shape and contradictory error/location data.

The final explicit Rust capture wrote `prince_dependencies_external_b/receipt.json`: all four IDs returned `Delivery(401)`, zero blobs were written, and the test exited with failure as intended for incomplete acquisition. This closes the error-classification check, not the dependency-acquisition gate. All six Blade Ball adapter/decoder/fetch source and test owners passed the canonical style check.

An authenticated, user-authorized development capture remains necessary for protected dependencies. No cookie was read or copied, and no alternate endpoint was tried to circumvent the denial. Existing OBJ geometry for carry mesh `443853663` is retained research data, not the missing original asset blob or a proof of current native mounting.

## External Rust source capture

A subsequent user-opened Player, PID 70100, showed Error 268 before the avatar chat's read-only capture ran. The cause is unproven. Its surviving DataModel is disconnected-client evidence, not an active gameplay session. The Blade Ball capture pinned process birth, executable path/hash, PE architecture/image size, offset-table hash, place, user, and current script ancestry. It used a query/read-only handle and exact known paths rather than a full-process or full-DataModel search.

The configured `ModuleScript.ByteCode` is zero in the Cec3 table. The first production-reader attempt failed closed. A separate test-only probe checked aligned fields from `0xc0` through `0x178` within four identified module objects, using the known holder pointer/size offsets, RSB1 checksum validation, and known literals in two scripts. All four had one matching holder at `0x128`. This result remains research evidence: neither the global offset table nor the production reader was changed or automatically activated.

The final capture is `work/bladeball_sword_effects_20261012/rust_source_70100_c/report.json`. It recorded 3,494 reads and 165,812 bytes, zero process writes, zero engine calls, and no script execution. It retained 189,947 bytes of decoded bytecode:

| Module | Bytecode bytes | SHA-256 | Source status |
| --- | ---: | --- | --- |
| `SwordsController` | 26,238 | `18cad8d8ae4e7471906480c710d9afbe4eea1db98527c7a0e848e6dbad42000e` | compile check passed |
| `SwordsController/PRY` | 152,032 | `c709b02c0a9d0c2530ec0b7770ece76fc2b36b5a068bf64c9cbba3110a087121` | decompiler output rejected |
| `VFXController` | 7,669 | `97fa2e994a794b3cd322c175e7032bf2dc078920488ff45cfa745f166c425728` | compile check passed |
| `SwordAPI` | 4,008 | `16bd68ed34565866e2ae598afa959c128d815e84d829adc04ee112f4a52ad31e` | compile check passed |

`PRY` reconstruction failed the unchanged worker compile gate at line 8028 with an exceeded recursion-depth diagnostic. Its raw bytecode is intact; it is not accepted as recovered source. A diagnostic-draft fallback is bounded separately and cannot substitute for that gate. The complete source-capture test therefore remains FAILED. The ordinary Blade Ball suite passed 20 cases with four intentionally ignored capture tests in 0.05 seconds; all five touched capture/codec wiring owners passed the canonical style check.

The external, compile-checked `SwordAPI.GetSlashName` confirms the separate `SwordFX` collection. An explicit slash name is returned directly; otherwise collection lookup tries the supplied name, then its whitespace-stripped name plus `Slash`, then `SlashEffect`. Prince metadata's explicit `PrinceSlash` is therefore a separate dependency. This identifies the lookup contract, not the complete active slash callback, all slash assets, or VFX timing. Syntax validation alone does not establish decompiler semantic equivalence.

## Attached development capture and normal rejoin

On October 13, Computer Use observed Potassium's `1 client attached`, selected PID 70100, and `Attached` status. MCP returned the same single PID. A guarded identity script wrote a fresh receipt with the expected Blade Ball place/universe and account, and independently read the visible Error 268 prompt. This verified the development connection; the disconnected Player could not establish gameplay or authenticated dependency acquisition.

The immutable capture is `work/bladeball_sword_effects_20261012/evidence/effects_20261013_attached_a/`. Potassium retained four source files totaling 302,431 bytes, including a 284,016-byte obfuscated PRY reconstruction, plus the 1,097-byte `ReplicatedInstances/SwordFX` source. The PRY source is obfuscated code, not a recovered slash implementation or evidence of semantic equivalence. The external Rust decompiler's prior failed PRY gate remains unchanged. The separate ignored Rust test pins all five source hashes, compiles without executing, and checks the retained dependency receipt. It passed when explicitly selected on October 13, in 0.02 seconds. This accepts the SDK reconstruction's syntax and identity only.

The already-loaded `ReplicatedInstances` module exposed cached metadata without a collection fetch or instance construction. Prince metadata still selects `Single`, `Prince`, and `PrinceSlash`. The SwordFX collection contains `PrinceSlash` metadata with `__Serialized=true`, but no cached instance for that key among ten SwordFX instances. Prince Blade was also absent from the seven cached sword instances. The SwordFX source resolves through `ReplicatedInstancesUtils.getInstance("SwordFX", name)`; on the server, its collection is populated from `ServerStorage.Misc.SwordFX`. The template remains a separate missing dependency.

The exact existing `SwordAPI/Collection/Prince` subtree contains three animations:

| Role | R6 asset ID | R15 asset ID |
| --- | --- | --- |
| Idle | 14909670696 | 126594516560748 |
| GrabParry | 14909890816 | 135642132612491 |
| SuccessParry | 14910040681 | 128491840503048 |

Each animation carries the matching role attribute and `R15PosesFixed=true`. None of these six IDs has a retained original blob in the inspected asset bank. IDs and metadata do not establish animation payload availability or playback acceptance.

After bounded capture completed, normal rejoin launched the existing, unmodified Player with the place URI. PID 70100 exited and PID 88712 entered Blade Ball. The client certificate hash remained the verified original; no proxy, certificate, security setting, or force termination was used. Computer Use reported that Potassium has higher Windows integrity than its helper; the attempted Attach click left MCP at zero clients. The fresh connection is pending, and no old PID or addresses are reused.

## PrinceSlash definition capture

The user subsequently completed Attach and explicitly resumed Computer Use. MCP confirmed the single connected PID 88712. Its window had returned to Roblox Home, so Computer Use opened the recently visited Blade Ball experience and joined through the same Player. A fresh guarded probe confirmed the expected account, place, universe, and new server job, with `loaded=true` and no disconnect prompt. Process birth and executable remained unchanged.

The development script `work/bladeball_sword_effects_20261012/__capture_prince_slash.luau` fetched exactly `SwordFX/PrinceSlash` through the already-loaded collection resolver. It retained the returned StringValue's serialized JSON and the buffer produced by `HttpService:JSONDecode`. It did not call InstanceSerde deserialization, equip a sword, mount a physical object, play a sound, emit particles, or install hooks. The normal game resolver cached the fetched raw definition. A deadline bounded capture acceptance; no repeated remote fetch was made.

Immutable evidence is under `work/bladeball_sword_effects_20261012/evidence/prince_slash_88712_20261013_a/`. The raw buffer is 10,241 bytes, SHA-256 `41c0f57558faf1b7a4b13378361d76e507a36284c3156b9ff131c05916df8e5e`; serialized JSON is 1,948 bytes. This is a fresh separate slash definition, not the retained Prince Blade model buffer. There are no raw carry children.

The graph has ten nodes: one invisible anchored Part, two Attachments, five ParticleEmitters, and two Sounds. All five emitters explicitly have `Enabled=false`. Their attributes specify burst counts 5, 5, 1, 1, and 5; four explicitly specify zero EmitDelay, while `chb` omits it. The two attachment positions are approximately `(0.3201637, -0.4736557, -1.2999992)` and `(1.3545837, -1.4027061, -7.2000008)`. The retained oracles include full native CFrame matrices, curves, flags, typed Content URIs, and original field presence.

| Asset ID | Definition role | Retained original blob |
| --- | --- | --- |
| 936447863 | Parried sound | absent |
| 5989945551 | glitch sound | absent |
| 9533204568 | Specs2 texture, used twice | absent |
| 12942158384 | Specs1 texture | absent |
| 14916920570 | RealLa flipbook texture | absent |
| 14917060869 | chb flipbook texture | absent |

The captured definition answers the asset-versus-script distinction: the graph stores emitter appearance, attachment placement, sound parameters, and burst metadata, but its disabled emitters require a separate activation path. An independently captured `FinishersController/ParticleUtils` implementation reads EmitCount and EmitDelay and calls ParticleEmitter.Emit. That establishes this utility's behavior, not ownership of the current sword-slash callback. The current ParrySuccessAll connection did not expose its function; the accessible ParrySuccess callback belongs to SwordsController. The complete slash trigger, root placement, sound timing, and lifetime remain unresolved. ParticleRecorder and PlayerSlashColor source captures are retained separately; neither has been accepted as the slash trigger owner.

The Rust decoder regression `captured_prince_slash_matches_native_graph` checks the immutable raw/oracle hashes, all ten class/property/attribute records, field presence, native CFrame reconstruction within float tolerance, curves, seven Content references to six distinct asset IDs, disabled emitters, and the 17-particle metadata total. The explicit test is data validation without engine calls or captured-source execution:

```powershell
cargo test --lib --locked --manifest-path apps/desktop/Cargo.toml games::bladeball::skin_changer::model::tests::captured_prince_slash_matches_native_graph -- --ignored --exact --nocapture --test-threads=1
```

This capture and regression do not establish downloaded image/audio payloads, native rendering, animation playback, effect timing, cadence, observer isolation, or the complete external skin changer. Potassium is a development capture dependency only; the production Rust owners have no Potassium runtime dependency.

The explicitly selected PrinceSlash regression passed on October 13 in 0.05 seconds. The ordinary Blade Ball adapter/decoder/fetch suite then passed 20 tests with six explicitly ignored capture tests in 0.05 seconds. The SDK source compilation check passed separately as described above. Canonical formatting completed with its built-in syntax/idempotence checks for the modified model-test owner. No production decoder change was needed: the existing Rust implementation correctly read this fresh slash graph, including its typed Content and full attachment rotations. No frontend or shared transport owner was changed in this capture/test batch.

A separate development-only loading probe used the documented [ContentProvider.PreloadAsync](https://create.roblox.com/docs/reference/engine/classes/ContentProvider#PreloadAsync) path. Six temporary unparented loading objects requested the four textures and two sounds; all six callbacks returned Success in 0.844 seconds, and all six objects were destroyed. No object was mounted and no sound or particle was activated. The receipt is `preload_report.json`. This proves client-side loading acceptance, not retained original bytes or rendering. The exact PID's `ContentProvider_88712` directory and the inspected HTTP body-cache directory were empty after loading; the original asset-bank blob status above remains absent. No credentials, encryption keys, certificates, or security settings were read or changed for this probe.

The user-authorized source session also retained the exact `Shared/ReplicatedInstances/SwordAccessories` module for the avatar chat's offline mount investigation: `sword_accessories.luau`, 6,878 bytes, SHA-256 `0086005fbf63e4c9007eeb387375690c6a431b8a9e4c25c75cc2c5ef36679730`. No equip or accessory method was invoked. Existing whole-sword mount sources were shared as references, without edits to the avatar or shared transport owners.

The final identity receipt subsequently observed Error 268 on the same PID and server job while MCP still listed PID 88712 as connected. The cause is unproven; the source capture and successful loading receipts do not establish what triggered disconnection. This session cannot provide final gameplay, native-rendering, timing, or cadence acceptance. No repeated rejoin, protective-control change, or client modification was attempted in response.

## Original-response recorder and slash callback source

The shared proxy owner granted a narrow Rust batch in `shared/asset_proxy.rs` and its unit suite. Capture mode requires an owner guard and an exact asset-ID allowlist. It retains only original response bytes, SHA-256, asset ID, and request count after a native batch response correlates that ID with a CDN route. It installs no replacement routes. Each body is bounded to 4 MiB, total retention to 12 MiB, and later URL aliasing, changed bodies, stale ownership, or late route results invalidate acceptance. Capture receipts contain no request headers, credentials, or URLs. The focused shared proxy suite passed 17 tests in 4.43 seconds on October 13. This is Rust validation; no native recorder launch or certificate change has occurred in this batch.

After the avatar chat's normal rejoin, a fresh guarded receipt identified PID 88712, the expected account/place, and job `800c1551-0b18-466b-98cc-d02d4446b531`. Computer Use then observed Error 268 again; PlayerScripts was empty. MCP connectivity and retained prototype trees do not establish an active session. The cause remains unproven. No further rejoin or protective-control change was attempted.

Exact StarterPlayer discovery located `StarterPlayer.StarterPlayerScripts.EffectScripts.ClientFX`, a LocalScript prototype retained after disconnect. Its decompiler reconstruction is 239,434 bytes, SHA-256 `85efa8de2feca7d010c3bd5c21412e8a1177bd597ff0dbd9b12e6e2ae3467e09`; original bytecode is 189,264 bytes, SHA-256 `62f8224abebf954f4e9118bd280953fbf5b201e3362298bf9e1b9a33c4bb630e`. Immutable evidence is `work/bladeball_sword_effects_20261012/evidence/prince_client_fx_88712_20261013_b/`. Capture did not execute this script, invoke a callback, mount an object, or activate an effect. A preceding module search hit its bounds; the retained partial receipt is explicitly incomplete and is not exhaustive discovery evidence.

The reconstructed `parrySuccessAll` function connects both `ParrySuccessAll.OnClientEvent` and the showroom-preview `ParrySuccessClient.Event`. It receives the slash name, anchor part, and sword name, resolves sword metadata and the separate SwordFX definition, and parents a `ParryFX` clone to the anchor. For `Prince Blade` or `Emperor Blade`, it copies the anchor CFrame, sets orientation to the anchor X/Y and 45 degrees Z, and emits the following immediate burst multiplied by the VFXController emission multiplier:

| Relative emitter path | Base count |
| --- | --- |
| `Attachment.RealLa` | 1 |
| `Attachment.Specs1` | 5 |
| `Attachment.Specs2` | 5 |
| `att2.Specs2` | 5 |
| `att2.chb` | 1 |

The branch then plays `glitch` and returns. The Parried sound is handled separately before this branch. A reusable graph removes the cloned Parried sound and plays a pooled copy under the anchor, recycling that sound after Ended. The reconstruction excludes a named set of complex effects or graphs containing descendant BaseParts from reuse; that branch instead schedules the sound for two seconds and the graph for three seconds. The captured PrinceSlash graph has a Part root with no descendant BaseParts, and its name is absent from that exclusion list. Source analysis therefore predicts reuse rather than the three-second graph disposal branch. This is an inference from retained source, not a live lifecycle observation. Disconnected event connections did not expose their functions; the current running callback and all reconstructed branch semantics remain unverified.

The exact accessory helper was also retained from `Common.Utils.Utilities.Physics`: `RigModelToChar` calls `attachModelToChar`, cloning the definition, mapping direct BasePart names to character parts (`Torso1` to `Torso`), and constructing Motor6D joints through `Inst`. A reconstructed nil-branch around sword motor rebinding is suspect; syntax checks alone cannot establish its semantics. This confirms a game-owned construction path in source, not an external data trigger or a verified external mount. Resource CDN replacement still cannot supply the serialized definition or construct these instance relationships by itself.

The explicit Rust ClientFX check passed one test in 0.04 seconds. It pins source, bytecode, and capture-receipt hashes; compiles the reconstruction without execution; and checks the five Prince burst paths against the separately pinned native graph oracle. It accepts syntax and graph compatibility, not source semantic equivalence or live callback execution. The recorder's actual loopback TLS upstream regression also passed: gzip wire bytes and content encoding are forwarded unchanged, unselected bodies are not retained, and a changed body revokes capture while preserving normal forwarding. The later focused shared suite passed 19 tests with both native tests explicitly ignored in 4.41 seconds. Raw receipts are `proxy_tests_20261013_e.log` and `client_fx_tests_20261013_b.log` in the case directory.

A test-only native original-capture harness is prepared under `tests/unit/shared/asset_capture.rs`. Its config pins the exact Cec3 executable and original CA hashes, account, place, and six PrinceSlash IDs. It snapshots ClientTrust recovery before any application, captures through a process-local proxy, and requires a query/read-only account/object identity pin before exporting bodies. Complete service/connection snapshots are bounded to 256/eight children and reject duplicate owners; later identity validation reads cached parent/pointer fences directly. Native pointer ranges and a replaced-root regression are checked. This identity pin deliberately does not claim an active game connection after Error 268.

Before normal client closure, the harness publishes `capture_finished.json`, keeps the owned Player available for the avatar chat's separate read-only cached-model probe, and waits up to 120 seconds for authoritative child exit. It then stops the proxy and restores ClientTrust. A still-running Player preserves its recovery snapshot and produces an explicit recovery-required result. No force termination is implemented. The native trial has not run; the prepared config is `native_original_20261013_a/input.json`. Original payload availability, full external mounting, native rendering, effect timing, and cadence remain unverified.

Fresh decompile-only captures of `Shared.ReplicatedInstances`, `ReplicatedInstancesUtils`, and `InstanceSerde` are retained under `evidence/replicated_sources_88712_20261013_c/`. The first two match the October 13 source hashes already accepted by the Rust syntax check. The current source confirms that a fetched instance is cloned into a Lua cache without a parent and the server original is then removed; the separate decoded model cache lives under `ReplicatedStorage.DeserializedInstances`. A missing transient PlayerGui definition does not establish that its native data ingress or decoded model never exists. No require, fetch, equip, or native mutation was used for this source refresh.

## Current Fishstrap client and external hierarchy capture

The previous Cec3 Player exited. The user opened PID 9784 from Fishstrap `version-02c37bc51a384b8f`, process birth `2026-10-13T02:47:39.1637208+07:00`. Its executable SHA-256 is `079449981533a8a369345256b6b3f28c570f1da31a42cd066135529f952273a2`, recognized by the repository's binary manifest and its separate supported offset index. The client CA baseline is `2eba303a7b3c87f0c52fa8f977b703ec6dea7de703f97644546d2d34e53e4cd9`; the retained Cec3 original CA hash remains unchanged. No old PID, addresses, or implicit offset table was used against this client.

The avatar chat's first explicitly bound read-only probe observed place ID zero and stopped. Its ordinary public experience URI request then joined Blade Ball through the same Player without SDK execution, memory writes, proxy configuration, or CA changes. A fresh read-only probe matched the requested account/place and found the persistent decoded-model cache, including a Part named `PrinceSlash`. These backend observations do not prove active server acceptance or native rendering.

The independent Blade Ball Rust probe `capture_cached_prince_slash_hierarchy` subsequently passed one explicitly selected test in 2.04 seconds. It selected the supported 02c37 table by verified executable hash, checked process path/birth and PE/module identity, and read only the exact decoded `PrinceSlash` subtree. Discovery reused bounded complete child snapshots; traversal was limited to 32 nodes and depth four. Every retained node's parent, name, and class was rechecked, followed by the DataModel/account/cache ownership fences. The probe made 1,824 reads totaling 26,134 bytes, with zero process writes, engine calls, or script execution.

The current hierarchy has the same ten classes and five emitter paths as the retained graph: one Part, two Attachments, five ParticleEmitters, and the `glitch`/`Parried` Sounds. The receipt is `prince_cache_9784_a/hierarchy.json`, SHA-256 `b83412a1de51e9504c163d8c476c9746b7b3e1cddf00e0a0b08701d706048e95`. This is a cache prototype, not a mounted effect. No raw content/property layout, attachment transform, current emission count, or original texture/audio bytes was inferred from the newer build. The snapshot is explicitly non-atomic and native-render/full-skin verification remains false.

The original-response harness now selects and restores its offset index from the supported binary hash before any ClientTrust preparation. The shared suite passed 19 tests with both native trials still ignored in 4.50 seconds (`proxy_tests_20261013_f.log`). The prepared Cec3 cold-capture config was not retargeted or launched while the user-owned Fishstrap client was running.

Windows Computer Use failed with `codex app-server exited before returning response 1` after a kernel reset and fresh initialization. A read-only alternative returned unsupported-provider evidence because its native UI utilities require macOS. No custom UI helper or app input followed those failures. Reliable normal-close/restore control is therefore unavailable for the planned cold proxy trial, which remains unrun.

Known current cache directories and `rbx-storage.db` were inspected read-only. The SQLite file has an opaque 16-byte key and a `files` table. Forty-two exact public URI/ID MD5 key candidates and eighteen selected-ID literal patterns produced no matches. The cache-key/record semantics are unverified; this is not proof that the resource bodies are absent from storage. No body, URL, header, cookie, or encryption key was exported. The six original PrinceSlash resource blobs remain unavailable in the retained asset bank.

## Pinned Cec3 session on October 13

The requested target is now Fishstrap PID 107052, creation time `134363113011249501`, with Cec3 executable SHA-256 `11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe`. The first Rust probe observed place ID zero and rejected capture before cache traversal. Windows Computer Use recovered through the documented `@oai/sky` entry point. The public experience URI opened a Froststrap dialog proposing to close the existing client; that request was cancelled. Normal Roblox Home navigation then joined Blade Ball without replacing the pinned process. The UI independently displayed the game lobby; the daily-login popup was dismissed without claiming a reward. These observations supersede the earlier unavailable-UI checkpoint, but do not establish external mounting.

The Rust capture owner now selects either reviewed Cec3 or 02c37 offsets by executable hash and rejects unknown builds. Separate query-only tests capture decoded cache metadata and the exact PrinceSlash hierarchy. An optional PlayerGui discovery failure is retained as an explicit incomplete result rather than preventing independently validated cache capture. The first GUI bound of 256 was exceeded; a separate development observation counted 257 children. The final bounded query uses 384 children, with the same process read/byte limits and identity fences. No broad fallback traversal was introduced.

The external PrinceSlash capture passed one test in 2.00 seconds: 2,193 reads, 29,068 bytes, ten nodes, zero process writes, engine calls, or script execution. It matched the five expected emitter paths and class counts. Evidence is `prince_cache_107052_c/hierarchy.json`, SHA-256 `078ce9248c85e5686c8165bb1ef2079f96d3ad12dcb287fa07285408eb73e33d`. A subsequent complete bounded ingress query passed one test in 2.05 seconds: 2,697 reads and 38,492 bytes. `PlayerGui.ReplicatedInstances` exists, but its selected Swords/SwordFX folders contained no transient definitions at that capture time. Evidence is `prince_cache_107052_d/inputs.json`, SHA-256 `8531bb8c9138f2cabc3acd0812ddff06dc76ac39d2825fa894582c2c2baf1ca5`. Neither non-atomic snapshot proves absence from detached Lua caches or continuous residency.

Development-only Potassium observations identified both active `ParrySuccessAll` and `ParrySuccessClient` callbacks as functions owned by `Players.lil_brxyan.PlayerScripts.EffectScripts.ClientFX`, in job `2ee61d3b-0df8-4216-af8e-ad1bc1ddf333`. The captured active bytecode is 189,256 bytes, SHA-256 `c2d3964a671a51b6c67575940cf3faa5e5545e51e35f8800a6642286e634212f`. Potassium returned a 64-byte decompilation-failure message. The independent Rust decompiler also failed its compilation gate with `Exceeded allowed recursion depth` at line 11252. The explicitly selected capture test retained that failure; its passing result validates the capture receipt, not accepted source or trigger semantics. No callback was invoked. Evidence is `evidence/prince_live_107052_20261013_a/`.

A separate single development fetch through the already-loaded replicated-instance resolver retained the raw Prince Blade StringValue without deserializing, mounting, or activating it. The packed 10,241-byte payload has SHA-256 `9cec079a4ac89dd68878812d13abbb34ecac0ce9958006de9d7677a49e8ab453`, identical to the previously validated fixture. Its serialized JSON is 2,936 bytes, SHA-256 `2475246c94135c0b0db0edc63a48c930db2b0c54079451e4cd40d543fa71a6c2`. The raw carry child is a MeshPart named `4`, with mesh `443853663` and texture `443853675`. The report completed in approximately 48 ms and no timeout receipt exists. Evidence is `evidence/prince_input_107052_20261013_a/`. This SDK-assisted acquisition is research input, not an external runtime dependency or original mesh/texture/audio body capture.

The final focused Rust skin suite passed 21 tests with ten development captures ignored. The existing pinned Prince decoder test also passed explicitly; the fresh payload matches its fixture hash. Canonical source style checks passed. Full Cargo, clippy, native full-skin fidelity, rollback, isolation, and cadence gates were not run or claimed. All owned build and native-test processes exited, and the shared source/native/UI slot was released to the avatar owner.

The external mount remains unimplemented. The current `external_luavm` GC reader is explicitly pinned to build `version-c5aecda2245e4fae` and a different executable hash; its offsets cannot be applied to Cec3. The detached serialized cache, decoded model cache, and active callback owners are identified, but a verified external data binding that makes the game construct, clone, attach, and select Prince Blade has not been established. The six original PrinceSlash resource bodies remain unavailable. No protected-code access, GC pointer mutation, allocator call, DLL injection, proxy launch, CA change, or SDK effect execution was added as a substitute.

## Current trigger and thread-reference evidence

A bounded standalone Rust analysis used the active ClientFX bytecode above, the repository bytecode parser, and its opcode map. It selected `parrySuccessAll` (prototype 37, six parameters, sixteen upvalues) and checked the adjacent Prince Blade/Emperor Blade guards. The symbolic analysis of words 1706 through 1777 reconstructs eight actions: assign effect orientation from anchor X/Y and Z 45; emit `1/5/5/5/1` times upvalue 11 along the five retained emitter paths; play `glitch`; return. Three Rust checks passed, including rejection of changed callback parameters and guard constants. The retained recipe is `evidence/prince_live_107052_20261013_a/prince_recipe.txt`. This establishes the selected branch's operations despite the full-source recursion failure; no callback or native effect was executed.

The read-only `capture_script_context_states` probe separately resolves the current DataModel, account, and ScriptContext by class. Cec3 RTTI identifies the exact `LiveLuaRef` shared-control-block vtable at RVA `0x6dd7638` and `WeakThreadRef` at `0x6b99d38`. The probe observes at most 80 and 48 bytes respectively, follows one data-pointer hop, and rechecks the owner slots and links. RTTI identifies roles only; object extents remain unverified.

`state_107052_d/states.json` records two distinct first-object thread candidates reached through offset `0x40`. Their type tag is at byte zero, and each hypothesized global pointer at `0x18` points to thread address plus `0x90`. The legacy global total-byte and page offsets fail their shape checks. The native test passed in 1.99 seconds with 1,326 reads, 25,120 bytes, no read errors, and zero process writes, engine calls, or script execution. No production GC layout guard was changed.

A subsequent 2.05-second query, `state_107052_e/states.json`, made 1,398 reads totaling 29,728 bytes and found 32 plausible size-class page headers per distinct global. Offsets `0x68` through `0x160` contain ascending block sizes from 24 through 840 bytes, with page size and block size at header offsets 32 and 36. This is bounded allocator-shape evidence, not validated GC ownership or a table binding. Current external mounting, rendering, rollback, isolation, and cadence acceptance remain open.

Further bounded queries retained in `state_107052_f/` confirm a main-thread backreference at global offset `0x2e8`. The standalone Rust probe reuses installed dependency artifacts and compiles in under one second, avoiding another whole-application test link for each research change. Its process handle is query/read only; it fences process birth, PE identity, DataModel/place, ScriptContext parent, reference-owner vtable, and thread/global links. Account identity is explicitly inherited from the preceding full capture rather than independently rediscovered by this smaller probe.

The thread field at `0x68` points to a LuaTable containing exact whitelisted `game`, `workspace`, `require`, `debug`, and `Instance` keys with expected value tags. The observed layout uses object type byte zero, table node-count logarithm byte five, mask byte six, node pointer offset 16, and 32-byte nodes with key pointer 16, key tag 28, and value tag 12. String length is at 20 and contents begin at 24. All ten retained builtin keys across both VMs confirm that the hash at 16 is stored relative to its own field: decoding adds the low 32 bits of `string_address + 16` with wrapping arithmetic. The unmodified upstream short-string hash matches after decoding.

With those independently checked builtin anchors, exact string-bucket lookups use the bucket array at global offset 32 and power-of-two bucket count at 24. The `string_bindings.json` receipt made 336 reads totaling 35,040 bytes and found `Prince Blade`, `PrinceSlash`, `Swords`, `SwordFX`, `CharacterSword`, `Collections`, and `Instances` in the first VM. Three standalone Rust tests cover malformed table headers, strict retained-string matching, and short-hash vectors. No unfamiliar key contents were retained. Finding interned names does not establish their owning model-cache tables or a writable mount path.

The ordinary page pointer observed at global offset `0x320` was not accepted as an all-GC-page head: one retained candidate has a nonzero previous-list link and zero next-list link, and its role remains unresolved. The production current-build guard remains unchanged. A development-only SDK registry-shape observation was bounded at 4,096 entries and retained only type counts; its printed table label is encoded and was not treated as a native pointer. The refreshed SDK identity reports job `b483eed9-941d-4287-aad4-25feb690681d`; the earlier job belongs to its original callback-capture time.

## Current registry and external input capture

PID 107052 previously reached an idle-disconnect screen while its SDK and old DataModel still answered queries. A normal UI reconnect preserved the pinned process birth, executable hash, and account. The fresh `state_107052_g/states.json` seed replaces the earlier state pointers for live queries; its SHA-256 is `3962f41e930e301be198d0a73c8d035d8018c548dc5e3ad481e95bd809ab204b`. The current DataModel is `2987155726528`. A later normal sword-menu preview of Prince Blade showed an icon only. No purchase, equip, mount, or effect activation was performed; temporary AFK selection was restored.

The standalone Rust reader's initial 1,536-byte global prefix stopped before two relevant fields. A bounded 4 KiB observation found the main environment at `global + 1552` and a table-valued reference at `global + 1568`. The latter's first 4,096 array slots contained 498 tables, 1,858 functions, and 1,730 threads in the game VM. The earlier SDK registry sample contained 498 tables, 1,829 functions, and 1,719 threads; these are separate, time-dependent samples. Exact registry reference 470 leads to an exported table with `Collections`, then to `Swords/Instances` and `SwordFX/Instances`. SDK registry inspection independently confirmed reference 470 and the current retained Prince Blade definition. This does not establish a mutable binding or a supported production GC layout.

After development-only acquisition of the original raw definitions through the already-loaded resolver, external Rust followed `Collections -> Swords -> Instances -> Prince Blade`. The Lua userdata's data field at offset 16 led to instance address `2987215851968`; both VM `game` userdata anchors independently match the pinned DataModel at that same data offset. The name is `Prince Blade`, parent is nil, and the 2,936-byte native Value has SHA-256 `2475246c94135c0b0db0edc63a48c930db2b0c54079451e4cd40d543fa71a6c2`, exactly matching the original SDK acquisition. Receipt `state_107052_g/cache_native_input_20261013_n.json` records 1,465 reads, 232,676 bytes, and 3,251 region queries, with zero process writes, engine calls, or script execution. The class descriptor was unavailable through the ordinary readable-page guard; native class and full instance identity remain explicitly unverified. The payload is retained beside the receipt as `cache_native_input_20261013_n.prince_blade.json`.

The raw PrinceSlash cache entry was no longer retained when checked again. SDK registry inspection agreed with this native result. The `SwordFX/PrinceSlash` compound name is present in the game string table, but its decoded cache owner is not yet externally bound. Neither raw definition fetch called InstanceSerde, a sword mount, or an effect callback. SDK acquisition remains a research aid and is absent from the delivered runtime path.

The production packed-model owner now accepts the observed `m:null`, `t:"buffer"`, `zbase64` envelope. It rejects unknown fields, malformed base64, broken compression, additional frames, and output exceeding 4 MiB; the decoder also limits the zstd window to 4 MiB. It then reuses the existing typed packed decoder. Nine regular Rust module tests passed, and the explicitly selected external-input comparison passed: all decoded values equal the original Prince fixture, including its 27 nodes and 7,269 used bytes. Canonical style checks passed. This was an isolated Rust harness using matching cached dependency fingerprints, not a whole-application Cargo build or native mounting test.

## Current mount source capture

Original bytecode from `ReplicatedStorage.Shared.ReplicatedInstances.Swords` is 9,874 bytes, SHA-256 `5f44387c0498e93cdb94b145e94c23a2a56e9220af5c300460b0fffaa31dd20c`. Its `SwordMounts` child is 3,456 bytes, SHA-256 `9b7d4304a8b1194bd4c129784c187b63292326b3aefae95b4697f44d1725f225`. Both SDK decompiles failed. Rust register-level output compiles locally without calling it; it remains a fallback reconstruction rather than accepted complete high-level source.

The emitter had a real receiver-alias bug: NameCall overwrote a register before preserving the receiver when source and destination registers overlapped. A focused Rust test failed before the fix with an attempt to index a function, then passed after preserving the receiver in a local. The crate's Cargo suite passed eight tests across three suites, including integration targets. Existing unrelated emitter edits were preserved.

The reconstructed `EquipSwordTo` path contains Clone at word 307, parent assignment at 369, and `SwordMounts.mount` at 401. The observed server checks govern later notification/attribute work; this is not proof that mounting is exclusively server-side. A bounded scan of the 1,978 already-loaded modules retained original bytecode for callers involving NPCs, showrooms, tutorial, rhythm, chest opening, and Titan Blade. The captured local SwordsController's SetSword updates animation state; its ordinary character mount trigger remains unresolved. Current external wrappers do not implement Clone or BindableFunction Invoke. All mount, effect activation, fidelity, rollback, isolation, and live cadence gates remain open.

## Current controller binding and local sword inventory

The development-only SDK inspection matched the second `FireSwordInfo.OnClientEvent` connection by function equality to registry reference 8332. Its single upvalue is the local SwordsController table. Exact source-name matching had previously missed the callback because the source label ends with a space and form-feed character; that label is classification evidence, not a native address. No connection was invoked.

The read-only Rust receipt `work/bladeball_sword_effects_20261012/state_107052_g/controller_external_20261013_a.json` independently follows registry reference 8332 to closure `2986673287104`, then upvalue one to table `2986689134608`. Exact key lookups retain `CharacterSword = "Base Sword"`, `AnimationCollection = "Single"`, `SwordType = "Single"`, and the SetSword closure. It made 1,476 reads totaling 230,224 bytes and 3,251 memory queries, with zero writes, engine calls, or script execution. Closure, registry storage, table-node, process-birth, PE, DataModel/place, ScriptContext, and thread/global fences were checked; GC write barriers and mutable binding lifetime remain unverified.

The local character respawned during further discovery. A separate Rust name/ancestry inventory, `state_107052_g/local_sword_graph_20261013_c.json`, resolves the current LocalPlayer by user ID `8577118279` and follows its current ModelInstance pointer to character `2979534819696`, named `lil_brxyan`. It rechecks the account, character pointer, bounded Workspace ancestry, and every retained node's name/parent. The previous character `2986898330608` is stale. The current Base Sword subtree has nine named nodes, compared with the decoded Prince definition's 27 nodes. The inventory uses one child snapshot per selected parent, at most 96 retained nodes and depth four beneath selected sword/torso roots. It made 1,583 reads totaling 91,548 bytes and 1,299 queries, with zero writes or calls.

The initial class reads were unavailable through the reader's region classification. Two captures rejected the strict Players class guard; the retained `c` inventory explicitly keeps unavailable classes null and all replacement flags false. Further metadata queries identified the actual cause: descriptor pages are committed `MEM_MAPPED` data with read/write protection, and their AllocationBase equals the pinned Roblox module base. They were rejected by an image/private-only policy, not by PAGE_NOACCESS. The distinction follows the documented [VirtualQueryEx](https://learn.microsoft.com/windows/win32/api/memoryapi/nf-memoryapi-virtualqueryex) and [MEMORY_BASIC_INFORMATION](https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-memory_basic_information) contracts.

The corrected read policy accepts mapped/image regions only within the pinned module extent and with the same AllocationBase, retaining bounded reads and readable-protection checks. It changes no target protection. Strict Players/Workspace/Model class checks were restored. `local_sword_graph_20261013_g.json` resolves all retained classes, including the Base Sword Model, its MeshPart carry, WeldConstraints, and Motor6D joints. The corrected capture made 2,597 reads totaling 111,228 bytes and 1,813 queries, with zero writes or calls. Writable lease and mounting flags remain false. Six standalone Rust tests pass, including rejection of unrelated mappings, guarded/no-access/execute-only pages, and region overruns.

The same correction allows `cache_class_input_20261013_a.json` to independently classify the original Prince definition as a StringValue. Capture now requires that class before reading Value. It retained the same 2,936 bytes and SHA-256 `2475246c94135c0b0db0edc63a48c930db2b0c54079451e4cd40d543fa71a6c2`, with 1,527 reads, 235,215 bytes, 3,302 queries, and zero writes/calls/scripts. The production decoder's explicitly selected Rust capture test now pins this receipt and checks its class, byte count, hash, and zero-write metadata before comparing every decoded value with the original 27-node fixture. Nine ordinary decoder tests and that capture test pass; the test owner's canonical style check passes. The initial sandbox path-canonicalization failure was resolved by running the offline fixture comparison outside the sandbox; it was not a decoding failure.

This research reader is not integrated into A7OMIC's production runtime. The captured showroom consumer reads preview-specific attributes and owns cleanup; its NPC target cannot be substituted with the live character without establishing that entire ownership contract. Native mount construction, effect activation, rollback, observer isolation, and cadence remain unresolved.

## Native clone construction trace

Offline Ghidra analysis under `evidence/native_clone_107052_20261013_a/` reuses a retained, hash-checked 8 KiB clone window from the avatar investigation without changing its files. The candidate at RVA `0x1cb0ae0` calls a factory with a context derived from the source instance, its class-name storage, and a mode; it also maintains a source-to-result map and walks children. This is bounded pseudocode inference, not a complete verified constructor or a safe callable ABI. The larger clone candidate's later pass handles object references and shared ownership, so copying a model's bytes cannot establish equivalent native joint ownership.

The Rust reader captured the exact direct factory callee at RVA `0xeb6e40` through normal readable pages only. `instance_factory.json` records 11 reads, 12,352 bytes read, two queries, zero writes/calls/scripts, and a 4,096-byte instruction-window SHA-256 of `273e4fa31f1fdb42a5a0b0044c4558faeec9807fd569bf9a3cb1b87818a90e04`. Offline `instance_factory.c` shows class lookup followed by indirect factory dispatch and a shared-result conversion; the raw dispatch sequence loads the selected factory object's vtable slot zero. Indirect targets, allocation semantics, full function extent, and an external data-only trigger remain unverified. Neither routine was called in Roblox, and no remote allocation or thread was created.

## Reconnect binding and generation scope

After an ordinary reconnect on the same PID and process birth, the previous `g` DataModel and Lua bindings became historical. The fresh `state_107052_h/states.json` retains DataModel `2979185172672`, ScriptContext `2987216067792`, game thread/global `3015102034128`/`3015102034272`, and core thread/global `3015102116048`/`3015102116192`. The SDK continued to read the current GUI; the changed native binding alone does not prove the SDK was disconnected. A development-only setter corrected the agent's own catalog search text to `Prince Blade`. No sword was purchased or equipped through that action.

Current SDK metadata classifies ReplicatedInstancesUtils export reference 1467, with its script still under the current DataModel. The independent read-only Rust receipt `state_107052_h/utils_binding_20261013_b.json` follows that reference to export table `2987353570000`, `getInstance` closure `2987275950400`, and seven upvalues matching the SDK classification. It records 1,457 reads, 229,360 bytes, 3,240 region queries, and zero writes/calls/scripts. Its account identity is inherited from the seed, not independently re-established by this narrow probe. Mutable binding validity remains false. Old references 1824 and 8332 must not be reused without a fresh binding.

ShowRoom3D's `scope("ShowRoomNPC")` comes from Shared.AttrGeneration, not CollectionService. The retained original 2,025-byte bytecode and corrected Rust output `attr_generation_20261013_c.luau` show only `get`, `begin`, `beginForced`, `isCurrent`, and `cancel`. These methods maintain `_generation_ShowRoomNPC` and `_generationCtx_ShowRoomNPC`; they do not register a listener or queue a mount request. A Rust regression test evaluates the captured module offline with a fake attribute receiver and verifies repeated-context rejection, generation replacement, independent scopes, cancellation, forced regeneration, and removal. This is decompiler validation, not Roblox execution or mount evidence.

That test exposed a register-output defect: `FORGPREP` previously left a generalized table iterator as a callable table. The Rust emitter now prepares ordinary tables, visible `__iter`/`__call` metamethods, and function/state/index triples before `FORGLOOP`, following the [Luau VM implementation](https://github.com/luau-lang/luau/blob/master/VM/src/lvmexecute.cpp). Protected metatables explicitly fail rather than being treated as ordinary tables. The fixture and five synthetic iteration cases pass alongside the existing receiver-overwrite checks. `cargo test --manifest-path crates/a7omic_luau_decompiler/Cargo.toml --locked --lib --test decompile -- --test-threads=1`, with the existing desktop target directory, passes five unit and five integration tests. Canonical style checks pass for both edited Rust owners. Dependency warnings and the kache index-lock warning remain; neither was changed.

Captured SwordAPI bytecode is 4,008 bytes. Corrected `sword_api_20261013_c.luau` exposes eight animation/style/slash selectors and no mounting method. The selected shop InfoBG has images and ordinary purchase/accessory controls, with no direct 3D preview control among its direct children. A source-only SDK closure classification retains ten ShowRoom3D closures, none with a captured local-character Instance; this bounded observation is not proof that every possible consumer is absent. Receipts `scope_and_shop`, `current_exports`, `source_inputs`, and `showroom_closures` under `state_107052_h/*_20261013_c.json` are explicitly development SDK metadata, not external mounting receipts.

The all-targets, no-dependency clippy check also passes: `cargo clippy --manifest-path crates/a7omic_luau_decompiler/Cargo.toml --locked --all-targets --no-deps`. The corrected captured sources remain offline research outputs; no corrected script was loaded into Roblox or delivered as an SDK dependency.

The latest native screenshot shows the catalog closed and AFK red/off; the agent made no restoration click against that already-restored state and released native UI ownership to the avatar chat. Prince Blade construction/mount, PrinceSlash activation, visual fidelity, restoration after an actual mount, and observer isolation are still unverified. The decoded payload and native factory address do not yet provide a lifecycle-safe external data trigger. No SDK constructor, mount, Clone, Emit, or Play was used to claim external success.

## Live GiveSwordNPC binding verification

The Rust reader now handles a requested registry reference that lies beyond a smaller core registry without aborting the valid game-registry capture. Requested counts remain bounded to 4,096; out-of-range registries produce explicit metadata. Two focused regressions cover registry boundaries and exact typed function-name parsing; all eight reader tests pass.

On PID 107052 with process birth 134363113011249501, `state_107052_h/factory_callback_20261013_f.json` independently retains game registry reference 45542, its callback closure at 2979385682512, nested creator closure at 2979579856016, and creator upvalue three at TValue slot 2979579856080. That slot references Instance userdata 2979391625840 and native Model 2986571813232, named GachaNPC with parent 2986571795312. The capture made 1,506 reads and zero writes or engine calls. The smaller core registry is explicitly skipped, not scanned at another reference.

Development SDK metadata identifies the enabled callback as `updateSword` and its nested function as `createSword` from `ReplicatedStorage.Observers.Lobby.GiveSwordNPC`. It separately confirms that the NPC Trove owns both its Idle AnimationTrack and EquippedSword Model with Destroy cleanup. Original captured source connects Sword and LobbySwordName attribute-change events; its callback cleans animations and the Trove before reading the name and invoking the creator. These SDK labels corroborate the native data capture; they are not a delivered-runtime dependency or external execution evidence. A later bounded native prototype inspection recovered no whitelisted function-name strings, so native prototype-name decoding remains unverified.

The destination TValue is not an external mount queue. Neither a GC-safe data rebinding transaction, a normal externally reachable event producer, ownership transfer from the NPC Trove, nor restoration after an actual player mount has been established. No pointer was rebound, no attribute was written, and no constructor, mount, Clone, Emit, or Play was invoked. `factory_binding_audit_20261013_f.json` records those limits explicitly. A bounded SDK search of local SwordsController closures exhausted its 100,000-object limit before covering all 422,161 objects; its empty result is incomplete and cannot establish that no other consumer exists. Production SkinPack behavior remains resource replacement only; full Prince Blade mounting and PrinceSlash activation remain unfinished.
