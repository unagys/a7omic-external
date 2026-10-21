export type { settings_page_id } from "./__settings_types";

import { __settings_notice as __Notice } from "../../components/controls/settings/__controls";
import { __universal_overlay as __UniversalOverlay } from "./__universal_settings";
import { __profile_page as ProfilePage } from "./__settings_profile";
import {
  __preferences_overview as PreferencesOverview,
  __interface_page as InterfacePage,
  __behavior_page as BehaviorPage,
  __keybinds_page as KeybindsPage,
  __security_page as SecurityPage
} from "./__settings_preferences";
import {
  __performance_overview as PerformanceOverview,
  __performance_alerts_page as PerformanceAlertsPage,
  __performance_runtime_page as PerformanceRuntimePage,
  __client_page as ClientPage,
  __launch_page as LaunchPage
} from "./__settings_performance";
import { __fflags_page as __FflagsPage } from "./__settings_fflags";
import { __configuration_page as ConfigurationPage } from "./__settings_configuration";
import { __notifications_page as NotificationsPage } from "./__settings_notifications";
import { __about_page as AboutPage, __design_system_page as DesignSystemPage } from "./__settings_about";
import type { settings_pages_props } from "./__settings_types";

/**begin settings pages */
export function __settings_pages({
  config_locked = false,
  flush_slider,
  on_config_loaded,
  on_hotkey_change,
  on_notify,
  page,
  queue_slider,
  retry,
  snapshot,
  update
}: settings_pages_props) {

  if (snapshot.loading)
    return (

      <__Notice
        description = "Reading the authoritative application state."
        on_close    = {() => undefined}
        title       = "Loading settings"
      />

    );
  if (!snapshot.state)
    return (

      <__Notice
        description = {snapshot.error ?? "The application state is unavailable."}
        on_close    = {() => void retry()}
        title       = "Settings unavailable"
        tone        = "warning"
      />

    );

  const props = { flush_slider, on_hotkey_change, queue_slider, state: snapshot.state, update };
  let content;

  if (page === "profile") content = <ProfilePage security={snapshot.state.settings.application.security} />;
  else if (page === "preferences") content = <PreferencesOverview application={snapshot.state.settings.application} />;
  else if (page === "preferences_interface") content = <InterfacePage {...props} />;
  else if (page === "overlay") content = <__UniversalOverlay snapshot={snapshot} update={update} />;
  else if (page === "preferences_behavior") content = <BehaviorPage {...props} />;
  else if (page === "preferences_keybinds") content = <KeybindsPage {...props} />;
  else if (page === "configuration")
    content = <ConfigurationPage locked={config_locked} on_loaded={on_config_loaded} on_notify={on_notify} />;
  else if (page === "security") content = <SecurityPage {...props} />;
  else if (page === "performance") content = <PerformanceOverview />;
  else if (page === "performance_alerts") content = <PerformanceAlertsPage {...props} />;
  else if (page === "performance_runtime") content = <PerformanceRuntimePage />;
  else if (page === "client") content = <ClientPage {...props} />;
  else if (page === "launch") content = <LaunchPage {...props} />;
  else if (page === "fflags") content = <__FflagsPage on_notify={on_notify} state={snapshot.state} update={update} />;
  else if (page === "notifications") content = <NotificationsPage on_notify={on_notify} {...props} />;
  else if (page === "designsystem") content = <DesignSystemPage />;
  else content = <AboutPage />;

  return <div className={`flex w-full flex-col gap-4 ${page === "profile" ? "h-full" : ""}`}>{content}</div>;

}
