import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import type { universal_esp_settings } from "../lib/__universal";

type props = {

  save: (values: Partial<universal_esp_settings>, delayed?: boolean) => void;
  settings: universal_esp_settings;

};

const __box_types = {

  corner: "Corner",
  full: "Full",

} as const;

const __tracer_origins = {

  bottom: "Bottom",
  center: "Center",
  mouse: "Mouse",

} as const;

const __fonts = {

  inter: "Inter",
  inter_medium: "Inter Medium",

} as const;

const __offscreen_styles = {

  minimal_chevron: "Minimal Chevron",
  avatar_chip: "Avatar Chip",
  segmented_arc: "Segmented Arc",

} as const;

/**begin universal player esp */
export function __UniversalPlayerEsp({ save, settings }: props) {

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="player-esp">
      <__SettingsGroup label="General">
        <__Card>
          <__SettingRow label="Player ESP"><__Toggle checked={settings.enabled} label="Player ESP" on_change={(enabled) => save({ enabled })} /></__SettingRow>
          <__SettingRow label="Max Distance"><__Slider label="ESP maximum distance" max={20000} min={1} on_change={(max_distance) => save({ fade_distance: Math.min(settings.fade_distance, max_distance), max_distance }, true)} step={25} suffix=" studs" value={settings.max_distance} /></__SettingRow>
          <__SettingRow label="Fade Distance"><__Slider label="ESP fade distance" max={settings.max_distance} min={0} on_change={(fade_distance) => save({ fade_distance }, true)} step={25} suffix=" studs" value={Math.min(settings.fade_distance, settings.max_distance)} /></__SettingRow>
          <__SettingRow label="Enemy ESP"><__Toggle checked={settings.enemy_esp} label="Enemy ESP" on_change={(enemy_esp) => save({ enemy_esp })} /></__SettingRow>
          <__SettingRow description="Hide teammates from player ESP while keeping Hypershot enemies and bots visible." label="Ignore Team"><__Toggle checked={!settings.team_esp} label="ESP ignore team" on_change={(ignore_team) => save({ team_check: ignore_team, team_esp: !ignore_team })} /></__SettingRow>
          <__SettingRow description="Hide Roblox friends from player ESP, including matching Hypershot bot identities." label="Ignore Friends"><__Toggle checked={settings.ignore_friends} label="ESP ignore friends" on_change={(ignore_friends) => save({ ignore_friends })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Box">
        <__Card>
          <__SettingRow label="Box"><__Toggle checked={settings.box_enabled} label="ESP box" on_change={(box_enabled) => save({ box_enabled })} /></__SettingRow>
          <__SettingRow label="Box Type"><__Select label="ESP box type" on_change={(value) => save({ box_type: value === "Corner" ? "corner" : "full" })} options={Object.values(__box_types)} value={__box_types[settings.box_type]} /></__SettingRow>
          <__SettingRow label="Filled Box"><__Toggle checked={settings.box_filled} label="Filled ESP box" on_change={(box_filled) => save({ box_filled })} /></__SettingRow>
          <__SettingRow label="Box Outline"><__Toggle checked={settings.box_outline} label="ESP box outline" on_change={(box_outline) => save({ box_outline })} /></__SettingRow>
          <__SettingRow label="Box Thickness"><__Slider label="ESP box thickness" max={5} min={0.5} on_change={(box_thickness) => save({ box_thickness }, true)} step={0.1} suffix=" px" value={settings.box_thickness} /></__SettingRow>
          <__SettingRow label="Fill Opacity"><__Slider label="ESP box fill opacity" max={1} min={0} on_change={(box_fill_opacity) => save({ box_fill_opacity }, true)} step={0.01} value={settings.box_fill_opacity} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Skeleton">
        <__Card>
          <__SettingRow label="Skeleton"><__Toggle checked={settings.skeleton} label="ESP skeleton" on_change={(skeleton) => save({ skeleton })} /></__SettingRow>
          <__SettingRow label="Skeleton Thickness"><__Slider label="ESP skeleton thickness" max={5} min={0.5} on_change={(skeleton_thickness) => save({ skeleton_thickness }, true)} step={0.1} suffix=" px" value={settings.skeleton_thickness} /></__SettingRow>
          <__SettingRow label="Head Dot"><__Toggle checked={settings.head_dot} label="ESP head dot" on_change={(head_dot) => save({ head_dot })} /></__SettingRow>
          <__SettingRow label="Joint Dots"><__Toggle checked={settings.joint_dots} label="ESP joint dots" on_change={(joint_dots) => save({ joint_dots })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Information">
        <__Card>
          <__SettingRow label="Username"><__Toggle checked={settings.name} label="ESP username" on_change={(name) => save({ name })} /></__SettingRow>
          <__SettingRow label="Display Name"><__Toggle checked={settings.display_name} label="ESP display name" on_change={(display_name) => save({ display_name })} /></__SettingRow>
          <__SettingRow label="Distance"><__Toggle checked={settings.distance} label="ESP distance" on_change={(distance) => save({ distance })} /></__SettingRow>
          <__SettingRow label="Health Bar"><__Toggle checked={settings.health_bar} label="ESP health bar" on_change={(health_bar) => save({ health_bar })} /></__SettingRow>
          <__SettingRow label="Health Text"><__Toggle checked={settings.health_text} label="ESP health text" on_change={(health_text) => save({ health_text })} /></__SettingRow>
          <__SettingRow label="Equipped Tool"><__Toggle checked={settings.weapons} label="ESP equipped tool" on_change={(weapons) => save({ weapons })} /></__SettingRow>
          <__SettingRow label="Team"><__Toggle checked={settings.team_label} label="ESP team" on_change={(team_label) => save({ team_label })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Tracers">
        <__Card>
          <__SettingRow label="Tracer"><__Toggle checked={settings.tracers} label="ESP tracer" on_change={(tracers) => save({ tracers })} /></__SettingRow>
          <__SettingRow label="Tracer Origin"><__Select label="ESP tracer origin" on_change={(value) => save({ tracer_origin: value === "Center" ? "center" : value === "Mouse" ? "mouse" : "bottom" })} options={Object.values(__tracer_origins)} value={__tracer_origins[settings.tracer_origin]} /></__SettingRow>
          <__SettingRow label="Snapline"><__Toggle checked={settings.snapline} label="ESP snapline" on_change={(snapline) => save({ snapline })} /></__SettingRow>
          <__SettingRow label="Tracer Thickness"><__Slider label="ESP tracer thickness" max={5} min={0.5} on_change={(tracer_thickness) => save({ tracer_thickness }, true)} step={0.1} suffix=" px" value={settings.tracer_thickness} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Look Direction">
        <__Card>
          <__SettingRow label="Look Direction"><__Toggle checked={settings.look_direction} label="ESP look direction" on_change={(look_direction) => save({ look_direction })} /></__SettingRow>
          <__SettingRow label="Direction Length"><__Slider label="ESP direction length" max={100} min={4} on_change={(direction_length) => save({ direction_length }, true)} step={1} suffix=" px" value={settings.direction_length} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Offscreen">
        <__Card>
          <__SettingRow label="Offscreen Arrow"><__Toggle checked={settings.indicator} label="ESP offscreen arrow" on_change={(indicator) => save({ indicator })} /></__SettingRow>
          <__SettingRow label="Design"><__Select label="ESP offscreen style" on_change={(value) => save({ offscreen_style: value === "Avatar Chip" ? "avatar_chip" : value === "Segmented Arc" ? "segmented_arc" : "minimal_chevron" })} options={Object.values(__offscreen_styles)} value={__offscreen_styles[settings.offscreen_style]} /></__SettingRow>
          <__SettingRow label="Arrow Size"><__Slider label="ESP arrow size" max={32} min={6} on_change={(arrow_size) => save({ arrow_size }, true)} step={1} suffix=" px" value={settings.arrow_size} /></__SettingRow>
          <__SettingRow label="Arrow Distance"><__Slider label="ESP arrow distance" max={120} min={12} on_change={(arrow_distance) => save({ arrow_distance }, true)} step={1} suffix=" px" value={settings.arrow_distance} /></__SettingRow>
          <__SettingRow label="Arrow Opacity"><__Slider label="ESP arrow opacity" max={1} min={0.05} on_change={(arrow_opacity) => save({ arrow_opacity }, true)} step={0.01} value={settings.arrow_opacity} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Target">
        <__Card>
          <__SettingRow description="Available while the V2 combat runtime publishes a current target." label="Target Highlight"><__Toggle checked={settings.target_highlight} label="ESP target highlight" on_change={(target_highlight) => save({ target_highlight })} /></__SettingRow>
          <__SettingRow description="Available while the V2 combat runtime publishes a current target." label="Target Line"><__Toggle checked={settings.target_line} label="ESP target line" on_change={(target_line) => save({ target_line })} /></__SettingRow>
          <__SettingRow description="Available while the V2 combat runtime publishes a current target point." label="Target Part Dot"><__Toggle checked={settings.target_part_dot} label="ESP target part dot" on_change={(target_part_dot) => save({ target_part_dot })} /></__SettingRow>
          <__SettingRow description="Available while the V2 combat runtime publishes a predicted target point." label="Prediction Dot"><__Toggle checked={settings.prediction_dot} label="ESP prediction dot" on_change={(prediction_dot) => save({ prediction_dot })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="ESP Style">
        <__Card>
          <__SettingRow label="Visible Color"><__ColorPicker label="ESP visible color" on_change={(visible_color) => save({ visible_color })} value={settings.visible_color} /></__SettingRow>
          <__SettingRow label="Hidden Color"><__ColorPicker label="ESP hidden color" on_change={(not_visible_color) => save({ not_visible_color })} value={settings.not_visible_color} /></__SettingRow>
          <__SettingRow label="Team Color"><__ColorPicker label="ESP team color" on_change={(team_color) => save({ team_color })} value={settings.team_color} /></__SettingRow>
          <__SettingRow label="Target Color"><__ColorPicker label="ESP target color" on_change={(target_color) => save({ target_color })} value={settings.target_color} /></__SettingRow>
          <__SettingRow label="Font"><__Select label="ESP font" on_change={(value) => save({ font: value === "Inter" ? "inter" : "inter_medium" })} options={Object.values(__fonts)} value={__fonts[settings.font]} /></__SettingRow>
          <__SettingRow label="Font Size"><__Slider label="ESP font size" max={24} min={8} on_change={(font_size) => save({ font_size }, true)} step={1} suffix=" px" value={settings.font_size} /></__SettingRow>
          <__SettingRow label="Text Outline"><__Toggle checked={settings.text_outline} label="ESP text outline" on_change={(text_outline) => save({ text_outline })} /></__SettingRow>
          <__SettingRow label="Text Shadow"><__Toggle checked={settings.text_shadow} label="ESP text shadow" on_change={(text_shadow) => save({ text_shadow })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
