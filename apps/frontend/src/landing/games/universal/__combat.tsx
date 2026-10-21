import { use_settings } from "../../../lib/settings/__use_settings";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence } from "motion/react";
import { useEffect, useRef, useState } from "react";

import {
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
  __settings_notice as __Notice,
  __settings_notify as __Notify,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingRow
} from "../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../lib/bridge/__bridge";
import type { app_state, settings_snapshot, settings_store } from "../../../lib/settings/__store";
import {
  __universal_defaults,
  type aim_part,
  type bound_feature_settings,
  type feature_mode,
  type target_priority,
  type universal_patch,
  type universal_settings,
  type universal_state,
  type universal_targeting_settings
} from "../../../lib/__universal";

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle"

};

type aimbot_aim_type    = "camera" | "mouse";
type aimbot_target_part = "closest_part" | "head" | "humanoid_root_part" | "lower_torso" | "upper_torso";

const __aim_type_labels: Record<aimbot_aim_type, string> = {

  camera: "Camera",
  mouse: "Mouse"

};

const __aimbot_part_labels: Record<aimbot_target_part, string> = {

  closest_part: "Closest Part",
  head: "Head",
  humanoid_root_part: "Root",
  lower_torso: "Lower Torso",
  upper_torso: "Upper Torso"

};

const __part_labels: Record<aim_part, string> = {

  ...__aimbot_part_labels,
  left_foot: "Left Foot",
  left_hand: "Left Hand",
  left_lower_arm: "Left Lower Arm",
  left_lower_leg: "Left Lower Leg",
  left_upper_arm: "Left Upper Arm",
  left_upper_leg: "Left Upper Leg",
  random: "Random",
  right_foot: "Right Foot",
  right_hand: "Right Hand",
  right_lower_arm: "Right Lower Arm",
  right_lower_leg: "Right Lower Leg",
  right_upper_arm: "Right Upper Arm",
  right_upper_leg: "Right Upper Leg"

};

const __priority_labels: Record<Exclude<target_priority, "composite">, string> = {

  closest_distance: "Closest Distance",
  closest_to_crosshair: "Closest to Crosshair",
  lowest_health: "Lowest Health"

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
    visibility: false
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
  wallcheck_supported: false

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
  write_unavailable: "Target access unavailable"

};

function same_runtime(left: universal_state, right: universal_state) {

  return (

    left.combat_v2_capabilities.camera_read === right.combat_v2_capabilities.camera_read &&
    left.combat_v2_capabilities.camera_write === right.combat_v2_capabilities.camera_write &&
    left.combat_v2_capabilities.relative_mouse === right.combat_v2_capabilities.relative_mouse &&
    left.silent_aim_restore_error === right.silent_aim_restore_error &&
    left.silent_aim_status === right.silent_aim_status

  );

}

function same_panel(left: settings_snapshot, right: settings_snapshot) {

  return (

    Boolean(left.state) === Boolean(right.state) &&
    left.state?.state_epoch === right.state?.state_epoch &&
    left.error === right.error &&
    left.loading === right.loading &&
    left.save_state === right.save_state &&
    left.state?.settings.universal.combat_v2 === right.state?.settings.universal.combat_v2 &&
    left.state?.connection === right.state?.connection &&
    left.state?.selected_game === right.state?.selected_game &&
    left.state?.profile_status === right.state?.profile_status &&
    left.state?.target_generation === right.state?.target_generation

  );

}

type notice_state = {
  description: string;
  title: string;
  tone: "info" | "warning";
};

export type universal_combat_page = "universal_aimbot" | "universal_silent_aim" | "universal_trigger_bot";

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function option_value<value_type extends string>(
  labels: Record<value_type, string>,
  label: string,
  fallback: value_type
) {

  return (Object.entries(labels).find(([, value]) => value === label)?.[0] ?? fallback) as value_type;

}

function universal_session_generation(state: app_state | null | undefined) {

  return state?.connection === "attached" &&
    (state.selected_game === "universal" || state.selected_game === "hypershot") &&
    state.profile_status === "active" &&
    state.target_generation
    ? state.target_generation
    : null;

}

function target_part_value(targeting: universal_targeting_settings) {

  if (targeting.hit_part_mode === "closest_part") return __aimbot_part_labels.closest_part;
  if (targeting.hit_part_mode === "closest_visible_part") return "Closest Visible Part (Existing)";
  if (targeting.hit_part_mode === "random_locked") return "Random Locked (Existing)";

  return (

    __aimbot_part_labels[targeting.fixed_part as aimbot_target_part] ??
    `${__part_labels[targeting.fixed_part]} (Existing)`

  );

}

function target_priority_value(priority: target_priority) {

  return priority === "composite" ? "Composite (Existing)" : __priority_labels[priority];

}

function normalized_settings(settings: universal_settings): universal_settings {

  return {
    ...__universal_defaults,
    ...settings,
    combat_v2: settings.combat_v2 ?? structuredClone(__universal_defaults.combat_v2)
  };

}

function __binding_row({
  binding,
  feature,
  on_enabled,
  on_keybind,
  on_mode,
  on_notify
}: {
  binding: bound_feature_settings;
  feature: string;
  on_enabled: (enabled: boolean) => void;
  on_keybind: (keybind: number) => void;
  on_mode: (mode: feature_mode) => void;
  on_notify: (notify: boolean) => void;
}) {

  return (

    <__SettingRow label={feature}>
      <__BindingControls checked={binding.enabled} label={feature} on_change={on_enabled}>
        <__Notify checked={binding.notify} label={`${feature} notifications`} on_change={on_notify} />
        <__Select
          label     = {`${feature} activation`}
          on_change = {(value) => on_mode(option_value(__mode_labels, value, "hold"))}
          options   = {Object.values(__mode_labels)}
          value     = {__mode_labels[binding.mode]}
        />
        <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
      </__BindingControls>
    </__SettingRow>

  );

}

/**begin universal combat */
export function __universal_combat({
  on_hotkey_change,
  page = "universal_aimbot",
  store
}: {
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_combat_page;
  store?: settings_store | undefined;
}) {

  const __BindingRow = __binding_row;

  const __mode                                       = get_runtime_mode();
  const __snapshot                                   = use_settings(store, (snapshot) => snapshot, same_panel);
  const settings                                     = normalized_settings(__snapshot.state?.settings.universal ?? __universal_defaults);
  const __target_generation                          = universal_session_generation(__snapshot.state);
  const __runtime_view                               = useRef<universal_state>(__runtime_default);
  const [runtime, set_runtime]                       = useState<universal_state>(__runtime_default);
  const [runtime_generation, set_runtime_generation] = useState<string | null>(null);
  const [runtime_error, set_runtime_error]           = useState<notice_state | null>(null);
  const [notice_hidden, set_notice_hidden]           = useState(false);
  const notice                                       =
    !notice_hidden && __snapshot.error
      ? {
          description: __snapshot.error,
          title: __snapshot.state ? "Combat settings were not saved" : "Combat settings could not be loaded",
          tone: "warning" as const
        }
      : null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.save_state]);

  useEffect(() => {

    if (__mode === "template") return;
    __runtime_view.current = __runtime_default;
    set_runtime(__runtime_default);
    set_runtime_generation(null);
    set_runtime_error(null);
    if (!store || !__target_generation) return;
    const __store                     = store;
    let __active                      = true;
    let __event_seen                  = false;
    let __loading                     = false;
    let __load_pending                = false;
    let __newest                      = -1;
    let __healthy                     = false;
    let __poll: number | null         = null;
    let __request_version             = 0;
    let __unlisten: UnlistenFn | null = null;
    const __expected_generation       = __target_generation;

    function is_current() {

      return __active && universal_session_generation(__store.get_snapshot().state) === __expected_generation;

    }

    function accept_runtime(state: universal_state, source: "event" | "request") {

      if (!is_current()) return;
      const __updated_at = state.updated_at_ms ?? 0;

      if (__updated_at < __newest) return;
      if (source === "event") {
        __event_seen = true;
        __request_version += 1;
      }
      __newest = __updated_at;
      const next = { ...__runtime_default, ...state };

      if (!same_runtime(__runtime_view.current, next)) {
        __runtime_view.current = next;
        set_runtime(next);
      }
      if (!__healthy) {
        set_runtime_generation(__expected_generation);
        set_runtime_error(null);
      }
      __healthy = true;

    }

    function fail_runtime(error: unknown, request?: number) {

      if (!is_current() || (request !== undefined && request !== __request_version)) return;
      __healthy = false;
      set_runtime_error({ description: error_text(error), title: "Universal runtime is unavailable", tone: "warning" });
      set_runtime_generation(null);

    }

    async function load_runtime() {

      if (!is_current()) return;
      if (__loading) {
        __load_pending = true;
        return;
      }
      __loading = true;
      __load_pending = false;
      const __request = ++__request_version;

      try {
        const __state = await invoke_backend<universal_state>("get_universal_state");

        if (__request === __request_version) accept_runtime(__state, "request");
      } catch (error) {
        fail_runtime(error, __request);
      } finally {
        __loading = false;
        if (is_current() && __load_pending) void load_runtime();
      }

    }

    function start_poll() {

      if (!is_current() || __poll !== null) return;
      __poll = window.setInterval(() => void load_runtime(), 750);

    }

    if (__mode === "native") {
      void listen<universal_state>("app://universal-state", (event) => {

        accept_runtime(event.payload, "event");

      })
        .then((unlisten) => {

          if (__active) __unlisten = unlisten;
          else unlisten();

        })
        .catch((error) => {

          if (!is_current()) return;
          if (!__event_seen) fail_runtime(error);
          start_poll();
          void load_runtime();

        });
    } else {
      start_poll();
    }

    void load_runtime();

    return () => {

      __active = false;
      if (__poll !== null) window.clearInterval(__poll);
      __unlisten?.();

    };

  }, [__mode, __target_generation, store]);

  useEffect(
    () => () => {

      void store?.flush_slider();

    },
    [store]
  );

  const __runtime_current =
    __mode === "template" || (__target_generation !== null && runtime_generation === __target_generation)
      ? runtime
      : __runtime_default;
  const __controls_ready  =
    Boolean(store && __snapshot.state?.settings.universal && !__snapshot.loading) &&
    (__mode === "template" || (__target_generation !== null && runtime_generation === __target_generation));

  function save_combat(values: universal_patch, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { combat_v2: { runtime_mode: "v2" as const, ...values } } };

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

  const __combat         = settings.combat_v2;
  const __aim            = __combat.aimbot;
  const __silent         = __combat.silent;
  const __trigger        = __combat.trigger;
  const __capabilities   = __runtime_current.combat_v2_capabilities;
  const __runtime_notice =
    __runtime_current.silent_aim_restore_error === null
      ? null
      : {
          description: __runtime_current.silent_aim_restore_error,
          title: "Silent Aim needs attention",
          tone: "warning" as const
        };
  const __notice         = runtime_error ?? notice ?? __runtime_notice;
  const __camera_ready   = __capabilities.camera_read && __capabilities.camera_write;
  const __aim_type_disabled = [

    ...(__capabilities.relative_mouse ? [] : [__aim_type_labels.mouse]),
    ...(__camera_ready ? [] : [__aim_type_labels.camera])

  ];
  const __aim_type_reasons = {

    [__aim_type_labels.camera]: "Camera read and write capabilities are unavailable",
    [__aim_type_labels.mouse]: "Relative mouse input is unavailable"

  };

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows">
      <AnimatePresence>
        {__notice && (
          <__Notice
            description = {__notice.description}
            key         = {__notice.title}
            on_close={() => {

              set_notice_hidden(true);
              set_runtime_error(null);

            }}
            title = {__notice.title}
            tone  = {__notice.tone}
          />
        )}
      </AnimatePresence>

      <fieldset aria-label="Universal combat controls" className="contents" disabled={!__controls_ready}>
        {page === "universal_aimbot" && (
          <>
            <__SettingsGroup label="General">
              <__Card>
                <__BindingRow
                  binding    = {__aim.binding}
                  feature    = "Aimbot"
                  on_enabled = {set_aimbot_enabled}
                  on_keybind={(keybind) =>
                    on_hotkey_change ? on_hotkey_change("aimbot", keybind) : save_aimbot_binding({ keybind })
                  }
                  on_mode   = {(mode) => save_aimbot_binding({ mode })}
                  on_notify = {(notify) => save_aimbot_binding({ notify })}
                />
                <__SettingRow label="Aim Type">
                  <__Select
                    disabled_options = {__aim_type_disabled}
                    label            = "Aimbot aim type"
                    on_change={(value) =>
                      save_aimbot({
                        output: {
                          mode:
                            option_value<aimbot_aim_type>(__aim_type_labels, value, "mouse") === "camera"
                              ? "camera_smooth"
                              : "mouse_relative"
                        }
                      })
                    }
                    option_reasons = {__aim_type_reasons}
                    options        = {Object.values(__aim_type_labels)}
                    value          = {__aim.output.mode === "mouse_relative" ? __aim_type_labels.mouse : __aim_type_labels.camera}
                  />
                </__SettingRow>
                <__SettingRow label="Hit Part">
                  <__Select
                    label="Aimbot target part"
                    on_change={(value) => {

                      const __part = option_value<aimbot_target_part>(__aimbot_part_labels, value, "head");

                      save_aimbot({
                        targeting:
                          __part === "closest_part"
                            ? { hit_part_mode: "closest_part" }
                            : { fixed_part: __part, hit_part_mode: "fixed" }
                      });

                    }}
                    options = {Object.values(__aimbot_part_labels)}
                    value   = {target_part_value(__aim.targeting)}
                  />
                </__SettingRow>
                <__SettingRow label="Distance">
                  <__Slider
                    label     = "Aimbot distance"
                    max       = {10000}
                    min       = {1}
                    on_change = {(range) => save_aimbot({ targeting: { range } }, true)}
                    suffix    = " studs"
                    value     = {__aim.targeting.range}
                  />
                </__SettingRow>
                <__SettingRow label="Sensitivity">
                  <__Slider
                    label     = "Aimbot sensitivity"
                    max       = {5}
                    min       = {0.1}
                    on_change = {(sensitivity) => save_aimbot({ output: { sensitivity } }, true)}
                    step      = {0.1}
                    suffix    = "×"
                    value     = {__aim.output.sensitivity}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Targeting">
              <__Card>
                <__SettingRow label="Team Check">
                  <__Toggle
                    checked   = {__aim.targeting.team_check}
                    label     = "Aimbot team check"
                    on_change = {(team_check) => save_aimbot({ targeting: { team_check } })}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Only target players with confirmed visibility." label="Visible Check">
                  <__Toggle
                    checked   = {__aim.targeting.wallcheck}
                    label     = "Aimbot visibility check"
                    on_change = {(wallcheck) => save_aimbot({ targeting: { wallcheck } })}
                  />
                </__SettingRow>
                <__SettingRow label="Health Check">
                  <__Toggle
                    checked   = {__aim.targeting.health_check}
                    label     = "Aimbot alive check"
                    on_change = {(health_check) => save_aimbot({ targeting: { health_check } })}
                  />
                </__SettingRow>
                <__SettingRow label="Ignore Friends">
                  <__Toggle
                    checked   = {__aim.targeting.ignore_friends}
                    label     = "Aimbot ignore friends"
                    on_change = {(ignore_friends) => save_aimbot({ targeting: { ignore_friends } })}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Keep aiming at the same valid target." label="Sticky Aim">
                  <__Toggle
                    checked   = {__aim.targeting.sticky}
                    label     = "Aimbot sticky aim"
                    on_change = {(sticky) => save_aimbot({ targeting: { sticky } })}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Prediction">
              <__Card>
                <__SettingRow label="Enabled">
                  <__Toggle
                    checked   = {__aim.targeting.prediction.enabled}
                    label     = "Aimbot prediction"
                    on_change = {(enabled) => save_aimbot({ targeting: { prediction: { enabled } } })}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Adjust lead using measured delay and available ping." label="Auto Prediction">
                  <__Toggle
                    checked = {__aim.targeting.prediction.lead_mode === "auto_latency"}
                    label   = "Aimbot auto prediction"
                    on_change={(enabled) =>
                      save_aimbot({
                        targeting: { prediction: { lead_mode: enabled ? "auto_latency" : "manual_time" } }
                      })
                    }
                  />
                </__SettingRow>
                <__SettingRow tooltip="Turn off Auto Prediction to adjust horizontal lead." label="Prediction X">
                  <__Slider
                    disabled = {__aim.targeting.prediction.lead_mode !== "manual_time"}
                    label    = "Aimbot prediction X"
                    max      = {500}
                    min      = {-250}
                    on_change={(manual_horizontal_ms) =>
                      save_aimbot({ targeting: { prediction: { manual_horizontal_ms } } }, true)
                    }
                    suffix = " ms"
                    value  = {__aim.targeting.prediction.manual_horizontal_ms}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Turn off Auto Prediction to adjust vertical lead." label="Prediction Y">
                  <__Slider
                    disabled = {__aim.targeting.prediction.lead_mode !== "manual_time"}
                    label    = "Aimbot prediction Y"
                    max      = {500}
                    min      = {-250}
                    on_change={(manual_vertical_ms) =>
                      save_aimbot({ targeting: { prediction: { manual_vertical_ms } } }, true)
                    }
                    suffix = " ms"
                    value  = {__aim.targeting.prediction.manual_vertical_ms}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Smoothness">
              <__Card>
                <__SettingRow label="Enabled">
                  <__Toggle
                    checked = {__aim.output.smoothing.method !== "snap"}
                    label   = "Aimbot smoothing"
                    on_change={(enabled) =>
                      save_aimbot({ output: { smoothing: { method: enabled ? "exponential" : "snap" } } })
                    }
                  />
                </__SettingRow>
                <__SettingRow label="Smoothness X">
                  <__Slider
                    disabled  = {__aim.output.smoothing.method === "snap"}
                    label     = "Aimbot smoothness X"
                    max       = {500}
                    min       = {1}
                    on_change = {(response_x_ms) => save_aimbot({ output: { smoothing: { response_x_ms } } }, true)}
                    suffix    = " ms"
                    value     = {__aim.output.smoothing.response_x_ms}
                  />
                </__SettingRow>
                <__SettingRow label="Smoothness Y">
                  <__Slider
                    disabled  = {__aim.output.smoothing.method === "snap"}
                    label     = "Aimbot smoothness Y"
                    max       = {500}
                    min       = {1}
                    on_change = {(response_y_ms) => save_aimbot({ output: { smoothing: { response_y_ms } } }, true)}
                    suffix    = " ms"
                    value     = {__aim.output.smoothing.response_y_ms}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="FOV">
              <__Card>
                <__SettingRow label="Enabled">
                  <__Toggle
                    checked   = {__aim.targeting.fov.gate_enabled}
                    label     = "Aimbot FOV"
                    on_change = {(gate_enabled) => save_aimbot({ targeting: { fov: { gate_enabled } } })}
                  />
                </__SettingRow>
                <__SettingRow label="Radius">
                  <__Slider
                    label     = "Aimbot FOV radius"
                    max       = {__aim.targeting.fov.unit === "degrees" ? 89.9 : 2000}
                    min       = {0.1}
                    on_change = {(radius) => save_aimbot({ targeting: { fov: { radius } } }, true)}
                    step      = {__aim.targeting.fov.unit === "degrees" ? 0.1 : 1}
                    suffix    = {__aim.targeting.fov.unit === "degrees" ? "°" : " px"}
                    value     = {__aim.targeting.fov.radius}
                  />
                </__SettingRow>
                <__SettingRow label="Circle">
                  <div className="flex items-center gap-2">
                    <__Slider
                      label     = "Aimbot FOV thickness"
                      max       = {5}
                      min       = {0.5}
                      on_change = {(thickness) => save_aimbot({ targeting: { fov: { thickness } } }, true)}
                      step      = {0.5}
                      suffix    = " px"
                      value     = {__aim.targeting.fov.thickness}
                    />
                    <__Toggle
                      checked   = {__aim.targeting.fov.circle_visible}
                      label     = "Aimbot show FOV"
                      on_change = {(circle_visible) => save_aimbot({ targeting: { fov: { circle_visible } } })}
                    />
                  </div>
                </__SettingRow>
                <__SettingRow label="Opacity">
                  <__Slider
                    label     = "Aimbot FOV opacity"
                    on_change = {(opacity) => save_aimbot({ targeting: { fov: { opacity: opacity / 100 } } }, true)}
                    suffix    = "%"
                    value     = {Math.round(__aim.targeting.fov.opacity * 100)}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>
          </>
        )}

        {page === "universal_silent_aim" && (
          <>
            <__SettingsGroup label="General">
              <__Card>
                <__BindingRow
                  binding    = {__silent.binding}
                  feature    = "Silent Aim"
                  on_enabled = {set_silent_enabled}
                  on_keybind={(keybind) =>
                    on_hotkey_change ? on_hotkey_change("silent", keybind) : save_silent_binding({ keybind })
                  }
                  on_mode   = {(mode) => save_silent_binding({ mode })}
                  on_notify = {(notify) => save_silent_binding({ notify })}
                />
                {__mode !== "template" && (
                  <__SettingRow label="Status">
                    <span>{__silent_status_labels[__runtime_current.silent_aim_status] ?? "Unavailable"}</span>
                  </__SettingRow>
                )}
                <__SettingRow label="Hit Part">
                  <__Select
                    label="Silent Aim target part"
                    on_change={(value) => {

                      const __part = option_value<aimbot_target_part>(__aimbot_part_labels, value, "head");

                      save_silent({
                        targeting:
                          __part === "closest_part"
                            ? { hit_part_mode: "closest_part" }
                            : { fixed_part: __part, hit_part_mode: "fixed" }
                      });

                    }}
                    options = {Object.values(__aimbot_part_labels)}
                    value   = {target_part_value(__silent.targeting)}
                  />
                </__SettingRow>
                <__SettingRow label="Priority">
                  <__Select
                    label="Silent Aim target priority"
                    on_change={(value) =>
                      save_silent({
                        targeting: { priority: option_value(__priority_labels, value, "closest_to_crosshair") }
                      })
                    }
                    options = {Object.values(__priority_labels)}
                    value   = {target_priority_value(__silent.targeting.priority)}
                  />
                </__SettingRow>
                <__SettingRow label="Hit Chance">
                  <__Slider
                    label     = "Silent Aim hit chance"
                    on_change = {(fire_chance) => save_silent({ fire_chance }, true)}
                    suffix    = "%"
                    value     = {__silent.fire_chance}
                  />
                </__SettingRow>
                <__SettingRow label="Distance">
                  <__Slider
                    label     = "Silent Aim max distance"
                    max       = {10000}
                    min       = {1}
                    on_change = {(range) => save_silent({ targeting: { range } }, true)}
                    suffix    = " studs"
                    value     = {__silent.targeting.range}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Targeting">
              <__Card>
                <__SettingRow label="Team Check">
                  <__Toggle
                    checked   = {__silent.targeting.team_check}
                    label     = "Silent Aim team check"
                    on_change = {(team_check) => save_silent({ targeting: { team_check } })}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Only target players with confirmed visibility." label="Visible Check">
                  <__Toggle
                    checked   = {__silent.targeting.wallcheck}
                    label     = "Silent Aim visibility check"
                    on_change = {(wallcheck) => save_silent({ targeting: { wallcheck } })}
                  />
                </__SettingRow>
                <__SettingRow label="Health Check">
                  <__Toggle
                    checked   = {__silent.targeting.health_check}
                    label     = "Silent Aim alive check"
                    on_change = {(health_check) => save_silent({ targeting: { health_check } })}
                  />
                </__SettingRow>
                <__SettingRow label="Ignore Friends">
                  <__Toggle
                    checked   = {__silent.targeting.ignore_friends}
                    label     = "Silent Aim ignore friends"
                    on_change = {(ignore_friends) => save_silent({ targeting: { ignore_friends } })}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Prediction">
              <__Card>
                <__SettingRow label="Enabled">
                  <__Toggle
                    checked   = {__silent.targeting.prediction.enabled}
                    label     = "Silent Aim prediction"
                    on_change = {(enabled) => save_silent({ targeting: { prediction: { enabled } } })}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Adjust lead using measured delay and available ping." label="Auto Prediction">
                  <__Toggle
                    checked = {__silent.targeting.prediction.lead_mode === "auto_latency"}
                    label   = "Silent Aim auto prediction"
                    on_change={(enabled) =>
                      save_silent({
                        targeting: { prediction: { lead_mode: enabled ? "auto_latency" : "manual_time" } }
                      })
                    }
                  />
                </__SettingRow>
                <__SettingRow tooltip="Turn off Auto Prediction to adjust horizontal lead." label="Prediction X">
                  <__Slider
                    disabled = {__silent.targeting.prediction.lead_mode !== "manual_time"}
                    label    = "Silent Aim prediction X"
                    max      = {500}
                    min      = {-250}
                    on_change={(manual_horizontal_ms) =>
                      save_silent({ targeting: { prediction: { manual_horizontal_ms } } }, true)
                    }
                    suffix = " ms"
                    value  = {__silent.targeting.prediction.manual_horizontal_ms}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Turn off Auto Prediction to adjust vertical lead." label="Prediction Y">
                  <__Slider
                    disabled = {__silent.targeting.prediction.lead_mode !== "manual_time"}
                    label    = "Silent Aim prediction Y"
                    max      = {500}
                    min      = {-250}
                    on_change={(manual_vertical_ms) =>
                      save_silent({ targeting: { prediction: { manual_vertical_ms } } }, true)
                    }
                    suffix = " ms"
                    value  = {__silent.targeting.prediction.manual_vertical_ms}
                  />
                </__SettingRow>
                <__SettingRow label="Velocity Compensation">
                  <__Toggle
                    checked = {__silent.targeting.prediction.motion_model !== "current"}
                    label   = "Silent Aim velocity compensation"
                    on_change={(enabled) =>
                      save_silent({
                        targeting: { prediction: { motion_model: enabled ? "constant_velocity" : "current" } }
                      })
                    }
                  />
                </__SettingRow>
                <__SettingRow tooltip="Account for current ping when available." label="Ping Compensation">
                  <__Toggle
                    checked = {__silent.targeting.prediction.network_model === "client_evaluated"}
                    label   = "Silent Aim ping compensation"
                    on_change={(enabled) =>
                      save_silent({
                        targeting: { prediction: { network_model: enabled ? "client_evaluated" : "unknown" } }
                      })
                    }
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="FOV">
              <__Card>
                <__SettingRow label="Enabled">
                  <__Toggle
                    checked   = {__silent.targeting.fov.gate_enabled}
                    label     = "Silent Aim FOV"
                    on_change = {(gate_enabled) => save_silent({ targeting: { fov: { gate_enabled } } })}
                  />
                </__SettingRow>
                <__SettingRow label="Radius">
                  <__Slider
                    label     = "Silent Aim FOV radius"
                    max       = {__silent.targeting.fov.unit === "degrees" ? 89.9 : 2000}
                    min       = {0.1}
                    on_change = {(radius) => save_silent({ targeting: { fov: { radius } } }, true)}
                    step      = {__silent.targeting.fov.unit === "degrees" ? 0.1 : 1}
                    suffix    = {__silent.targeting.fov.unit === "degrees" ? "°" : " px"}
                    value     = {__silent.targeting.fov.radius}
                  />
                </__SettingRow>
                <__SettingRow label="Circle">
                  <div className="flex items-center gap-2">
                    <__Slider
                      label     = "Silent Aim FOV thickness"
                      max       = {5}
                      min       = {0.5}
                      on_change = {(thickness) => save_silent({ targeting: { fov: { thickness } } }, true)}
                      step      = {0.5}
                      suffix    = " px"
                      value     = {__silent.targeting.fov.thickness}
                    />
                    <__Toggle
                      checked   = {__silent.targeting.fov.circle_visible}
                      label     = "Silent Aim show FOV"
                      on_change = {(circle_visible) => save_silent({ targeting: { fov: { circle_visible } } })}
                    />
                  </div>
                </__SettingRow>
                <__SettingRow label="Opacity">
                  <__Slider
                    label     = "Silent Aim FOV opacity"
                    on_change = {(opacity) => save_silent({ targeting: { fov: { opacity: opacity / 100 } } }, true)}
                    suffix    = "%"
                    value     = {Math.round(__silent.targeting.fov.opacity * 100)}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Sticky Aim">
              <__Card>
                <__SettingRow label="Enabled">
                  <__Toggle
                    checked   = {__silent.targeting.sticky}
                    label     = "Silent Aim lock target"
                    on_change = {(sticky) => save_silent({ targeting: { sticky } })}
                  />
                </__SettingRow>
                <__SettingRow label="Target Switch Delay">
                  <__Slider
                    label     = "Silent Aim target switch delay"
                    max       = {1000}
                    on_change = {(switch_dwell_ms) => save_silent({ targeting: { switch_dwell_ms } }, true)}
                    suffix    = " ms"
                    value     = {__silent.targeting.switch_dwell_ms}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Indicators">
              <__Card>
                <__SettingRow label="Prediction Point">
                  <__Toggle
                    checked   = {__silent.targeting.prediction.debug_point}
                    label     = "Silent Aim prediction point"
                    on_change = {(debug_point) => save_silent({ targeting: { prediction: { debug_point } } })}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>
          </>
        )}

        {page === "universal_trigger_bot" && (
          <>
            <__SettingsGroup label="General">
              <__Card>
                <__BindingRow
                  binding    = {__trigger.binding}
                  feature    = "Trigger Bot"
                  on_enabled = {set_trigger_enabled}
                  on_keybind={(keybind) =>
                    on_hotkey_change ? on_hotkey_change("trigger", keybind) : save_trigger_binding({ keybind })
                  }
                  on_mode   = {(mode) => save_trigger_binding({ mode })}
                  on_notify = {(notify) => save_trigger_binding({ notify })}
                />
                <__SettingRow label="Delay">
                  <__Slider
                    label = "Trigger Bot delay"
                    max   = {1000}
                    on_change={(delay_min_ms) =>
                      save_trigger({ delay_max_ms: delay_min_ms, delay_min_ms, delay_mode: "fixed" }, true)
                    }
                    suffix = " ms"
                    value  = {__trigger.delay_min_ms}
                  />
                </__SettingRow>
                <__SettingRow label="Release">
                  <__Slider
                    label     = "Trigger Bot click duration"
                    max       = {250}
                    on_change = {(release_ms) => save_trigger({ release_ms }, true)}
                    suffix    = " ms"
                    value     = {__trigger.release_ms}
                  />
                </__SettingRow>
                <__SettingRow label="Hit Chance">
                  <__Slider
                    label     = "Trigger Bot hit chance"
                    on_change = {(fire_chance) => save_trigger({ fire_chance }, true)}
                    value     = {__trigger.fire_chance}
                  />
                </__SettingRow>
                <__SettingRow label="Distance">
                  <__Slider
                    label     = "Trigger Bot max distance"
                    max       = {10000}
                    min       = {1}
                    on_change = {(range) => save_trigger({ targeting: { range } }, true)}
                    suffix    = " studs"
                    value     = {__trigger.targeting.range}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Targeting">
              <__Card>
                <__SettingRow label="Hit Part">
                  <__Select
                    label="Trigger Bot target part"
                    on_change={(value) => {

                      const __part = option_value<aimbot_target_part>(__aimbot_part_labels, value, "head");

                      save_trigger({
                        targeting:
                          __part === "closest_part"
                            ? { hit_part_mode: "closest_part" }
                            : { fixed_part: __part, hit_part_mode: "fixed" }
                      });

                    }}
                    options = {Object.values(__aimbot_part_labels)}
                    value   = {target_part_value(__trigger.targeting)}
                  />
                </__SettingRow>
                <__SettingRow label="Trigger FOV">
                  <__Slider
                    label     = "Trigger Bot FOV"
                    max       = {__trigger.targeting.fov.unit === "degrees" ? 89.9 : 2000}
                    min       = {0.1}
                    on_change = {(radius) => save_trigger({ targeting: { fov: { gate_enabled: true, radius } } }, true)}
                    step      = {__trigger.targeting.fov.unit === "degrees" ? 0.1 : 1}
                    suffix    = {__trigger.targeting.fov.unit === "degrees" ? "°" : " px"}
                    value     = {__trigger.targeting.fov.radius}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Conditions">
              <__Card>
                <__SettingRow label="Team Check">
                  <__Toggle
                    checked   = {__trigger.targeting.team_check}
                    label     = "Trigger Bot team check"
                    on_change = {(team_check) => save_trigger({ targeting: { team_check } })}
                  />
                </__SettingRow>
                <__SettingRow tooltip="Only target players with confirmed visibility." label="Visible Check">
                  <__Toggle
                    checked   = {__trigger.targeting.wallcheck}
                    label     = "Trigger Bot visibility check"
                    on_change = {(wallcheck) => save_trigger({ targeting: { wallcheck } })}
                  />
                </__SettingRow>
                <__SettingRow label="Health Check">
                  <__Toggle
                    checked   = {__trigger.targeting.health_check}
                    label     = "Trigger Bot alive check"
                    on_change = {(health_check) => save_trigger({ targeting: { health_check } })}
                  />
                </__SettingRow>
                <__SettingRow label="Ignore Friends">
                  <__Toggle
                    checked   = {__trigger.targeting.ignore_friends}
                    label     = "Trigger Bot ignore friends"
                    on_change = {(ignore_friends) => save_trigger({ targeting: { ignore_friends } })}
                  />
                </__SettingRow>
              </__Card>
            </__SettingsGroup>
          </>
        )}
      </fieldset>
    </div>

  );

}
