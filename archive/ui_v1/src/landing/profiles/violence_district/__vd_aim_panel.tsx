import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, type __vd_panel_props } from "./__violence_district_panels";

/**begin __vd_aim_panel */
export function __VdAimPanel({ on_change, settings }: __vd_panel_props) {

  const patch_aim = (aim: Partial<typeof settings.aim>) => on_change({ ...settings, aim: { ...settings.aim, ...aim } });

  return (

    <__VdCanvas badge="role aware" heading="VD Aim">
      <section className={__vd_section}>
        <h2 className={__vd_title}>Activation</h2>
        <div className={`${__vd_group} !overflow-visible`}>
          <__FeatureControl checked={settings.aim.enabled} description="Survivors target the killer; killers target survivors." keybind={settings.aim.keybind} label="Aimbot" mode={settings.aim.mode} notify={settings.aim.notify} on_change={(enabled) => patch_aim({ enabled })} on_keybind_change={(keybind) => patch_aim({ keybind })} on_mode_change={(mode) => patch_aim({ mode })} on_notify_change={(notify) => patch_aim({ notify })} />
          <__Toggle checked={settings.aim.sticky_aim} label="Sticky Aim" on_change={(sticky_aim) => patch_aim({ sticky_aim })} />
          <__Toggle checked={settings.aim.dont_reacquire} label="Do Not Reacquire" on_change={(dont_reacquire) => patch_aim({ dont_reacquire })} />
          <__Toggle checked={settings.aim.wallcheck} label="External Visibility Check" note="Fails closed when collision geometry is unavailable." on_change={(wallcheck) => patch_aim({ wallcheck })} />
        </div>
      </section>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Targeting</h2>
        <div className={__vd_group}>
          <__Slider label="Field of View" max={1000} min={1} on_change={(fov) => patch_aim({ fov })} suffix=" px" value={settings.aim.fov} />
          <__Slider label="Range" max={5000} min={10} on_change={(range) => patch_aim({ range })} suffix=" studs" value={settings.aim.range} />
          <__Slider label="Smoothness" max={0.99} min={0} on_change={(smoothness) => patch_aim({ smoothness })} step={0.01} value={settings.aim.smoothness} />
          <__Toggle checked={settings.aim.prediction_enabled} label="Movement Prediction" on_change={(prediction_enabled) => patch_aim({ prediction_enabled })} />
          <__Toggle checked={settings.aim.show_fov_circle} label="FOV Circle" on_change={(show_fov_circle) => patch_aim({ show_fov_circle })} />
          <__Toggle checked={settings.world.crosshair} label="Crosshair" on_change={(crosshair) => on_change({ ...settings, world: { ...settings.world, crosshair } })} />
        </div>
      </section>
    </__VdCanvas>

  );

}
