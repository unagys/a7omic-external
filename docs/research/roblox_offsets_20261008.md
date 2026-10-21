# Roblox offset update, 2026-10-08

The requested build is `version-cec3ad5889b447cf`, client version `0.742.0.7421053`.
The running signed executable and the executable in the official client package
have the same SHA-256:
`11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe`.
The official package MD5 is `fcb9e6e381cdc82049c9bfe03ae54878`.

The update replaces the latest offset and FastFlag snapshots and adds this
executable to the bundled binary registry. The previous `version-02c37bc51a384b8f`
pair is archived byte-for-byte. All previous executable hashes remain unchanged.
Folder names do not select offsets, and unknown executable hashes remain rejected.

## Sources and missing fields

Sources were fetched directly and checked against their version and checksum:

- [Official WindowsPlayer production identity](https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer)
- [Versioned provider metadata](https://www.rbxoffsets.com/api/v1/windows/offsets/version-cec3ad5889b447cf)
- [Versioned provider dump](https://www.rbxoffsets.com/api/v1/windows/offsets/version-cec3ad5889b447cf/json)
- [Versioned FastFlags](https://www.rbxoffsets.com/api/v1/windows/fflags/version-cec3ad5889b447cf/json)
- [Official RobloxApp.zip](https://setup.rbxcdn.com/version-cec3ad5889b447cf-RobloxApp.zip)

The raw provider JSON matches metadata SHA-256
`8bc07967415eb4f365f156824e3b96f66d43e9137eea097dcb0f1926ecdbff2d`.
The provider and its mirrored dump omit two required fields. Build-specific
overrides were added only after read-only verification of this exact executable:

- `VisualEngine.FrameCounter = 0x10`: 60 bounded header observations on PID 5100
  retained the same process creation time, executable digest, module, and visual
  engine pointer. The counter advanced from 815396 to 815635 over 2.1178 seconds,
  with no failed reads. Other increasing header fields decode as elapsed-time
  floating-point values and were excluded. This is field identity evidence, not
  a display cadence acceptance measurement.
- `LinearVelocity.VectorVelocity = 0x234`: the initialized `LinearVelocity`
  descriptor at RVA `0x8b28860` identifies the property and owns its descriptor.
  Getter RVA `0xe60370` reads 12 bytes at `rcx + 0xdc`; adapter RVA `0xe29560`
  passes `r8 + 0x158`, giving `0xdc + 0x158 = 0x234`. The current reflected
  property stores its accessor at `0x98`, whereas the earlier probe used `0x90`.
  These exact instructions and descriptor checks establish the override; no
  gameplay velocity readback or target write is claimed.

The static executable has a readable thin import table and no on-disk exception
directory. Static registration search found no usable references. A bounded
read-only pass over the loaded code located the initialized class registration;
unreadable pages remained unreadable and were skipped. No complete module dump,
hook, patch, injected code, protection change, or gameplay input was used.
Existing internal runtime offsets in `__runtime.json` are unchanged and retain
their own executable/version guards.

## Validation

The synced data supplies all 98 fields required by the current Rust build source.
There are 127 selected FastFlag offsets; `DisablePostFx` remains explicitly
unavailable, as in the preceding snapshot. PowerShell parsing, the existing four
required-field checks, and the canonical spacing check for the edited offset
test owner pass. The real generated offset module and its private unit suite
pass three tests, including this executable, previous builds, and unknown-hash
rejection. The standalone offset harness emits existing constant-name warnings.

The configured command `bun.cmd run app:dev -NoWatch` completed the development
build in 4m 35s. The rebuilt app, PID 73084, reports `connection=attached`,
`target_pid=5100`, `target_version=version-cec3ad5889b447cf`,
`target_identity_verified=true`, and `error=null` through its authenticated local
bridge. Native executable SHA-256 is
`e07ce55e7137900a7d26d7192a3362c2209e6ee3e9537240abce5ebce5902056`.

The existing avatar bridge smoke suite was rerun against this rebuilt executable:
21 checks passed and its test draft was released. The original receipt remains
in the earlier avatar task directory. The new receipt is `live_app_result.json`
under this offset task. The draft backend still reports
`character_apply_available=false`; these checks do not establish visible avatar
application. The development launcher uses its existing auth bypass, so this
does not validate a production license session. Profile selection remains unset,
profile status is idle, and no gameplay or active-profile cadence acceptance is
claimed. The configured development app remains running.

Evidence and reproducible probes are under `work/offset_update_20261008`.
Preimages preserve the starting snapshots and updater. Independent concurrent
launcher/updater edits were retained; this task adds only the two verified map
entries to that script. No commit, push, branch switch, dependency installation,
or cleanup occurred. Native validation uses the user's existing session-specific
storage exception; the normal 30 GiB development floor is unchanged.
