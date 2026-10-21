import {
  __settings_button as __Button,
  __settings_toggle as __Toggle
} from "../../components/controls/settings/__controls";
import type { a7omic_notification } from "../../components/feedback/__notifications";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../components/layout/__settings_frame";
import { __unavailable as __Unavailable, __value as __Value } from "./__settings_common";
import type { application_page_props } from "./__settings_types";

/**begin notifications page */
export function __notifications_page({
  on_notify,
  state,
  update
}: application_page_props & { on_notify: (notification?: a7omic_notification) => void }) {

  const value = state.settings.application.notifications;
  const set   = (patch: Partial<typeof value>) => void update({ application: { notifications: patch } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup
        description = "All categories route through the normal V2 topmost notification window."
        label       = "Categories"
      >
        <__Card>
          {(
            [
              ["All notifications", "enabled"],
              ["Client connected / disconnected", "client_connection"],
              ["Config applied", "config_applied"],
              ["FFlags applied", "fflags_applied"],
              ["Feature status", "feature_status"],
              ["Performance warning", "performance_warning"],
              ["Performance critical", "performance_critical"],
              ["Performance recovery", "performance_recovery"],
              ["Update available", "update_available"]
            ] as const
          ).map(([label, key]) => (
            <__Row key={key} label={label}>
              <__Toggle checked={value[key]} label={label} on_change={(next) => set({ [key]: next })} />
            </__Row>
          ))}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Sound">
        <__Card>
          <__Row description="No native audio consumer is active yet" label="Notification sounds">
            <__Unavailable />
          </__Row>
          <__Row description="Volume becomes available with the native audio consumer" label="Alert volume">
            <__Unavailable />
          </__Row>
          <__Row label="Preview">
            <__Button label="Preview" on_click={on_notify} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
