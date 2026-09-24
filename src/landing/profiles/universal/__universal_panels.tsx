import { motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";

import { __ColorPicker } from "../../../components/controls/__color_picker";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __Select, type select_option } from "../../../components/controls/__select";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import { get_runtime_performance, listen_fastflags_state, listen_player_mods_state, listen_runtime_performance, listen_universal_state } from "../../../lib/__api";
import type {
  bound_feature_settings,
  fastflag_state_dto,
  player_mods_state_dto,
  runtime_perf_dto,
  settings_patch,
  universal_aimbot_settings,
  universal_esp_settings,
  universal_fastflag_settings,
  universal_modifier_settings,
  universal_player_mods_settings,
  universal_silent_aim_settings,
  universal_state_dto,
  universal_triggerbot_settings,
} from "../../../lib/__types";

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

const __bones: readonly select_option[] = [

  { label: "Head", value: 0 },
  { label: "Humanoid Root Part", value: 1 },
  { label: "Upper Torso", value: 2 },
  { label: "Lower Torso", value: 3 },
  { label: "Left Upper Arm", value: 4 },
  { label: "Left Lower Arm", value: 5 },
  { label: "Left Hand", value: 6 },
  { label: "Right Upper Arm", value: 7 },
  { label: "Right Lower Arm", value: 8 },
  { label: "Right Hand", value: 9 },
  { label: "Left Upper Leg", value: 10 },
  { label: "Left Lower Leg", value: 11 },
  { label: "Left Foot", value: 12 },
  { label: "Right Upper Leg", value: 13 },
  { label: "Right Lower Leg", value: 14 },
  { label: "Right Foot", value: 15 },
  { label: "Random", value: 16 },
  { label: "Closest Part", value: 17 },

] as const;

const __bone_names: readonly universal_aimbot_settings["target_bone"][] = [

  "head",
  "humanoid_root_part",
  "upper_torso",
  "lower_torso",
  "left_upper_arm",
  "left_lower_arm",
  "left_hand",
  "right_upper_arm",
  "right_lower_arm",
  "right_hand",
  "left_upper_leg",
  "left_lower_leg",
  "left_foot",
  "right_upper_leg",
  "right_lower_leg",
  "right_foot",
  "random",
  "closest_part",

] as const;

const __output_modes: readonly select_option[] = [

  { label: "Mouse", value: 0 },
  { label: "Camera Smooth", value: 1 },
  { label: "Camera Snap", value: 2 },

] as const;

const __output_mode_names: readonly universal_aimbot_settings["output_mode"][] = ["mouse", "camera_smooth", "camera_snap"] as const;

const __aim_logics: readonly select_option[] = [

  { label: "Closest Player", value: 0 },
  { label: "Closest to FOV", value: 1 },

] as const;

const __aim_logic_names: readonly universal_aimbot_settings["aim_logic"][] = ["closest_player", "closest_to_fov"] as const;

const __prediction_types: readonly select_option[] = [

  { label: "Linear", value: 0 },
  { label: "Exponential", value: 1 },

] as const;

const __prediction_type_names: readonly universal_aimbot_settings["prediction_type"][] = ["linear", "exponential"] as const;

const __prediction_math_modes: readonly select_option[] = [

  { label: "Multiply", value: 0 },
  { label: "Divide", value: 1 },

] as const;

const __prediction_math_mode_names: readonly universal_aimbot_settings["prediction_math_mode"][] = ["multiply", "divide"] as const;

const __origins: readonly select_option[] = [

  { label: "Top", value: 0 },
  { label: "Center", value: 1 },
  { label: "Bottom", value: 2 },
  { label: "Mouse", value: 3 },
  { label: "Custom", value: 4 },

] as const;

const __origin_names: readonly universal_esp_settings["tracer_origin"][] = ["top", "center", "bottom", "mouse", "custom"] as const;

const __positions: readonly select_option[] = [

  { label: "Top", value: 0 },
  { label: "Bottom", value: 1 },
  { label: "Left", value: 2 },
  { label: "Right", value: 3 },

] as const;

const __position_names: readonly universal_esp_settings["name_position"][] = ["top", "bottom", "left", "right"] as const;

const __box_types: readonly select_option[] = [

  { label: "Full", value: 0 },
  { label: "Corner", value: 1 },

] as const;

const __esp_styles: readonly select_option[] = [

  { label: "Standard", value: 0 },
  { label: "External 2", value: 1 },

] as const;

const __wall_actions: readonly select_option[] = [

  { label: "Hide", value: 0 },
  { label: "Not-visible Color", value: 1 },

] as const;

function bone_value(value: universal_aimbot_settings["target_bone"]) {

  return Math.max(0, __bone_names.indexOf(value));

}

function bone_name(value: number): universal_aimbot_settings["target_bone"] {

  return __bone_names[value] ?? "head";

}

function output_mode_name(value: number): universal_aimbot_settings["output_mode"] {

  return __output_mode_names[value] ?? "mouse";

}

function output_mode_value(value: universal_aimbot_settings["output_mode"]) {

  return Math.max(0, __output_mode_names.indexOf(value));

}

function aim_logic_name(value: number): universal_aimbot_settings["aim_logic"] {

  return __aim_logic_names[value] ?? "closest_to_fov";

}

function aim_logic_value(value: universal_aimbot_settings["aim_logic"]) {

  return Math.max(0, __aim_logic_names.indexOf(value));

}

function prediction_type_name(value: number): universal_aimbot_settings["prediction_type"] {

  return __prediction_type_names[value] ?? "linear";

}

function prediction_type_value(value: universal_aimbot_settings["prediction_type"]) {

  return Math.max(0, __prediction_type_names.indexOf(value));

}

function prediction_math_mode_name(value: number): universal_aimbot_settings["prediction_math_mode"] {

  return __prediction_math_mode_names[value] ?? "multiply";

}

function prediction_math_mode_value(value: universal_aimbot_settings["prediction_math_mode"]) {

  return Math.max(0, __prediction_math_mode_names.indexOf(value));

}

function position_name(value: number): universal_esp_settings["name_position"] {

  return __position_names[value] ?? "top";

}

function position_value(value: universal_esp_settings["name_position"]) {

  return Math.max(0, __position_names.indexOf(value));

}

function origin_name(value: number): universal_esp_settings["tracer_origin"] {

  return __origin_names[value] ?? "bottom";

}

function origin_value(value: universal_esp_settings["tracer_origin"]) {

  return Math.max(0, __origin_names.indexOf(value));

}

function use_universal_state() {

  const [runtime, set_runtime] = useState<universal_state_dto | null>(null);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;
    void listen_universal_state((state) => {

      if (active) set_runtime(state);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });
    return () => {

      active = false;
      stop?.();

    };

  }, []);

  return runtime;

}

function use_runtime_performance() {

  const [performance, set_performance] = useState<runtime_perf_dto | null>(null);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;
    void get_runtime_performance().then((value) => {

      if (active) set_performance(value);

    }).catch(() => undefined);
    void listen_runtime_performance((value) => {

      if (active) set_performance(value);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });
    return () => {

      active = false;
      stop?.();

    };

  }, []);

  return performance;

}

interface __canvas_props {
  badge?: string;
  children: ReactNode;
  heading: string;
}

function __UniversalCanvas({ badge, children, heading }: __canvas_props) {

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <div className="flex items-end justify-between gap-4">
            <h1 className={__styles.__heading}>{heading}</h1>
            {badge ? <span className="rounded-full border border-white/[0.07] bg-white/[0.035] px-2.5 py-1 text-[10px] font-semibold text-[#999b9e]">{badge}</span> : null}
          </div>
          {children}
        </motion.div>
      </div>
    </div>

  );

}

interface __aimbot_props {
  patch: (patch: settings_patch) => void;
  settings: universal_aimbot_settings;
}

/**begin __universal_aimbot_panel */
export function __UniversalAimbotPanel({ patch, settings }: __aimbot_props) {

  const runtime = use_universal_state();
  const performance = use_runtime_performance();

  return (

    <__UniversalCanvas badge={runtime?.aimbot_status || "idle"} heading="Universal Aimbot">
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Activation</h2>
        <div className={__styles.__group}>
          <__FeatureControl checked={settings.enabled} description="Move the native mouse toward the closest allowed crosshair target." keybind={settings.keybind} label="Aimbot" mode={settings.mode} notify={settings.notify} on_change={(enabled) => patch({ universal: { aimbot: { enabled } } })} on_keybind_change={(keybind) => patch({ universal: { aimbot: { keybind } } })} on_mode_change={(mode) => patch({ universal: { aimbot: { mode } } })} on_notify_change={(notify) => patch({ universal: { aimbot: { notify } } })} />
          <__Toggle checked={settings.sticky_aim} label="Sticky Aim" note="Keep the selected target while it remains valid." on_change={(sticky_aim) => patch({ universal: { aimbot: { sticky_aim } } })} />
          <__Toggle checked={settings.dont_reacquire} label="Do Not Reacquire" note="After a sticky target is lost, wait for activation release." on_change={(dont_reacquire) => patch({ universal: { aimbot: { dont_reacquire } } })} />
          <__Toggle checked={settings.team_check} label="Team Check" on_change={(team_check) => patch({ universal: { aimbot: { team_check } } })} />
          <__Toggle checked={settings.wallcheck} label="Wallcheck" note="Fails closed when generic visibility data is unavailable." on_change={(wallcheck) => patch({ universal: { aimbot: { wallcheck } } })} />
          <__Toggle checked={settings.health_check} label="Health Check" on_change={(health_check) => patch({ universal: { aimbot: { health_check } } })} />
          <__Toggle checked={settings.render_bots} label="Target Bots" on_change={(render_bots) => patch({ universal: { aimbot: { render_bots } } })} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Targeting</h2>
        <div className={__styles.__group}>
          <__Select label="Output Mode" on_change={(value) => patch({ universal: { aimbot: { output_mode: output_mode_name(value) } } })} options={__output_modes} value={output_mode_value(settings.output_mode)} />
          <__Select label="Aim Logic" on_change={(value) => patch({ universal: { aimbot: { aim_logic: aim_logic_name(value) } } })} options={__aim_logics} value={aim_logic_value(settings.aim_logic)} />
          <__Select label="Target Bone" on_change={(value) => patch({ universal: { aimbot: { target_bone: bone_name(value) } } })} options={__bones} value={bone_value(settings.target_bone)} />
          <__Toggle checked={settings.airpart_enabled} label="Air Target Part" note="Use the separate air bone when vertical target velocity indicates airtime." on_change={(airpart_enabled) => patch({ universal: { aimbot: { airpart_enabled } } })} />
          <__Select label="Air Target Bone" on_change={(value) => patch({ universal: { aimbot: { air_target_bone: bone_name(value) } } })} options={__bones} value={bone_value(settings.air_target_bone)} />
          <__Toggle checked={settings.resolver} label="Velocity Resolver" on_change={(resolver) => patch({ universal: { aimbot: { resolver } } })} />
          <__Slider label="Field of View" max={1000} min={1} on_change={(fov) => patch({ universal: { aimbot: { fov } } })} suffix=" px" value={settings.fov} />
          <__Slider label="Range" max={10000} min={1} on_change={(range) => patch({ universal: { aimbot: { range } } })} suffix=" studs" value={settings.range} />
          <__Toggle checked={settings.smoothing_enabled} label="Smoothing" on_change={(smoothing_enabled) => patch({ universal: { aimbot: { smoothing_enabled } } })} />
          <__Slider label="Horizontal Smoothness" max={0.99} min={0} on_change={(smoothness) => patch({ universal: { aimbot: { smoothness } } })} step={0.01} value={settings.smoothness} />
          <__Slider label="Vertical Smoothness" max={0.99} min={0} on_change={(smoothness_y) => patch({ universal: { aimbot: { smoothness_y } } })} step={0.01} value={settings.smoothness_y} />
          <__Slider label="Sensitivity" max={5} min={0.1} on_change={(sensitivity) => patch({ universal: { aimbot: { sensitivity } } })} step={0.1} value={settings.sensitivity} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Prediction</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          <__FeatureControl checked={settings.prediction_enabled} description="Apply the recovered axis-split velocity prediction before projection." keybind={settings.prediction_keybind} label="Prediction" mode={settings.prediction_mode} notify={settings.prediction_notify} on_change={(prediction_enabled) => patch({ universal: { aimbot: { prediction_enabled } } })} on_keybind_change={(prediction_keybind) => patch({ universal: { aimbot: { prediction_keybind } } })} on_mode_change={(prediction_mode) => patch({ universal: { aimbot: { prediction_mode } } })} on_notify_change={(prediction_notify) => patch({ universal: { aimbot: { prediction_notify } } })} />
          <__Select label="Prediction Type" on_change={(value) => patch({ universal: { aimbot: { prediction_type: prediction_type_name(value) } } })} options={__prediction_types} value={prediction_type_value(settings.prediction_type)} />
          <__Select label="Prediction Math" on_change={(value) => patch({ universal: { aimbot: { prediction_math_mode: prediction_math_mode_name(value) } } })} options={__prediction_math_modes} value={prediction_math_mode_value(settings.prediction_math_mode)} />
          <__Slider label="Horizontal Prediction" max={100} min={0} on_change={(prediction_time_x) => patch({ universal: { aimbot: { prediction_time_x } } })} step={0.1} suffix="%" value={settings.prediction_time_x} />
          <__Slider label="Vertical Prediction" max={100} min={0} on_change={(prediction_time_y) => patch({ universal: { aimbot: { prediction_time_y } } })} step={0.1} suffix="%" value={settings.prediction_time_y} />
          <__Toggle checked={settings.prediction_only_fov} label="Prediction Only in FOV" on_change={(prediction_only_fov) => patch({ universal: { aimbot: { prediction_only_fov } } })} />
          <__Toggle accessory={<__ColorPicker compact label="Prediction point color" on_change={(prediction_point_color) => patch({ universal: { aimbot: { prediction_point_color } } })} value={settings.prediction_point_color} />} checked={settings.prediction_point} label="Prediction Point" on_change={(prediction_point) => patch({ universal: { aimbot: { prediction_point } } })} />
          <__Toggle checked={settings.dampen_fall} label="Dampen Fall" on_change={(dampen_fall) => patch({ universal: { aimbot: { dampen_fall } } })} />
          <__Slider label="Fall Dampening" max={100} min={0.01} on_change={(dampen_fall_multiplier) => patch({ universal: { aimbot: { dampen_fall_multiplier } } })} step={0.01} value={settings.dampen_fall_multiplier} />
          <__Toggle checked={settings.fall_multiplier_enabled} label="Fall Multiplier" on_change={(fall_multiplier_enabled) => patch({ universal: { aimbot: { fall_multiplier_enabled } } })} />
          <__Slider label="Fall Multiplier Value" max={100} min={0} on_change={(fall_multiplier_value) => patch({ universal: { aimbot: { fall_multiplier_value } } })} step={0.1} value={settings.fall_multiplier_value} />
          <__Toggle checked={settings.invert_fall} label="Invert Fall" on_change={(invert_fall) => patch({ universal: { aimbot: { invert_fall } } })} />
          <__Slider label="Inverted Fall Multiplier" max={100} min={0} on_change={(invert_fall_multiplier) => patch({ universal: { aimbot: { invert_fall_multiplier } } })} step={0.1} value={settings.invert_fall_multiplier} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Display and Shake</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          <__Toggle accessory={<__ColorPicker compact label="FOV color" on_change={(fov_color) => patch({ universal: { aimbot: { fov_color } } })} value={settings.fov_color} />} checked={settings.show_fov_circle} label="FOV Circle" on_change={(show_fov_circle) => patch({ universal: { aimbot: { show_fov_circle } } })} />
          <__Toggle accessory={<__ColorPicker compact label="FOV glow color" on_change={(fov_glow_color) => patch({ universal: { aimbot: { fov_glow_color } } })} value={settings.fov_glow_color} />} checked={settings.fov_glow} label="FOV Glow" on_change={(fov_glow) => patch({ universal: { aimbot: { fov_glow } } })} />
          <__Slider label="FOV Glow Thickness" max={12} min={0} on_change={(fov_glow_thickness) => patch({ universal: { aimbot: { fov_glow_thickness } } })} step={0.1} value={settings.fov_glow_thickness} />
          <__FeatureControl checked={settings.shake_enabled} description="Blend a bounded deterministic shake wave into active Aimbot movement." keybind={settings.shake_keybind} label="Aim Shake" mode={settings.shake_mode} notify={settings.shake_notify} on_change={(shake_enabled) => patch({ universal: { aimbot: { shake_enabled } } })} on_keybind_change={(shake_keybind) => patch({ universal: { aimbot: { shake_keybind } } })} on_mode_change={(shake_mode) => patch({ universal: { aimbot: { shake_mode } } })} on_notify_change={(shake_notify) => patch({ universal: { aimbot: { shake_notify } } })} />
          <__Slider label="Shake Speed" max={50} min={0} on_change={(shake_speed) => patch({ universal: { aimbot: { shake_speed } } })} step={0.1} value={settings.shake_speed} />
          <__Slider label="Shake Smoothness" max={100} min={0} on_change={(shake_smoothness) => patch({ universal: { aimbot: { shake_smoothness } } })} step={0.1} suffix="%" value={settings.shake_smoothness} />
          <__Slider label="Horizontal Shake" max={100} min={0} on_change={(shake_x) => patch({ universal: { aimbot: { shake_x } } })} step={0.1} suffix=" px" value={settings.shake_x} />
          <__Slider label="Vertical Shake" max={100} min={0} on_change={(shake_y) => patch({ universal: { aimbot: { shake_y } } })} step={0.1} suffix=" px" value={settings.shake_y} />
        </div>
      </section>

      {runtime?.aimbot_target ? <p className="mt-4 text-[11px] text-[#8e9094]">Target: <span className="text-[#d8d9da]">{runtime.aimbot_target}</span>{runtime.aimbot_screen_distance === null ? null : ` · ${runtime.aimbot_screen_distance.toFixed(1)} px`}</p> : null}
      {performance ? <p className="mt-2 text-[10px] tabular-nums text-[#777a7e]">Realtime · control p99 {(performance.control.p99_us / 1000).toFixed(2)} ms · viewport {performance.viewport_age_ms ?? 0} ms · {performance.viewport_anchor_mode}</p> : null}
      {runtime?.aimbot_input_result ? <p className="mt-2 rounded-[12px] border border-white/[0.06] bg-white/[0.025] px-3 py-2 text-[10px] text-[#96989c]">{runtime.aimbot_input_result}</p> : null}
    </__UniversalCanvas>

  );

}

interface __silent_aim_props {
  patch: (patch: settings_patch) => void;
  settings: universal_silent_aim_settings;
}

/**begin __universal_silent_aim_panel */
export function __UniversalSilentAimPanel({ patch, settings }: __silent_aim_props) {

  const runtime = use_universal_state();

  return (

    <__UniversalCanvas badge={runtime?.silent_aim_status || "idle"} heading="Universal Silent Aim">
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Activation</h2>
        <div className={__styles.__group}>
          <__FeatureControl checked={settings.enabled} description="Redirect the physical click transaction to the selected target, then restore the original part state." keybind={settings.keybind} label="Silent Aim" mode={settings.mode} notify={settings.notify} on_change={(enabled) => patch({ universal: { silent_aim: { enabled } } })} on_keybind_change={(keybind) => patch({ universal: { silent_aim: { keybind } } })} on_mode_change={(mode) => patch({ universal: { silent_aim: { mode } } })} on_notify_change={(notify) => patch({ universal: { silent_aim: { notify } } })} />
          <__Toggle checked={settings.sticky_aim} label="Sticky Aim" on_change={(sticky_aim) => patch({ universal: { silent_aim: { sticky_aim } } })} />
          <__Toggle checked={settings.team_check} label="Team Check" on_change={(team_check) => patch({ universal: { silent_aim: { team_check } } })} />
          <__Toggle checked={settings.wallcheck} label="Wallcheck" note="Fails closed when visibility is unavailable or stale." on_change={(wallcheck) => patch({ universal: { silent_aim: { wallcheck } } })} />
          <__Toggle checked={settings.health_check} label="Health Check" on_change={(health_check) => patch({ universal: { silent_aim: { health_check } } })} />
          <__Toggle checked={settings.render_bots} label="Target Bots" on_change={(render_bots) => patch({ universal: { silent_aim: { render_bots } } })} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Targeting</h2>
        <div className={__styles.__group}>
          <__Select label="Target Bone" on_change={(value) => patch({ universal: { silent_aim: { target_bone: bone_name(value) } } })} options={__bones} value={bone_value(settings.target_bone)} />
          <__Slider label="Field of View" max={1000} min={1} on_change={(fov) => patch({ universal: { silent_aim: { fov } } })} suffix=" px" value={settings.fov} />
          <__Slider label="Range" max={10000} min={1} on_change={(range) => patch({ universal: { silent_aim: { range } } })} suffix=" studs" value={settings.range} />
          <__Slider label="Restore Hold" max={50} min={0} on_change={(redirect_hold_ms) => patch({ universal: { silent_aim: { redirect_hold_ms } } })} step={1} suffix=" ms" value={settings.redirect_hold_ms} />
          <__Toggle checked={settings.resolver} label="Velocity Resolver" on_change={(resolver) => patch({ universal: { silent_aim: { resolver } } })} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Prediction and FOV</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          <__Toggle checked={settings.prediction_enabled} label="Prediction" on_change={(prediction_enabled) => patch({ universal: { silent_aim: { prediction_enabled } } })} />
          <__Select label="Prediction Type" on_change={(value) => patch({ universal: { silent_aim: { prediction_type: prediction_type_name(value) } } })} options={__prediction_types} value={prediction_type_value(settings.prediction_type)} />
          <__Select label="Prediction Math" on_change={(value) => patch({ universal: { silent_aim: { prediction_math_mode: prediction_math_mode_name(value) } } })} options={__prediction_math_modes} value={prediction_math_mode_value(settings.prediction_math_mode)} />
          <__Slider label="Horizontal Prediction" max={100} min={0} on_change={(prediction_time_x) => patch({ universal: { silent_aim: { prediction_time_x } } })} step={0.1} suffix="%" value={settings.prediction_time_x} />
          <__Slider label="Vertical Prediction" max={100} min={0} on_change={(prediction_time_y) => patch({ universal: { silent_aim: { prediction_time_y } } })} step={0.1} suffix="%" value={settings.prediction_time_y} />
          <__Toggle accessory={<__ColorPicker compact label="FOV color" on_change={(fov_color) => patch({ universal: { silent_aim: { fov_color } } })} value={settings.fov_color} />} checked={settings.show_fov_circle} label="FOV Circle" on_change={(show_fov_circle) => patch({ universal: { silent_aim: { show_fov_circle } } })} />
          <__Toggle accessory={<__ColorPicker compact label="FOV glow color" on_change={(fov_glow_color) => patch({ universal: { silent_aim: { fov_glow_color } } })} value={settings.fov_glow_color} />} checked={settings.fov_glow} label="FOV Glow" on_change={(fov_glow) => patch({ universal: { silent_aim: { fov_glow } } })} />
        </div>
      </section>

      {runtime?.silent_aim_target ? <p className="mt-4 text-[11px] text-[#8e9094]">Target: <span className="text-[#d8d9da]">{runtime.silent_aim_target}</span> · {runtime.silent_aim_transaction_phase}</p> : null}
      {runtime?.silent_aim_restore_error ? <p className="mt-2 rounded-[12px] border border-[#ff5a63]/20 bg-[#ff5a63]/[0.06] px-3 py-2 text-[10px] text-[#d98a90]">{runtime.silent_aim_restore_error}</p> : null}
    </__UniversalCanvas>

  );

}

interface __triggerbot_props {
  patch: (patch: settings_patch) => void;
  settings: universal_triggerbot_settings;
}

/**begin __universal_triggerbot_panel */
export function __UniversalTriggerbotPanel({ patch, settings }: __triggerbot_props) {

  const runtime = use_universal_state();

  return (

    <__UniversalCanvas badge={runtime?.triggerbot_status || "idle"} heading="Universal Triggerbot">
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Activation</h2>
        <div className={__styles.__group}>
          <__FeatureControl checked={settings.enabled} description="Send one native left click when an allowed target enters the crosshair threshold." keybind={settings.keybind} label="Triggerbot" mode={settings.mode} notify={settings.notify} on_change={(enabled) => patch({ universal: { triggerbot: { enabled } } })} on_keybind_change={(keybind) => patch({ universal: { triggerbot: { keybind } } })} on_mode_change={(mode) => patch({ universal: { triggerbot: { mode } } })} on_notify_change={(notify) => patch({ universal: { triggerbot: { notify } } })} />
          <__Toggle checked={settings.team_check} label="Team Check" on_change={(team_check) => patch({ universal: { triggerbot: { team_check } } })} />
          <__Toggle checked={settings.wallcheck} label="Wallcheck" note="Fails closed when generic visibility data is unavailable." on_change={(wallcheck) => patch({ universal: { triggerbot: { wallcheck } } })} />
          <__Toggle checked={settings.forcefield_check} label="Ignore Forcefields" on_change={(forcefield_check) => patch({ universal: { triggerbot: { forcefield_check } } })} />
          <__Toggle checked={settings.render_bots} label="Target Bots" on_change={(render_bots) => patch({ universal: { triggerbot: { render_bots } } })} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Timing and Target</h2>
        <div className={__styles.__group}>
          <__Select label="Target Bone" on_change={(value) => patch({ universal: { triggerbot: { target_bone: bone_name(value) } } })} options={__bones} value={bone_value(settings.target_bone)} />
          <__Slider label="Delay" max={5000} min={0} on_change={(delay_ms) => patch({ universal: { triggerbot: { delay_ms } } })} suffix=" ms" value={settings.delay_ms} />
          <__Toggle checked={settings.fov_check} label="FOV Check" on_change={(fov_check) => patch({ universal: { triggerbot: { fov_check } } })} />
          <__Slider label="Field of View" max={1000} min={1} on_change={(fov) => patch({ universal: { triggerbot: { fov } } })} suffix=" px" value={settings.fov} />
          <__Slider label="Crosshair Threshold" max={500} min={1} on_change={(threshold) => patch({ universal: { triggerbot: { threshold } } })} step={0.5} suffix=" px" value={settings.threshold} />
          <__Slider label="Hitchance" max={100} min={0} on_change={(hitchance) => patch({ universal: { triggerbot: { hitchance } } })} suffix="%" value={settings.hitchance} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Prediction</h2>
        <div className={__styles.__group}>
          <__FeatureControl checked={settings.prediction_enabled} description="Predict the generic fire target without depending on Aimbot." keybind={settings.prediction_keybind} label="Prediction" mode={settings.prediction_mode} notify={settings.prediction_notify} on_change={(prediction_enabled) => patch({ universal: { triggerbot: { prediction_enabled } } })} on_keybind_change={(prediction_keybind) => patch({ universal: { triggerbot: { prediction_keybind } } })} on_mode_change={(prediction_mode) => patch({ universal: { triggerbot: { prediction_mode } } })} on_notify_change={(prediction_notify) => patch({ universal: { triggerbot: { prediction_notify } } })} />
          <__Select label="Prediction Type" on_change={(value) => patch({ universal: { triggerbot: { prediction_type: prediction_type_name(value) } } })} options={__prediction_types} value={prediction_type_value(settings.prediction_type)} />
          <__Select label="Prediction Math" on_change={(value) => patch({ universal: { triggerbot: { prediction_math_mode: prediction_math_mode_name(value) } } })} options={__prediction_math_modes} value={prediction_math_mode_value(settings.prediction_math_mode)} />
          <__Slider label="Horizontal Prediction" max={100} min={0} on_change={(prediction_time_x) => patch({ universal: { triggerbot: { prediction_time_x } } })} step={0.1} suffix="%" value={settings.prediction_time_x} />
          <__Slider label="Vertical Prediction" max={100} min={0} on_change={(prediction_time_y) => patch({ universal: { triggerbot: { prediction_time_y } } })} step={0.1} suffix="%" value={settings.prediction_time_y} />
          <__Toggle checked={settings.prediction_only_fov} label="Prediction Only in FOV" on_change={(prediction_only_fov) => patch({ universal: { triggerbot: { prediction_only_fov } } })} />
          <__Toggle accessory={<__ColorPicker compact label="Trigger prediction point color" on_change={(prediction_point_color) => patch({ universal: { triggerbot: { prediction_point_color } } })} value={settings.prediction_point_color} />} checked={settings.prediction_point} label="Prediction Point" on_change={(prediction_point) => patch({ universal: { triggerbot: { prediction_point } } })} />
        </div>
      </section>

      {runtime?.triggerbot_target ? <p className="mt-4 text-[11px] text-[#8e9094]">Target: <span className="text-[#d8d9da]">{runtime.triggerbot_target}</span>{runtime.triggerbot_pending_ms === null ? null : ` · ${runtime.triggerbot_pending_ms} ms`}{runtime.triggerbot_roll === null ? null : ` · roll ${runtime.triggerbot_roll}`}</p> : null}
      {runtime?.triggerbot_input_result ? <p className="mt-2 rounded-[12px] border border-white/[0.06] bg-white/[0.025] px-3 py-2 text-[10px] text-[#96989c]">{runtime.triggerbot_input_result}</p> : null}
    </__UniversalCanvas>

  );

}

interface __esp_props {
  patch: (patch: settings_patch) => void;
  settings: universal_esp_settings;
}

/**begin __universal_esp_panel */
export function __UniversalEspPanel({ patch, settings }: __esp_props) {

  const runtime = use_universal_state();
  const external_2 = settings.style === "external_2";

  return (

    <__UniversalCanvas badge={`${runtime?.esp_status || "idle"} · ${runtime?.esp_players || 0}`} heading="Universal ESP">
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Filters</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          <__Toggle checked={settings.enabled} label="Enable ESP" on_change={(enabled) => patch({ universal: { esp: { enabled } } })} />
          <__Select label="ESP Style" note="External 2 renders a part-level red silhouette with a dark box and left health bar." on_change={(value) => patch({ universal: { esp: { style: value === 1 ? "external_2" : "standard" } } })} options={__esp_styles} value={external_2 ? 1 : 0} />
          <__Toggle checked={settings.team_check} label="Team Check" on_change={(team_check) => patch({ universal: { esp: { team_check } } })} />
          <__Toggle checked={settings.render_bots} label="Render Bots" on_change={(render_bots) => patch({ universal: { esp: { render_bots } } })} />
          <__Slider label="Maximum Distance" max={20000} min={1} on_change={(max_distance) => patch({ universal: { esp: { max_distance } } })} suffix=" studs" value={settings.max_distance} />
          <__Toggle checked={settings.wallcheck} label="Wallcheck" note="Generic visibility is unavailable; Hide fails closed and Color marks unknown visibility." on_change={(wallcheck) => patch({ universal: { esp: { wallcheck } } })} />
          <__Select label="Wallcheck Action" on_change={(value) => patch({ universal: { esp: { wallcheck_action: value === 0 ? "hide" : "color" } } })} options={__wall_actions} value={settings.wallcheck_action === "hide" ? 0 : 1} />
          {external_2 ? null : (
            <>
              <__Toggle accessory={<__ColorPicker compact label="Visible color" on_change={(visible_color) => patch({ universal: { esp: { visible_color } } })} value={settings.visible_color} />} checked={settings.box_enabled} label="Box" on_change={(box_enabled) => patch({ universal: { esp: { box_enabled } } })} />
              <__Select label="Box Type" on_change={(value) => patch({ universal: { esp: { box_type: value === 1 ? "corner" : "full" } } })} options={__box_types} value={settings.box_type === "corner" ? 1 : 0} />
            </>
          )}
          <__Toggle accessory={<__ColorPicker compact label="Not-visible color" on_change={(not_visible_color) => patch({ universal: { esp: { not_visible_color } } })} value={settings.not_visible_color} />} checked={settings.wallcheck_action === "color"} label="Not-visible Color" on_change={(enabled) => patch({ universal: { esp: { wallcheck_action: enabled ? "color" : "hide" } } })} />
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Boxes and Effects</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          {external_2 ? (
            <>
              <__ColorPicker label="External 2 Box Color" on_change={(external_2_box_color) => patch({ universal: { esp: { external_2_box_color } } })} value={settings.external_2_box_color} />
              <__ColorPicker label="External 2 Chams Color" on_change={(external_2_chams_color) => patch({ universal: { esp: { external_2_chams_color } } })} value={settings.external_2_chams_color} />
              <__ColorPicker label="External 2 Glow Color" on_change={(external_2_glow_color) => patch({ universal: { esp: { external_2_glow_color } } })} value={settings.external_2_glow_color} />
              <__ColorPicker label="External 2 Health Bar Color" on_change={(external_2_health_bar_color) => patch({ universal: { esp: { external_2_health_bar_color } } })} value={settings.external_2_health_bar_color} />
            </>
          ) : (
            <>
              <__Toggle accessory={<__ColorPicker compact label="Box fill color" on_change={(box_fill_color) => patch({ universal: { esp: { box_fill_color } } })} value={settings.box_fill_color} />} checked={settings.box_fill} label="Box Fill" on_change={(box_fill) => patch({ universal: { esp: { box_fill } } })} />
              <__Toggle accessory={<__ColorPicker compact label="Box glow color" on_change={(box_glow_color) => patch({ universal: { esp: { box_glow_color } } })} value={settings.box_glow_color} />} checked={settings.box_glow} label="Box Glow" on_change={(box_glow) => patch({ universal: { esp: { box_glow } } })} />
              <__Toggle accessory={<__ColorPicker compact label="Chams color" on_change={(chams_color) => patch({ universal: { esp: { chams_color } } })} value={settings.chams_color} />} checked={settings.chams} label="Screen-space Chams" on_change={(chams) => patch({ universal: { esp: { chams } } })} />
              <__Toggle accessory={<__ColorPicker compact label="Glow color" on_change={(glow_color) => patch({ universal: { esp: { glow_color } } })} value={settings.glow_color} />} checked={settings.glow} label="Glow" on_change={(glow) => patch({ universal: { esp: { glow } } })} />
              <__Slider label="Glow Value" max={20} min={0.1} on_change={(glow_value) => patch({ universal: { esp: { glow_value } } })} step={0.1} value={settings.glow_value} />
            </>
          )}
          {external_2 ? null : (
            <>
              <__Toggle accessory={<__ColorPicker compact label="Sonar color" on_change={(sonar_color) => patch({ universal: { esp: { sonar_color } } })} value={settings.sonar_color} />} checked={settings.sonar} label="Sonar" on_change={(sonar) => patch({ universal: { esp: { sonar } } })} />
              <__Slider label="Sonar Base Radius" max={200} min={1} on_change={(sonar_base_radius) => patch({ universal: { esp: { sonar_base_radius } } })} step={0.5} suffix=" px" value={settings.sonar_base_radius} />
              <__Slider label="Sonar Pulse Multiplier" max={5} min={0} on_change={(sonar_pulse_multiplier) => patch({ universal: { esp: { sonar_pulse_multiplier } } })} step={0.05} value={settings.sonar_pulse_multiplier} />
              <__Slider label="Sonar Thickness" max={12} min={0.1} on_change={(sonar_thickness) => patch({ universal: { esp: { sonar_thickness } } })} step={0.1} suffix=" px" value={settings.sonar_thickness} />
              <__Toggle accessory={<__ColorPicker compact label="China hat color" on_change={(china_hat_color) => patch({ universal: { esp: { china_hat_color } } })} value={settings.china_hat_color} />} checked={settings.china_hat} label="China Hat" on_change={(china_hat) => patch({ universal: { esp: { china_hat } } })} />
              <__Toggle accessory={<__ColorPicker compact label="Indicator color" on_change={(indicator_color) => patch({ universal: { esp: { indicator_color } } })} value={settings.indicator_color} />} checked={settings.indicator} label="Indicator" on_change={(indicator) => patch({ universal: { esp: { indicator } } })} />
            </>
          )}
        </div>
      </section>

      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Labels and Health</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          <__Toggle accessory={<__ColorPicker compact label="Name color" on_change={(name_color) => patch({ universal: { esp: { name_color } } })} value={settings.name_color} />} checked={settings.name} label="Name" on_change={(name) => patch({ universal: { esp: { name } } })} />
          <__Toggle checked={settings.display_name} label="Use Display Name" on_change={(display_name) => patch({ universal: { esp: { display_name } } })} />
          <__Select label="Name Position" on_change={(value) => patch({ universal: { esp: { name_position: position_name(value) } } })} options={__positions} value={position_value(settings.name_position)} />
          {external_2 ? null : (
            <>
              <__Toggle accessory={<__ColorPicker compact label="Health bar color" on_change={(health_bar_color) => patch({ universal: { esp: { health_bar_color } } })} value={settings.health_bar_color} />} checked={settings.health_bar} label="Health Bar" on_change={(health_bar) => patch({ universal: { esp: { health_bar } } })} />
              <__Select label="Health Bar Position" on_change={(value) => patch({ universal: { esp: { health_bar_position: position_name(value) } } })} options={__positions} value={position_value(settings.health_bar_position)} />
            </>
          )}
          <__Toggle accessory={<__ColorPicker compact label="Health text color" on_change={(health_text_color) => patch({ universal: { esp: { health_text_color } } })} value={settings.health_text_color} />} checked={settings.health_text} label="Health Text" on_change={(health_text) => patch({ universal: { esp: { health_text } } })} />
          <__Select label="Health Text Position" on_change={(value) => patch({ universal: { esp: { health_text_position: position_name(value) } } })} options={__positions} value={position_value(settings.health_text_position)} />
          <__Toggle accessory={<__ColorPicker compact label="Distance color" on_change={(distance_color) => patch({ universal: { esp: { distance_color } } })} value={settings.distance_color} />} checked={settings.distance} label="Distance" on_change={(distance) => patch({ universal: { esp: { distance } } })} />
          <__Select label="Distance Position" on_change={(value) => patch({ universal: { esp: { distance_position: position_name(value) } } })} options={__positions} value={position_value(settings.distance_position)} />
          <__Toggle accessory={<__ColorPicker compact label="Weapon color" on_change={(weapon_color) => patch({ universal: { esp: { weapon_color } } })} value={settings.weapon_color} />} checked={settings.weapons} label="Weapons" on_change={(weapons) => patch({ universal: { esp: { weapons } } })} />
          <__Select label="Weapon Position" on_change={(value) => patch({ universal: { esp: { weapon_position: position_name(value) } } })} options={__positions} value={position_value(settings.weapon_position)} />
          <__Toggle accessory={<__ColorPicker compact label="Flags color" on_change={(flags_color) => patch({ universal: { esp: { flags_color } } })} value={settings.flags_color} />} checked={settings.flags} label="Flags" on_change={(flags) => patch({ universal: { esp: { flags } } })} />
          <__Select label="Flags Position" on_change={(value) => patch({ universal: { esp: { flags_position: position_name(value) } } })} options={__positions} value={position_value(settings.flags_position)} />
        </div>
      </section>

      {external_2 ? null : (
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Skeleton and Tracers</h2>
        <div className={`${__styles.__group} !overflow-visible`}>
          <__Toggle accessory={<__ColorPicker compact label="Skeleton color" on_change={(skeleton_color) => patch({ universal: { esp: { skeleton_color } } })} value={settings.skeleton_color} />} checked={settings.skeleton} label="Skeleton" on_change={(skeleton) => patch({ universal: { esp: { skeleton } } })} />
          <__Toggle accessory={<__ColorPicker compact label="Tracer color" on_change={(tracer_color) => patch({ universal: { esp: { tracer_color } } })} value={settings.tracer_color} />} checked={settings.tracers} label="Tracers" on_change={(tracers) => patch({ universal: { esp: { tracers } } })} />
          <__Select label="Tracer Origin" on_change={(value) => patch({ universal: { esp: { tracer_origin: origin_name(value) } } })} options={__origins} value={origin_value(settings.tracer_origin)} />
          <__Slider label="Tracer Thickness" max={12} min={0.1} on_change={(tracer_thickness) => patch({ universal: { esp: { tracer_thickness } } })} step={0.1} suffix=" px" value={settings.tracer_thickness} />
          <__Slider label="Custom Origin X" max={1} min={0} on_change={(origin_x) => patch({ universal: { esp: { origin_x } } })} step={0.01} value={settings.origin_x} />
          <__Slider label="Custom Origin Y" max={1} min={0} on_change={(origin_y) => patch({ universal: { esp: { origin_y } } })} step={0.01} value={settings.origin_y} />
          <__Toggle checked={settings.tracer_bezier} label="Bezier Tracers" on_change={(tracer_bezier) => patch({ universal: { esp: { tracer_bezier } } })} />
          <__Slider label="Bezier Tension" max={1} min={0} on_change={(tracer_tension) => patch({ universal: { esp: { tracer_tension } } })} step={0.05} value={settings.tracer_tension} />
        </div>
      </section>
      )}
    </__UniversalCanvas>

  );

}

interface __modifier_control_props {
  label: string;
  maximum: number;
  minimum: number;
  on_binding: (binding: Partial<bound_feature_settings>) => void;
  on_value: (value: number) => void;
  settings: universal_modifier_settings;
  step?: number;
  suffix?: string;
}

function __ModifierControl({ label, maximum, minimum, on_binding, on_value, settings, step = 1, suffix = "" }: __modifier_control_props) {

  return (

    <>
      <__FeatureControl checked={settings.binding.enabled} keybind={settings.binding.keybind} label={label} mode={settings.binding.mode} notify={settings.binding.notify} on_change={(enabled) => on_binding({ enabled })} on_keybind_change={(keybind) => on_binding({ keybind })} on_mode_change={(mode) => on_binding({ mode })} on_notify_change={(notify) => on_binding({ notify })} />
      <__Slider label={`${label} Value`} max={maximum} min={minimum} on_change={on_value} step={step} suffix={suffix} value={settings.value} />
    </>

  );

}

interface __mods_props {
  patch: (patch: settings_patch) => void;
  settings: universal_player_mods_settings;
}

/**begin __universal_player_mods_panel */
export function __UniversalPlayerModsPanel({ patch, settings }: __mods_props) {

  const [runtime, set_runtime] = useState<player_mods_state_dto | null>(null);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;
    void listen_player_mods_state((state) => {

      if (active) set_runtime(state);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });
    return () => {

      active = false;
      stop?.();

    };

  }, []);

  return (

    <__UniversalCanvas badge={runtime?.status || "idle"} heading="Universal Player Mods">
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Bound Modifiers</h2>
        <div className={__styles.__group}>
          <__ModifierControl label="Walkspeed" maximum={500} minimum={0} on_binding={(binding) => patch({ universal: { player_mods: { walkspeed: { binding } } } })} on_value={(value) => patch({ universal: { player_mods: { walkspeed: { value } } } })} settings={settings.walkspeed} />
          <__ModifierControl label="Jump Power" maximum={500} minimum={0} on_binding={(binding) => patch({ universal: { player_mods: { jump_power: { binding } } } })} on_value={(value) => patch({ universal: { player_mods: { jump_power: { value } } } })} settings={settings.jump_power} />
          <__ModifierControl label="Camera FOV" maximum={120} minimum={1} on_binding={(binding) => patch({ universal: { player_mods: { camera_fov: { binding } } } })} on_value={(value) => patch({ universal: { player_mods: { camera_fov: { value } } } })} settings={settings.camera_fov} suffix="°" />
          <__FeatureControl checked={settings.noclip.enabled} description="Capture and restore each original collision flag." keybind={settings.noclip.keybind} label="Noclip" mode={settings.noclip.mode} notify={settings.noclip.notify} on_change={(enabled) => patch({ universal: { player_mods: { noclip: { enabled } } } })} on_keybind_change={(keybind) => patch({ universal: { player_mods: { noclip: { keybind } } } })} on_mode_change={(mode) => patch({ universal: { player_mods: { noclip: { mode } } } })} on_notify_change={(notify) => patch({ universal: { player_mods: { noclip: { notify } } } })} />
          <__ModifierControl label="Fly" maximum={500} minimum={1} on_binding={(binding) => patch({ universal: { player_mods: { fly: { binding } } } })} on_value={(value) => patch({ universal: { player_mods: { fly: { value } } } })} settings={settings.fly} />
          <__ModifierControl label="Spinbot" maximum={50} minimum={-50} on_binding={(binding) => patch({ universal: { player_mods: { spinbot: { binding } } } })} on_value={(value) => patch({ universal: { player_mods: { spinbot: { value } } } })} settings={settings.spinbot} step={0.1} suffix=" rad/s" />
        </div>
      </section>
      {runtime?.last_error ? <p className="mt-4 rounded-[12px] border border-red-400/15 bg-red-400/[0.055] px-3 py-2 text-[11px] text-red-300">{runtime.last_error}</p> : null}
    </__UniversalCanvas>

  );

}

interface __fastflags_props {
  patch: (patch: settings_patch) => void;
  settings: universal_fastflag_settings;
}

type __universal_preset_key = "fps_boost" | "gray_sky" | "force_region" | "lag_ball" | "disable_shadows" | "ping_boost" | "low_quality" | "display_roblox_fps" | "fps_ping_boost_streamable";

const __universal_presets: readonly { key: __universal_preset_key; label: string }[] = [

  { key: "fps_boost", label: "FPS Boost" },
  { key: "gray_sky", label: "Gray Sky" },
  { key: "force_region", label: "Force Region" },
  { key: "lag_ball", label: "Lag Ball" },
  { key: "disable_shadows", label: "Disable Shadows" },
  { key: "ping_boost", label: "Ping Boost" },
  { key: "low_quality", label: "Low Quality" },
  { key: "display_roblox_fps", label: "Display Roblox FPS" },
  { key: "fps_ping_boost_streamable", label: "FPS + Ping Boost Streamable" },

] as const;

/**begin __universal_fastflags_panel */
export function __UniversalFastFlagsPanel({ patch, settings }: __fastflags_props) {

  const [runtime, set_runtime] = useState<fastflag_state_dto | null>(null);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;
    void listen_fastflags_state((state) => {

      if (active) set_runtime(state);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });
    return () => {

      active = false;
      stop?.();

    };

  }, []);

  const supported = runtime?.live_supported === true;

  return (

    <__UniversalCanvas badge={runtime?.status || "waiting"} heading="Universal FastFlags">
      <div className={`mt-5 rounded-[13px] border px-3.5 py-3 text-[11px] leading-[1.5] ${supported ? "border-emerald-400/15 bg-emerald-400/[0.055] text-emerald-200" : "border-amber-400/15 bg-amber-400/[0.055] text-amber-200"}`}>{supported ? "The attached build has a verified live locator and read-back rollback path." : `Presets stay locked because the live locator is not verified for ${runtime?.target_version || "the attached build"}.`}</div>
      <section className={__styles.__section}>
        <h2 className={__styles.__section_title}>Universal Presets</h2>
        <div className={__styles.__group}>
          <__Toggle checked={settings.continuously_set_fastflags} label="Continuously Set FastFlags" note="Reapply enabled presets every five seconds after verified read-back writes." on_change={(continuously_set_fastflags) => patch({ universal: { fastflags: { continuously_set_fastflags } } })} />
          <__Slider label="Disable Shadows Value" max={21} min={0} on_change={(disable_shadows_value) => patch({ universal: { fastflags: { disable_shadows_value } } })} value={settings.disable_shadows_value} />
          <__Slider label="Low Quality Value" max={255} min={0} on_change={(low_quality_value) => patch({ universal: { fastflags: { low_quality_value } } })} value={settings.low_quality_value} />
          {__universal_presets.map((preset) => (

            <__Toggle checked={settings[preset.key]} disabled={!supported} key={preset.key} label={preset.label} note="Apply on enable; restore and reapply remaining presets on disable." on_change={(enabled) => patch({ universal: { fastflags: { [preset.key]: enabled } } })} />

          ))}
        </div>
      </section>
      {runtime?.last_error ? <p className="mt-4 rounded-[12px] border border-amber-400/15 bg-amber-400/[0.055] px-3 py-2 text-[11px] text-amber-200">{runtime.last_error}</p> : null}
    </__UniversalCanvas>

  );

}
