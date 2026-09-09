import { RiArrowDownSLine } from "@remixicon/react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useId, useState, useSyncExternalStore } from "react";

import {
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsNotify as __Notify,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,

  type aim_part,
  type bound_feature_settings,
  type combat_output_mode,
  type feature_mode,
  type trigger_hit_test,

  type universal_patch,
  type universal_settings,
  type universal_state,
  type universal_targeting_settings,
} from "../lib/__universal";

const __part_labels: Record<aim_part, string> = {

  closest_part: "Closest Part",
  head: "Head",
  humanoid_root_part: "Humanoid Root Part",
  left_foot: "Left Foot",
  left_hand: "Left Hand",
  left_lower_arm: "Left Lower Arm",
  left_lower_leg: "Left Lower Leg",
  left_upper_arm: "Left Upper Arm",
  left_upper_leg: "Left Upper Leg",
  lower_torso: "Lower Torso",
  random: "Random",
  right_foot: "Right Foot",
  right_hand: "Right Hand",
  right_lower_arm: "Right Lower Arm",
  right_lower_leg: "Right Lower Leg",
  right_upper_arm: "Right Upper Arm",
  right_upper_leg: "Right Upper Leg",
  upper_torso: "Upper Torso",

};

const __fixed_part_labels = Object.fromEntries(
  Object.entries(__part_labels).filter(([part]) => part !== "closest_part" && part !== "random"),
) as Record<Exclude<aim_part, "closest_part" | "random">, string>;

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __output_labels: Record<combat_output_mode, string> = {

  camera_smooth: "Camera Smooth",
  camera_snap: "Camera Teleport",
  mouse_relative: "Mouse Relative",

};

const __hit_test_labels: Record<trigger_hit_test, string> = {

  closest_part: "Closest Part",
  selected_part: "Selected Part",
  whole_avatar: "Whole Avatar",

};

const __runtime_default: universal_state = {

  active: false,
  combat_v2_capabilities: {

    camera_read: false,
    camera_write: false,
    precise_parts: false,
    primitive_read: false,
    primitive_write: false,
    relative_mouse: false,
    trajectory: false,
    visibility: false,

  },
  combat_v2_dispatch: null,
  combat_v2_drop_reason: null,
  combat_v2_mode: "shadow",
  combat_v2_shadow: null,
  combat_v2_telemetry: null,
  input_allowed: false,
  silent_aim_restore_error: null,
  silent_aim_status: "disabled",
  triggerbot_status: "disabled",
  visibility_capability: "unsupported",
  wallcheck_supported: false,

};

const __silent_status_labels: Record<string, string> = {

  armed: "Ready",
  blocked: "Restore needed",
  disabled: "Off",
  dispatch_error: "Action failed",
  hook_starting: "Starting input",
  input_blocked: "Input paused",
  no_target: "Waiting for a target",
  prediction_unavailable: "Prediction unavailable",
  redirected: "Click sent",
  redirecting: "Finishing click",
  restored: "Target restored",
  restoring: "Restoring target",
  stale_or_unfocused: "Waiting for game focus and fresh data",
  wallcheck_unavailable: "Visibility data unavailable",
  write_unavailable: "Target access unavailable",

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

type notice_state = {

  description: string;
  title: string;
  tone: "info" | "warning";

};

type aimbot_preset = "camera_snap" | "legit_mouse" | "projectile" | "smooth_camera";

export type universal_combat_page = "universal_aimbot" | "universal_silent_aim" | "universal_trigger_bot";

const __preset_labels: Record<aimbot_preset, string> = {

  legit_mouse: "Legit Mouse",
  smooth_camera: "Smooth Camera",
  camera_snap: "Camera Snap",
  projectile: "Projectile Profile",

};

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function option_value<value_type extends string>(labels: Record<value_type, string>, label: string, fallback: value_type) {

  return (Object.entries(labels).find(([, value]) => value === label)?.[0] ?? fallback) as value_type;

}

function normalized_settings(settings: universal_settings): universal_settings {

  return {

    ...__universal_defaults,
    ...settings,
    combat_v2: settings.combat_v2 ?? structuredClone(__universal_defaults.combat_v2),

  };

}

function __BindingRow({ binding, feature, on_enabled, on_keybind, on_mode, on_notify }: {

  binding: bound_feature_settings;
  feature: string;
  on_enabled: (enabled: boolean) => void;
  on_keybind: (keybind: number) => void;
  on_mode: (mode: feature_mode) => void;
  on_notify: (notify: boolean) => void;

}) {

  return (

    <__SettingRow label={feature}>
      <div aria-label={`${feature} binding controls`} className="flex items-center justify-end gap-2">
        <__Notify checked={binding.notify} label={`${feature} notifications`} on_change={on_notify} />
        <__Select label={`${feature} activation`} on_change={(value) => on_mode(option_value(__mode_labels, value, "hold"))} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
        <__Toggle checked={binding.enabled} label={`${feature} enabled`} on_change={on_enabled} />
      </div>
    </__SettingRow>

  );

}

function __TargetLock({ feature, on_change, targeting }: {

  feature: string;
  on_change: (values: universal_patch, delayed?: boolean) => void;
  targeting: universal_targeting_settings;

}) {

  const [advanced, set_advanced] = useState(false);
  const __details_id             = useId();
  const __reduced_motion         = useReducedMotion();
  const __details_label          = `${advanced ? "Hide" : "Show"} ${feature} Targeting Details`;

  return (

    <__SettingsGroup
      action={(

        <motion.button
          aria-controls={__details_id}
          aria-expanded={advanced}
          aria-label={__details_label}
          className="flex h-7 cursor-pointer items-center gap-1 rounded-lg border border-settings-border bg-settings-primary px-2 text-[13px] leading-[18px] font-medium text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
          onClick={() => set_advanced((current) => !current)}
          transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
          type="button"
          whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)" }}
          whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
        >
          <span>Advanced</span>
          <motion.span animate={{ rotate: advanced ? 180 : 0 }} aria-hidden="true" className="grid size-4 place-items-center text-settings-text-secondary" transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}>
            <RiArrowDownSLine className="size-4" />
          </motion.span>
        </motion.button>

      )}
      label="Target Lock"
    >
      <__Card>
        <__SettingRow description="Keeps the current lock until a break rule or stronger challenger wins." label="Sticky Target"><__Toggle checked={targeting.sticky} label={`${feature} sticky target`} on_change={(sticky) => on_change({ sticky })} /></__SettingRow>
        <AnimatePresence initial={false}>
          {advanced ? (

            <motion.div
              animate={{ height: "auto", opacity: 1 }}
              className="overflow-hidden"
              exit={{ height: 0, opacity: 0 }}
              id={__details_id}
              initial={{ height: 0, opacity: 0 }}
              key="targeting-details"
              transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
            >
              <__SettingRow description="How much better a challenger must score before switching." label="Switch Threshold"><__Slider label={`${feature} switch threshold`} max={100} on_change={(switch_margin) => on_change({ switch_margin: switch_margin / 100 }, true)} suffix="%" value={Math.round(targeting.switch_margin * 100)} /></__SettingRow>
              <__SettingRow description="How long a better challenger must stay ahead." label="Switch Delay"><__Slider label={`${feature} switch delay`} max={1000} on_change={(switch_dwell_ms) => on_change({ switch_dwell_ms }, true)} suffix=" ms" value={targeting.switch_dwell_ms} /></__SettingRow>
              <__SettingRow description="How long a locked target may remain outside the break radius." label="FOV Break Delay"><__Slider label={`${feature} FOV break delay`} max={1000} on_change={(break_dwell_ms) => on_change({ break_dwell_ms }, true)} suffix=" ms" value={targeting.break_dwell_ms} /></__SettingRow>
              <__SettingRow description="How long a hidden target may remain locked when Visible Check is on." label="Occlusion Break Delay"><__Slider label={`${feature} occlusion break delay`} max={1000} on_change={(occlusion_break_ms) => on_change({ occlusion_break_ms }, true)} suffix=" ms" value={targeting.occlusion_break_ms} /></__SettingRow>
              <__SettingRow description="After a lock breaks, wait for the next activation before selecting again." label="Don't Reacquire"><__Toggle checked={targeting.dont_reacquire} label={`${feature} don't reacquire`} on_change={(dont_reacquire) => on_change({ dont_reacquire })} /></__SettingRow>
            </motion.div>

          ) : null}
        </AnimatePresence>
      </__Card>
    </__SettingsGroup>

  );

}

/**begin universal combat */
export function __UniversalCombat({ on_hotkey_change, page = "universal_aimbot", store }: { on_hotkey_change?: ((id: string, keybind: number) => void) | undefined; page?: universal_combat_page; store?: settings_store | undefined }) {

  const __mode                            = get_runtime_mode();
  const __snapshot                        = useSyncExternalStore(
    store?.subscribe ?? (() => () => undefined),
    store?.get_snapshot ?? (() => __empty_snapshot),
    store?.get_snapshot ?? (() => __empty_snapshot),
  );
  const settings                          = normalized_settings(__snapshot.state?.settings.universal ?? __universal_defaults);
  const [runtime, set_runtime]            = useState<universal_state>(__runtime_default);
  const [runtime_error, set_runtime_error] = useState<notice_state | null>(null);
  const [runtime_ready, set_runtime_ready] = useState(__mode === "template");
  const [notice_hidden, set_notice_hidden] = useState(false);
  const notice                            = !notice_hidden && __snapshot.error ? {

    description: __snapshot.error,
    title: __snapshot.state ? "Combat settings were not saved" : "Combat settings could not be loaded",
    tone: "warning" as const,

  } : null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.save_state]);

  useEffect(() => {

    if (__mode === "template") return;
    let __active = true;
    let __poll: number | null = null;
    let __unlisten: UnlistenFn | null = null;

    async function load_runtime() {

      try {

        const __state = await invoke_backend<universal_state>("get_universal_state");

        if (!__active) return;
        set_runtime({ ...__runtime_default, ...__state });
        set_runtime_error(null);
        set_runtime_ready(true);

      } catch (error) {

        if (!__active) return;
        set_runtime_error({ description: error_text(error), title: "Universal runtime is unavailable", tone: "warning" });
        set_runtime_ready(false);

      }

    }

    if (__mode === "native") {

      void listen<universal_state>("app://universal-state", (event) => {

        if (!__active) return;
        set_runtime({ ...__runtime_default, ...event.payload });
        set_runtime_error(null);
        set_runtime_ready(true);

      }).then((unlisten) => {

        if (__active) __unlisten = unlisten;
        else unlisten();

      }).catch((error) => {

        if (!__active) return;
        set_runtime_error({ description: error_text(error), title: "Universal runtime is unavailable", tone: "warning" });
        set_runtime_ready(false);

      });

    } else {

      __poll = window.setInterval(() => void load_runtime(), 750);

    }

    void load_runtime();

    return () => {

      __active = false;
      if (__poll !== null) window.clearInterval(__poll);
      __unlisten?.();

    };

  }, [__mode]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  const __controls_ready = Boolean(store && __snapshot.state?.settings.universal && !__snapshot.loading)
    && (__mode === "template" || runtime_ready);

  function save_combat(values: universal_patch, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { combat_v2: values } };

    if (delayed) store.queue_slider(__patch);
    else void store.update(__patch);

  }

  function save_aimbot(values: universal_patch, delayed = false) {

    save_combat({ aimbot: values }, delayed);

  }

  function save_silent(values: universal_patch, delayed = false) {

    save_combat({ silent: values }, delayed);

  }

  function save_trigger(values: universal_patch, delayed = false) {

    save_combat({ trigger: values }, delayed);

  }

  function apply_preset(preset: aimbot_preset) {

    if (preset === "legit_mouse") {

      save_aimbot({
        output: { mode: "mouse_relative", smoothing: { max_angular_acceleration_degrees_per_second_squared: 6000, max_angular_rate_degrees_per_second: 720, method: "exponential", response_x_ms: 90, response_y_ms: 110 } },
        targeting: { prediction: { enabled: true, lead_mode: "auto_latency", motion_model: "constant_velocity", network_model: "unknown", network_ratio: 0, user_bias_ms: 0 } },
      });
      return;

    }
    if (preset === "smooth_camera") {

      save_aimbot({
        output: { mode: "camera_smooth", smoothing: { max_angular_acceleration_degrees_per_second_squared: 6000, max_angular_rate_degrees_per_second: 720, method: "critical_spring", response_x_ms: 90, response_y_ms: 110 } },
        targeting: { prediction: { enabled: true, lead_mode: "auto_latency", motion_model: "constant_velocity", network_model: "unknown", network_ratio: 0, user_bias_ms: 0 } },
      });
      return;

    }
    if (preset === "camera_snap") {

      save_aimbot({ output: { mode: "camera_snap", smoothing: { method: "snap" } } });
      return;

    }
    save_aimbot({ targeting: { prediction: { enabled: true, motion_model: "projectile" } } });

  }

  function set_aimbot_enabled(enabled: boolean) {

    save_aimbot_binding({ enabled });

  }

  function save_aimbot_binding(values: universal_patch) {

    save_combat({ aimbot: { binding: values }, runtime_mode: "v2" });

  }

  function set_silent_enabled(enabled: boolean) {

    save_silent_binding({ enabled });

  }

  function save_silent_binding(values: universal_patch) {

    save_combat({ runtime_mode: "v2", silent: { binding: values } });

  }

  function set_trigger_enabled(enabled: boolean) {

    save_trigger_binding({ enabled });

  }

  function save_trigger_binding(values: universal_patch) {

    save_combat({ runtime_mode: "v2", trigger: { binding: values } });

  }

  const __combat             = settings.combat_v2;
  const __aim                = __combat.aimbot;
  const __silent             = __combat.silent;
  const __trigger            = __combat.trigger;
  const __capabilities       = runtime.combat_v2_capabilities;
  const __runtime_notice     = runtime.silent_aim_restore_error === null ? null : { description: runtime.silent_aim_restore_error, title: "Silent Aim needs attention", tone: "warning" as const };
  const __notice             = runtime_error ?? notice ?? __runtime_notice;
  const __camera_disabled    = [__output_labels.camera_smooth, __output_labels.camera_snap];
  const __camera_ready       = __capabilities.camera_read && __capabilities.camera_write;
  const __output_disabled    = [...(__capabilities.relative_mouse ? [] : [__output_labels.mouse_relative]), ...(__camera_ready ? [] : __camera_disabled)];
  const __preset_disabled    = [...(__camera_ready ? [] : [__preset_labels.smooth_camera, __preset_labels.camera_snap]), ...(__aim.targeting.prediction.projectile.available ? [] : [__preset_labels.projectile])];
  const __preset_reasons     = {

    ...(__camera_ready ? {} : { [__preset_labels.smooth_camera]: "Camera read and write capabilities are unavailable", [__preset_labels.camera_snap]: "Camera read and write capabilities are unavailable" }),
    ...(__aim.targeting.prediction.projectile.available ? {} : { [__preset_labels.projectile]: "The current adapter has no projectile profile" }),

  };

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows">
      <AnimatePresence>
        {__notice && <__Notice description={__notice.description} key={__notice.title} on_close={() => {

          set_notice_hidden(true);
          set_runtime_error(null);

        }} title={__notice.title} tone={__notice.tone} />}
      </AnimatePresence>

      <fieldset aria-label="Universal combat controls" className="contents" disabled={!__controls_ready}>
      {page === "universal_aimbot" && <>
        <__SettingsGroup label="Aimbot">
          <__Card>
            <__BindingRow binding={__aim.binding} feature="Aimbot" on_enabled={set_aimbot_enabled} on_keybind={(keybind) => on_hotkey_change ? on_hotkey_change("aimbot", keybind) : save_aimbot_binding({ keybind })} on_mode={(mode) => save_aimbot_binding({ mode })} on_notify={(notify) => save_aimbot_binding({ notify })} />
            <__SettingRow description="Sets aim method, smoothing, and prediction together." label="Profile"><__Select disabled_options={__preset_disabled} label="Aimbot profile" on_change={(value) => apply_preset(option_value(__preset_labels, value, "legit_mouse"))} option_reasons={__preset_reasons} options={Object.values(__preset_labels)} /></__SettingRow>
            <__SettingRow label="Aim Method"><__Select disabled_options={__output_disabled} label="Aimbot aim method" on_change={(value) => save_aimbot({ output: { mode: option_value(__output_labels, value, "mouse_relative") } })} option_reasons={{ [__output_labels.mouse_relative]: "Mouse input is unavailable", [__output_labels.camera_smooth]: "Camera access is unavailable", [__output_labels.camera_snap]: "Camera access is unavailable" }} options={Object.values(__output_labels)} value={__output_labels[__aim.output.mode]} /></__SettingRow>
            <__SettingRow label="Target Part"><__Select label="Aimbot target part" on_change={(value) => save_aimbot({ targeting: { fixed_part: option_value(__fixed_part_labels, value, "head"), hit_part_mode: "fixed" } })} options={Object.values(__fixed_part_labels)} value={__part_labels[__aim.targeting.fixed_part]} /></__SettingRow>
            <__SettingRow label="Team Check"><__Toggle checked={__aim.targeting.team_check} label="Aimbot team check" on_change={(team_check) => save_aimbot({ targeting: { team_check } })} /></__SettingRow>
            <__SettingRow description="Ignore targets behind walls." label="Visible Check"><__Toggle checked={__aim.targeting.wallcheck} label="Aimbot visible check" on_change={(wallcheck) => save_aimbot({ targeting: { wallcheck } })} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Aim Feel">
          <__Card>
            <__SettingRow label="Sensitivity"><__Slider label="Aimbot sensitivity" max={5} min={0.1} on_change={(sensitivity) => save_aimbot({ output: { sensitivity } }, true)} step={0.1} suffix="×" value={__aim.output.sensitivity} /></__SettingRow>
            {__aim.output.mode !== "camera_snap" && <__SettingRow label="Smoothness"><__Slider label="Aimbot smoothness" max={500} min={10} on_change={(value) => save_aimbot({ output: { smoothing: { method: "exponential", response_x_ms: value, response_y_ms: value } } }, true)} suffix=" ms" value={Math.round((__aim.output.smoothing.response_x_ms + __aim.output.smoothing.response_y_ms) * 0.5)} /></__SettingRow>}
            <__SettingRow description="Accounts for movement and latency." label="Prediction"><__Toggle checked={__aim.targeting.prediction.enabled} label="Aimbot prediction" on_change={(enabled) => save_aimbot({ targeting: { prediction: { enabled } } })} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__TargetLock feature="Aimbot" on_change={(values, delayed) => save_aimbot({ targeting: values }, delayed)} targeting={__aim.targeting} />

        <__SettingsGroup label="FOV">
          <__Card>
            <__SettingRow label="Limit Targets"><__Toggle checked={__aim.targeting.fov.gate_enabled} label="Aimbot FOV gate" on_change={(gate_enabled) => save_aimbot({ targeting: { fov: { gate_enabled } } })} /></__SettingRow>
            <__SettingRow label="Show Circle"><__Toggle checked={__aim.targeting.fov.circle_visible} label="Aimbot FOV visible" on_change={(circle_visible) => save_aimbot({ targeting: { fov: { circle_visible } } })} /></__SettingRow>
            <__SettingRow label="Radius"><__Slider label="Aimbot FOV radius" max={__aim.targeting.fov.unit === "degrees" ? 89.9 : 2000} min={0.1} on_change={(radius) => save_aimbot({ targeting: { fov: { radius } } }, true)} step={__aim.targeting.fov.unit === "degrees" ? 0.1 : 1} suffix={__aim.targeting.fov.unit === "degrees" ? "°" : " px"} value={__aim.targeting.fov.radius} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </>}

      {page === "universal_silent_aim" && <>
        <__SettingsGroup label="Silent Aim">
          <__Card>
            <__BindingRow binding={__silent.binding} feature="Silent Aim" on_enabled={set_silent_enabled} on_keybind={(keybind) => on_hotkey_change ? on_hotkey_change("silent", keybind) : save_silent_binding({ keybind })} on_mode={(mode) => save_silent_binding({ mode })} on_notify={(notify) => save_silent_binding({ notify })} />
            {__mode !== "template" && <__SettingRow label="Status"><span>{__silent_status_labels[runtime.silent_aim_status] ?? "Unavailable"}</span></__SettingRow>}
            <__SettingRow label="Target Part"><__Select label="Silent Aim target part" on_change={(value) => save_silent({ targeting: { fixed_part: option_value(__fixed_part_labels, value, "head"), hit_part_mode: "fixed" } })} options={Object.values(__fixed_part_labels)} value={__part_labels[__silent.targeting.fixed_part]} /></__SettingRow>
            <__SettingRow label="Team Check"><__Toggle checked={__silent.targeting.team_check} label="Silent Aim team check" on_change={(team_check) => save_silent({ targeting: { team_check } })} /></__SettingRow>
            <__SettingRow description="Ignore targets behind walls." label="Visible Check"><__Toggle checked={__silent.targeting.wallcheck} label="Silent Aim visible check" on_change={(wallcheck) => save_silent({ targeting: { wallcheck } })} /></__SettingRow>
            <__SettingRow description="Accounts for movement and latency." label="Prediction"><__Toggle checked={__silent.targeting.prediction.enabled} label="Silent Aim prediction" on_change={(enabled) => save_silent({ targeting: { prediction: { enabled } } })} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__TargetLock feature="Silent Aim" on_change={(values, delayed) => save_silent({ targeting: values }, delayed)} targeting={__silent.targeting} />

        <__SettingsGroup label="FOV">
          <__Card>
            <__SettingRow label="Limit Targets"><__Toggle checked={__silent.targeting.fov.gate_enabled} label="Silent Aim FOV gate" on_change={(gate_enabled) => save_silent({ targeting: { fov: { gate_enabled } } })} /></__SettingRow>
            <__SettingRow label="Show Circle"><__Toggle checked={__silent.targeting.fov.circle_visible} label="Silent Aim FOV visible" on_change={(circle_visible) => save_silent({ targeting: { fov: { circle_visible } } })} /></__SettingRow>
            <__SettingRow label="Radius"><__Slider label="Silent Aim FOV radius" max={__silent.targeting.fov.unit === "degrees" ? 89.9 : 2000} min={0.1} on_change={(radius) => save_silent({ targeting: { fov: { radius } } }, true)} step={__silent.targeting.fov.unit === "degrees" ? 0.1 : 1} suffix={__silent.targeting.fov.unit === "degrees" ? "°" : " px"} value={__silent.targeting.fov.radius} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </>}

      {page === "universal_trigger_bot" && <>
        <__SettingsGroup label="Trigger Bot">
          <__Card>
            <__BindingRow binding={__trigger.binding} feature="Trigger Bot" on_enabled={set_trigger_enabled} on_keybind={(keybind) => on_hotkey_change ? on_hotkey_change("trigger", keybind) : save_trigger_binding({ keybind })} on_mode={(mode) => save_trigger_binding({ mode })} on_notify={(notify) => save_trigger_binding({ notify })} />
            <__SettingRow label="Target Part"><__Select label="Trigger Bot target part" on_change={(value) => save_trigger({ targeting: { fixed_part: option_value(__fixed_part_labels, value, "head"), hit_part_mode: "fixed" } })} options={Object.values(__fixed_part_labels)} value={__part_labels[__trigger.targeting.fixed_part]} /></__SettingRow>
            <__SettingRow label="Hit Area"><__Select label="Trigger Bot hit area" on_change={(value) => save_trigger({ hit_test: option_value(__hit_test_labels, value, "selected_part") })} options={Object.values(__hit_test_labels)} value={__hit_test_labels[__trigger.hit_test]} /></__SettingRow>
            <__SettingRow label="Team Check"><__Toggle checked={__trigger.targeting.team_check} label="Trigger Bot team check" on_change={(team_check) => save_trigger({ targeting: { team_check } })} /></__SettingRow>
            <__SettingRow description="Ignore targets behind walls." label="Visible Check"><__Toggle checked={__trigger.targeting.wallcheck} label="Trigger Bot visible check" on_change={(wallcheck) => save_trigger({ targeting: { wallcheck } })} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Timing">
          <__Card>
            <__SettingRow label="Delay"><__Slider label="Trigger Bot delay" max={1000} on_change={(delay_min_ms) => save_trigger({ delay_max_ms: delay_min_ms, delay_min_ms, delay_mode: "fixed" }, true)} suffix=" ms" value={__trigger.delay_min_ms} /></__SettingRow>
            <__SettingRow label="Click Hold"><__Slider label="Trigger Bot click hold" max={250} on_change={(release_ms) => save_trigger({ release_ms }, true)} suffix=" ms" value={__trigger.release_ms} /></__SettingRow>
            <__SettingRow label="Cooldown"><__Slider label="Trigger Bot cooldown" max={2000} on_change={(cooldown_ms) => save_trigger({ cooldown_ms }, true)} suffix=" ms" value={__trigger.cooldown_ms} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="FOV">
          <__Card>
            <__SettingRow label="Limit Targets"><__Toggle checked={__trigger.targeting.fov.gate_enabled} label="Trigger Bot FOV gate" on_change={(gate_enabled) => save_trigger({ targeting: { fov: { gate_enabled } } })} /></__SettingRow>
            <__SettingRow label="Radius"><__Slider label="Trigger Bot FOV radius" max={__trigger.targeting.fov.unit === "degrees" ? 89.9 : 2000} min={0.1} on_change={(radius) => save_trigger({ targeting: { fov: { radius } } }, true)} step={__trigger.targeting.fov.unit === "degrees" ? 0.1 : 1} suffix={__trigger.targeting.fov.unit === "degrees" ? "°" : " px"} value={__trigger.targeting.fov.radius} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </>}
      </fieldset>
    </div>

  );

}
