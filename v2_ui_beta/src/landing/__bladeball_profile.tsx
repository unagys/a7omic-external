import { AnimatePresence } from "motion/react";
import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsButton as __Button,
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import { __BladeBallBoundControl, __BladeBallFeatureControl } from "./__bladeball_combat";
import { __BladeBallBallStats } from "./__bladeball_ball_stats";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import type { bound_feature_settings } from "../lib/__universal";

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

type preview_feature_props = {

  default_keybind: string;
  default_mode?: string;
  description: string;
  label: string;

};

type manual_spam_settings = {

  binding: bound_feature_settings;
  parry_type: "keyboard" | "mouse";
  target_cps: number;

};

type manual_spam_patch = {

  binding?: Partial<bound_feature_settings>;
  parry_type?: manual_spam_settings["parry_type"];
  target_cps?: number;

};

const __manual_spam_defaults: manual_spam_settings = {

  binding: { enabled: false, keybind: 0, mode: "hold", notify: false },
  parry_type: "keyboard",
  target_cps: 150,

};

const __empty_snapshot = {

  error: null,
  loading: true,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

} as settings_snapshot;

const __subscribe = () => () => undefined;
const __snapshot  = () => __empty_snapshot;

const __flag_items = [

  "Display Roblox FPS",
  "FPS Boost",
  "Gray Sky",
  "Force Region",
  "Lag Ball",
  "Disable Shadows",
  "Hide GUI",
  "Ping Boost",
  "Low Quality",
  "FPS/Ping Boost Streamable",
  "Continuously Set FastFlags",

] as const;

function __PreviewFeature({ default_keybind, default_mode = "Toggle", description, label }: preview_feature_props) {

  const [enabled, set_enabled] = useState(false);
  const [keybind, set_keybind] = useState(default_keybind);
  const [mode, set_mode]       = useState(default_mode);

  return (

    <__BladeBallFeatureControl
      description={description}
      enabled={enabled}
      keybind={keybind}
      label={label}
      mode={mode}
      on_enabled_change={set_enabled}
      on_keybind_change={set_keybind}
      on_mode_change={set_mode}
    />

  );

}

function __BladeBallManualSpam({ store }: { store?: settings_store | undefined }) {

  const __state = useSyncExternalStore(store?.subscribe ?? __subscribe, store?.get_snapshot ?? __snapshot, store?.get_snapshot ?? __snapshot);
  const __blade = __state.state?.settings.blade_ball as { manual_spam?: manual_spam_settings } | undefined;
  const __settings = __blade?.manual_spam ?? null;
  const __disabled = true;
  const settings = __settings ?? __manual_spam_defaults;
  const [notice_hidden, set_notice_hidden] = useState(false);

  useEffect(() => {

    set_notice_hidden(false);

  }, [__state.error]);

  function save(values: manual_spam_patch, delayed = false) {

    if (!store || __disabled) return;
    const patch = { blade_ball: { manual_spam: values } };

    if (delayed) {

      store.queue_slider(patch);
      return;

    }

    void store.update(patch);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="manual-spam" data-layout="grouped-rows">
      <AnimatePresence>
        {__state.error && !notice_hidden ? <__Notice description={__state.error} key={__state.error} on_close={() => set_notice_hidden(true)} title="Manual Spam settings unavailable" tone="warning" /> : null}
      </AnimatePresence>
      <__SettingsGroup label="Manual Spam">
        <__Card>
          <__BladeBallBoundControl binding={settings.binding} description="Unavailable until the input scheduler and arbitration consumer are ready" disabled={__disabled} label="Manual Spam" on_change={(binding) => save({ binding })} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Spam Settings">
        <__Card>
          <__SettingRow description="Input used by Manual Spam" label="Parry Type"><__Select disabled={__disabled} label="Manual Spam parry type" on_change={(value) => save({ parry_type: value === "Mouse" ? "mouse" : "keyboard" })} options={["Keyboard", "Mouse"]} value={settings.parry_type === "mouse" ? "Mouse" : "Keyboard"} /></__SettingRow>
          <__SettingRow description="Target input rate used while Manual Spam is active" label="Target CPS"><__Slider disabled={__disabled} label="Target CPS" max={1000} min={20} on_change={(target_cps) => save({ target_cps }, true)} suffix=" CPS" value={settings.target_cps} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin blade ball profile */
export function __BladeBallProfile({ page, store }: { page: bladeball_profile_page; store?: settings_store | undefined }) {

  const [movement_values, set_movement_values] = useState({

    camera_fov: 90,
    fly_speed: 24,
    jump_power: 50,
    spinbot_speed: 8,
    walk_speed: 16,

  });
  const [auto_spam_enabled, set_auto_spam_enabled] = useState(false);
  const [auto_spam_keybind, set_auto_spam_keybind] = useState("None");
  const [auto_spam_mode, set_auto_spam_mode]       = useState("Toggle");
  const [auto_spam_type, set_auto_spam_type]       = useState("Keyboard");
  const [spam_threshold, set_spam_threshold]       = useState(3);
  const [auto_spam_detections, set_auto_spam_detections] = useState({

    dribble: false,
    pulse: false,
    singularity: true,

  });
  const [fastflags, set_fastflags] = useState<Record<string, boolean>>(() => Object.fromEntries(__flag_items.map((label) => [label, false])));
  const [ranked_tracker, set_ranked_tracker] = useState(false);
  const [webhook_ready, set_webhook_ready]     = useState(false);
  const [menu_key, set_menu_key]               = useState("Insert");
  const [accent_color, set_accent_color]       = useState("#478AF7");
  const [background_dimming, set_background_dimming] = useState(true);
  const [snowfall, set_snowfall]               = useState(false);
  const [auto_select_game, set_auto_select_game] = useState(true);
  const [auto_load_config, set_auto_load_config] = useState(true);
  const [display_fps, set_display_fps]         = useState(true);
  const [display_ping, set_display_ping]       = useState(true);
  const [staff_detection, set_staff_detection] = useState(true);

  function update_fastflag(label: string, value: boolean) {

    set_fastflags((current) => ({ ...current, [label]: value }));

  }

  function update_auto_spam_detection(key: keyof typeof auto_spam_detections, value: boolean) {

    set_auto_spam_detections((current) => ({ ...current, [key]: value }));

  }

  if (page === "blade_auto_spam") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-spam" data-layout="grouped-rows">
        <__SettingsGroup label="Auto Spam">
          <__Card>
            <__BladeBallFeatureControl description="Repeat the selected parry input when the spam threshold is reached" enabled={auto_spam_enabled} keybind={auto_spam_keybind} label="Auto Spam" mode={auto_spam_mode} on_enabled_change={set_auto_spam_enabled} on_keybind_change={set_auto_spam_keybind} on_mode_change={set_auto_spam_mode} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Spam Settings">
          <__Card>
            <__SettingRow description="Input used by the spam worker" label="Parry Type"><__Select label="Auto Spam parry type" on_change={set_auto_spam_type} options={["Keyboard", "Mouse", "Use Ability"]} value={auto_spam_type} /></__SettingRow>
            <__SettingRow description="Number of target events required before spamming" label="Spam Threshold"><__Slider label="Spam threshold" max={20} min={1} on_change={set_spam_threshold} suffix="" value={spam_threshold} /></__SettingRow>
            <__SettingRow description="Skip singularity states before sending input" label="Singularity Check"><__Toggle checked={auto_spam_detections.singularity} label="Auto Spam singularity check enabled" on_change={(value) => update_auto_spam_detection("singularity", value)} /></__SettingRow>
            <__SettingRow description="Auto Spam Dribble is unavailable until its own counter signal is proven" label="Dribble Detection"><__Toggle checked={false} disabled label="Auto Spam dribble detection enabled" on_change={() => undefined} /></__SettingRow>
            <__SettingRow description="Recognize pulse timing before sending input" label="Pulse Detection"><__Toggle checked={auto_spam_detections.pulse} label="Auto Spam pulse detection enabled" on_change={(value) => update_auto_spam_detection("pulse", value)} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_manual_spam") {

    return <__BladeBallManualSpam store={store} />;

  }

  if (page === "blade_ball_stats") {

    return <__BladeBallBallStats store={store} />;

  }

  if (page === "blade_player_movement") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="player-movement" data-layout="grouped-rows">
        <__SettingsGroup label="Movement">
          <__Card>
            <__PreviewFeature default_keybind="None" description="Override the local player's movement speed" label="Walkspeed" />
            <__PreviewFeature default_keybind="None" description="Override the local player's jump force" label="Jump Power" />
            <__PreviewFeature default_keybind="None" description="Move freely without collision checks" label="Noclip" />
            <__PreviewFeature default_keybind="V" description="Enable free movement while held" label="Fly" />
            <__PreviewFeature default_keybind="None" description="Rotate the local character continuously" label="Spinbot" />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Values">
          <__Card>
            <__SettingRow description="Movement speed applied while Walkspeed is enabled" label="Walk Speed"><__Slider label="Walk speed" max={100} on_change={(value) => set_movement_values((current) => ({ ...current, walk_speed: value }))} suffix="" value={movement_values.walk_speed} /></__SettingRow>
            <__SettingRow description="Jump force applied while Jump Power is enabled" label="Jump Power"><__Slider label="Jump power" max={150} on_change={(value) => set_movement_values((current) => ({ ...current, jump_power: value }))} suffix="" value={movement_values.jump_power} /></__SettingRow>
            <__SettingRow description="Flight speed used by the movement assist" label="Fly Speed"><__Slider label="Fly speed" max={100} on_change={(value) => set_movement_values((current) => ({ ...current, fly_speed: value }))} suffix="" value={movement_values.fly_speed} /></__SettingRow>
            <__SettingRow description="Rotation rate used by Spinbot" label="Spinbot Speed"><__Slider label="Spinbot speed" max={30} on_change={(value) => set_movement_values((current) => ({ ...current, spinbot_speed: value }))} suffix="" value={movement_values.spinbot_speed} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_player_camera") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="player-camera" data-layout="grouped-rows">
        <__SettingsGroup label="Camera">
          <__Card>
            <__PreviewFeature default_keybind="None" description="Set a custom field of view for the local camera" label="Camera FOV" />
            <__SettingRow description="Field of view applied while Camera FOV is enabled" label="FOV"><__Slider label="Camera FOV" max={140} min={40} on_change={(value) => set_movement_values((current) => ({ ...current, camera_fov: value }))} suffix="°" value={movement_values.camera_fov} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_fastflags") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="fastflags" data-layout="grouped-rows">
        <__SettingsGroup label="FastFlags">
          <__Card>
            {__flag_items.map((label) => (

              <__SettingRow description="Apply this preset to the attached Roblox session" key={label} label={label}>
                <__Toggle checked={fastflags[label] ?? false} label={`${label} enabled`} on_change={(value) => update_fastflag(label, value)} />
              </__SettingRow>

            ))}
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Preset Values">
          <__Card>
            <__SettingRow description="Optional region value used by the Force Region preset" label="Region"><__Select label="Force region" options={["Automatic", "Singapore", "Tokyo", "Virginia"]} value="Automatic" /></__SettingRow>
            <__SettingRow description="Quality value used by the Low Quality preset" label="Quality"><__Select label="Quality level" options={["Low", "Medium", "High"]} value="Low" /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_ranked_tracker") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="ranked-tracker" data-layout="grouped-rows">
        <__SettingsGroup label="Ranked Tracker">
          <__Card>
            <__SettingRow description="Track lobby, match, roster, and Elo changes" label="Ranked Tracker"><__Toggle checked={ranked_tracker} label="Ranked tracker enabled" on_change={set_ranked_tracker} /></__SettingRow>
            <__SettingRow description="Post ranked updates to the configured webhook" label="Webhook"><__Button label={webhook_ready ? "Configured" : "Configure"} on_click={() => set_webhook_ready((current) => !current)} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_interface") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="interface" data-layout="grouped-rows">
        <__SettingsGroup label="Interface">
          <__Card>
            <__SettingRow description="Shortcut used to show or hide the menu" label="Menu Key"><__Keybind label="Menu key" on_change={set_menu_key} value={menu_key} /></__SettingRow>
            <__SettingRow description="Primary accent used by feature controls" label="Accent Color"><__ColorPicker label="Accent color" on_change={set_accent_color} value={accent_color} /></__SettingRow>
            <__SettingRow description="Dim the game behind the feature window" label="Background Dimming"><__Toggle checked={background_dimming} label="Background dimming enabled" on_change={set_background_dimming} /></__SettingRow>
            <__SettingRow description="Show a subtle animated background detail" label="Snowfall"><__Toggle checked={snowfall} label="Snowfall enabled" on_change={set_snowfall} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_configs") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="configs" data-layout="grouped-rows">
        <__SettingsGroup label="Configs">
          <__Card>
            <__SettingRow description="Write the current Blade Ball settings to disk" label="Save Config"><__Button label="Save" /></__SettingRow>
            <__SettingRow description="Restore a saved Blade Ball settings profile" label="Load Config"><__Button label="Load" /></__SettingRow>
            <__SettingRow description="Remove the selected local settings profile" label="Delete Config"><__Button label="Delete" tone="danger" /></__SettingRow>
            <__SettingRow description="Return the visible controls to their defaults" label="Reset Config"><__Button label="Reset" /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="application" data-layout="grouped-rows">
      <__SettingsGroup label="Application">
        <__Card>
          <__SettingRow description="Use the detected supported game automatically" label="Auto Select Game"><__Toggle checked={auto_select_game} label="Auto select game enabled" on_change={set_auto_select_game} /></__SettingRow>
          <__SettingRow description="Load the last saved profile when the app starts" label="Auto Load Configuration"><__Toggle checked={auto_load_config} label="Auto load configuration enabled" on_change={set_auto_load_config} /></__SettingRow>
          <__SettingRow description="Show the live frame rate in the overlay" label="Display FPS"><__Toggle checked={display_fps} label="Display FPS enabled" on_change={set_display_fps} /></__SettingRow>
          <__SettingRow description="Show the live network latency in the overlay" label="Display Ping"><__Toggle checked={display_ping} label="Display Ping enabled" on_change={set_display_ping} /></__SettingRow>
          <__SettingRow description="Warn when a staff account is detected" label="Staff Detection"><__Toggle checked={staff_detection} label="Staff detection enabled" on_change={set_staff_detection} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
