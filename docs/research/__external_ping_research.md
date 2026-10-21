# External local ping research

Date: 2026-09-27. Scope: primary-source research, external reader implementation, and read-only validation on the verified owner client.

The original Roblox value of about 50 ms versus A7OMIC's 25 ms was user-reported. The implementation now reads the local client's live `Data Ping` running average. A factor-of-two adjustment was not applied. Native application presentation still requires a rebuilt binary and its live cadence gate.

## Implemented reader and live evidence

[__ping.rs](../../apps/desktop/src/runtime/session/__ping.rs) supports only `version-2366ba214ec740ca`, verified against the owner's live process and executable SHA-256 `8e249c4fd24df55ee589b522dd8c389a9b78fad2bbd900d0744ae68964f6ea2d`. The exact `Stats/Network/ServerStatsItem/Data Ping` object has class `RunningAverageItemInt`. Its vtable RVA is `0x6CCA8C8`, and virtual slot 76 points to the formatting accessor at RVA `0x316B4B0`. Instructions at RVA `0x316B4D1` load the running-average pointer from `item + 0xC8` and the double mean from `average + 0x10`. These observed version-specific details are not a public Roblox ABI.

The reader checks the version, class, vtable, accessor entry, and the exact load instructions before binding. It returns the live mean in milliseconds without numeric-type or unit guessing. The generic `StatsItem.Value = 0xF80` read and its fallback decoders were removed from the active session. Both runtime metrics and Home use the same reader. The older recorder diagnostic continues to report its own unverified raw offset and was not changed into a validated ping reader.

Discovery runs on a dedicated read-only worker. Requests and results retain only the latest state. Existing session refresh bounds retry requests, while valid caches avoid child-list discovery. Sampling checks the current DataModel, every cached parent link, vtable, and running-average pointer before and after reading. Reparenting, removal, session replacement, failed reads, invalid values, and an unsupported layout return no ping. Samples do not enumerate children.

Initial read-only observations found live Data Ping around 47–52 ms while the separate Network Ping cached value was 18 ms. Data Ping's display cache at `item + 0xA0` remained around 63 ms during that interval, confirming why the live average is preferable to that stale cache. The final focused executable including the production reader collected 100 valid samples, with median 54.79 ms and range 47.00–78.84 ms. Direct-reader p50/p95 was 25.0/33.9 microseconds using the probe's RPM adapter. These timings do not include the production TargetProcess authorization wrapper and do not establish that Roblox's panel and A7OMIC presented synchronized values.

Evidence, focused test harnesses, and probes are retained in [work/external_ping_20260927](../../work/external_ping_20260927). The harness compiles the production ping owner and address types while stubbing unrelated SDK discovery. Full Cargo/application checks and live application cadence remain pending because C: and D: are below the repository's 30 GiB development floor and another native application/build owns the shared target. The standalone live probe is reader evidence, not application presentation acceptance.

The user clarified that the desired path is device -> server -> Roblox, rather than a server-wide ping statistic. This is interpreted as the local client's round trip until a reply reaches the Roblox client. Network ping measures the packet round trip. Data ping is the closer built-in metric when reliable replication queues are included. Neither measurement alone establishes input-to-visible gameplay response time, which additionally depends on input sampling, game-specific server work, and rendering. That distinction follows from the documented packet/replication boundaries. [Official ping definitions](https://create.roblox.com/docs/performance-optimization/identify#ping)

## Concrete external packet source

The follow-up request asks for actual public external implementation source. [userinfected/raknet-decryption](https://github.com/userinfected/raknet-decryption/tree/c1d2fad4e3bfc37743feda493bbeaf9384be6e03) contains an out-of-process Python UDP decoder, rather than a Roblox Lua ping script. The inspected repository was created and last pushed on 2026-03-23. This is implementation evidence, not proof of compatibility with the attached September client.

- [Connected ping decoder](https://github.com/userinfected/raknet-decryption/blob/c1d2fad4e3bfc37743feda493bbeaf9384be6e03/src/packets/packet_00_connected_ping.py) reads the ping timestamp. [Connected pong decoder](https://github.com/userinfected/raknet-decryption/blob/c1d2fad4e3bfc37743feda493bbeaf9384be6e03/src/packets/packet_03_connected_pong.py) reads ping and pong timestamps.
- [Replication ping decoder](https://github.com/userinfected/raknet-decryption/blob/c1d2fad4e3bfc37743feda493bbeaf9384be6e03/src/packets/packet_83_05_ping.py) and [ping-back decoder](https://github.com/userinfected/raknet-decryption/blob/c1d2fad4e3bfc37743feda493bbeaf9384be6e03/src/packets/packet_83_06_ping_back.py) parse timing fields. The ping decoder handles versions through 2, retaining raw output for newer versions. These functions decode fields, not a finished RTT calculation.
- [Sniffer implementation](https://github.com/userinfected/raknet-decryption/blob/c1d2fad4e3bfc37743feda493bbeaf9384be6e03/src/sniffer.py) requires a supplied session-key file to decode encrypted traffic. Its buffers retain payload/address tuples without packet capture timestamps, and logging uses `time.time()` at processing time. Replayed/deferred logs are therefore not valid capture-time RTT evidence. The [README](https://github.com/userinfected/raknet-decryption/blob/c1d2fad4e3bfc37743feda493bbeaf9384be6e03/README.md) explicitly requires the user's own session keys and provides no acquisition method. No keys were obtained and no traffic was captured in this research.

The engineering direction is to correlate an observed outbound ping with its inbound reply and calculate `local_reply_capture_time - local_ping_capture_time` using preserved timestamps from the same capture clock. This would measure that packet exchange at the capture boundary. It would not establish completion of Roblox client processing or presentation. Correlation, clock resolution, dropped packets, retransmission ambiguity and current protocol compatibility still need validation. Subtracting a server timestamp from a client clock is not a substitute for same-clock RTT.

The decoder credits [Arisstath/raknet-dissector](https://github.com/Arisstath/raknet-dissector/tree/1d25a8915c87606ed15cdefe02e8a99b37d7bb09). Its [ping packet structs](https://github.com/Arisstath/raknet-dissector/blob/1d25a8915c87606ed15cdefe02e8a99b37d7bb09/peer/PingPacketLayers.go) and [replication ping-back parser](https://github.com/Arisstath/raknet-dissector/blob/1d25a8915c87606ed15cdefe02e8a99b37d7bb09/peer/Packet83_06.go) are another concrete source for echoed timestamps. This older repository last pushed in 2020, so its packet layout must not be treated as a current-client contract.

## Which ping is being compared?

| Metric | Official meaning | Reference surface |
| --- | --- | --- |
| Network ping | Packet round-trip time, excluding replication processing | Performance Stats bar |
| Data ping | Reliable replication round-trip time, including client/server queues and retransmissions | Shift+F3 network debug stats; server-wide average in Developer Console |
| `Player:GetNetworkPing()` | Isolated network round-trip latency, returned in seconds | Engine method, client-side only for `Players.LocalPlayer` |

Roblox states that data ping is greater than or equal to network ping. Different processing and averaging can produce different displayed numbers. Identify the exact Roblox label and panel before choosing the target metric. These are separate measurements, not a universal factor-of-two relationship. [Official performance documentation](https://create.roblox.com/docs/performance-optimization/identify#ping)

The current method summary says: "Returns the round-trip, isolated network latency in seconds." Its API return type is `float`, and conversion to milliseconds is `seconds * 1000`, without another factor of two. This describes the engine method, not an arbitrary memory field. [Player documentation](https://create.roblox.com/docs/reference/engine/classes/Player#GetNetworkPing), [official YAML, lines 1627-1652](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/Player.yaml#L1627)

## Historical claims and official clarification

- A 2022 community tutorial inferred one-way latency because its readings were around half the debug-panel value. That is an observation and inference, not a confirmed API contract or evidence for today's external reader. [Historical tutorial](https://devforum.roblox.com/t/using-getnetworkping-to-get-players-ping/1613691)
- Roblox engineer `tnavarts` clarified in July 2021 that the originally described property had become a method returning a float in seconds. Timing an empty remote round trip differs because remote batching contributes delay. [Official engineering reply](https://devforum.roblox.com/t/release-notes-for-488/1379418/8)
- Roblox staff `ramblinwrek` explained in October 2023 that `GetNetworkPing()` isolates packet latency, while Shift+F3 also includes engine deserialization/processing. Different running-average algorithms can add discrepancies. [Official staff reply](https://devforum.roblox.com/t/getnetworkping-not-working-properly/2627647/2)
- In that thread, staff `PlumJar` described an average of five points and roughly five seconds between ping/pong initiation in October 2023. Staff explicitly warned that implementation details could change. This is historical evidence, not a current sampling guarantee. [Historical implementation explanation](https://devforum.roblox.com/t/getnetworkping-not-working-properly/2627647/8), [changeability caveat](https://devforum.roblox.com/t/getnetworkping-not-working-properly/2627647/10)
- In November 2025, `ramblinwrek` explained that the performance display's new source was named network ping and its old source data ping, which remained available in debug overlays and Developer Console. [Release 699 staff explanation](https://devforum.roblox.com/t/release-notes-for-699/4066099/41)

No primary source found establishes a historical one-way-to-round-trip API transition. Do not describe the community inference as such a transition.

## A7OMIC path before this implementation

The active [session module](../../apps/desktop/src/runtime/session/mod.rs) declares `resolve` and `engine`. Similarly named `session_resolver.rs`/`session_engine.rs` files are not the active module owners.

- `resolve.rs` resolved `Stats/Network/ServerStatsItem/Data Ping`.
- Its removed `read_metric` tried `f64`, then `u64`, then `f32` at one `item + offsets::stats_item::value()` address, accepting plausible ranges. Plausibility did not establish the field type, ownership, units, or metric.
- Its removed `normalize_ping_ms` multiplied values below 1 by 1000 and otherwise left them unchanged. A value of 25 stayed 25. There was no division by two in this path. Value-based unit guessing was ambiguous for valid sub-millisecond readings.
- `engine.rs` sampled that guessed value. [Live metrics UI](../../apps/frontend/src/components/__live_metrics.tsx) passed and rounded the resulting milliseconds. This was the local runtime metric, not server-list ping.
- [Offset JSON](../../apps/desktop/offsets/__offsets.json) identifies source `rbxoffsets`, Roblox `version-2366ba214ec740ca`, client `0.740.0.7400927`, and `StatsItem.Value = 3968` (`0xF80`). These are third-party metadata, not an official ABI contract or proof of the current process layout.
- The previous fake-memory decoding tests were replaced by [typed reader tests](../../apps/desktop/tests/unit/runtime/session/__ping_tests.rs). The old tests exercised the guessed decoding branches, not Roblox's actual layout or matching on-screen ping.

## Existing evidence already rejects an assumed field

[Recorder metrics, lines 102-106](../../tools/bladeball_recorder/__signals.py) deliberately returns `local_ping_ms: null` with `ping_state: unknown_unverified_offset`, retaining only the unverified raw `f64`. The [recorder README, line 22](../../tools/bladeball_recorder/README.md) says its historical live probe produced an invalid value and must not be used for timing corrections.

The existing [September 17 probe](../../work/bladeball/manual_20260917_201316/probe_schema3.json), at `sample.client_metrics`, contains `local_ping_ms: null`, `ping_state: unknown_unverified_offset`, and `ping_raw_unverified: 4.112441973302713e-294`. This is an observed historical artifact, not a new live measurement or proof of today's exact failure.

## Official API versus external memory

`StatsItem:GetValue()` returns the numeric metric as `double`; `GetValueString()` returns a formatted string. Both carry `PluginSecurity`. The official class has no `Value` property and documents no native address, byte offset, storage representation, or subclass layout. A method return type does not prove that an inline `f64` exists at `0xF80`. [StatsItem documentation](https://create.roblox.com/docs/reference/engine/classes/StatsItem), [official class YAML](https://github.com/Roblox/creator-docs/blob/main/content/en-us/reference/engine/classes/StatsItem.yaml)

Roblox's archived official Core-Scripts maps its ping metric to `Stats/PerformanceStats/Ping`, calls `GetValue()`, and formats the result directly as milliseconds without scaling. [StatsAggregator, lines 115-133](https://github.com/Roblox/Core-Scripts/blob/425d2d641bdc4b6c1104a9d5f6c53c9ea758c5cb/CoreScriptsRoot/Modules/Stats/StatsAggregator.lua#L115), [metric name, line 121](https://github.com/Roblox/Core-Scripts/blob/425d2d641bdc4b6c1104a9d5f6c53c9ea758c5cb/CoreScriptsRoot/Modules/Stats/StatsUtils.lua#L121), [milliseconds formatting, lines 247-248](https://github.com/Roblox/Core-Scripts/blob/425d2d641bdc4b6c1104a9d5f6c53c9ea758c5cb/CoreScriptsRoot/Modules/Stats/StatsUtils.lua#L247)

That repository is archived, with its last push in June 2020. `PerformanceStats/Ping` is a historical discovery candidate only. It does not prove that today's object exists, uses the same storage, or represents the post-2025 metric. No verified current official CoreScript reading `ServerStatsItem/Data Ping` was found in this research.

## Evidence required before a repair

1. Record the live client version and intended Roblox metric label, then collect timestamped readings from the same attached session and matching panel.
2. Verify the exact object's identity, class, parent chain, storage type and version-specific layout. Do not select a type because its decoded number looks reasonable.
3. Specify units from verified source behavior. Keep network RTT and replication RTT separate, and retain sample time/age and unavailable state.
4. Treat a typed, verified, version-specific read-only memory accessor as a research direction. Its feasibility for this metric has not been demonstrated. The engine Lua method itself is not an out-of-process API.
5. Discover only when needed, cache direct paths, validate parent/identity directly, and invalidate on session/target/object replacement. Missing objects need bounded worker retries. Discovery must stay off control/presentation hot paths and must not enumerate every frame.
6. Add focused ownership/read-count checks if traversal changes. Any runtime scheduling or control-to-presentation repair must also pass the repository's live cadence gate. No runtime or gameplay validation was performed for this documentation-only change.

An external screen capture/OCR of the selected Roblox stats panel is an engineering fallback for comparison when the memory accessor is not verified. It measures a displayed, potentially averaged and rounded statistic, not every packet or input-to-visible latency. ICMP probing of a server address measures a different echo path and cannot supply Roblox replication queue time. An exact application-response measurement requires a correlated request/reply with local timestamps and, if the target is visible response, an observed presentation timestamp. There is no verified generic external accessor for that complete path in this research.

The research-only conclusion was that the original external metric reader was unverified. The later implementation and its read-only field evidence are described above. A factor-of-two patch would have concealed the original uncertainty.

## Public external memory implementations

Public implementation source was inspected on 2026-09-27. The following C++ examples actually read another process's memory rather than calling Roblox Lua. They are historical implementation evidence, not validated current offsets or correctness receipts.

| Source and pinned commit date | Actual ping accessor | Validity limits |
| --- | --- | --- |
| [jaesybr/Silence-External, 2024-05-18](https://github.com/jaesybr/Silence-External/blob/ea39e2f0c03d9112210ee4f4941dc7d2a1ddd2c5/roblox/classes/classes.cpp#L437) | Reads `float` from generic instance `self + 0x3F8`, then multiplies by `2000`. | Commented debug usage at lines 288-294 calls `players.get_local_player().get_ping()`. The repository description explicitly says it is not updated to the latest Roblox version. No live evidence or semantic proof accompanies that scaling. |
| [4r6z/Silence, 2026-03-04](https://github.com/4r6z/Silence/blob/bf5dc27a425d11ab2b3e52761ea112fbb9ea5bbc/Silence/rbx/sdk/sdk.cpp#L278) | Reads `float` from generic instance `self + 0xCC`, then multiplies by `2000`. | Its active caller reads the selected character part rather than verified LocalPlayer. That object mismatch defeats using this implementation as a correct reference. |
| [4r6z/antagonist, 2026-03-04](https://github.com/4r6z/antagonist/blob/b0e05975f6798dcf4433a2ae9ab9363c1886b16a/antagonist/roblox/classes/classes.cpp#L282) | Reads `float` from `self + Offsets::DataModel::ServerIP`, then multiplies by `2000`. | The referenced constant is `0x5E0` and explicitly named ServerIP. No matching `get_ping` call site was found by repository-scoped code search beyond its declaration/definition. This is a suspicious accessor, not demonstrated latency storage. |

The original Silence backend calls `DeviceIoControl` through `mem::read_physical`, so it is an external kernel-driver read, not `ReadProcessMemory`. [Original backend, lines 47-58 and 117-122](https://github.com/jaesybr/Silence-External/blob/ea39e2f0c03d9112210ee4f4941dc7d2a1ddd2c5/roblox/driver/driver_impl.hpp#L47)

Both 4r6z versions retain a `drv` namespace but their concrete `ReadPhys` implementation calls Win32 `ReadProcessMemory`. Thus there are concrete usermode external examples, despite the misleading backend name. They request `PROCESS_ALL_ACCESS` and discard read success/byte count, so their error handling should not be copied. [Silence backend, lines 12-22](https://github.com/4r6z/Silence/blob/bf5dc27a425d11ab2b3e52761ea112fbb9ea5bbc/Silence/driver/driver.cpp#L12), [antagonist backend, lines 12-22](https://github.com/4r6z/antagonist/blob/b0e05975f6798dcf4433a2ae9ab9363c1886b16a/antagonist/driver/driver.cpp#L12)

In 4r6z/Silence, selection assigns `closest_player = head` and returns that part, later passes it into `run`, and calls `player.get_ping()` inside that function. This is an observed wrong-object use, not a proven LocalPlayer read. [Selection at lines 152-156](https://github.com/4r6z/Silence/blob/bf5dc27a425d11ab2b3e52761ea112fbb9ea5bbc/Silence/features/aimbot/aimbot.cpp#L152), [ping use at line 191](https://github.com/4r6z/Silence/blob/bf5dc27a425d11ab2b3e52761ea112fbb9ea5bbc/Silence/features/aimbot/aimbot.cpp#L191), [call at line 301](https://github.com/4r6z/Silence/blob/bf5dc27a425d11ab2b3e52761ea112fbb9ea5bbc/Silence/features/aimbot/aimbot.cpp#L301)

The antagonist offset's actual name/value is visible in [offsets.hpp, line 123](https://github.com/4r6z/antagonist/blob/b0e05975f6798dcf4433a2ae9ab9363c1886b16a/antagonist/roblox/classes/offsets.hpp#L123). A recent repository commit timestamp does not show that this field or scaling was tested on a recent Roblox build.

The Rust [Nexus external demo offset loader](https://github.com/nexusunderground/Nexus-Roblox-External-DEMO/blob/89f8d4c81475196dd6c6dfa8b91b27803e89cc02/src/core/offset_loader.rs#L50) stores a `stats_item` offset map and maps a legacy `Ping` name to `misc.Ping` at line 454. This metadata import is not a ping accessor or live result. The bounded searches did not identify an independently verified current Rust `StatsItem.Value` reader.

The original Silence LocalPlayer call remains a separate research candidate, not proof that a suitable current player field exists. The implementation instead uses the version-matched local Data Ping average validated above. The three public offsets must not be transplanted into A7OMIC, and their `*2000` operation must not be applied to StatsItem data. Native-panel comparison remains a required application acceptance step.
