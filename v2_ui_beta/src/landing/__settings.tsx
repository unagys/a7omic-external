import {
  RiArchiveDrawerLine,
  RiDashboardLine,
  RiFlag2Line,
  RiGamepadLine,
  RiInformationLine,
  RiKeyboardBoxLine,
  RiNotification3Line,
  RiPaletteLine,
  RiPulseLine,
  RiRefreshLine,
  RiRocketLine,
  RiSettings3Line,
  RiShieldKeyholeLine,
  RiTerminalBoxLine,
  RiUser3Line,
} from "@remixicon/react";
import { useEffect, useMemo, useState, useSyncExternalStore } from "react";

import { __SettingsFrame, type settings_frame_group } from "../components/__settings_frame";
import {
  create_settings_port,
  create_settings_store,
  type settings_store,
} from "../lib/__settings_state";
import { __SettingsPages, type settings_page_id } from "./__settings_pages";

type settings_props = {

  hotkey_list_visible: boolean;
  on_close: () => void;
  on_hotkey_list_change: (visible: boolean) => void;
  on_notify: () => void;
  manage_store?: boolean;
  store?: settings_store;

};

const __base_nav_groups: readonly settings_frame_group<settings_page_id>[] = [

  {

    label: "Settings",
    items: [

      { icon: RiUser3Line, id: "profile", label: "Profile" },
      {

        children: [

          { icon: RiDashboardLine, id: "preferences", label: "Overview" },
          { icon: RiPaletteLine, id: "preferences_interface", label: "Interface" },
          { icon: RiSettings3Line, id: "preferences_behavior", label: "Behavior" },
          { icon: RiKeyboardBoxLine, id: "preferences_keybinds", label: "Keybinds" },

        ],
        icon: RiSettings3Line,
        id: "preferences",
        label: "Preferences",

      },
      { icon: RiArchiveDrawerLine, id: "configuration", label: "Configuration" },
      { icon: RiShieldKeyholeLine, id: "security", label: "Security" },
      {

        children: [

          { icon: RiDashboardLine, id: "performance", label: "Overview" },
          { icon: RiPulseLine, id: "performance_alerts", label: "Alerts" },
          { icon: RiTerminalBoxLine, id: "performance_runtime", label: "Runtime" },

        ],
        icon: RiPulseLine,
        id: "performance",
        label: "Performance",

      },

    ],

  },
  {

    label: "Roblox",
    items: [

      { icon: RiGamepadLine, id: "client", label: "Client" },
      { icon: RiRocketLine, id: "launch", label: "Launch" },
      { icon: RiFlag2Line, id: "fflags", label: "FFlags" },

    ],

  },
  {

    label: "Application",
    items: [

      { icon: RiNotification3Line, id: "notifications", label: "Notifications" },
      { icon: RiTerminalBoxLine, id: "diagnostics", label: "Diagnostics" },
      { icon: RiRefreshLine, id: "updates", label: "Updates" },
      { icon: RiInformationLine, id: "about", label: "About" },

    ],

  },

] as const;

const __page_labels: Record<settings_page_id, string> = {

  about: "About",
  client: "Roblox Client",
  configuration: "Configuration",
  designsystem: "Design System",
  diagnostics: "Diagnostics",
  fflags: "FFlags",
  launch: "Launch",
  notifications: "Notifications",
  performance: "Performance Overview",
  performance_alerts: "Performance Alerts",
  performance_runtime: "Runtime Performance",
  preferences: "Preferences",
  preferences_behavior: "Behavior",
  preferences_interface: "Interface",
  preferences_keybinds: "Keybinds",
  profile: "Profile",
  security: "Security",
  updates: "Updates",

};

function with_developer_route(groups: readonly settings_frame_group<settings_page_id>[]) {

  if (!import.meta.env.DEV) return groups;

  return groups.map((group) => group.label !== "Application" ? group : {

    ...group,
    items: [...group.items, { icon: RiPaletteLine, id: "designsystem" as const, label: "Design System" }],

  });

}

/**begin settings */
export function __Settings({ hotkey_list_visible, manage_store = true, on_close, on_hotkey_list_change, on_notify, store: supplied_store }: settings_props) {

  const [store] = useState(() => supplied_store ?? create_settings_store(create_settings_port()));
  const [page, set_page] = useState<settings_page_id>("profile");
  const snapshot = useSyncExternalStore(store.subscribe, store.get_snapshot, store.get_snapshot);
  const groups = useMemo(() => with_developer_route(__base_nav_groups), []);

  useEffect(() => {

    if (!manage_store) return;
    void store.start();
    return store.stop;

  }, [manage_store, store]);

  useEffect(() => {

    const visible = snapshot.state?.settings.application.preferences.behavior.hotkey_overlay_visible;

    if (visible !== undefined && visible !== hotkey_list_visible) on_hotkey_list_change(visible);

  }, [hotkey_list_visible, on_hotkey_list_change, snapshot.state]);

  async function close() {

    await store.flush_slider();
    on_close();

  }

  return (

    <__SettingsFrame
      active_id={page}
      close_label="Close settings"
      dialog_label="Settings"
      groups={groups}
      layout_id="settings-sections"
      nav_label="Settings sections"
      on_close={() => void close()}
      on_navigate={set_page}
      overlay_label="Settings overlay"
      reduced_motion={snapshot.state?.settings.application.preferences.interface.motion === false}
      title={__page_labels[page]}
    >
      <__SettingsPages
        flush_slider={store.flush_slider}
        on_notify={on_notify}
        page={page}
        queue_slider={store.queue_slider}
        retry={store.retry}
        snapshot={snapshot}
        update={store.update}
      />
    </__SettingsFrame>

  );

}
