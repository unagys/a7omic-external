import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";

import {
  __SettingsButton as __Button,
  __SettingsColorPicker as __ColorPicker,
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
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import {
  __universal_defaults,
  create_patch_sender,
  merge_patch,
  type aim_part,
  type bound_feature_settings,
  type combat_output_mode,
  type combat_runtime_mode,
  type feature_mode,
  type fov_anchor,
  type fov_unit,
  type hit_part_mode,
  type lead_mode,
  type motion_model,
  type motion_source,
  type network_model,
  type redirect_hold_mode,
  type smoothing_method,
  type target_priority,
  type trigger_delay_mode,
  type trigger_hit_test,
  type trigger_precision,
  type universal_app_state,
  type universal_combat_v2_settings,
  type universal_fov_settings,
  type universal_patch,
  type universal_prediction_settings,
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

const __runtime_labels: Record<combat_runtime_mode, string> = {

  legacy: "Legacy",
  shadow: "Shadow Evaluator",
  v2: "Combat V2",

};

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __priority_labels: Record<target_priority, string> = {

  closest_distance: "Closest Distance",
  closest_to_crosshair: "Closest to Crosshair",
  composite: "Composite",
  lowest_health: "Lowest Health",

};

const __hit_part_labels: Record<hit_part_mode, string> = {

  closest_part: "Closest Part",
  closest_visible_part: "Closest Visible Part",
  fixed: "Fixed",
  random_locked: "Random Locked",

};

const __output_labels: Record<combat_output_mode, string> = {

  camera_smooth: "Camera Smooth",
  camera_snap: "Camera Teleport",
  mouse_relative: "Mouse Relative",

};

const __motion_labels: Record<motion_model, string> = {

  constant_acceleration: "Auto Acceleration",
  constant_velocity: "Velocity",
  current: "Current Pose",
  projectile: "Projectile",

};

const __lead_labels: Record<lead_mode, string> = {

  auto_latency: "Auto Latency",
  manual_time: "Manual Time",
  snapshot_only: "Snapshot Only",

};

const __network_labels: Record<network_model, string> = {

  client_evaluated: "Client Evaluated",
  manual: "Manual Ratio",
  server_rewind: "Server Rewind",
  unknown: "Unknown",

};

const __resolver_labels: Record<motion_source, string> = {

  auto_resolver: "Auto Resolver",
  history: "History Only",
  reported_velocity: "Reported Velocity",

};

const __smoothing_labels: Record<smoothing_method, string> = {

  constant_rate: "Constant Rate",
  critical_spring: "Critical Spring",
  exponential: "Exponential",
  snap: "Snap",

};

const __fov_unit_labels: Record<fov_unit, string> = {

  degrees: "Degrees",
  pixels: "Pixels",

};

const __anchor_labels: Record<fov_anchor, string> = {

  auto: "Auto",
  crosshair: "Crosshair",
  cursor: "Cursor",

};

const __hit_test_labels: Record<trigger_hit_test, string> = {

  closest_part: "Closest Part",
  selected_part: "Selected Part",
  whole_avatar: "Whole Avatar",

};

const __precision_labels: Record<trigger_precision, string> = {

  allow_approximate: "Allow Approximate",
  precise_only: "Precise Only",

};

const __delay_labels: Record<trigger_delay_mode, string> = {

  fixed: "Fixed",
  random_range: "Random Range",

};

const __hold_labels: Record<redirect_hold_mode, string> = {

  auto: "Auto",
  manual: "Manual",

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

type notice_state = {

  description: string;
  title: string;
  tone: "info" | "warning";

};

type capabilities = universal_state["combat_v2_capabilities"];

type targeting_rows_props = {

  capabilities: capabilities;
  label: string;
  on_change: (patch: universal_patch, delayed?: boolean) => void;
  settings: universal_targeting_settings;

};

type prediction_rows_props = {

  capabilities: capabilities;
  label: string;
  motion: universal_targeting_settings["motion"];
  on_change: (patch: universal_patch, delayed?: boolean) => void;
  settings: universal_prediction_settings;
  wallcheck: boolean;

};

type fov_rows_props = {

  label: string;
  on_change: (patch: universal_patch, delayed?: boolean) => void;
  settings: universal_fov_settings;

};

export type universal_combat_page = "universal_aimbot" | "universal_silent_aim" | "universal_trigger_bot";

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

function __Disclosure({ children, description, label }: { children: ReactNode; description: string; label: string }) {

  const [open, set_open] = useState(false);
  const __reduced_motion = useReducedMotion();

  return (

    <>
      <__SettingRow description={description} label={label}><__Button label={`${open ? "Hide" : "Show"} ${label}`} on_click={() => set_open((value) => !value)} /></__SettingRow>
      <AnimatePresence initial={false}>
        {open && <motion.div animate={{ height: "auto", opacity: 1 }} className="overflow-hidden" exit={{ height: 0, opacity: 0 }} initial={{ height: 0, opacity: 0 }} key={`${label}-content`} transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}>{children}</motion.div>}
      </AnimatePresence>
    </>

  );

}

function __TargetingRows({ capabilities, label, on_change, settings }: targeting_rows_props) {

  const __closest_visible = __hit_part_labels.closest_visible_part;

  return (

    <>
      <__SettingRow description="Score candidates only after every hard eligibility gate passes" label="Priority"><__Select label={`${label} target priority`} on_change={(value) => on_change({ priority: option_value(__priority_labels, value, "closest_to_crosshair") })} options={Object.values(__priority_labels)} value={__priority_labels[settings.priority]} /></__SettingRow>
      <__SettingRow description="Choose the body part from the current pose before prediction" label="Hit Part Method"><__Select disabled_options={capabilities.visibility ? [] : [__closest_visible]} label={`${label} hit part method`} on_change={(value) => on_change({ hit_part_mode: option_value(__hit_part_labels, value, "fixed") })} option_reasons={{ [__closest_visible]: "Visibility snapshot is unavailable" }} options={Object.values(__hit_part_labels)} value={__hit_part_labels[settings.hit_part_mode]} /></__SettingRow>
      {settings.hit_part_mode === "fixed" && <__SettingRow description="Fixed never falls back to another part" label="Fixed Part"><__Select label={`${label} fixed part`} on_change={(value) => on_change({ fixed_part: option_value(__fixed_part_labels, value, "head") })} options={Object.values(__fixed_part_labels)} value={__part_labels[settings.fixed_part]} /></__SettingRow>}
      <__SettingRow description="Reject players on the local team" label="Team Check"><__Toggle checked={settings.team_check} label={`${label} team check`} on_change={(team_check) => on_change({ team_check })} /></__SettingRow>
      <__SettingRow description="Require a fresh external visibility sample; unknown fails closed" label="Visible Check"><__Toggle checked={settings.wallcheck} label={`${label} visible check`} on_change={(wallcheck) => on_change({ wallcheck })} /></__SettingRow>
      <__SettingRow description="Keep the current target using time-based switch and break dwell" label="Sticky"><__Toggle checked={settings.sticky} label={`${label} sticky`} on_change={(sticky) => on_change({ sticky })} /></__SettingRow>
      <__SettingRow description="Maximum root-to-root target distance" label="Distance"><__Slider label={`${label} distance`} max={10000} min={1} on_change={(range) => on_change({ range }, true)} step={25} suffix=" studs" value={settings.range} /></__SettingRow>
    </>

  );

}

function __BindingRows({ binding, label, on_change }: { binding: bound_feature_settings; label: string; on_change: (patch: universal_patch) => void }) {

  return (

    <>
      <__SettingRow description="Hold follows the key state; Toggle changes state once per press" label="Activation"><__Select label={`${label} activation mode`} on_change={(value) => on_change({ mode: option_value(__mode_labels, value, "hold") })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} /></__SettingRow>
      <__SettingRow description="Show a normal V2 notification when the feature state changes" label="Notify"><__Toggle checked={binding.notify} label={`${label} notifications`} on_change={(notify) => on_change({ notify })} /></__SettingRow>
    </>

  );

}

function __AdvancedTargetingRows({ capabilities, label, on_change, settings }: targeting_rows_props) {

  return (

    <>
      {settings.priority === "composite" && <>
        <__SettingRow description="Crosshair contribution; backend renormalizes all three weights" label="FOV Weight"><__Slider label={`${label} FOV weight`} max={1} on_change={(fov) => on_change({ weights: { fov } }, true)} step={0.01} value={settings.weights.fov} /></__SettingRow>
        <__SettingRow description="Root-distance contribution; backend renormalizes all three weights" label="Distance Weight"><__Slider label={`${label} distance weight`} max={1} on_change={(distance) => on_change({ weights: { distance } }, true)} step={0.01} value={settings.weights.distance} /></__SettingRow>
        <__SettingRow description="Health-ratio contribution; backend renormalizes all three weights" label="Health Weight"><__Slider label={`${label} health weight`} max={1} on_change={(health) => on_change({ weights: { health } }, true)} step={0.01} value={settings.weights.health} /></__SettingRow>
      </>}
      <__SettingRow description="Reject targets protected by a ForceField" label="Forcefield Check"><__Toggle checked={settings.forcefield_check} label={`${label} forcefield check`} on_change={(forcefield_check) => on_change({ forcefield_check })} /></__SettingRow>
      <__SettingRow description="Allow adapter-classified bot snapshots to enter acquisition" label="Target Bots"><__Toggle checked={settings.render_bots} label={`${label} target bots`} on_change={(render_bots) => on_change({ render_bots })} /></__SettingRow>
      {settings.sticky && <>
        <__SettingRow description="Block acquisition until activation releases after a lock break" label="Don't Reacquire"><__Toggle checked={settings.dont_reacquire} label={`${label} don't reacquire`} on_change={(dont_reacquire) => on_change({ dont_reacquire })} /></__SettingRow>
        <__SettingRow description="Continuous challenger advantage required before switching" label="Switch Margin"><__Slider label={`${label} switch margin`} max={1} on_change={(switch_margin) => on_change({ switch_margin }, true)} step={0.01} suffix=" ratio" value={settings.switch_margin} /></__SettingRow>
        <__SettingRow description="Time the same challenger must remain better" label="Switch Dwell"><__Slider label={`${label} switch dwell`} max={1000} on_change={(switch_dwell_ms) => on_change({ switch_dwell_ms }, true)} suffix=" ms" value={settings.switch_dwell_ms} /></__SettingRow>
        <__SettingRow description="Time outside the sticky break radius before lock release" label="FOV Break Dwell"><__Slider label={`${label} FOV break dwell`} max={1000} on_change={(break_dwell_ms) => on_change({ break_dwell_ms }, true)} suffix=" ms" value={settings.break_dwell_ms} /></__SettingRow>
        <__SettingRow description={capabilities.visibility ? "Time hidden before a sticky lock is released" : "Visibility capability is unavailable; visible checks fail closed"} label="Occlusion Dwell"><__Slider label={`${label} occlusion dwell`} max={1000} on_change={(occlusion_break_ms) => on_change({ occlusion_break_ms }, true)} suffix=" ms" value={settings.occlusion_break_ms} /></__SettingRow>
      </>}
      <__SettingRow description="Use a different fixed body part while airborne" label="Air Part"><__Toggle checked={settings.air_part_enabled} label={`${label} air part`} on_change={(air_part_enabled) => on_change({ air_part_enabled })} /></__SettingRow>
      {settings.air_part_enabled && <__SettingRow description="Fixed part used by the airborne override" label="Air Hit Part"><__Select label={`${label} air hit part`} on_change={(value) => on_change({ air_part: option_value(__fixed_part_labels, value, "upper_torso") })} options={Object.values(__fixed_part_labels)} value={__part_labels[settings.air_part]} /></__SettingRow>}
    </>

  );

}

function __PredictionRows({ capabilities, label, motion, on_change, settings, wallcheck }: prediction_rows_props) {

  const __projectile        = __motion_labels.projectile;
  const __projectile_ready  = settings.projectile.available && (!wallcheck || capabilities.trajectory);
  const __projectile_reason = !settings.projectile.available
    ? "The current adapter has no projectile profile"
    : "Trajectory validation is unavailable while Visible Check is enabled";

  return (

    <>
      <__SettingRow description="Prediction changes only the aim point after target acquisition" label="Enabled"><__Toggle checked={settings.enabled} label={`${label} prediction enabled`} on_change={(enabled) => on_change({ prediction: { enabled } })} /></__SettingRow>
      <__SettingRow description="Motion formula with explicit units and confidence gates" label="Motion Model"><__Select disabled_options={__projectile_ready ? [] : [__projectile]} label={`${label} motion model`} on_change={(value) => on_change({ prediction: { motion_model: option_value(__motion_labels, value, "constant_velocity") } })} option_reasons={{ [__projectile]: __projectile_reason }} options={Object.values(__motion_labels)} value={__motion_labels[settings.motion_model]} /></__SettingRow>
      <__SettingRow description="Choose snapshot-only, explicit milliseconds, or measured latency" label="Lead Mode"><__Select label={`${label} lead mode`} on_change={(value) => on_change({ prediction: { lead_mode: option_value(__lead_labels, value, "auto_latency") } })} options={Object.values(__lead_labels)} value={__lead_labels[settings.lead_mode]} /></__SettingRow>
      {settings.lead_mode === "manual_time" && <>
        <__SettingRow description="Horizontal velocity lead in milliseconds" label="Horizontal Lead"><__Slider label={`${label} horizontal lead`} max={250} on_change={(manual_horizontal_ms) => on_change({ prediction: { manual_horizontal_ms } }, true)} suffix=" ms" value={settings.manual_horizontal_ms} /></__SettingRow>
        <__SettingRow description="Vertical velocity lead in milliseconds" label="Vertical Lead"><__Slider label={`${label} vertical lead`} max={250} on_change={(manual_vertical_ms) => on_change({ prediction: { manual_vertical_ms } }, true)} suffix=" ms" value={settings.manual_vertical_ms} /></__SettingRow>
      </>}
      {settings.lead_mode === "auto_latency" && <>
        <__SettingRow description="Universal never assumes the full RTT is target lead" label="Network Model"><__Select label={`${label} network model`} on_change={(value) => on_change({ prediction: { network_model: option_value(__network_labels, value, "unknown") } })} options={Object.values(__network_labels)} value={__network_labels[settings.network_model]} /></__SettingRow>
        {settings.network_model === "manual" && <__SettingRow description="Advanced RTT contribution from zero to one half" label="Network Ratio"><__Slider label={`${label} network ratio`} max={0.5} on_change={(network_ratio) => on_change({ prediction: { network_ratio } }, true)} step={0.01} suffix="× RTT" value={settings.network_ratio} /></__SettingRow>}
        <__SettingRow description="Explicit correction after capture, dispatch, and network timing" label="User Bias"><__Slider label={`${label} user bias`} max={250} min={-250} on_change={(user_bias_ms) => on_change({ prediction: { user_bias_ms } }, true)} suffix=" ms" value={settings.user_bias_ms} /></__SettingRow>
      </>}
      <__SettingRow description="Hard cap for capture, dispatch, network, and manual lead" label="Maximum Lead"><__Slider label={`${label} maximum lead`} max={250} on_change={(max_effective_ms) => on_change({ prediction: { max_effective_ms } }, true)} suffix=" ms" value={settings.max_effective_ms} /></__SettingRow>
      {settings.motion_model === "projectile" && settings.projectile.available && <>
        <__SettingRow description="Launch velocity supplied by the active adapter profile" label="Launch Speed"><__Slider label={`${label} projectile launch speed`} max={100000} min={0.01} on_change={(launch_speed) => on_change({ prediction: { projectile: { launch_speed } } }, true)} suffix=" studs/s" value={settings.projectile.launch_speed} /></__SettingRow>
        <__SettingRow description="World gravity used by the intercept solver" label="Gravity"><__Slider label={`${label} projectile gravity`} max={10000} min={-10000} on_change={(gravity) => on_change({ prediction: { projectile: { gravity } } }, true)} step={0.1} suffix=" studs/s²" value={settings.projectile.gravity} /></__SettingRow>
        <__SettingRow description="Delay before the projectile begins flight" label="Launch Delay"><__Slider label={`${label} projectile launch delay`} max={2000} on_change={(launch_delay_ms) => on_change({ prediction: { projectile: { launch_delay_ms } } }, true)} suffix=" ms" value={settings.projectile.launch_delay_ms} /></__SettingRow>
        <__SettingRow description="Projectile radius supplied by the active profile" label="Projectile Radius"><__Slider label={`${label} projectile radius`} max={100} on_change={(radius) => on_change({ prediction: { projectile: { radius } } }, true)} step={0.1} suffix=" studs" value={settings.projectile.radius} /></__SettingRow>
        <__SettingRow description="Reject intercepts outside this flight window" label="Maximum Flight"><__Slider label={`${label} projectile maximum flight`} max={2000} min={10} on_change={(max_flight_ms) => on_change({ prediction: { projectile: { max_flight_ms } } }, true)} suffix=" ms" value={settings.projectile.max_flight_ms} /></__SettingRow>
      </>}
      <__SettingRow description="Timestamp-aware history fit or reported velocity" label="Motion Source"><__Select label={`${label} motion source`} on_change={(value) => on_change({ motion: { source: option_value(__resolver_labels, value, "auto_resolver") } })} options={Object.values(__resolver_labels)} value={__resolver_labels[motion.source]} /></__SettingRow>
      {motion.source !== "reported_velocity" && <__Disclosure description="History window, robust-fit rejection, teleport reset, and confidence gates" label="Resolver Details">
        <__SettingRow description="Maximum unique samples retained for each target" label="History Samples"><__Slider label={`${label} history samples`} max={64} min={4} on_change={(history_samples) => on_change({ motion: { history_samples } }, true)} step={1} value={motion.history_samples} /></__SettingRow>
        <__SettingRow description="Timestamp span retained by the robust estimator" label="History Window"><__Slider label={`${label} history window`} max={1000} min={24} on_change={(history_window_ms) => on_change({ motion: { history_window_ms } }, true)} suffix=" ms" value={motion.history_window_ms} /></__SettingRow>
        <__SettingRow description="Recent-sample weighting half life" label="Recent Half Life"><__Slider label={`${label} recent half life`} max={1000} min={1} on_change={(recent_half_life_ms) => on_change({ motion: { recent_half_life_ms } }, true)} suffix=" ms" value={motion.recent_half_life_ms} /></__SettingRow>
        <__SettingRow description="Huber residual threshold for outlier rejection" label="Residual Limit"><__Slider label={`${label} residual threshold`} max={100} min={0.01} on_change={(residual_threshold_studs) => on_change({ motion: { residual_threshold_studs } }, true)} step={0.01} suffix=" studs" value={motion.residual_threshold_studs} /></__SettingRow>
        <__SettingRow description="Reset history after this positional jump" label="Teleport Distance"><__Slider label={`${label} teleport distance`} max={1000} min={0.1} on_change={(teleport_distance_studs) => on_change({ motion: { teleport_distance_studs } }, true)} step={0.1} suffix=" studs" value={motion.teleport_distance_studs} /></__SettingRow>
        <__SettingRow description="Reset history above this implied speed" label="Teleport Speed"><__Slider label={`${label} teleport speed`} max={100000} min={1} on_change={(teleport_speed_studs_per_second) => on_change({ motion: { teleport_speed_studs_per_second } }, true)} suffix=" studs/s" value={motion.teleport_speed_studs_per_second} /></__SettingRow>
        <__SettingRow description="Below this confidence prediction is disabled" label="Raw Fallback"><__Slider label={`${label} raw fallback confidence`} max={motion.history_confidence} on_change={(raw_fallback_confidence) => on_change({ motion: { raw_fallback_confidence } }, true)} step={0.01} value={motion.raw_fallback_confidence} /></__SettingRow>
        <__SettingRow description="Minimum confidence for full history velocity" label="History Confidence"><__Slider label={`${label} history confidence`} max={motion.acceleration_confidence} min={motion.raw_fallback_confidence} on_change={(history_confidence) => on_change({ motion: { history_confidence } }, true)} step={0.01} value={motion.history_confidence} /></__SettingRow>
        <__SettingRow description="Minimum confidence before acceleration may be used" label="Acceleration Confidence"><__Slider label={`${label} acceleration confidence`} max={1} min={motion.history_confidence} on_change={(acceleration_confidence) => on_change({ motion: { acceleration_confidence } }, true)} step={0.01} value={motion.acceleration_confidence} /></__SettingRow>
      </__Disclosure>}
      <__SettingRow description="Draw base and predicted points in the debug overlay" label="Debug Point"><__Toggle checked={settings.debug_point} label={`${label} debug point`} on_change={(debug_point) => on_change({ prediction: { debug_point } })} /></__SettingRow>
      {settings.debug_point && <__SettingRow description="Prediction debug point color" label="Debug Color"><__ColorPicker label={`${label} debug point color`} on_change={(debug_point_color) => on_change({ prediction: { debug_point_color } })} value={settings.debug_point_color} /></__SettingRow>}
    </>

  );

}

function __FovRows({ label, on_change, settings }: fov_rows_props) {

  const __degrees = settings.unit === "degrees";

  return (

    <>
      <__SettingRow description="Restrict candidate eligibility to this FOV" label="Gate"><__Toggle checked={settings.gate_enabled} label={`${label} FOV gate`} on_change={(gate_enabled) => on_change({ gate_enabled })} /></__SettingRow>
      <__SettingRow description="Render the FOV guide without changing target eligibility" label="Visible"><__Toggle checked={settings.circle_visible} label={`${label} FOV visible`} on_change={(circle_visible) => on_change({ circle_visible })} /></__SettingRow>
      <__SettingRow description="Pixels are familiar; degrees stay stable across resolutions" label="Unit"><__Select label={`${label} FOV unit`} on_change={(value) => on_change({ unit: option_value(__fov_unit_labels, value, "pixels") })} options={Object.values(__fov_unit_labels)} value={__fov_unit_labels[settings.unit]} /></__SettingRow>
      <__SettingRow description="Auto uses viewport center while captured and cursor while free" label="Anchor"><__Select label={`${label} FOV anchor`} on_change={(value) => on_change({ anchor: option_value(__anchor_labels, value, "auto") })} options={Object.values(__anchor_labels)} value={__anchor_labels[settings.anchor]} /></__SettingRow>
      <__SettingRow description={__degrees ? "Angular cone radius" : "Client-pixel radius"} label="Radius"><__Slider label={`${label} FOV radius`} max={__degrees ? 89.9 : 2000} min={0.1} on_change={(radius) => on_change({ radius }, true)} step={__degrees ? 0.1 : 1} suffix={__degrees ? "°" : " px"} value={settings.radius} /></__SettingRow>
      <__SettingRow description="Sticky lock break radius as a multiple of the acquisition radius" label="Break Scale"><__Slider label={`${label} FOV break scale`} max={4} min={1} on_change={(break_scale) => on_change({ break_scale }, true)} step={0.05} suffix="×" value={settings.break_scale} /></__SettingRow>
      <__SettingRow description="Fill the inside of the rendered guide" label="Filled"><__Toggle checked={settings.filled} label={`${label} FOV filled`} on_change={(filled) => on_change({ filled })} /></__SettingRow>
      <__SettingRow description="Rendered FOV guide color" label="Color"><__ColorPicker label={`${label} FOV color`} on_change={(color) => on_change({ color })} value={settings.color} /></__SettingRow>
      <__SettingRow description="Render a glow around the FOV guide" label="Glow"><__Toggle checked={settings.glow} label={`${label} FOV glow`} on_change={(glow) => on_change({ glow })} /></__SettingRow>
      {settings.glow && <>
        <__SettingRow description="Rendered glow color" label="Glow Color"><__ColorPicker label={`${label} FOV glow color`} on_change={(glow_color) => on_change({ glow_color })} value={settings.glow_color} /></__SettingRow>
        <__SettingRow description="Additional glow stroke width" label="Glow Width"><__Slider label={`${label} FOV glow width`} max={12} on_change={(glow_thickness) => on_change({ glow_thickness }, true)} step={0.1} suffix=" px" value={settings.glow_thickness} /></__SettingRow>
      </>}
    </>

  );

}

/**begin universal combat */
export function __UniversalCombat({ page = "universal_aimbot" }: { page?: universal_combat_page }) {

  const __mode                                  = get_runtime_mode();
  const [settings, set_settings]                = useState<universal_settings>(__universal_defaults);
  const [runtime, set_runtime]                  = useState<universal_state>(__runtime_default);
  const [notice, set_notice]                    = useState<notice_state | null>(null);
  const __settings_ref                          = useRef(settings);
  const __revision_ref                          = useRef(0);
  const __dirty_ref                             = useRef(false);
  const __slider_patch_ref                      = useRef<universal_patch>({});
  const __slider_timer_ref                      = useRef<number | null>(null);
  const __reload_ref                            = useRef<() => Promise<void>>(async () => undefined);
  const __sender_ref                            = useRef<ReturnType<typeof create_patch_sender<universal_app_state>> | null>(null);

  useEffect(() => {

    __settings_ref.current = settings;

  }, [settings]);

  const load_settings = useCallback(async () => {

    if (__mode === "template") return;

    try {

      const __state = await invoke_backend<universal_app_state>("get_app_state");
      const __next  = normalized_settings(__state.settings.universal);

      if (!__dirty_ref.current) {

        __settings_ref.current = __next;
        set_settings(__next);

      }
      set_notice(null);

    } catch (error) {

      set_notice({ description: error_text(error), title: "Combat settings could not be loaded", tone: "warning" });

    }

  }, [__mode]);

  __reload_ref.current = load_settings;

  if (__sender_ref.current === null) {

    __sender_ref.current = create_patch_sender<universal_app_state>(
      (patch) => invoke_backend("update_settings", { patch }),
      {

        on_error: (error, revision) => {

          if (revision !== __revision_ref.current || __slider_timer_ref.current !== null) return;
          __dirty_ref.current = false;
          const __save_notice = { description: error_text(error), title: "Combat settings were not saved", tone: "warning" as const };

          void __reload_ref.current().finally(() => set_notice(__save_notice));

        },
        on_success: (state, revision) => {

          if (revision !== __revision_ref.current || __slider_timer_ref.current !== null) return;
          const __next           = normalized_settings(state.settings.universal);

          __dirty_ref.current    = false;
          __settings_ref.current = __next;
          set_settings(__next);
          set_notice(null);

        },

      },
    );

  }

  useEffect(() => {

    void load_settings();
    if (__mode === "template") return;

    let __active = true;
    let __poll: number | null = null;
    const __unlisten: UnlistenFn[] = [];

    async function load_runtime() {

      try {

        const __state = await invoke_backend<universal_state>("get_universal_state");

        if (__active) set_runtime({ ...__runtime_default, ...__state });

      } catch (error) {

        if (__active) set_notice({ description: error_text(error), title: "Universal runtime is unavailable", tone: "warning" });

      }

    }

    if (__mode === "native") {

      void listen<universal_app_state>("app://state", (event) => {

        if (!__active || __dirty_ref.current) return;
        const __next           = normalized_settings(event.payload.settings.universal);

        __settings_ref.current = __next;
        set_settings(__next);

      }).then((unlisten) => __unlisten.push(unlisten));
      void listen<universal_state>("app://universal-state", (event) => {

        if (__active) set_runtime({ ...__runtime_default, ...event.payload });

      }).then((unlisten) => __unlisten.push(unlisten));

    } else {

      __poll = window.setInterval(() => {

        void load_settings();
        void load_runtime();

      }, 750);

    }

    void load_runtime();

    return () => {

      __active = false;
      if (__poll !== null) window.clearInterval(__poll);
      for (const unlisten of __unlisten) unlisten();

    };

  }, [__mode, load_settings]);

  useEffect(() => () => {

    if (__slider_timer_ref.current !== null) window.clearTimeout(__slider_timer_ref.current);

  }, []);

  function save_combat(values: universal_patch, delayed = false) {

    const __revision = ++__revision_ref.current;
    const __combat   = merge_patch(__settings_ref.current.combat_v2 as unknown as universal_patch, values) as unknown as universal_combat_v2_settings;
    const __next     = { ...__settings_ref.current, combat_v2: __combat };
    const __patch    = { universal: { combat_v2: values } };

    __settings_ref.current = __next;
    set_settings(__next);

    if (__mode === "template") return;
    __dirty_ref.current = true;

    if (!delayed) {

      if (__slider_timer_ref.current !== null) {

        window.clearTimeout(__slider_timer_ref.current);
        __slider_timer_ref.current = null;
        const __combined           = merge_patch(__slider_patch_ref.current, __patch);

        __slider_patch_ref.current = {};
        __sender_ref.current?.enqueue(__combined, __revision);
        return;

      }
      __sender_ref.current?.enqueue(__patch, __revision);
      return;

    }

    __slider_patch_ref.current = merge_patch(__slider_patch_ref.current, __patch);
    if (__slider_timer_ref.current !== null) window.clearTimeout(__slider_timer_ref.current);
    __slider_timer_ref.current = window.setTimeout(() => {

      __sender_ref.current?.enqueue(__slider_patch_ref.current, __revision_ref.current);
      __slider_patch_ref.current = {};
      __slider_timer_ref.current = null;

    }, 120);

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

  function apply_preset(preset: "camera_snap" | "legit_mouse" | "projectile" | "smooth_camera") {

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

  const __combat             = settings.combat_v2;
  const __aim                = __combat.aimbot;
  const __silent             = __combat.silent;
  const __trigger            = __combat.trigger;
  const __capabilities       = runtime.combat_v2_capabilities;
  const __visibility_ready   = runtime.wallcheck_supported && runtime.visibility_capability === "ready";
  const __visibility_notice  = !__visibility_ready && (__aim.targeting.wallcheck || __silent.targeting.wallcheck || __trigger.targeting.wallcheck);
  const __runtime_notice     = runtime.silent_aim_restore_error === null ? null : { description: runtime.silent_aim_restore_error, title: "Silent Aim restore stopped", tone: "warning" as const };
  const __migration_notice   = __combat.migration_notice === null ? null : {

    description: __combat.migration_notice === "legacy_lead_out_of_range"
      ? "Legacy prediction was outside the safe 250 ms range and was replaced by Auto Velocity. The original value is in the migration backup."
      : "Legacy fall multipliers were replaced by the velocity and acceleration model. The original values remain in the migration backup.",
    title: "Combat settings were migrated",
    tone: "info" as const,

  };
  const __notice             = notice ?? __runtime_notice ?? __migration_notice ?? (__visibility_notice ? { description: `Visibility is ${runtime.visibility_capability}; visible checks fail closed until a complete snapshot is ready.`, title: "Visibility capability is not ready", tone: "info" as const } : null);
  const __camera_disabled    = [__output_labels.camera_smooth, __output_labels.camera_snap];
  const __camera_ready       = __capabilities.camera_read && __capabilities.camera_write;
  const __output_disabled    = [...(__capabilities.relative_mouse ? [] : [__output_labels.mouse_relative]), ...(__camera_ready ? [] : __camera_disabled)];

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows">
      <AnimatePresence>
        {__notice && <__Notice description={__notice.description} key={__notice.title} on_close={() => set_notice(null)} title={__notice.title} tone={__notice.tone} />}
      </AnimatePresence>

      <__SettingsGroup label="Combat V2">
        <__Card>
          <__SettingRow description="Shadow evaluates and records decisions without sending input" label="Runtime"><__Select label="Combat runtime mode" on_change={(value) => save_combat({ runtime_mode: option_value(__runtime_labels, value, "shadow") })} options={Object.values(__runtime_labels)} value={__runtime_labels[__combat.runtime_mode]} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      {page === "universal_aimbot" && <__SettingsGroup label="Aimbot Presets">
        <__Card>
          <__SettingRow description="Each preset is one atomic patch; every resulting value remains editable" label="Profiles"><div className="flex max-w-[420px] flex-wrap justify-end gap-1.5"><__Button label="Legit Mouse" on_click={() => apply_preset("legit_mouse")} /><__Button disabled={!__camera_ready} label="Smooth Camera" on_click={() => apply_preset("smooth_camera")} /><__Button disabled={!__camera_ready} label="Camera Snap" on_click={() => apply_preset("camera_snap")} /><__Button disabled={!__aim.targeting.prediction.projectile.available} label="Projectile Profile" on_click={() => apply_preset("projectile")} /></div></__SettingRow>
        </__Card>
      </__SettingsGroup>}

      {page === "universal_aimbot" && <>
        <__SettingsGroup label="Aimbot">
          <__Card>
            <__SettingRow description="Track the selected target while the activation binding is active" label="Enabled"><__Toggle checked={__aim.binding.enabled} label="Aimbot enabled" on_change={(enabled) => save_aimbot({ binding: { enabled } })} /></__SettingRow>
            <__SettingRow description="Keyboard or mouse activation binding" label="Keybind"><__Keybind label="Aimbot keybind" on_change={(keybind) => save_aimbot({ binding: { keybind } })} value={__aim.binding.keybind} /></__SettingRow>
            <__BindingRows binding={__aim.binding} label="Aimbot" on_change={(binding) => save_aimbot({ binding })} />
            <__SettingRow description="All options map directly to a dispatcher backend" label="Output"><__Select disabled_options={__output_disabled} label="Aimbot output" on_change={(value) => save_aimbot({ output: { mode: option_value(__output_labels, value, "mouse_relative") } })} option_reasons={{ [__output_labels.mouse_relative]: "Relative mouse capability is unavailable", [__output_labels.camera_smooth]: "Camera write capability is unavailable", [__output_labels.camera_snap]: "Camera write capability is unavailable" }} options={Object.values(__output_labels)} value={__output_labels[__aim.output.mode]} /></__SettingRow>
            <__SettingRow description="Relative mouse calibration scale" label="Sensitivity"><__Slider label="Aimbot sensitivity" max={5} min={0.1} on_change={(sensitivity) => save_aimbot({ output: { sensitivity } }, true)} step={0.1} suffix="×" value={__aim.output.sensitivity} /></__SettingRow>
            <__TargetingRows capabilities={__capabilities} label="Aimbot" on_change={(targeting, delayed) => save_aimbot({ targeting }, delayed)} settings={__aim.targeting} />
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Aimbot Prediction">
          <__Card><__PredictionRows capabilities={__capabilities} label="Aimbot" motion={__aim.targeting.motion} on_change={(targeting, delayed) => save_aimbot({ targeting }, delayed)} settings={__aim.targeting.prediction} wallcheck={__aim.targeting.wallcheck} /></__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Aimbot Smoothing">
          <__Card>
            <__SettingRow description="Frame-rate independent controller contract" label="Method"><__Select label="Aimbot smoothing method" on_change={(value) => save_aimbot({ output: { smoothing: { method: option_value(__smoothing_labels, value, "exponential") } } })} options={Object.values(__smoothing_labels)} value={__smoothing_labels[__aim.output.smoothing.method]} /></__SettingRow>
            {__aim.output.smoothing.method !== "snap" && <>
              <__SettingRow description="Horizontal response time" label="Response X"><__Slider label="Aimbot response X" max={1000} min={1} on_change={(response_x_ms) => save_aimbot({ output: { smoothing: { response_x_ms } } }, true)} suffix=" ms" value={__aim.output.smoothing.response_x_ms} /></__SettingRow>
              <__SettingRow description="Vertical response time" label="Response Y"><__Slider label="Aimbot response Y" max={1000} min={1} on_change={(response_y_ms) => save_aimbot({ output: { smoothing: { response_y_ms } } }, true)} suffix=" ms" value={__aim.output.smoothing.response_y_ms} /></__SettingRow>
              <__SettingRow description="Maximum angular controller speed" label="Max Rate"><__Slider label="Aimbot max angular rate" max={5000} min={1} on_change={(max_angular_rate_degrees_per_second) => save_aimbot({ output: { smoothing: { max_angular_rate_degrees_per_second } } }, true)} suffix="°/s" value={__aim.output.smoothing.max_angular_rate_degrees_per_second} /></__SettingRow>
              <__SettingRow description="Maximum change in angular controller speed" label="Max Acceleration"><__Slider label="Aimbot max angular acceleration" max={1000000} min={1} on_change={(max_angular_acceleration_degrees_per_second_squared) => save_aimbot({ output: { smoothing: { max_angular_acceleration_degrees_per_second_squared } } }, true)} suffix="°/s²" value={__aim.output.smoothing.max_angular_acceleration_degrees_per_second_squared} /></__SettingRow>
            </>}
            <__SettingRow description="Visual-only post-controller offset; selection and FOV are unchanged" label="Shake"><__Toggle checked={__aim.output.shake_enabled} label="Aimbot shake" on_change={(shake_enabled) => save_aimbot({ output: { shake_enabled } })} /></__SettingRow>
            {__aim.output.shake_enabled && <>
              <__SettingRow description="Oscillation speed of the visual offset" label="Shake Speed"><__Slider label="Aimbot shake speed" max={50} on_change={(shake_speed) => save_aimbot({ output: { shake_speed } }, true)} suffix=" Hz" value={__aim.output.shake_speed} /></__SettingRow>
              <__SettingRow description="Horizontal post-controller offset" label="Shake X"><__Slider label="Aimbot shake X" max={100} on_change={(shake_x) => save_aimbot({ output: { shake_x } }, true)} value={__aim.output.shake_x} /></__SettingRow>
              <__SettingRow description="Vertical post-controller offset" label="Shake Y"><__Slider label="Aimbot shake Y" max={100} on_change={(shake_y) => save_aimbot({ output: { shake_y } }, true)} value={__aim.output.shake_y} /></__SettingRow>
            </>}
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Aimbot FOV">
          <__Card><__FovRows label="Aimbot" on_change={(fov, delayed) => save_aimbot({ targeting: { fov } }, delayed)} settings={__aim.targeting.fov} /></__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Advanced Aimbot">
          <__Card>
            <__Disclosure description="Composite weights, lock timing, filters, and airborne override" label="Targeting Details"><__AdvancedTargetingRows capabilities={__capabilities} label="Aimbot" on_change={(targeting, delayed) => save_aimbot({ targeting }, delayed)} settings={__aim.targeting} /></__Disclosure>
          </__Card>
        </__SettingsGroup>
      </>}

      {page === "universal_silent_aim" && <>
        <__SettingsGroup label="Silent Aim">
          <__Card>
            <__SettingRow description="Redirect one eligible physical click without rotating the camera" label="Enabled"><__Toggle checked={__silent.binding.enabled} label="Silent Aim enabled" on_change={(enabled) => save_silent({ binding: { enabled } })} /></__SettingRow>
            <__SettingRow description="Keyboard or mouse activation binding" label="Keybind"><__Keybind label="Silent Aim keybind" on_change={(keybind) => save_silent({ binding: { keybind } })} value={__silent.binding.keybind} /></__SettingRow>
            <__BindingRows binding={__silent.binding} label="Silent Aim" on_change={(binding) => save_silent({ binding })} />
            <__SettingRow description={__capabilities.primitive_read && __capabilities.primitive_write ? "Transient primitive redirect with mandatory restore readback" : "Primitive read/write capability is unavailable"} label="Method"><__Select disabled={!__capabilities.primitive_read || !__capabilities.primitive_write} label="Silent Aim method" options={["Primitive Click Redirect"]} value="Primitive Click Redirect" /></__SettingRow>
            <__TargetingRows capabilities={__capabilities} label="Silent Aim" on_change={(targeting, delayed) => save_silent({ targeting }, delayed)} settings={__silent.targeting} />
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Silent Aim Prediction">
          <__Card><__PredictionRows capabilities={__capabilities} label="Silent Aim" motion={__silent.targeting.motion} on_change={(targeting, delayed) => save_silent({ targeting }, delayed)} settings={__silent.targeting.prediction} wallcheck={__silent.targeting.wallcheck} /></__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Silent Aim FOV">
          <__Card><__FovRows label="Silent Aim" on_change={(fov, delayed) => save_silent({ targeting: { fov } }, delayed)} settings={__silent.targeting.fov} /></__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Advanced Silent Aim">
          <__Card>
            <__Disclosure description="Composite weights, lock timing, filters, and airborne override" label="Targeting Details"><__AdvancedTargetingRows capabilities={__capabilities} label="Silent Aim" on_change={(targeting, delayed) => save_silent({ targeting }, delayed)} settings={__silent.targeting} /></__Disclosure>
            <__SettingRow description="Auto uses twice the measured control interval, capped to 4–16 ms" label="Hold Mode"><__Select label="Silent Aim hold mode" on_change={(value) => save_silent({ hold_mode: option_value(__hold_labels, value, "auto") })} options={Object.values(__hold_labels)} value={__hold_labels[__silent.hold_mode]} /></__SettingRow>
            {__silent.hold_mode === "manual" && <__SettingRow description="Manual redirect hold before mandatory restore" label="Redirect Hold"><__Slider label="Silent Aim redirect hold" max={50} on_change={(redirect_hold_ms) => save_silent({ redirect_hold_ms }, true)} suffix=" ms" value={__silent.redirect_hold_ms} /></__SettingRow>}
          </__Card>
        </__SettingsGroup>
      </>}

      {page === "universal_trigger_bot" && <>
        <__SettingsGroup label="Trigger Bot">
          <__Card>
            <__SettingRow description="Fire when the crosshair enters the predicted hit shape" label="Enabled"><__Toggle checked={__trigger.binding.enabled} label="Trigger Bot enabled" on_change={(enabled) => save_trigger({ binding: { enabled } })} /></__SettingRow>
            <__SettingRow description="Keyboard or mouse activation binding" label="Keybind"><__Keybind label="Trigger Bot keybind" on_change={(keybind) => save_trigger({ binding: { keybind } })} value={__trigger.binding.keybind} /></__SettingRow>
            <__BindingRows binding={__trigger.binding} label="Trigger Bot" on_change={(binding) => save_trigger({ binding })} />
            <__SettingRow description="Projected shape used by the trigger state machine" label="Hit Test"><__Select label="Trigger Bot hit test" on_change={(value) => save_trigger({ hit_test: option_value(__hit_test_labels, value, "selected_part") })} options={Object.values(__hit_test_labels)} value={__hit_test_labels[__trigger.hit_test]} /></__SettingRow>
            <__SettingRow description="Precise mode rejects incomplete part transforms" label="Precision"><__Select disabled_options={__capabilities.precise_parts ? [] : [__precision_labels.precise_only]} label="Trigger Bot precision" on_change={(value) => save_trigger({ precision: option_value(__precision_labels, value, "allow_approximate") })} option_reasons={{ [__precision_labels.precise_only]: "Precise part transforms are unavailable" }} options={Object.values(__precision_labels)} value={__precision_labels[__trigger.precision]} /></__SettingRow>
            <__TargetingRows capabilities={__capabilities} label="Trigger Bot" on_change={(targeting, delayed) => save_trigger({ targeting }, delayed)} settings={__trigger.targeting} />
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Trigger Timing">
          <__Card>
            <__SettingRow description="Use one delay or a deterministic random range per acquisition" label="Delay Mode"><__Select label="Trigger Bot delay mode" on_change={(value) => save_trigger({ delay_mode: option_value(__delay_labels, value, "fixed") })} options={Object.values(__delay_labels)} value={__delay_labels[__trigger.delay_mode]} /></__SettingRow>
            <__SettingRow description={__trigger.delay_mode === "fixed" ? "Fixed dwell before firing" : "Minimum deterministic dwell"} label={__trigger.delay_mode === "fixed" ? "Delay" : "Minimum Delay"}><__Slider label="Trigger Bot minimum delay" max={5000} on_change={(delay_min_ms) => save_trigger({ delay_min_ms, ...(__trigger.delay_mode === "fixed" ? { delay_max_ms: delay_min_ms } : {}) }, true)} suffix=" ms" value={__trigger.delay_min_ms} /></__SettingRow>
            {__trigger.delay_mode === "random_range" && <__SettingRow description="Maximum deterministic dwell" label="Maximum Delay"><__Slider label="Trigger Bot maximum delay" max={5000} min={__trigger.delay_min_ms} on_change={(delay_max_ms) => save_trigger({ delay_max_ms }, true)} suffix=" ms" value={__trigger.delay_max_ms} /></__SettingRow>}
            <__SettingRow description="Mouse-down hold before release" label="Release"><__Slider label="Trigger Bot release" max={250} on_change={(release_ms) => save_trigger({ release_ms }, true)} suffix=" ms" value={__trigger.release_ms} /></__SettingRow>
            <__SettingRow description="Cooldown after a completed fire" label="Cooldown"><__Slider label="Trigger Bot cooldown" max={5000} on_change={(cooldown_ms) => save_trigger({ cooldown_ms }, true)} suffix=" ms" value={__trigger.cooldown_ms} /></__SettingRow>
            <__SettingRow description="Intentional deterministic skip, not simulated accuracy" label="Fire Chance"><__Slider label="Trigger Bot fire chance" on_change={(fire_chance) => save_trigger({ fire_chance }, true)} value={__trigger.fire_chance} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Trigger Shape">
          <__Card>
            <__SettingRow description="Scale part half-extents before projection" label="World Scale"><__Slider label="Trigger Bot world scale" max={5} min={0.1} on_change={(world_scale) => save_trigger({ world_scale }, true)} step={0.1} suffix="×" value={__trigger.world_scale} /></__SettingRow>
            <__SettingRow description="Add client-pixel padding after projection" label="Screen Padding"><__Slider label="Trigger Bot screen padding" max={500} on_change={(screen_padding_px) => save_trigger({ screen_padding_px }, true)} suffix=" px" value={__trigger.screen_padding_px} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Advanced Trigger Bot">
          <__Card><__Disclosure description="Composite weights, lock timing, filters, and airborne override" label="Targeting Details"><__AdvancedTargetingRows capabilities={__capabilities} label="Trigger Bot" on_change={(targeting, delayed) => save_trigger({ targeting }, delayed)} settings={__trigger.targeting} /></__Disclosure></__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Trigger Prediction">
          <__Card><__PredictionRows capabilities={__capabilities} label="Trigger Bot" motion={__trigger.targeting.motion} on_change={(targeting, delayed) => save_trigger({ targeting }, delayed)} settings={__trigger.targeting.prediction} wallcheck={__trigger.targeting.wallcheck} /></__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Trigger FOV">
          <__Card><__FovRows label="Trigger Bot" on_change={(fov, delayed) => save_trigger({ targeting: { fov } }, delayed)} settings={__trigger.targeting.fov} /></__Card>
        </__SettingsGroup>
      </>}
    </div>

  );

}
