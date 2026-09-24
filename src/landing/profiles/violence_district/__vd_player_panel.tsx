import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import type { bound_feature_settings, universal_modifier_settings } from "../../../lib/__types";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, type __vd_panel_props } from "./__violence_district_panels";

interface __modifier_props {
  label: string;
  maximum: number;
  minimum: number;
  on_binding: (binding: Partial<bound_feature_settings>) => void;
  on_value: (value: number) => void;
  settings: universal_modifier_settings;
  suffix?: string;
}

function __modifier({ label, maximum, minimum, on_binding, on_value, settings, suffix = "" }: __modifier_props) {

  return <><__FeatureControl checked={settings.binding.enabled} keybind={settings.binding.keybind} label={label} mode={settings.binding.mode} notify={settings.binding.notify} on_change={(enabled) => on_binding({ enabled })} on_keybind_change={(keybind) => on_binding({ keybind })} on_mode_change={(mode) => on_binding({ mode })} on_notify_change={(notify) => on_binding({ notify })} /><__Slider label={`${label} Value`} max={maximum} min={minimum} on_change={on_value} suffix={suffix} value={settings.value} /></>;

}

/**begin __vd_player_panel */
export function __VdPlayerPanel({ on_change, settings }: __vd_panel_props) {

  const patch_mods = (player_mods: typeof settings.player_mods) => on_change({ ...settings, player_mods });
  const patch_world = (world: Partial<typeof settings.world>) => on_change({ ...settings, world: { ...settings.world, ...world } });
  const patch_modifier = (key: "walkspeed" | "jump_power" | "camera_fov" | "fly", value: Partial<universal_modifier_settings>) => patch_mods({ ...settings.player_mods, [key]: { ...settings.player_mods[key], ...value, binding: { ...settings.player_mods[key].binding, ...value.binding } } });

  return (

    <__VdCanvas badge="reversible" heading="VD Player">
      <section className={__vd_section}>
        <h2 className={__vd_title}>Movement and camera</h2>
        <div className={`${__vd_group} !overflow-visible`}>
          {__modifier({ label: "Walkspeed", maximum: 150, minimum: 1, settings: settings.player_mods.walkspeed, suffix: " studs/s", on_binding: (binding) => patch_modifier("walkspeed", { binding: { ...settings.player_mods.walkspeed.binding, ...binding } }), on_value: (value) => patch_modifier("walkspeed", { value }) })}
          {__modifier({ label: "Jump Power", maximum: 200, minimum: 1, settings: settings.player_mods.jump_power, on_binding: (binding) => patch_modifier("jump_power", { binding: { ...settings.player_mods.jump_power.binding, ...binding } }), on_value: (value) => patch_modifier("jump_power", { value }) })}
          {__modifier({ label: "Camera FOV", maximum: 120, minimum: 30, settings: settings.player_mods.camera_fov, suffix: "°", on_binding: (binding) => patch_modifier("camera_fov", { binding: { ...settings.player_mods.camera_fov.binding, ...binding } }), on_value: (value) => patch_modifier("camera_fov", { value }) })}
          {__modifier({ label: "Fly", maximum: 200, minimum: 1, settings: settings.player_mods.fly, suffix: " studs/s", on_binding: (binding) => patch_modifier("fly", { binding: { ...settings.player_mods.fly.binding, ...binding } }), on_value: (value) => patch_modifier("fly", { value }) })}
          <__FeatureControl checked={settings.player_mods.noclip.enabled} keybind={settings.player_mods.noclip.keybind} label="Noclip" mode={settings.player_mods.noclip.mode} notify={settings.player_mods.noclip.notify} on_change={(enabled) => patch_mods({ ...settings.player_mods, noclip: { ...settings.player_mods.noclip, enabled } })} on_keybind_change={(keybind) => patch_mods({ ...settings.player_mods, noclip: { ...settings.player_mods.noclip, keybind } })} on_mode_change={(mode) => patch_mods({ ...settings.player_mods, noclip: { ...settings.player_mods.noclip, mode } })} on_notify_change={(notify) => patch_mods({ ...settings.player_mods, noclip: { ...settings.player_mods.noclip, notify } })} />
        </div>
      </section>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Local world</h2>
        <div className={__vd_group}>
          <__Toggle checked={settings.world.fullbright} label="Fullbright" note="Restores the captured Lighting values when disabled or detached." on_change={(fullbright) => patch_world({ fullbright })} />
          <__Toggle checked={settings.world.no_fog} label="No Fog" note="Restores the captured fog range when disabled or detached." on_change={(no_fog) => patch_world({ no_fog })} />
          <__Toggle checked={false} disabled label="Hide SkillCheck UI" note="Fail-closed until the GUI mapping survives a full QTE generation." on_change={() => undefined} />
          <__Toggle checked={settings.world.third_person} label="Killer Third Person" note="Applies only to the killer role and restores zoom and camera mode on every exit path." on_change={(third_person) => patch_world({ third_person })} />
          <__Toggle checked={false} disabled label="Shift Lock" note="Unavailable until the active build has a generated and reversible mouse-lock mapping." on_change={() => undefined} />
        </div>
      </section>
    </__VdCanvas>

  );

}
