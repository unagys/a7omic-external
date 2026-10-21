import { useEffect, useState } from "react";

import {
  __settings_button as __Button,
  __settings_color_picker as __ColorPicker,
  __settings_notice as __Notice,
  __settings_slider as __Slider,
  __settings_text_input as __TextInput,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../components/layout/__settings_frame";
import { __application_defaults, type app_state, type settings_store } from "../../../lib/settings/__store";
import { invoke_backend } from "../../../lib/bridge/__bridge";
import {
  __fastflag_defaults,
  __player_bindings_defaults,
  __player_mods_defaults,
  __ranked_tracker_defaults,
  type bladeball_fastflag_settings,
  type bladeball_feature_binding_settings,
  type bladeball_player_bindings_settings,
  type bladeball_player_mods_settings
} from "../../../lib/__bladeball";
import type { bound_feature_settings } from "../../../lib/__universal";
import { __blade_ball_ball_stats as __BladeBallBallStats } from "./__ball_stats";
import { __blade_ball_bound_control as __BladeBallBoundControl } from "./__controls";
import { __blade_ball_configs as __BladeBallConfigs } from "./__configs";
import { __blade_ball_spam as __BladeBallSpam } from "./combat/__spam";
import { use_bladeball } from "./__use_bladeball";

export type bladeball_profile_page =
  | "blade_application"
  | "blade_auto_spam"
  | "blade_ball_stats"
  | "blade_configs"
  | "blade_fastflags"
  | "blade_interface"
  | "blade_manual_spam"
  | "blade_player_camera"
  | "blade_player_movement"
  | "blade_ranked_tracker";

type player_id = keyof bladeball_player_bindings_settings;
type player_enabled_key =
  | "camera_fov_enabled"
  | "fly_enabled"
  | "jump_power_enabled"
  | "noclip_enabled"
  | "spinbot_enabled"
  | "walkspeed_enabled";
type fastflag_toggle_key = Exclude<keyof bladeball_fastflag_settings, "disable_shadows_value" | "low_quality_value">;

const __enabled_keys: Record<player_id, player_enabled_key> = {

  camera_fov: "camera_fov_enabled",
  fly: "fly_enabled",
  jump_power: "jump_power_enabled",
  noclip: "noclip_enabled",
  spinbot: "spinbot_enabled",
  walkspeed: "walkspeed_enabled"

};

const __flag_items: readonly { key: fastflag_toggle_key; label: string }[] = [

  { key: "display_roblox_fps", label: "Display Roblox FPS" },
  { key: "fps_boost", label: "FPS Boost" },
  { key: "gray_sky", label: "Gray Sky" },
  { key: "force_region", label: "Force Region" },
  { key: "lag_ball", label: "Lag Ball" },
  { key: "disable_shadows", label: "Disable Shadows" },
  { key: "hide_gui", label: "Hide GUI" },
  { key: "ping_boost", label: "Ping Boost" },
  { key: "low_quality", label: "Low Quality" },
  { key: "fps_ping_boost_streamable", label: "FPS/Ping Boost Streamable" },
  { key: "continuously_set_fastflags", label: "Continuously Set FastFlags" }

] as const;

function player_binding(
  mods: bladeball_player_mods_settings,
  bindings: bladeball_player_bindings_settings,
  id: player_id
): bound_feature_settings {

  return {
    enabled: mods[__enabled_keys[id]],
    keybind: bindings[id].keybind,
    mode: bindings[id].mode,
    notify: bindings[id].notify
  };

}

function __player_feature({
  bindings,
  disabled,
  id,
  label,
  mods,
  store
}: {
  bindings: bladeball_player_bindings_settings;
  disabled: boolean;
  id: player_id;
  label: string;
  mods: bladeball_player_mods_settings;
  store?: settings_store | undefined;
}) {

  function save(patch: Partial<bound_feature_settings>) {

    if (disabled || !store) return;
    const player_mods = patch.enabled === undefined ? {} : { [__enabled_keys[id]]: patch.enabled };
    const player_bindings: Partial<bladeball_feature_binding_settings> = {

      ...(patch.keybind === undefined ? {} : { keybind: patch.keybind }),
      ...(patch.mode === undefined ? {} : { mode: patch.mode }),
      ...(patch.notify === undefined ? {} : { notify: patch.notify })

    };

    void store.update({
      ...(Object.keys(player_mods).length === 0 ? {} : { player_mods }),
      ...(Object.keys(player_bindings).length === 0 ? {} : { player_bindings: { [id]: player_bindings } })
    });

  }

  return (

    <__BladeBallBoundControl
      binding   = {player_binding(mods, bindings, id)}
      disabled  = {disabled}
      label     = {label}
      on_change = {save}
    />

  );

}

const __PlayerFeature = __player_feature;

function __player_movement({ store }: { store?: settings_store | undefined }) {

  const { settings, snapshot } = use_bladeball(store);
  const mods                   = settings?.player_mods ?? __player_mods_defaults;
  const bindings               = settings?.player_bindings ?? __player_bindings_defaults;
  const disabled               = snapshot.loading || !store || !settings?.player_mods || !settings?.player_bindings;

  function save(values: Partial<bladeball_player_mods_settings>, delayed = false) {

    if (disabled || !store) return;
    const update = { player_mods: values };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="player-movement" data-layout="grouped-rows">
      <__SettingsGroup label="Movement">
        <__Card>
          <__PlayerFeature
            bindings = {bindings}
            disabled = {disabled}
            id       = "walkspeed"
            label    = "Walkspeed"
            mods     = {mods}
            store    = {store}
          />
          <__PlayerFeature
            bindings = {bindings}
            disabled = {disabled}
            id       = "jump_power"
            label    = "Jump Power"
            mods     = {mods}
            store    = {store}
          />
          <__PlayerFeature
            bindings = {bindings}
            disabled = {disabled}
            id       = "noclip"
            label    = "Noclip"
            mods     = {mods}
            store    = {store}
          />
          <__PlayerFeature bindings={bindings} disabled={disabled} id="fly" label="Fly" mods={mods} store={store} />
          <__PlayerFeature
            bindings = {bindings}
            disabled = {disabled}
            id       = "spinbot"
            label    = "Spinbot"
            mods     = {mods}
            store    = {store}
          />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Values">
        <__Card>
          <__Row label="Walk Speed">
            <__Slider
              disabled  = {disabled}
              label     = "Walk speed"
              max       = {1000}
              min       = {1}
              on_change = {(walkspeed) => save({ walkspeed }, true)}
              suffix    = ""
              value     = {mods.walkspeed}
            />
          </__Row>
          <__Row label="Jump Power">
            <__Slider
              disabled  = {disabled}
              label     = "Jump power"
              max       = {1000}
              min       = {1}
              on_change = {(jump_power) => save({ jump_power }, true)}
              suffix    = ""
              value     = {mods.jump_power}
            />
          </__Row>
          <__Row label="Fly Speed">
            <__Slider
              disabled  = {disabled}
              label     = "Fly speed"
              max       = {1000}
              min       = {1}
              on_change = {(fly_speed) => save({ fly_speed }, true)}
              suffix    = ""
              value     = {mods.fly_speed}
            />
          </__Row>
          <__Row label="Spinbot Speed">
            <__Slider
              disabled  = {disabled}
              label     = "Spinbot speed"
              max       = {50}
              min       = {1}
              on_change = {(spinbot_speed) => save({ spinbot_speed }, true)}
              suffix    = ""
              value     = {mods.spinbot_speed}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __player_camera({ store }: { store?: settings_store | undefined }) {

  const { settings, snapshot } = use_bladeball(store);
  const mods                   = settings?.player_mods ?? __player_mods_defaults;
  const bindings               = settings?.player_bindings ?? __player_bindings_defaults;
  const disabled               = snapshot.loading || !store || !settings?.player_mods || !settings?.player_bindings;

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="player-camera" data-layout="grouped-rows">
      <__SettingsGroup label="Camera">
        <__Card>
          <__PlayerFeature
            bindings = {bindings}
            disabled = {disabled}
            id       = "camera_fov"
            label    = "Camera FOV"
            mods     = {mods}
            store    = {store}
          />
          <__Row label="FOV">
            <__Slider
              disabled = {disabled}
              label    = "Camera FOV"
              max      = {120}
              min      = {30}
              on_change={(camera_fov_degrees) => {

                if (store && !disabled) store.queue_slider({ player_mods: { camera_fov_degrees } });

              }}
              suffix = "°"
              value  = {mods.camera_fov_degrees}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __fast_flags({ store }: { store?: settings_store | undefined }) {

  const { settings, snapshot } = use_bladeball(store);
  const values                 = settings?.fastflags ?? __fastflag_defaults;
  const disabled               = snapshot.loading || !store || !settings?.fastflags;
  const [warning, set_warning] = useState(true);

  function save(patch: Partial<bladeball_fastflag_settings>, delayed = false) {

    if (disabled || !store) return;
    const update = { fastflags: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="fastflags" data-layout="grouped-rows">
      {warning && (
        <__Notice
          description = "Blade Ball's vendor baseline warns that FastFlags can cause bans and may require a Roblox restart. These controls expose only A7OMIC presets with native restore ownership."
          on_close    = {() => set_warning(false)}
          title       = "Ban-risk settings"
          tone        = "warning"
        />
      )}
      <__SettingsGroup label="FastFlags">
        <__Card>
          {__flag_items.map(({ key, label }) => (
            <__Row key={key} label={label}>
              <__Toggle
                checked   = {Boolean(values[key])}
                disabled  = {disabled}
                label     = {label + " enabled"}
                on_change = {(value) => save({ [key]: value })}
              />
            </__Row>
          ))}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Preset Values">
        <__Card>
          <__Row label="Shadow Quality">
            <__Slider
              disabled  = {disabled || !values.disable_shadows}
              label     = "Disable shadows value"
              max       = {21}
              min       = {0}
              on_change = {(disable_shadows_value) => save({ disable_shadows_value }, true)}
              suffix    = ""
              value     = {values.disable_shadows_value}
            />
          </__Row>
          <__Row label="Low Quality Value">
            <__Slider
              disabled  = {disabled || !values.low_quality}
              label     = "Low quality value"
              max       = {255}
              min       = {0}
              on_change = {(low_quality_value) => save({ low_quality_value }, true)}
              suffix    = ""
              value     = {values.low_quality_value}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __ranked_tracker({ store }: { store?: settings_store | undefined }) {

  const { settings, snapshot } = use_bladeball(store);
  const values                 = settings?.ranked_tracker ?? __ranked_tracker_defaults;
  const disabled               = snapshot.loading || !store || !settings?.ranked_tracker;
  const [webhook, set_webhook] = useState(values.webhook_url);

  useEffect(() => {

    set_webhook(values.webhook_url);

  }, [values.webhook_url]);

  const valid = webhook.trim() === "" || webhook.trim().startsWith("https://");

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ranked-tracker" data-layout="grouped-rows">
      <__SettingsGroup label="Ranked Tracker">
        <__Card>
          <__Row description="Track verified ranked lobby, match, roster, and Elo transitions" label="Ranked Tracker">
            <__Toggle
              checked  = {values.enabled}
              disabled = {disabled}
              label    = "Ranked tracker enabled"
              on_change={(enabled) => {

                if (store && !disabled) void store.update({ ranked_tracker: { enabled } });

              }}
            />
          </__Row>
          <__Row description="Optional HTTPS endpoint used by the bounded ranked update worker" label="Webhook">
            <div className="flex w-72 items-center justify-end gap-2">
              <div className="min-w-0 flex-1">
                <__TextInput
                  disabled    = {disabled}
                  label       = "Ranked tracker webhook URL"
                  max_length  = {2048}
                  on_change   = {set_webhook}
                  placeholder = "https://..."
                  value       = {webhook}
                />
              </div>
              <__Button
                disabled = {disabled || !valid || webhook.trim() === values.webhook_url}
                label    = "Save"
                on_click={() => {

                  if (store) void store.update({ ranked_tracker: { webhook_url: webhook.trim() } });

                }}
              />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __interface({ store }: { store?: settings_store | undefined }) {

  const { application: current_application, snapshot } = use_bladeball(store);
  const application                                    = current_application ?? __application_defaults;
  const value                                          = application.preferences.interface;
  const keybinds                                       = application.preferences.keybinds;
  const disabled                                       = snapshot.loading || !store || !current_application;
  const menu_binding: bound_feature_settings = {

    enabled: keybinds.menu_key_enabled,
    keybind: keybinds.menu_keybind,
    mode: keybinds.menu_key_mode,
    notify: keybinds.menu_key_notify

  };

  function save_interface(patch: Partial<typeof value>, delayed = false) {

    if (disabled || !store) return;
    const update = { application: { preferences: { interface: patch } } };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  function save_menu(patch: Partial<bound_feature_settings>) {

    if (disabled || !store) return;
    void store.update({
      application: {
        preferences: {
          keybinds: {
            ...(patch.enabled === undefined ? {} : { menu_key_enabled: patch.enabled }),
            ...(patch.keybind === undefined ? {} : { menu_keybind: patch.keybind }),
            ...(patch.mode === undefined ? {} : { menu_key_mode: patch.mode }),
            ...(patch.notify === undefined ? {} : { menu_key_notify: patch.notify })
          }
        }
      }
    });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="interface" data-layout="grouped-rows">
      <__SettingsGroup label="Interface">
        <__Card>
          <__BladeBallBoundControl binding={menu_binding} disabled={disabled} label="Menu Key" on_change={save_menu} />
          <__Row label="Accent Color">
            <__ColorPicker
              disabled  = {disabled}
              label     = "Accent color"
              on_change = {(accent_color) => save_interface({ accent_color }, true)}
              value     = {value.accent_color ?? "#478AF7"}
            />
          </__Row>
          <__Row label="Background Dimming">
            <__Toggle
              checked   = {value.background_dimming}
              disabled  = {disabled}
              label     = "Background dimming enabled"
              on_change = {(background_dimming) => save_interface({ background_dimming })}
            />
          </__Row>
          <__Row label="Snowfall">
            <__Toggle
              checked   = {value.snow_effect}
              disabled  = {disabled}
              label     = "Snowfall enabled"
              on_change = {(snow_effect) => save_interface({ snow_effect })}
            />
          </__Row>
          <__Row label="Interface Motion">
            <__Toggle
              checked   = {value.motion}
              disabled  = {disabled}
              label     = "Interface motion enabled"
              on_change = {(motion) => save_interface({ motion })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __application({ store }: { store?: settings_store | undefined }) {

  const { application: current_application, snapshot } = use_bladeball(store);
  const application                                    = current_application ?? __application_defaults;
  const behavior                                       = application.preferences.behavior;
  const disabled                                       = snapshot.loading || !store || !current_application;
  const [status, set_status]                           = useState<string | null>(null);

  function set_behavior(patch: Partial<typeof behavior>) {

    if (disabled || !store) return;
    void store.update({ application: { preferences: { behavior: patch } } });

  }

  async function run(label: string, action: () => Promise<unknown>) {

    set_status(null);
    try {
      await action();
      set_status(label + " completed.");
    } catch (error) {
      set_status(error instanceof Error ? error.message : String(error));
    }

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="application" data-layout="grouped-rows">
      <__SettingsGroup label="Application">
        <__Card>
          <__Row label="Auto Detect Roblox">
            <__Toggle
              checked  = {application.client.auto_detect}
              disabled = {disabled}
              label    = "Auto detect Roblox enabled"
              on_change={(auto_detect) => {

                if (store && !disabled) void store.update({ application: { client: { auto_detect } } });

              }}
            />
          </__Row>
          <__Row label="Auto Attach">
            <__Toggle
              checked  = {application.launch.auto_attach}
              disabled = {disabled}
              label    = "Auto attach enabled"
              on_change={(auto_attach) => {

                if (store && !disabled) void store.update({ application: { launch: { auto_attach } } });

              }}
            />
          </__Row>
          <__Row label="Apply Active Config">
            <__Toggle
              checked  = {application.launch.apply_active_config}
              disabled = {disabled}
              label    = "Apply active config enabled"
              on_change={(apply_active_config) => {

                if (store && !disabled) void store.update({ application: { launch: { apply_active_config } } });

              }}
            />
          </__Row>
          <__Row label="Display FPS">
            <__Toggle
              checked   = {behavior.display_fps}
              disabled  = {disabled}
              label     = "Display FPS enabled"
              on_change = {(display_fps) => set_behavior({ display_fps })}
            />
          </__Row>
          <__Row label="Display Ping">
            <__Toggle
              checked   = {behavior.display_ping}
              disabled  = {disabled}
              label     = "Display Ping enabled"
              on_change = {(display_ping) => set_behavior({ display_ping })}
            />
          </__Row>
          <__Row label="Fast Loading">
            <__Toggle
              checked   = {behavior.fast_loading}
              disabled  = {disabled}
              label     = "Fast loading enabled"
              on_change = {(fast_loading) => set_behavior({ fast_loading })}
            />
          </__Row>
          <__Row label="Staff Detection">
            <__Toggle
              checked   = {behavior.staff_detection}
              disabled  = {disabled}
              label     = "Staff detection enabled"
              on_change = {(staff_detection) => set_behavior({ staff_detection })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Privacy">
        <__Card>
          <__Row description="Request native capture exclusion for supported A7OMIC windows" label="Streamproof">
            <__Toggle
              checked  = {application.security.stream_proof}
              disabled = {disabled}
              label    = "Streamproof enabled"
              on_change={(stream_proof) => {

                if (store && !disabled) void store.update({ application: { security: { stream_proof } } });

              }}
            />
          </__Row>
          <__Row description="Apply the existing reduced-surface application mode" label="Stealth Mode">
            <__Toggle
              checked  = {application.security.stealth_mode}
              disabled = {disabled}
              label    = "Stealth mode enabled"
              on_change={(stealth_mode) => {

                if (store && !disabled) void store.update({ application: { security: { stealth_mode } } });

              }}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Runtime">
        <__Card>
          <__Row description="Ask the backend watcher to rescan without restarting Roblox" label="Force Rescan">
            <__Button
              disabled = {disabled}
              label    = "Rescan"
              on_click = {() => void run("Rescan", () => invoke_backend("rescan_game"))}
            />
          </__Row>
          <__Row description="Stop the active runtime and restore owned process state" label="Eject">
            <__Button
              disabled = {disabled}
              label    = "Eject"
              on_click = {() => void run("Eject", () => invoke_backend("eject_game"))}
              tone     = "danger"
            />
          </__Row>
          <__Row description="Unselect Blade Ball and return to the game picker" label="Game Select">
            <__Button
              disabled = {disabled}
              label    = "Return"
              on_click={() =>
                void run("Return", async () => {

                  const state = await invoke_backend<app_state>("select_game_profile", { profile: null });
                  store?.install?.(state);

                })
              }
            />
          </__Row>
          {status && (
            <__Row label="Action Status">
              <span className="max-w-[360px] text-right text-[13px] leading-[18px] text-settings-text-secondary">
                {status}
              </span>
            </__Row>
          )}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin blade ball profile */
export function __blade_ball_profile({
  page,
  store
}: {
  page: bladeball_profile_page;
  store?: settings_store | undefined;
}) {

  const __PlayerMovement = __player_movement;
  const __PlayerCamera   = __player_camera;
  const __FastFlags      = __fast_flags;
  const __RankedTracker  = __ranked_tracker;
  const __Interface      = __interface;
  const __Application    = __application;

  if (page === "blade_auto_spam" || page === "blade_manual_spam")
    return <__BladeBallSpam manual={page === "blade_manual_spam"} store={store} />;
  if (page === "blade_ball_stats") return <__BladeBallBallStats store={store} />;
  if (page === "blade_player_movement") return <__PlayerMovement store={store} />;
  if (page === "blade_player_camera") return <__PlayerCamera store={store} />;
  if (page === "blade_fastflags") return <__FastFlags store={store} />;
  if (page === "blade_ranked_tracker") return <__RankedTracker store={store} />;
  if (page === "blade_interface") return <__Interface store={store} />;
  if (page === "blade_configs") return <__BladeBallConfigs store={store} />;

  return <__Application store={store} />;

}
