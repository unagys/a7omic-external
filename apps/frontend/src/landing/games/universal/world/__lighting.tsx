import {
  __settings_color_picker as __ColorPicker,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_text_input as __TextInput,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import { __universal_defaults, type universal_settings } from "../../../../lib/__universal";

type lighting_settings = universal_settings["world"];
type sky_settings      = lighting_settings["sky"];

const __sky_presets = {

  "Warm Cabin": {
    skybox_bk: "162001887",
    skybox_dn: "161998893",
    skybox_ft: "162001897",
    skybox_lf: "162001904",
    skybox_rt: "162001919",
    skybox_up: "162001926"
  },
  "Purple Nebula": {
    skybox_bk: "159454299",
    skybox_dn: "159454296",
    skybox_ft: "159454293",
    skybox_lf: "159454286",
    skybox_rt: "159454300",
    skybox_up: "159454288"
  },
  "Night Sky": {
    skybox_bk: "12064107",
    skybox_dn: "12064152",
    skybox_ft: "12064121",
    skybox_lf: "12063984",
    skybox_rt: "12064115",
    skybox_up: "12064131"
  },
  "Pink Daylight": {
    skybox_bk: "271042516",
    skybox_dn: "271077243",
    skybox_ft: "271042556",
    skybox_lf: "271042310",
    skybox_rt: "271042467",
    skybox_up: "271077958"
  }

} as const satisfies Record<string, Omit<sky_settings, "enabled">>;

const __sky_options = [...Object.keys(__sky_presets), "Custom"] as const;

type props = {
  save: (patch: Record<string, unknown>, next: lighting_settings, delayed?: boolean) => void;
  settings: lighting_settings;
};

/**begin universal lighting */
export function __universal_lighting({ save, settings }: props) {

  const __exposure = settings.exposure ?? __universal_defaults.world.exposure;
  const __sky      = settings.sky ?? __universal_defaults.world.sky;
  const __preset   =
    Object.entries(__sky_presets).find(([, faces]) =>
      Object.entries(faces).every(([key, value]) => __sky[key as keyof typeof faces] === value)
    )?.[0] ?? "Custom";

  function save_sky(patch: Partial<sky_settings>) {

    save({ sky: patch }, { ...settings, sky: { ...__sky, ...patch } });

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-world-page="lighting">
      <__SettingsGroup label="World Lighting">
        <__Card>
          <__Row tooltip="Restore the original color when disabled or detached." label="Ambience">
            <div className="flex items-center gap-2">
              <__ColorPicker
                disabled = {!settings.ambient.enabled}
                label    = "Ambient override color"
                on_change={(color) =>
                  save({ ambient: { color } }, { ...settings, ambient: { ...settings.ambient, color } })
                }
                value={settings.ambient.color}
              />
              <__Toggle
                checked = {settings.ambient.enabled}
                label   = "Ambient override enabled"
                on_change={(enabled) =>
                  save({ ambient: { enabled } }, { ...settings, ambient: { ...settings.ambient, enabled } })
                }
              />
            </div>
          </__Row>
          <__Row tooltip="Restore the original brightness when disabled or detached." label="Brightness">
            <div className="flex items-center gap-2">
              <__Slider
                disabled = {!settings.brightness.enabled}
                label    = "World brightness"
                max      = {10}
                min      = {0}
                on_change={(value) =>
                  save({ brightness: { value } }, { ...settings, brightness: { ...settings.brightness, value } }, true)
                }
                step   = {0.1}
                suffix = ""
                value  = {settings.brightness.value}
              />
              <__Toggle
                checked = {settings.brightness.enabled}
                label   = "Brightness override enabled"
                on_change={(enabled) =>
                  save({ brightness: { enabled } }, { ...settings, brightness: { ...settings.brightness, enabled } })
                }
              />
            </div>
          </__Row>
          <__Row tooltip="Restore the original exposure when disabled or detached." label="Exposure">
            <div className="flex items-center gap-2">
              <__Slider
                disabled = {!__exposure.enabled}
                label    = "World exposure"
                max      = {5}
                min      = {-5}
                on_change={(value) =>
                  save({ exposure: { value } }, { ...settings, exposure: { ...__exposure, value } }, true)
                }
                step   = {0.1}
                suffix = ""
                value  = {__exposure.value}
              />
              <__Toggle
                checked = {__exposure.enabled}
                label   = "Exposure override enabled"
                on_change={(enabled) =>
                  save({ exposure: { enabled } }, { ...settings, exposure: { ...__exposure, enabled } })
                }
              />
            </div>
          </__Row>
          <__Row tooltip="Set the fog distance. Disable to restore the original fog." label="Custom Fog">
            <div className="flex items-center gap-2">
              <__Slider
                disabled  = {!settings.fog.enabled}
                label     = "Fog distance"
                max       = {100000}
                min       = {Math.max(0, settings.fog.start)}
                on_change = {(end) => save({ fog: { end } }, { ...settings, fog: { ...settings.fog, end } }, true)}
                step      = {25}
                suffix    = " studs"
                value     = {settings.fog.end}
              />
              <__Toggle
                checked   = {settings.fog.enabled}
                label     = "Fog override enabled"
                on_change = {(enabled) => save({ fog: { enabled } }, { ...settings, fog: { ...settings.fog, enabled } })}
              />
            </div>
          </__Row>
          <__Row tooltip="Distance where fog begins." label="Fog Start">
            <__Slider
              disabled  = {!settings.fog.enabled || settings.fog.end <= 0}
              label     = "Fog start"
              max       = {Math.max(1, settings.fog.end)}
              min       = {0}
              on_change = {(start) => save({ fog: { start } }, { ...settings, fog: { ...settings.fog, start } }, true)}
              suffix    = " studs"
              value     = {settings.fog.start}
            />
          </__Row>
          <__Row tooltip="Set the time of day. Disable to restore the original time." label="Clock Time">
            <div className="flex items-center gap-2">
              <__Slider
                disabled = {!settings.time.enabled}
                label    = "Time of day"
                max      = {24}
                min      = {0}
                on_change={(value) =>
                  save({ time: { value } }, { ...settings, time: { ...settings.time, value } }, true)
                }
                step   = {0.25}
                suffix = " h"
                value  = {settings.time.value}
              />
              <__Toggle
                checked = {settings.time.enabled}
                label   = "Time override enabled"
                on_change={(enabled) =>
                  save({ time: { enabled } }, { ...settings, time: { ...settings.time, enabled } })
                }
              />
            </div>
          </__Row>
          <__Row
            tooltip = "Replace all six faces of the active Roblox Sky instance and restore them when disabled."
            label   = "Custom Sky"
          >
            <div className="flex items-center gap-2">
              <__Select
                disabled = {!__sky.enabled}
                label    = "Sky preset"
                on_change={(value) => {

                  if (value === "Custom") return;
                  const __faces = __sky_presets[value as keyof typeof __sky_presets];
                  if (__faces) save_sky(__faces);

                }}
                options = {__sky_options}
                value   = {__preset}
              />
              <__Toggle
                checked   = {__sky.enabled}
                label     = "Custom Sky enabled"
                on_change = {(enabled) => save_sky({ enabled })}
              />
            </div>
          </__Row>
          {(
            [
              ["Back asset ID", "skybox_bk"],
              ["Down asset ID", "skybox_dn"],
              ["Front asset ID", "skybox_ft"],
              ["Left asset ID", "skybox_lf"],
              ["Right asset ID", "skybox_rt"],
              ["Up asset ID", "skybox_up"]
            ] as const
          ).map(([label, key]) => (
            <__Row key={key} tooltip="Enter the numeric Roblox image asset ID for this cubemap face." label={label}>
              <__TextInput
                input_mode = "numeric"
                label      = {`Sky ${label.toLowerCase()}`}
                max_length = {20}
                on_change  = {(value) => save_sky({ [key]: value })}
                value      = {__sky[key]}
              />
            </__Row>
          ))}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
