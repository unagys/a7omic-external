# FastFlag JSON reload

Existing preset JSON files are read at runtime as well as embedded as fallbacks.
In development, edit `apps/desktop/assets/fastflags/<preset-file>.json`.
Packaged Windows builds read `assets/fastflags/<preset-file>.json` beside the executable.
The bundle includes these JSON files. A rebuild is needed once to install this reload implementation.

Only enabled presets are polled. The existing runtime cycle requests file reads on a dedicated worker
and consumes the completed batch on a later cycle. With the current five-second runtime cycle,
allow approximately five to ten seconds for an edit to apply, plus any file I/O delay.
Reload also works when continuous reapplication is disabled. Adding a new preset file still requires
registering its preset; adding or changing entries in an existing preset does not.

Values may be booleans, 32-bit integers, or their string forms:

```json
{
  "FFlagDebugDisplayFPS": "True"
}
```

Unprefixed names are accepted in preset JSON when they match a known offset name.
A name such as `ImproveGraphics` only works if the target's versioned offset table contains it.
Unknown names fail the apply with an error; adding a JSON key does not create a target feature.
Known removed preset flags retain their existing skip behavior. Custom settings still require the
existing FastFlag prefixes and reject all missing offsets.

The engine restores original values before applying an edited active preset, so deleted entries
do not remain applied. Malformed JSON and unsupported value types hold the last applied target
values and report an asset error until corrected. Files are limited to 1 MiB. Missing files fall
back to their embedded preset. No file reads occur on the control/presentation path.

The existing precedence remains: preset order, UI overrides for shadow/texture values, custom
values, then exclusions. File changes do not override those explicit settings.
