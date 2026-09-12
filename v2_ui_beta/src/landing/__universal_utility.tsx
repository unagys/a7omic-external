import {
  __SettingsButton as __Button,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import type { app_state, settings_store } from "../lib/__settings_state";

type props = {

  command_available: boolean;
  panic_error: string | null;
  ready: boolean;
  state: app_state | null;
  stopping: boolean;
  stop_runtime: () => void;
  store?: settings_store | undefined;

};

/**begin universal utility */
export function __UniversalUtility({ command_available, panic_error, ready, state, stopping, stop_runtime, store }: props) {

  const application = state?.settings.application;
  const behavior    = application?.preferences.behavior;
  const utilities   = state?.settings.universal.utilities;

  function save_behavior(patch: Record<string, boolean>) {

    if (ready) void store?.update({ application: { preferences: { behavior: patch } } });

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-misc-page="utility">
      <__SettingsGroup label="Overlay Items">
        <__Card>
          <__Row label="FPS Counter">
            <__Toggle checked={behavior?.display_fps ?? false} disabled={!ready} label="FPS Counter" on_change={(display_fps) => save_behavior({ display_fps })} />
          </__Row>
          <__Row label="Ping Display">
            <__Toggle checked={behavior?.display_ping ?? false} disabled={!ready} label="Ping Display" on_change={(display_ping) => save_behavior({ display_ping })} />
          </__Row>
          <__Row label="Notifications">
            <__Toggle checked={application?.notifications.enabled ?? false} disabled={!ready} label="Notifications" on_change={(enabled) => ready && void store?.update({ application: { notifications: { enabled } } })} />
          </__Row>
          <__Row label="Keybind List">
            <__Toggle checked={behavior?.hotkey_overlay_visible ?? false} disabled={!ready} label="Keybind List" on_change={(hotkey_overlay_visible) => save_behavior({ hotkey_overlay_visible })} />
          </__Row>
          <__Row description="Show health and distance for the tracked, spectated, or current combat target." label="Target HUD">
            <__Toggle checked={utilities?.target_hud_enabled ?? false} disabled={!ready || typeof utilities?.target_hud_enabled !== "boolean"} label="Target HUD enabled" on_change={(target_hud_enabled) => ready && void store?.update({ universal: { utilities: { target_hud_enabled } } })} />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Session Safety">
        <__Card>
          <__Row description="Stop active features and restore their changes. Select a profile to resume." label="Panic Stop">
            <__Button disabled={!command_available || stopping} label={stopping ? "Stopping…" : "Stop features"} on_click={stop_runtime} tone="danger" />
          </__Row>
          {panic_error && <__Row label="Panic Stop Status">
            <span className="max-w-80 text-right text-[13px] text-red-300" role="alert">{panic_error}</span>
          </__Row>}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
