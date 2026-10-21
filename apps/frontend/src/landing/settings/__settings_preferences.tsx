import { motion } from "motion/react";
import { useState } from "react";
import {
  __settings_button as __Button,
  __settings_keybind as __Keybind,
  __settings_notice as __Notice,
  __settings_notify as __Notify,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../components/layout/__settings_frame";
import { invoke_backend } from "../../lib/bridge/__bridge";
import type { application_settings } from "../../lib/settings/__store";
import { error_text, __unavailable as __Unavailable, __value as __Value } from "./__settings_common";
import type { application_page_props } from "./__settings_types";

/**begin preferences overview */
export function __preferences_overview({ application }: { application: application_settings }) {

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Current values from the application settings snapshot." label="Overview">
        <__Card>
          <__Row label="Interface motion">
            <__Value>{application.preferences.interface.motion ? "Enabled" : "Reduced"}</__Value>
          </__Row>
          <__Row label="Interface scale">
            <__Value>{`${Math.round(application.preferences.interface.scale * 100)}%`}</__Value>
          </__Row>
          <__Row label="Auto reconnect">
            <__Value>{application.preferences.behavior.auto_reconnect ? "Enabled" : "Disabled"}</__Value>
          </__Row>
          <__Row label="Menu key">
            <__Value>{application.preferences.keybinds.menu_key_enabled ? "Enabled" : "Disabled"}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin interface page */
export function __interface_page({ on_hotkey_change, queue_slider, state, update }: application_page_props) {

  const value         = state.settings.application.preferences.interface;
  const keybinds      = state.settings.application.preferences.keybinds;
  const set_interface = (patch: Partial<typeof value>) =>
    void update({ application: { preferences: { interface: patch } } });
  const set_keybinds  = (patch: Partial<typeof keybinds>) =>
    void update({ application: { preferences: { keybinds: patch } } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Appearance changes apply across every V2 surface after saving." label="Appearance">
        <__Card>
          <__Row description="Switch every V2 surface between light and dark colors" label="Theme">
            <__Select
              label     = "Theme"
              on_change = {(theme) => set_interface({ theme: theme === "Light" ? "light" : "dark" })}
              options   = {["Light", "Dark"]}
              value     = {value.theme === "light" ? "Light" : "Dark"}
            />
          </__Row>
          <__Row label="Interface scale">
            <__Slider
              label     = "Interface scale"
              max       = {1.25}
              min       = {0.75}
              on_change = {(scale) => queue_slider({ application: { preferences: { interface: { scale } } } })}
              step      = {0.05}
              suffix    = "x"
              value     = {value.scale}
            />
          </__Row>
          <__Row label="Interface opacity">
            <__Slider
              label = "Interface opacity"
              max   = {100}
              min   = {35}
              on_change={(menu_opacity) =>
                queue_slider({ application: { preferences: { interface: { menu_opacity } } } })
              }
              suffix = "%"
              value  = {value.menu_opacity}
            />
          </__Row>
          <__Row description="Reduce movement while keeping state changes immediate" label="Motion">
            <__Select
              label     = "Motion"
              on_change = {(motion) => set_interface({ motion: motion === "Full" })}
              options   = {["Full", "Reduced"]}
              value     = {value.motion ? "Full" : "Reduced"}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Window">
        <__Card>
          <__Row description="Keep A7OMIC above the Roblox window" label="Always on top">
            <__Toggle
              checked   = {value.always_on_top}
              label     = "Always on top"
              on_change = {(always_on_top) => set_interface({ always_on_top })}
            />
          </__Row>
          <__Row description="Dim the game while the menu is open" label="Background dimming">
            <__Toggle
              checked   = {value.background_dimming}
              label     = "Background dimming"
              on_change = {(background_dimming) => set_interface({ background_dimming })}
            />
          </__Row>
          <__Row label="Dimming strength">
            <__Slider
              disabled = {!value.background_dimming}
              label    = "Dimming strength"
              on_change={(dimming_strength) =>
                queue_slider({ application: { preferences: { interface: { dimming_strength } } } })
              }
              suffix = "%"
              value  = {value.dimming_strength}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup description="Click a key field, then press the replacement key." label="Shortcuts">
        <__Card>
          <__Row label="Menu key">
            <div aria-label="Menu key controls" className="flex items-center justify-end gap-2">
              <__Notify
                checked   = {keybinds.menu_key_notify}
                label     = "Menu key notification"
                on_change = {(menu_key_notify) => set_keybinds({ menu_key_notify })}
              />
              <__Select
                label     = "Menu key activation"
                on_change = {(next) => set_keybinds({ menu_key_mode: next.toLowerCase() as "hold" | "toggle" })}
                options   = {["Toggle", "Hold"]}
                value     = {keybinds.menu_key_mode === "hold" ? "Hold" : "Toggle"}
              />
              <__Keybind
                disabled = {!keybinds.menu_key_enabled}
                label    = "Menu key"
                on_change={(menu_keybind) =>
                  on_hotkey_change ? on_hotkey_change("menu", menu_keybind) : set_keybinds({ menu_keybind })
                }
                value={keybinds.menu_keybind}
              />
              <__Toggle
                checked   = {keybinds.menu_key_enabled}
                label     = "Menu key enabled"
                on_change = {(menu_key_enabled) => set_keybinds({ menu_key_enabled })}
              />
            </div>
          </__Row>
          <__Row label="Panic key">
            <div aria-label="Panic key controls" className="flex items-center justify-end gap-2">
              <__Notify
                checked   = {keybinds.panic_key_notify}
                label     = "Panic key notification"
                on_change = {(panic_key_notify) => set_keybinds({ panic_key_notify })}
              />
              <__Keybind
                disabled = {!keybinds.panic_key_enabled}
                label    = "Panic key"
                on_change={(panic_keybind) =>
                  on_hotkey_change ? on_hotkey_change("panic", panic_keybind) : set_keybinds({ panic_keybind })
                }
                value={keybinds.panic_keybind}
              />
              <__Toggle
                checked   = {keybinds.panic_key_enabled}
                label     = "Panic key enabled"
                on_change = {(panic_key_enabled) => set_keybinds({ panic_key_enabled })}
              />
            </div>
          </__Row>
          <__Row description="Enable the active menu and panic shortcuts" label="Global shortcuts">
            <__Toggle
              checked   = {keybinds.global_shortcuts}
              label     = "Global shortcuts"
              on_change = {(global_shortcuts) => set_keybinds({ global_shortcuts })}
            />
          </__Row>
          <__Row description="Allow menu shortcuts while an input is focused" label="Allow while typing">
            <__Toggle
              checked   = {keybinds.allow_while_typing}
              label     = "Allow while typing"
              on_change = {(allow_while_typing) => set_keybinds({ allow_while_typing })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin behavior page */
export function __behavior_page({ state, update }: application_page_props) {

  const value = state.settings.application.preferences.behavior;
  const set   = (patch: Partial<typeof value>) => void update({ application: { preferences: { behavior: patch } } });

  return (

    <__SettingsGroup description="Runtime behavior stays separate from game profile selection." label="Behavior">
      <__Card>
        <__Row label="Fast loading">
          <__Toggle
            checked   = {value.fast_loading}
            label     = "Fast loading"
            on_change = {(fast_loading) => set({ fast_loading })}
          />
        </__Row>
        <__Row
          description = "Reconnect when the active Roblox target disappears; does not select a game profile"
          label       = "Auto reconnect"
        >
          <__Toggle
            checked   = {value.auto_reconnect}
            label     = "Auto reconnect"
            on_change = {(auto_reconnect) => set({ auto_reconnect })}
          />
        </__Row>
        <__Row label="Auto-detect Roblox">
          <__Toggle
            checked   = {value.auto_detect_roblox}
            label     = "Auto-detect Roblox"
            on_change = {(auto_detect_roblox) => set({ auto_detect_roblox })}
          />
        </__Row>
        <__Row label="Display FPS">
          <__Toggle checked={value.display_fps} label="Display FPS" on_change={(display_fps) => set({ display_fps })} />
        </__Row>
        <__Row label="Display ping">
          <__Toggle
            checked   = {value.display_ping}
            label     = "Display ping"
            on_change = {(display_ping) => set({ display_ping })}
          />
        </__Row>
        <__Row label="Staff detection">
          <__Toggle
            checked   = {value.staff_detection}
            label     = "Staff detection"
            on_change = {(staff_detection) => set({ staff_detection })}
          />
        </__Row>
        <__Row label="Hotkey overlay">
          <__Toggle
            checked   = {value.hotkey_overlay_visible}
            label     = "Hotkey overlay"
            on_change = {(hotkey_overlay_visible) => set({ hotkey_overlay_visible })}
          />
        </__Row>
      </__Card>
    </__SettingsGroup>

  );

}

/**begin keybinds page */
export function __keybinds_page({ on_hotkey_change, state, update }: application_page_props) {

  const value = state.settings.application.preferences.keybinds;
  const set   = (patch: Partial<typeof value>) => void update({ application: { preferences: { keybinds: patch } } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="The backend rejects duplicate non-zero shortcuts." label="Global shortcuts">
        <__Card>
          <__Row description="No native shortcut consumer is active for this action" label="Open External">
            <__Unavailable />
          </__Row>
          <__Row description="No native shortcut consumer is active for this action" label="Toggle Home">
            <__Unavailable />
          </__Row>
          <__Row description="No native shortcut consumer is active for this action" label="Streamer mode">
            <__Unavailable />
          </__Row>
          <__Row description="Use the real Rescan button until a shortcut consumer is added" label="Rescan Roblox">
            <__Unavailable />
          </__Row>
          <__Row description="No transactional shortcut consumer is active yet" label="Apply active config">
            <__Unavailable />
          </__Row>
          <__Row description="No Roblox launcher command is active yet" label="Quick launch">
            <__Unavailable />
          </__Row>
          <__Row label="Menu key">
            <div aria-label="Menu key controls" className="flex items-center justify-end gap-2">
              <__Notify
                checked   = {value.menu_key_notify}
                label     = "Menu key notification"
                on_change = {(menu_key_notify) => set({ menu_key_notify })}
              />
              <__Select
                label     = "Menu key activation"
                on_change = {(next) => set({ menu_key_mode: next.toLowerCase() as "hold" | "toggle" })}
                options   = {["Toggle", "Hold"]}
                value     = {value.menu_key_mode === "hold" ? "Hold" : "Toggle"}
              />
              <__Keybind
                disabled = {!value.menu_key_enabled}
                label    = "Menu key"
                on_change={(menu_keybind) =>
                  on_hotkey_change ? on_hotkey_change("menu", menu_keybind) : set({ menu_keybind })
                }
                value={value.menu_keybind}
              />
              <__Toggle
                checked   = {value.menu_key_enabled}
                label     = "Menu key enabled"
                on_change = {(menu_key_enabled) => set({ menu_key_enabled })}
              />
            </div>
          </__Row>
          <__Row label="Panic key">
            <div aria-label="Panic key controls" className="flex items-center justify-end gap-2">
              <__Notify
                checked   = {value.panic_key_notify}
                label     = "Panic key notification"
                on_change = {(panic_key_notify) => set({ panic_key_notify })}
              />
              <__Keybind
                disabled = {!value.panic_key_enabled}
                label    = "Panic key"
                on_change={(panic_keybind) =>
                  on_hotkey_change ? on_hotkey_change("panic", panic_keybind) : set({ panic_keybind })
                }
                value={value.panic_keybind}
              />
              <__Toggle
                checked   = {value.panic_key_enabled}
                label     = "Panic key enabled"
                on_change = {(panic_key_enabled) => set({ panic_key_enabled })}
              />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Shortcut policy">
        <__Card>
          <__Row description="Allow the menu key to open the shell while editing inputs" label="Allow while typing">
            <__Toggle
              checked   = {value.allow_while_typing}
              label     = "Allow while typing"
              on_change = {(allow_while_typing) => set({ allow_while_typing })}
            />
          </__Row>
          <__Row description="Enable the active menu and panic shortcuts" label="Global shortcuts">
            <__Toggle
              checked   = {value.global_shortcuts}
              label     = "Global shortcuts"
              on_change = {(global_shortcuts) => set({ global_shortcuts })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin security page */
export function __security_page({ state, update }: application_page_props) {

  const value                              = state.settings.application.security;
  const [private_error, set_private_error] = useState<string | null>(null);
  const set                                = (patch: Partial<typeof value>) => void update({ application: { security: patch } });

  async function clear_private_data() {

    if (
      !window.confirm(
        "Clear the DPAPI saved login and local diagnostics files? Settings and saved configs will be kept."
      )
    )
      return;
    try {
      await invoke_backend("clear_private_data");
      set_private_error(null);
    } catch (error) {
      set_private_error(error_text(error));
    }

  }

  return (

    <div className="flex flex-col gap-6">
      {private_error ? (
        <__Notice
          description = {private_error}
          on_close    = {() => set_private_error(null)}
          title       = "Private data could not be cleared"
          tone        = "warning"
        />
      ) : null}
      <__SettingsGroup
        description = "Native overlay and notification protection is reported separately. The V2 control panel stays visible to capture."
        label       = "Capture protection"
      >
        <__Card>
          <__Row description="Requests native capture affinity for supported surfaces" label="Streamproof">
            <__Toggle
              checked   = {value.stream_proof}
              label     = "Streamproof"
              on_change = {(stream_proof) => set({ stream_proof })}
            />
          </__Row>
          {(["menu", "overlay", "notifications"] as const).map((surface) => {

            const status = state.streamproof?.[surface];
            const text   = !status
              ? "Waiting for native status"
              : (status.error ??
                (status.applied
                  ? status.requested
                    ? "Capture protection applied"
                    : "Capture protection off"
                  : "Not applied"));

            return (

              <__Row key={surface} label={`${surface.charAt(0).toUpperCase()}${surface.slice(1)} capture`}>
                <span className="max-w-72 text-right text-[13px] text-settings-text-secondary">{text}</span>
              </__Row>

            );

          })}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup
        description = "Stealth mode only hides the diagnostic console. It does not hide process identity or traffic."
        label       = "Stealth"
      >
        <__Card>
          <__Row label="Stealth mode">
            <__Toggle
              checked   = {value.stealth_mode}
              label     = "Stealth mode"
              on_change = {(stealth_mode) => set({ stealth_mode })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Privacy">
        <__Card>
          <__Row label="Streamer mode">
            <__Toggle
              checked   = {value.streamer_mode}
              label     = "Streamer mode"
              on_change = {(streamer_mode) => set({ streamer_mode })}
            />
          </__Row>
          <__Row label="Hide account details">
            <__Toggle
              checked   = {value.hide_account_details}
              label     = "Hide account details"
              on_change = {(hide_account_details) => set({ hide_account_details })}
            />
          </__Row>
          <__Row label="Hide player identity">
            <__Toggle
              checked   = {value.hide_player_identity}
              label     = "Hide player identity"
              on_change = {(hide_player_identity) => set({ hide_player_identity })}
            />
          </__Row>
          <__Row label="Hide server details">
            <__Toggle
              checked   = {value.hide_server_details}
              label     = "Hide server details"
              on_change = {(hide_server_details) => set({ hide_server_details })}
            />
          </__Row>
          <__Row description="Block copying player identity and debug information" label="Clipboard protection">
            <__Toggle
              checked   = {value.clipboard_protection}
              label     = "Clipboard protection"
              on_change = {(clipboard_protection) => set({ clipboard_protection })}
            />
          </__Row>
          <__Row
            description = "Remove names, IDs, addresses and paths from copied debug information"
            label       = "Redact diagnostics"
          >
            <__Toggle
              checked   = {value.redact_diagnostics}
              label     = "Redact diagnostics"
              on_change = {(redact_diagnostics) => set({ redact_diagnostics })}
            />
          </__Row>
          <__Row
            description = "Sensitive previews remain disabled while streamer mode is active"
            label       = "Sensitive notification previews"
          >
            <__Toggle
              checked   = {value.sensitive_notification_previews}
              label     = "Sensitive notification previews"
              on_change = {(sensitive_notification_previews) => set({ sensitive_notification_previews })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Private local data">
        <__Card>
          <__Row
            description = "Removes the DPAPI saved login and local diagnostics files. Settings and configs are kept."
            label       = "Clear private data"
          >
            <__Button label="Clear" on_click={() => void clear_private_data()} tone="danger" />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
