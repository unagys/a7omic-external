# Roblox offset versions

The desktop runtime selects a bundled offset and FastFlag snapshot by the SHA-256
of the attached `RobloxPlayerBeta.exe`. `__binary_hashes.json` maps the executable
hash to its `version-<16 hex digits>` build ID. Folder names are not trusted for
offset selection: a launcher can keep an older binary inside a newer folder.
The latest snapshot lives in `apps/desktop/offsets/__offsets.json` and
`__fastflags.json`. Older snapshots live in `apps/desktop/offsets/versions/` and
`apps/desktop/offsets/versions/fastflags/`. An unknown executable fails attachment;
the runtime never substitutes a neighboring version.

The hourly `roblox-offset-update` workflow runs `scripts/__sync_offsets.ps1`
against the current production build and opens a reviewable PR. It archives the
previous snapshots before replacing the latest pair. For a new build, it also
downloads the official `RobloxApp.zip`, verifies its package MD5, and records
the executable SHA-256. An older build can be
added or refreshed with:

```powershell
pwsh -NoProfile -File scripts/__sync_offsets.ps1 -Version version-4310300497aa4917
```

The script keeps the current snapshot when the requested historical build is
different. It requires version-matched offset and FastFlag data, validates the
provider's offset checksum, and retains an existing archive if a historical
provider response fails that checksum. The archived build becomes available to
users after the resulting application build is shipped; running applications
do not download or apply unreviewed offsets.
