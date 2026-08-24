import {
  RiArchiveDrawerLine,
  RiCalendarLine,
  RiCheckLine,
  RiDeleteBinLine,
  RiDiscordLine,
  RiDownloadCloud2Line,
  RiExternalLinkLine,
  RiFileSettingsLine,
  RiFlag2Line,
  RiGamepadLine,
  RiInformationLine,
  RiKeyboardBoxLine,
  RiLogoutCircleRLine,
  RiMailLine,
  RiMore2Line,
  RiNotification3Line,
  RiPaletteLine,
  RiRefreshLine,
  RiRocketLine,
  RiSearchLine,
  RiShieldKeyholeLine,
  RiUploadCloud2Line,
  RiUser3Line,
  type RemixiconComponentType,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useState } from "react";
import { __RangeSlider } from "../components/__range_slider";
import { __RequestModal } from "../components/__request_modal";
import {
  __SettingsCard as __Card,
  __SettingsFrame,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
  type settings_frame_group,
} from "../components/__settings_frame";
import {
  __SettingsButton as __ActionButton,
  __SettingsColorPicker as __ColorPicker,
  __SettingsKeybind as __Keybind,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
  __SettingsNotice as __Notice,
} from "../components/__settings_controls";

type settings_props = {

  hotkey_list_visible: boolean;
  on_close: () => void;
  on_hotkey_list_change: (visible: boolean) => void;
  on_notify: () => void;

};

type settings_page_props = {

  hotkey_list_visible: boolean;
  on_hotkey_list_change: (visible: boolean) => void;
  on_notify: () => void;
  on_open_modal: () => void;
  page: page_id;

};

type keybinds_page_props = {

  hotkey_list_visible: boolean;
  on_hotkey_list_change: (visible: boolean) => void;

};

type page_id = "about" | "appearance" | "client" | "configs" | "designsystem" | "fflags" | "keybinds" | "launch" | "notifications" | "profile" | "security" | "updates";

const __nav_groups: readonly settings_frame_group<page_id>[] = [

  {

    label: "Settings",
    items: [

      { icon: RiUser3Line, id: "profile", label: "Profile" },
      { icon: RiArchiveDrawerLine, id: "configs", label: "Configs" },
      { icon: RiShieldKeyholeLine, id: "security", label: "Security" },
      { icon: RiPaletteLine, id: "appearance", label: "Appearance" },
      { icon: RiKeyboardBoxLine, id: "keybinds", label: "Keybinds" },

    ],

  },
  {

    label: "Roblox",
    items: [

      { icon: RiFlag2Line, id: "fflags", label: "FFlags" },
      { icon: RiGamepadLine, id: "client", label: "Client" },
      { icon: RiRocketLine, id: "launch", label: "Launch" },

    ],

  },
  {

    label: "Application",
    items: [

      { icon: RiPaletteLine, id: "designsystem", label: "DesignSystem" },
      { icon: RiNotification3Line, id: "notifications", label: "Notifications" },
      { icon: RiRefreshLine, id: "updates", label: "Updates" },
      { icon: RiInformationLine, id: "about", label: "About" },

    ],

  },

] as const;

const __page_labels: Record<page_id, string> = {

  about: "About",
  appearance: "Appearance",
  client: "Roblox Client",
  configs: "Configs",
  designsystem: "DesignSystem",
  fflags: "FFlags",
  keybinds: "Keybinds",
  launch: "Launch",
  notifications: "Notifications",
  profile: "Profile",
  security: "Security",
  updates: "Updates",

};

/**begin settings */
export function __Settings({ hotkey_list_visible, on_close, on_hotkey_list_change, on_notify }: settings_props) {

  const [modal_open, set_modal_open] = useState(false);
  const [page, set_page]             = useState<page_id>("profile");

  return (

    <>
      <__SettingsFrame
        active_id={page}
        close_label="Close settings"
        dialog_label="Settings"
        groups={__nav_groups}
        layout_id="settings-sections"
        nav_label="Settings sections"
        on_close={on_close}
        on_navigate={set_page}
        overlay_label="Settings overlay"
        title={__page_labels[page]}
      >
        <__SettingsPage
          hotkey_list_visible={hotkey_list_visible}
          on_hotkey_list_change={on_hotkey_list_change}
          on_notify={on_notify}
          on_open_modal={() => set_modal_open(true)}
          page={page}
        />
      </__SettingsFrame>
      <AnimatePresence>
        {modal_open && <__RequestModal on_close={() => set_modal_open(false)} />}
      </AnimatePresence>
    </>

  );

}

function __SettingsPage({ hotkey_list_visible, on_hotkey_list_change, on_notify, on_open_modal, page }: settings_page_props) {

  if (page === "profile") return <__ProfilePage />;
  if (page === "configs") return <__ConfigsPage />;
  if (page === "security") return <__SecurityPage />;
  if (page === "appearance") return <__AppearancePage />;
  if (page === "keybinds") return <__KeybindsPage hotkey_list_visible={hotkey_list_visible} on_hotkey_list_change={on_hotkey_list_change} />;
  if (page === "fflags") return <__FflagsPage />;
  if (page === "client") return <__ClientPage />;
  if (page === "launch") return <__LaunchPage />;
  if (page === "designsystem") return <__DesignSystemPage on_notify={on_notify} on_open_modal={on_open_modal} />;
  if (page === "notifications") return <__NotificationsPage on_notify={on_notify} />;
  if (page === "updates") return <__UpdatesPage />;

  return <__AboutPage />;

}

function __SecurityPage() {

  const [streamer_mode, set_streamer_mode]     = useState(false);
  const [hide_player, set_hide_player]         = useState(false);
  const [hide_server, set_hide_server]         = useState(true);
  const [clipboard_guard, set_clipboard_guard] = useState(true);
  const [remember_device, set_remember_device] = useState(true);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup description="Control what stays hidden when you share or record your screen." label="Privacy">
        <__Card>
          <__SettingRow description="Hide account, license, server, and player details throughout the app" label="Streamer mode"><__Toggle checked={streamer_mode} label="Streamer mode" on_change={set_streamer_mode} /></__SettingRow>
          <__SettingRow description="Replace your Roblox name and avatar with neutral placeholders" label="Hide player identity"><__Toggle checked={hide_player} label="Hide player identity" on_change={set_hide_player} /></__SettingRow>
          <__SettingRow description="Mask server IDs and join information" label="Hide server details"><__Toggle checked={hide_server} label="Hide server details" on_change={set_hide_server} /></__SettingRow>
          <__SettingRow description="Clear sensitive values shortly after they are copied" label="Clipboard protection"><__Toggle checked={clipboard_guard} label="Clipboard protection" on_change={set_clipboard_guard} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Session">
        <__Card>
          <__SettingRow description="Keep this device signed in after A7omic External closes" label="Remember this device"><__Toggle checked={remember_device} label="Remember this device" on_change={set_remember_device} /></__SettingRow>
          <__SettingRow description="Review devices currently using this account" label="Active sessions"><__ActionButton label="Manage" /></__SettingRow>
          <__SettingRow description="Remove locally stored account and Roblox identifiers" label="Clear private data"><__ActionButton icon={RiDeleteBinLine} label="Clear" tone="danger" /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __ProfilePage() {

  const [profile_sync, set_profile_sync] = useState(true);

  return (

    <div className="flex w-full flex-col gap-6">
      <__Card>
        <__FieldRow icon={RiDiscordLine} label="Discord account" value="Discord User" />
        <__FieldRow icon={RiMailLine} label="Email" value="discord@a7omic.app" />
        <__FieldRow label="Display name" value="Discord User" />
        <__FieldRow date label="Access expires" value="In 30 days" />
      </__Card>
      <__SettingsGroup label="Account">
        <__Card>
          <__SettingRow label="A7omic account"><__ActionButton icon={RiExternalLinkLine} label="Manage" /></__SettingRow>
          <__SettingRow description="Keep profile details and preferences consistent across devices" label="Profile sync"><__Toggle checked={profile_sync} label="Profile sync" on_change={set_profile_sync} /></__SettingRow>
          <__SettingRow label="Device ID"><span className="flex h-8 w-[202px] items-center truncate rounded-[10px] bg-settings-tertiary px-2 text-[14px] leading-5 text-settings-text-secondary">a7mc-desktop</span></__SettingRow>
          <__SettingRow label="Log out from all devices"><__ActionButton icon={RiLogoutCircleRLine} label="Log out" /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __FflagsPage() {

  const [apply_on_launch, set_apply_on_launch] = useState(true);
  const [keep_backup, set_keep_backup]         = useState(true);
  const [safe_only, set_safe_only]             = useState(true);
  const [fullscreen, set_fullscreen]           = useState(false);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup description="The Roblox FastFlag set currently managed by A7omic External." label="Active profile">
        <__Card>
          <__SettingRow description="18 flags enabled" label="Performance"><__Select label="Active" options={["Active", "Preview", "Disabled"]} /></__SettingRow>
          <__SettingRow description="Open the full flag list and edit values" label="Flag editor"><__ActionButton icon={RiFileSettingsLine} label="Open editor" /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Apply behavior">
        <__Card>
          <__SettingRow description="Apply the selected FFlag profile before Roblox starts" label="Apply on launch"><__Toggle checked={apply_on_launch} label="Apply on launch" on_change={set_apply_on_launch} /></__SettingRow>
          <__SettingRow description="Save the current ClientAppSettings before making changes" label="Keep a backup"><__Toggle checked={keep_backup} label="Keep a backup" on_change={set_keep_backup} /></__SettingRow>
          <__SettingRow description="Block flags known to cause crashes or login issues" label="Verified flags only"><__Toggle checked={safe_only} label="Verified flags only" on_change={set_safe_only} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Quick flags">
        <__Card>
          <__SettingRow label="FPS limit"><__Select label="120 FPS" options={["60 FPS", "120 FPS", "240 FPS", "Uncapped"]} /></__SettingRow>
          <__SettingRow label="Graphics renderer"><__Select label="Automatic" options={["Automatic", "Direct3D 11", "Vulkan"]} /></__SettingRow>
          <__SettingRow description="Use Roblox fullscreen optimizations when supported" label="Fullscreen optimizations"><__Toggle checked={fullscreen} label="Fullscreen optimizations" on_change={set_fullscreen} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __ConfigsPage() {

  const __reduced_motion = useReducedMotion();

  return (

    <div className="flex w-full flex-col gap-6">
      <motion.button
        className="grid h-[126px] w-full cursor-pointer place-items-center rounded-2xl border border-dashed border-settings-border bg-settings-secondary text-center outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
        whileHover={{ backgroundColor: "lab(15.204% 0 -0.00000596046)", borderColor: "lab(48.496% 0 0)" }}
        whileTap={{ scale: __reduced_motion ? 1 : 0.995 }}
      >
        <span className="grid place-items-center gap-2">
          <span className="grid size-10 place-items-center rounded-full bg-settings-tertiary text-settings-text-secondary"><RiUploadCloud2Line aria-hidden="true" className="size-5" /></span>
          <span className="text-[14px] leading-5 text-settings-text-secondary">Drop a config here or <span className="text-[#5790f7]">browse files</span></span>
          <span className="text-[13px] leading-[18px] text-settings-text-tertiary">JSON and TXT configs up to 8 MB</span>
        </span>
      </motion.button>
      <div className="overflow-hidden rounded-2xl border border-settings-separator bg-settings-secondary">
        <div className="flex h-16 items-center gap-2 border-b border-settings-separator px-3">
          <div className="mr-auto">
            <p className="m-0 text-[13px] leading-[18px] text-settings-text-secondary">Saved locally</p>
            <p className="m-0 text-[14px] leading-5">5 configs</p>
          </div>
          <__Select label="All configs" options={["All configs", "Roblox", "External"]} />
          <__Select label="Modified" options={["Modified", "Newest", "Oldest"]} />
          <label className="flex h-8 w-[150px] items-center gap-1.5 rounded-[10px] bg-settings-tertiary px-2 text-settings-text-secondary">
            <RiSearchLine aria-hidden="true" className="size-4" />
            <input aria-label="Search configs" className="min-w-0 flex-1 border-0 bg-transparent text-[14px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-secondary" placeholder="Search" />
          </label>
        </div>
        <div className="grid h-10 grid-cols-[26px_1.4fr_1fr_0.7fr_84px] items-center px-3 text-[13px] leading-[18px] text-settings-text-secondary">
          <span className="size-3.5 rounded-[4px] border border-settings-border" />
          <span>Config name</span><span>Modified</span><span>Size</span><span>Actions</span>
        </div>
        <__ConfigRow name="default.json" size="24 KB" />
        <__ConfigRow name="streamer.json" selected size="12 KB" />
        <__ConfigRow name="performance.json" size="6 KB" />
        <__ConfigRow name="visuals.json" selected size="18 KB" />
        <__ConfigRow name="backup.json" size="8 KB" />
      </div>
    </div>

  );

}

function __AppearancePage() {

  const [background_dimming, set_background_dimming] = useState(true);
  const [dimming_strength, set_dimming_strength]      = useState(58);
  const [interface_motion, set_interface_motion]      = useState(true);
  const [compact_dock, set_compact_dock]              = useState(false);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Interface">
        <__Card>
          <__SettingRow description="Choose how A7omic External follows your system appearance" label="Theme"><__Select label="System" options={["System", "Dark", "Light"]} /></__SettingRow>
          <__SettingRow description="Adjust the size of panels, controls, and text" label="Interface scale"><__Select label="100%" options={["90%", "100%", "110%"]} /></__SettingRow>
          <__SettingRow description="Use smooth panel and control transitions" label="Interface motion"><__Toggle checked={interface_motion} label="Interface motion" on_change={set_interface_motion} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Home">
        <__Card>
          <__SettingRow description="Darken the wallpaper behind active panels" label="Background dimming"><__Toggle checked={background_dimming} label="Background dimming" on_change={set_background_dimming} /></__SettingRow>
          <__SettingRow description="Control how much the wallpaper is darkened" label="Dimming strength"><__Slider disabled={!background_dimming} label="Dimming strength" on_change={set_dimming_strength} value={dimming_strength} /></__SettingRow>
          <__SettingRow description="Use less horizontal space for the bottom navigation" label="Compact dock"><__Toggle checked={compact_dock} label="Compact dock" on_change={set_compact_dock} /></__SettingRow>
          <__SettingRow description="Use the current desktop wallpaper behind the interface" label="Wallpaper"><__Select label="Desktop" options={["Desktop", "Built in", "Solid color"]} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __KeybindsPage({ hotkey_list_visible, on_hotkey_list_change }: keybinds_page_props) {

  const [global_keybinds, set_global_keybinds]       = useState(true);
  const [allow_while_typing, set_allow_while_typing] = useState(false);
  const [open_external, set_open_external]           = useState("K");
  const [toggle_home, set_toggle_home]               = useState("Home");
  const [streamer_mode, set_streamer_mode]           = useState("Ctrl+Shift+S");
  const [rescan_roblox, set_rescan_roblox]           = useState("R");
  const [apply_config, set_apply_config]             = useState("Ctrl+Enter");
  const [quick_launch, set_quick_launch]             = useState("F6");

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Hotkey overlay">
        <__Card>
          <__SettingRow description="Show active feature shortcuts as a compact overlay" label="Hotkey list"><__Toggle checked={hotkey_list_visible} label="Hotkey list" on_change={on_hotkey_list_change} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup description="Click a shortcut, then press the replacement keys." label="Global shortcuts">
        <__Card>
          <__SettingRow description="Show or hide A7omic External from anywhere" label="Open External"><__Keybind label="Open External" on_change={set_open_external} value={open_external} /></__SettingRow>
          <__SettingRow description="Return to the External home dashboard" label="Toggle Home"><__Keybind label="Toggle Home" on_change={set_toggle_home} value={toggle_home} /></__SettingRow>
          <__SettingRow description="Hide sensitive account and Roblox details" label="Streamer mode"><__Keybind label="Streamer mode" on_change={set_streamer_mode} value={streamer_mode} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Roblox shortcuts">
        <__Card>
          <__SettingRow label="Rescan Roblox"><__Keybind label="Rescan Roblox" on_change={set_rescan_roblox} value={rescan_roblox} /></__SettingRow>
          <__SettingRow label="Apply active config"><__Keybind label="Apply active config" on_change={set_apply_config} value={apply_config} /></__SettingRow>
          <__SettingRow label="Quick launch"><__Keybind label="Quick launch" on_change={set_quick_launch} value={quick_launch} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Behavior">
        <__Card>
          <__SettingRow description="Keep shortcuts active while External is in the background" label="Global keybinds"><__Toggle checked={global_keybinds} label="Global keybinds" on_change={set_global_keybinds} /></__SettingRow>
          <__SettingRow description="Allow shortcuts while a text field is focused" label="Allow while typing"><__Toggle checked={allow_while_typing} label="Allow while typing" on_change={set_allow_while_typing} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __ClientPage() {

  const [auto_detect, set_auto_detect]     = useState(true);
  const [process_watch, set_process_watch] = useState(true);
  const [client_logs, set_client_logs]     = useState(false);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Installation">
        <__Card>
          <__SettingRow description="Automatically find the installed Roblox Player" label="Roblox location"><__ActionButton label="Auto detected" /></__SettingRow>
          <__SettingRow description="Choose which Roblox release channel External should use" label="Release channel"><__Select label="Live" options={["Live", "Beta", "Custom"]} /></__SettingRow>
          <__SettingRow description="Detect Roblox again if the installation moves" label="Auto detect client"><__Toggle checked={auto_detect} label="Auto detect client" on_change={set_auto_detect} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Connection">
        <__Card>
          <__SettingRow description="Keep player and server details in sync while Roblox is open" label="Watch Roblox process"><__Toggle checked={process_watch} label="Watch Roblox process" on_change={set_process_watch} /></__SettingRow>
          <__SettingRow description="Keep local client logs for troubleshooting" label="Client logs"><__Toggle checked={client_logs} label="Client logs" on_change={set_client_logs} /></__SettingRow>
          <__SettingRow description="Run Roblox detection again" label="Client status"><__ActionButton icon={RiRefreshLine} label="Rescan" /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __LaunchPage() {

  const [apply_config, set_apply_config]     = useState(true);
  const [minimize_after, set_minimize_after] = useState(true);
  const [restore_server, set_restore_server] = useState(false);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Launch behavior">
        <__Card>
          <__SettingRow description="Choose how Roblox is opened from A7omic External" label="Launch mode"><__Select label="Standard" options={["Standard", "Quick launch", "Ask every time"]} /></__SettingRow>
          <__SettingRow description="Apply the selected External config before Roblox starts" label="Apply active config"><__Toggle checked={apply_config} label="Apply active config" on_change={set_apply_config} /></__SettingRow>
          <__SettingRow description="Hide A7omic External after Roblox opens successfully" label="Minimize after launch"><__Toggle checked={minimize_after} label="Minimize after launch" on_change={set_minimize_after} /></__SettingRow>
          <__SettingRow description="Attempt to reconnect to the last detected server" label="Restore last server"><__Toggle checked={restore_server} label="Restore last server" on_change={set_restore_server} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Join links">
        <__Card>
          <__SettingRow description="Handle Roblox join links through A7omic External" label="Default join handler"><__Select label="External" options={["External", "Roblox", "Ask every time"]} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __DesignSystemPage({ on_notify, on_open_modal }: { on_notify: () => void; on_open_modal: () => void }) {

  const [color, set_color]             = useState("#478AF7");
  const [enabled, set_enabled]         = useState(true);
  const [keybind, set_keybind]         = useState("⌘+K");
  const [notice_open, set_notice_open] = useState(true);
  const [price_range, set_price_range] = useState<readonly [number, number]>([25, 75]);
  const [volume, set_volume]           = useState(45);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Feedback">
        <__Card>
          <__SettingRow description="Open the request limit dialog over the current screen" label="Modal"><__ActionButton label="Open modal" on_click={on_open_modal} /></__SettingRow>
          <__SettingRow description="Show the desktop notification stack" label="Notification"><__ActionButton icon={RiNotification3Line} label="Show notification" on_click={on_notify} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Controls">
        <__Card>
          <__SettingRow description="Standard enabled and disabled state" label="Toggle"><__Toggle checked={enabled} label="Design system toggle" on_change={set_enabled} /></__SettingRow>
          <__SettingRow description="Single-choice menu rendered above the settings frame" label="Select"><__Select label="Default" options={["Default", "Compact", "Comfortable"]} /></__SettingRow>
          <__SettingRow description="Spectrum, hue, HEX, and preset color selection" label="Color picker"><__ColorPicker label="Design system color" on_change={set_color} value={color} /></__SettingRow>
          <__SettingRow description="Click and press a new shortcut" label="Keybind"><__Keybind label="Design system keybind" on_change={set_keybind} value={keybind} /></__SettingRow>
          <__SettingRow description="Standard single-value range control" label="Slider"><__Slider label="Design system volume" on_change={set_volume} value={volume} /></__SettingRow>
          <__SettingRow description="Two independent values with labels shown only while interacting" label="Dual-value slider">
            <div className="flex h-12 items-end">
              <__RangeSlider label="Price range" on_change={set_price_range} prefix="$" show_value value={price_range} />
            </div>
          </__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Buttons">
        <__Card>
          <__SettingRow description="Default and destructive action treatments" label="Actions">
            <span className="flex items-center gap-2">
              <__ActionButton label="Default" />
              <__ActionButton label="Danger" tone="danger" />
            </span>
          </__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup action={!notice_open ? <__ActionButton label="Show notice" on_click={() => set_notice_open(true)} /> : undefined} label="Status">
        <AnimatePresence initial={false}>
          {notice_open && <__Notice description="This is the shared inline feedback treatment." on_close={() => set_notice_open(false)} title="Design system notice" />}
        </AnimatePresence>
      </__SettingsGroup>
    </div>

  );

}

function __NotificationsPage({ on_notify }: { on_notify: () => void }) {

  const [client_status, set_client_status] = useState(true);
  const [config_status, set_config_status] = useState(true);
  const [update_alerts, set_update_alerts] = useState(true);
  const [sounds, set_sounds]               = useState(false);
  const [volume, set_volume]               = useState(35);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Preview">
        <__Card>
          <__SettingRow description="Show the notification stack at the top-right of this window" label="Desktop preview"><__ActionButton label="Show preview" on_click={on_notify} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Desktop notifications">
        <__Card>
          <__SettingRow description="Notify when Roblox connects, disconnects, or changes server" label="Client status"><__Toggle checked={client_status} label="Client status" on_change={set_client_status} /></__SettingRow>
          <__SettingRow description="Notify after configs and FFlags are applied" label="Config activity"><__Toggle checked={config_status} label="Config activity" on_change={set_config_status} /></__SettingRow>
          <__SettingRow description="Notify when a new External version is ready" label="Update alerts"><__Toggle checked={update_alerts} label="Update alerts" on_change={set_update_alerts} /></__SettingRow>
          <__SettingRow description="Play a short sound for important notifications" label="Notification sounds"><__Toggle checked={sounds} label="Notification sounds" on_change={set_sounds} /></__SettingRow>
          <__SettingRow description="Adjust the volume used by External alerts" label="Alert volume"><__Slider disabled={!sounds} label="Alert volume" on_change={set_volume} value={volume} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __UpdatesPage() {

  const [automatic_updates, set_automatic_updates] = useState(true);
  const [roblox_data, set_roblox_data]             = useState(true);

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="A7omic External">
        <__Card>
          <__SettingRow description="Version 1.0.0 · You are up to date" label="Application update"><__ActionButton icon={RiDownloadCloud2Line} label="Check now" /></__SettingRow>
          <__SettingRow description="Install stable External updates when the app closes" label="Automatic updates"><__Toggle checked={automatic_updates} label="Automatic updates" on_change={set_automatic_updates} /></__SettingRow>
          <__SettingRow description="Choose the update stream used by this installation" label="Update channel"><__Select label="Stable" options={["Stable", "Preview"]} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Roblox data">
        <__Card>
          <__SettingRow description="Keep verified FFlag definitions and client metadata current" label="Background data updates"><__Toggle checked={roblox_data} label="Background data updates" on_change={set_roblox_data} /></__SettingRow>
          <__SettingRow description="Last checked just now" label="Flag database"><__ActionButton icon={RiRefreshLine} label="Refresh" /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __AboutPage() {

  return (

    <div className="flex w-full flex-col gap-6">
      <__SettingsGroup label="Version information">
        <__Card>
          <__SettingRow description="Waiting for the Roblox client" label="Roblox Version"><span className="text-[14px] leading-5 text-settings-text-secondary">Not detected</span></__SettingRow>
          <__SettingRow description="Stable channel · build a7mc-100" label="A7omic Version"><span className="text-[14px] leading-5 text-settings-text-secondary">1.0.0</span></__SettingRow>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Application">
        <__Card>
          <__SettingRow description="Copy information useful for troubleshooting" label="Diagnostics"><__ActionButton label="Copy report" /></__SettingRow>
          <__SettingRow label="Privacy policy"><__ActionButton icon={RiExternalLinkLine} label="Open" /></__SettingRow>
          <__SettingRow label="Open-source licenses"><__ActionButton icon={RiExternalLinkLine} label="View" /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __FieldRow({ date = false, icon: __FieldIcon, label, value }: { date?: boolean; icon?: RemixiconComponentType; label: string; value: string }) {

  return (

    <label className="flex min-h-[52px] w-full items-center justify-between gap-4 border-b border-settings-separator py-2.5 pr-2.5 last:border-b-0">
      <span className="min-w-0 flex-1 truncate text-[14px] leading-5 text-settings-text-primary">{label}</span>
      {date ? (

        <motion.button className="flex h-8 w-[202px] cursor-pointer items-center justify-between rounded-lg border border-settings-border bg-settings-primary px-2 text-[14px] leading-5 font-medium text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]" type="button" whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)" }} whileTap={{ scale: 0.99 }}>
          <span>{value}</span>
          <RiCalendarLine aria-hidden="true" className="size-[18px]" />
        </motion.button>

      ) : (

        <span className="relative block w-[202px]">
          {__FieldIcon && <__FieldIcon aria-hidden="true" className="absolute top-1/2 left-2 size-[18px] -translate-y-1/2 text-settings-text-secondary" />}
          <input className={`h-8 w-full rounded-[10px] border-0 bg-settings-tertiary px-2 text-[14px] leading-5 text-settings-text-primary outline-none focus:ring-2 focus:ring-[#478af7] ${__FieldIcon ? "pl-8" : ""}`} defaultValue={value} />
        </span>

      )}
    </label>

  );

}

function __ConfigRow({ name, selected = false, size }: { name: string; selected?: boolean; size: string }) {

  const [checked, set_checked] = useState(selected);

  return (

    <div className="grid h-[53px] grid-cols-[26px_1.4fr_1fr_0.7fr_84px] items-center border-t border-settings-separator px-3 text-[13px] leading-[18px] text-settings-text-secondary">
      <motion.button aria-label={`Select ${name}`} aria-pressed={checked} className={`grid size-4 cursor-pointer place-items-center rounded-[4px] border ${checked ? "border-[#5790f7] bg-[#5790f7] text-white" : "border-settings-border bg-settings-tertiary text-transparent"}`} onClick={() => set_checked(!checked)} type="button" whileTap={{ scale: 0.9 }}><RiCheckLine aria-hidden="true" className="size-3" /></motion.button>
      <span className="flex min-w-0 items-center gap-2 truncate text-settings-text-primary"><RiFileSettingsLine aria-hidden="true" className="size-4 shrink-0 text-[#78a4fb]" />{name}</span>
      <span>Today</span>
      <span>{size}</span>
      <span className="flex gap-1">
        <motion.button aria-label={`Delete ${name}`} className="grid size-8 cursor-pointer place-items-center rounded-lg border border-settings-border bg-settings-primary text-settings-text-primary" type="button" whileHover={{ backgroundColor: "lab(27.036% 0 0)" }} whileTap={{ scale: 0.94 }}><RiDeleteBinLine aria-hidden="true" className="size-4" /></motion.button>
        <motion.button aria-label={`More actions for ${name}`} className="grid size-8 cursor-pointer place-items-center rounded-lg border border-settings-border bg-settings-primary text-settings-text-secondary" type="button" whileHover={{ backgroundColor: "lab(27.036% 0 0)", color: "lab(98.26% 0 0)" }} whileTap={{ scale: 0.94 }}><RiMore2Line aria-hidden="true" className="size-[18px]" /></motion.button>
      </span>
    </div>

  );

}
