import { act, fireEvent, render, waitFor, within } from "@testing-library/react";
import { Profiler } from "react";
import { describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  __violence_district_defaults,
  create_settings_store,
  merge_settings,
  type app_state,
  type settings_port
} from "../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../src/lib/__universal";
import { __assist_defaults } from "../../../../src/lib/__bladeball";
import { __settings as __Settings } from "../../../../src/landing/settings/__settings";

function state(): app_state {

  const affinity = { affinity: 17, applied: true, error: null, requested: true };

  return {
    state_epoch: "test",
    state_revision: 1,
    connection: "searching",
    error: null,
    menu_open: true,
    notification_receipt: {
      focused: false,
      notification_id: null,
      observed_at_ms: null,
      reason: null,
      source_key: null,
      source_sequence: null,
      status: "idle",
      visible: false
    },
    player_mods_state: {
      camera_fov_applied: false,
      fall_guard_ready: false,
      fly_applied: false,
      foreground: false,
      jump_applied: false,
      jump_power_applied: false,
      last_error: null,
      noclip_applied: false,
      requested_jump: "disabled",
      spinbot_applied: false,
      status: "",
      stun_applied: false,
      updated_at_ms: 0,
      walkspeed_applied: false,
      writes: 0
    },
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {
      application: structuredClone(__application_defaults),
      assist: structuredClone(__assist_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults)
    },
    settings_revision: 3,
    streamproof: { menu: affinity, notifications: affinity, overlay: affinity },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null
  };

}

it("does not render settings for unrelated runtime receipts", async () => {

  const initial = state();
  let publish: ((state: app_state) => void) | undefined;
  const store = create_settings_store({
    get_state: async () => initial,
    subscribe: async (listener) => {

      publish = listener;
      return () => undefined;

    },
    update_settings: async () => initial
  });
  await store.start();

  const commits = vi.fn();
  const view    = render(
    <Profiler id="settings" onRender={commits}>
      <__Settings
        hotkey_list_visible
        manage_store          = {false}
        on_close              = {() => undefined}
        on_hotkey_list_change = {() => undefined}
        on_notify             = {() => undefined}
        store                 = {store}
      />
    </Profiler>
  );
  await act(async () => {

    await Promise.resolve();

  });
  commits.mockClear();
  for (let index = 2; index <= 101; index++) {
    act(() =>
      publish?.({
        ...initial,
        state_revision: index,
        player_mods_state: { ...initial.player_mods_state, updated_at_ms: index, writes: index }
      })
    );
  }
  expect(commits).toHaveBeenCalledTimes(0);
  act(() => publish?.({ ...initial, state_revision: 102, connection: "attached", target_pid: 42 }));
  expect(commits).toHaveBeenCalledTimes(1);
  view.unmount();
  store.stop();

});

function render_settings(current = state()) {

  const on_notify = vi.fn();
  const port: settings_port = {

    get_state: vi.fn().mockResolvedValue(current),
    subscribe: vi.fn(async () => () => undefined),
    update_settings: vi.fn(async (patch) => {

      current = {
        ...current,
        settings: merge_settings(current.settings, patch),
        settings_revision: current.settings_revision + 1,
        state_revision: current.state_revision + 1
      };
      return current;

    })

  };

  const view = render(
    <__Settings
      hotkey_list_visible
      on_close              = {vi.fn()}
      on_hotkey_list_change = {vi.fn()}
      on_notify             = {on_notify}
      store                 = {create_settings_store(port)}
    />
  );

  return { on_notify, port, view };

}

describe("v2 settings", () => {

  it("opens on the real profile surface and routes directly to interface settings", async () => {

    const { view } = render_settings();
    const page     = within(view.container);

    expect(await page.findByRole("region", { name: "Account profile" })).toBeTruthy();
    fireEvent.click(page.getByRole("button", { name: "Interface" }));

    expect(await page.findByRole("heading", { name: "Interface", level: 2 })).toBeTruthy();

  });

  it("keeps the functional sidebar sections without settings search", async () => {

    const { view } = render_settings();
    const page     = within(view.container);
    await page.findByRole("region", { name: "Account profile" });
    const navigation_element = page.getByRole("navigation", { name: "Settings sections" });
    const navigation         = within(navigation_element);

    expect(navigation.queryByRole("textbox")).toBeNull();
    expect(navigation.getByText("Settings")).toBeTruthy();
    expect(navigation.getByText("Roblox")).toBeTruthy();
    expect(navigation.getByText("Application")).toBeTruthy();
    expect(
      navigation.getByRole("button", { name: "Profile" }).querySelector('[style*="central-icons-fill/user.svg"]')
    ).toBeTruthy();
    expect(
      navigation
        .getByRole("button", { name: "Interface" })
        .querySelector('[style*="central-icons-fill/studio-display.svg"]')
    ).toBeTruthy();
    expect(
      navigation.getByRole("button", { name: "Overlay" }).querySelector('[style*="central-icons-fill/eye-open.svg"]')
    ).toBeTruthy();
    expect(
      navigation
        .getByRole("button", { name: "Configuration" })
        .querySelector('[style*="central-icons-fill/drawer-2.svg"]')
    ).toBeTruthy();
    expect(
      navigation
        .getByRole("button", { name: "Security" })
        .querySelector('[style*="central-icons-fill/shield-keyhole.svg"]')
    ).toBeTruthy();
    expect(
      navigation.getByRole("button", { name: "Alerts" }).querySelector('[style*="central-icons-fill/bubble-alert.svg"]')
    ).toBeTruthy();
    expect(
      navigation.getByRole("button", { name: "Client" }).querySelector('[style*="central-icons-fill/gamepad.svg"]')
    ).toBeTruthy();
    expect(
      navigation.getByRole("button", { name: "FFlags" }).querySelector('[style*="central-icons-fill/flag-2.svg"]')
    ).toBeTruthy();
    expect(
      navigation.getByRole("button", { name: "About" }).querySelector('[style*="central-icons-fill/info-simple.svg"]')
    ).toBeTruthy();
    expect(navigation.queryByRole("img")).toBeNull();
    expect(navigation_element.querySelector("svg")).toBeNull();

  });

  it("does not invent account identity or an active session in preview mode", async () => {

    const { view } = render_settings();
    const page     = within(view.container);

    const profile = await page.findByRole("region", { name: "Account profile" });
    const content = within(profile);

    expect(content.getByText("A7OMIC Account")).toBeTruthy();
    expect(content.getByText("Profile unavailable")).toBeTruthy();
    expect(content.getByText("Discord ID")).toBeTruthy();
    expect(page.getByText("Session since")).toBeTruthy();
    expect(content.getByText("Session expires")).toBeTruthy();
    expect(content.queryByText("Streak")).toBeNull();
    expect(content.getByText("Status")).toBeTruthy();
    expect(content.getByText("Actions")).toBeTruthy();
    expect(content.getByText("License Key")).toBeTruthy();
    expect(content.getByText("A7OMIC")).toBeTruthy();
    const discord  = content.getByRole("link", { name: "Join A7OMIC Discord" });
    const show_key = content.getByRole("button", { name: "Show key" });

    expect(discord).toHaveAttribute("href", "https://discord.gg/getsades");
    expect(discord).toHaveAttribute("target", "_blank");
    expect(within(discord).getByText("Join", { exact: true })).toBeTruthy();
    expect(content.getByRole("button", { name: "Sign out" })).toBeTruthy();
    expect(show_key).toHaveClass("bg-transparent", "border-0");
    expect(show_key.className).not.toContain("rounded");
    expect(content.getByText("End session")).toHaveClass("text-[#e77777]");
    expect(content.getByRole("img", { name: "A7OMIC Account default avatar" })).toBeTruthy();
    expect(show_key).toBeDisabled();
    expect(content.queryByText("Active", { exact: true })).toBeNull();
    const credits = content.getByRole("contentinfo", { name: "Profile credits" });

    expect(within(credits).getByText("© 2026 A7OMIC — Backed by 7Conductor")).toBeTruthy();
    expect(within(credits).getByText("UI Made by Tibo")).toBeTruthy();
    expect(profile.querySelector('[style*="central-icons-fill/people-id-card.svg"]')).toBeTruthy();
    expect(profile.querySelector('[style*="central-icons-fill/calendar-clock.svg"]')).toBeTruthy();
    expect(profile.querySelector('[style*="central-icons-fill/hourglass.svg"]')).toBeTruthy();
    expect(profile.querySelector('[style*="central-icons-fill/fire-1.svg"]')).toBeNull();
    expect(discord.querySelector('[style*="central-icons-fill/discord.svg"]')).toBeTruthy();
    expect(discord.querySelector('[style*="central-icons-fill/arrow-out-of-box.svg"]')).toBeTruthy();
    expect(page.queryByText("Session ID")).toBeNull();
    expect(page.queryByText("Clear saved login")).toBeNull();
    expect(page.queryByText("Sign out all devices")).toBeNull();

  });

  it("stages working interface preferences and shortcuts", async () => {

    const { port, view } = render_settings();
    const page           = within(view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Interface" }));

    expect(await page.findByText("Appearance")).toBeTruthy();
    expect(page.getByRole("slider", { name: "Interface scale" })).toBeTruthy();
    expect(page.getByRole("slider", { name: "Interface opacity" })).toBeTruthy();
    expect(page.getByRole("switch", { name: "Always on top" })).toHaveAttribute("aria-checked", "true");
    expect(page.queryByRole("switch", { name: "Hotkey overlay" })).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Theme" }));
    fireEvent.click(within(document.body).getByRole("option", { name: "Light" }));
    expect(document.documentElement.dataset.v2Theme).toBe("light");
    fireEvent.click(page.getByRole("switch", { name: "Global shortcuts" }));
    fireEvent.click(page.getByRole("button", { name: "Menu key: ;" }));
    fireEvent.keyDown(window, { code: "KeyK", key: "k" });

    expect(page.getByRole("button", { name: "Menu key: K" })).toBeTruthy();
    const actions = page.getByRole("contentinfo", { name: "Unsaved settings actions" });
    const undo    = within(actions).getByRole("button", { name: "Undo unsaved settings" });
    const save    = within(actions).getByRole("button", { name: "Save settings" });

    expect(undo).toHaveClass("hover:bg-settings-primary-hover", "hover:border-settings-border-hover");
    expect(undo).not.toHaveAttribute("style", expect.stringContaining("lab(27.036%"));
    expect(save).toHaveClass("border-settings-text-primary", "bg-settings-text-primary", "text-settings-full");

    fireEvent.click(save);
    await waitFor(() =>
      expect(port.update_settings).toHaveBeenCalledWith({
        application: {
          preferences: {
            interface: { theme: "light" },
            keybinds: { global_shortcuts: false, menu_keybind: 75 }
          }
        }
      })
    );

  });

  it("stages overlay preferences from the global settings page", async () => {

    const { port, view } = render_settings();
    const page           = within(view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Overlay" }));

    expect(await page.findByText("UI Elements")).toBeTruthy();
    const target_hud = page.getByRole("switch", { name: "Target HUD enabled" });

    expect(target_hud).toHaveAttribute("aria-checked", "false");
    fireEvent.click(target_hud);
    expect(target_hud).toHaveAttribute("aria-checked", "true");
    expect(port.update_settings).not.toHaveBeenCalled();

    fireEvent.click(
      within(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).getByRole("button", {
        name: "Save settings"
      })
    );
    await waitFor(() =>
      expect(port.update_settings).toHaveBeenCalledWith({ universal: { utilities: { target_hud_enabled: true } } })
    );

  });

  it("confirms before ending the local session", async () => {

    const { view } = render_settings();
    const page     = within(view.container);
    const profile  = await page.findByRole("region", { name: "Account profile" });

    fireEvent.click(within(profile).getByRole("button", { name: "Sign out" }));
    const dialog = within(view.container).getByRole("dialog", { name: "Sign out?" });

    expect(within(dialog).getByText("This ends the local session and detaches the active runtime.")).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "Confirm sign out" })).toHaveClass("text-[#e77777]");
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(within(view.container).queryByRole("dialog", { name: "Sign out?" })).toBeNull());

  });

  it("never uses monospace typography in settings", async () => {

    const { view } = render_settings();
    const page     = within(view.container);

    await page.findByRole("region", { name: "Account profile" });

    expect(view.container.querySelector(".font-mono")).toBeNull();

  });

  it("stages settings until Save and keeps fixed actions clear of scroll content", async () => {

    const { port, view }        = render_settings();
    const page                  = within(view.container);
    let finish_save: () => void = () => undefined;

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Security" }));
    const streamproof = await page.findByRole("switch", { name: "Streamproof" });

    expect(streamproof).toHaveAttribute("aria-checked", "false");
    fireEvent.click(streamproof);
    expect(streamproof).toHaveAttribute("aria-checked", "true");
    expect(port.update_settings).not.toHaveBeenCalled();

    const actions = page.getByRole("contentinfo", { name: "Unsaved settings actions" });
    const wrapper = actions.parentElement;
    const scroll  = view.container.querySelector('[data-settings-scroll="content"]');
    const header  = view.container.querySelector('[data-settings-header="scroll-aware"]');

    expect(wrapper).toHaveClass("absolute", "right-8", "bottom-8");
    expect(header).toHaveClass("absolute", "overflow-hidden");
    expect(scroll).toHaveClass("pt-[70px]", "pb-24");
    expect(actions.querySelector('img[src*="arrow-rotate-counter-clockwise.svg"]')).toBeTruthy();
    expect(actions.querySelector('img[src*="floppy-disk-2.svg"]')).toBeTruthy();
    fireEvent.click(within(actions).getByRole("button", { name: "Undo unsaved settings" }));
    expect(streamproof).toHaveAttribute("aria-checked", "false");
    expect(port.update_settings).not.toHaveBeenCalled();
    await waitFor(() => expect(page.queryByRole("contentinfo", { name: "Unsaved settings actions" })).toBeNull());
    expect(scroll).toHaveClass("pb-8");

    fireEvent.click(streamproof);
    const next_actions = page.getByRole("contentinfo", { name: "Unsaved settings actions" });

    vi.mocked(port.update_settings).mockImplementationOnce(
      () =>
        new Promise((resolve) => {

          finish_save = () => {

            const saved = state();

            saved.settings.application.security.stream_proof = true;
            saved.settings_revision += 1;
            saved.state_revision += 1;
            resolve(saved);

          };

        })
    );
    fireEvent.click(within(next_actions).getByRole("button", { name: "Save settings" }));
    await waitFor(() => expect(port.update_settings).toHaveBeenCalledTimes(1));
    expect(port.update_settings).toHaveBeenCalledWith({ application: { security: { stream_proof: true } } });
    await waitFor(() =>
      expect(within(next_actions).getByRole("button", { name: "Saving settings" })).toHaveTextContent("Saving")
    );
    await waitFor(() => expect(next_actions.querySelector('img[src*="loader.svg"]')).toBeTruthy());
    finish_save();
    await waitFor(() =>
      expect(within(next_actions).getByRole("button", { name: "Saved settings" })).toHaveTextContent("Saved")
    );
    expect(next_actions.querySelector('img[src*="checkmark-2.svg"]')).toBeTruthy();
    expect(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).toBeTruthy();
    await waitFor(() => expect(page.queryByRole("contentinfo", { name: "Unsaved settings actions" })).toBeNull(), {
      timeout: 1500
    });

  });

  it("lists typed FFlag values and opens an exportable JSON modal", async () => {

    const current    = state();
    const write_text = vi.fn().mockResolvedValue(undefined);

    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: write_text }
    });

    current.settings.universal = {
      ...structuredClone(__universal_defaults),
      fastflags: {
        ...structuredClone(__universal_defaults.fastflags),
        fps_boost: true,
        low_quality_value: 44
      }
    };

    const { on_notify, port, view } = render_settings(current);
    const page                      = within(view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "FFlags" }));

    expect(await page.findByRole("columnheader", { name: "Name" })).toBeTruthy();
    expect(page.getByRole("columnheader", { name: "Value" })).toBeTruthy();
    expect(page.queryByRole("columnheader", { name: "Type" })).toBeNull();
    expect(page.getByRole("row", { name: /DFIntClientPacketMaxFrameMicroseconds 200/ })).toBeTruthy();
    expect(page.getByRole("row", { name: /FIntDebugTextureManagerSkipMips 44/ })).toBeTruthy();
    expect(page.queryByRole("textbox", { name: "Search FFlags" })).toBeNull();
    expect(page.queryByLabelText("FFlag pagination")).toBeNull();
    const select_all = page.getByRole("checkbox", { name: "Select all FFlags" });

    expect(select_all).toHaveClass("bg-settings-primary", "opacity-100");
    expect(select_all.className).not.toContain("group-hover");
    fireEvent.click(select_all);
    expect(page.getByRole("checkbox", { name: "Deselect DFIntClientPacketMaxFrameMicroseconds" })).toHaveAttribute(
      "aria-checked",
      "true"
    );

    const bulk_actions = page.getByLabelText("FFlag bulk actions");

    expect(within(bulk_actions).queryByText("8 selected")).toBeNull();
    expect(within(bulk_actions).queryByRole("button", { name: "Edit selected" })).toBeNull();
    expect(within(bulk_actions).getAllByRole("button")[0]).toHaveTextContent("Clear selection");
    expect(within(bulk_actions).getByRole("button", { name: "Delete selected" })).not.toBeDisabled();
    expect(within(bulk_actions).getByRole("button", { name: "Copy selected" })).toHaveTextContent("Copy");
    fireEvent.click(within(bulk_actions).getByRole("button", { name: "Copy selected" }));
    await waitFor(() =>
      expect(within(bulk_actions).getByRole("button", { name: "Copied to clipboard" })).toHaveClass(
        "bg-[#4fbd59]",
        "text-white"
      )
    );
    await waitFor(() =>
      expect(within(bulk_actions).getByRole("button", { name: "Copied to clipboard" })).toHaveTextContent(/^Copied$/)
    );
    expect(write_text).toHaveBeenCalledWith(expect.stringContaining('"DFIntClientPacketMaxFrameMicroseconds": 200'));
    fireEvent.click(page.getByRole("button", { name: "Open actions for DFIntClientPacketMaxFrameMicroseconds" }));

    const action_menu = within(document.body).getByRole("listbox", {
      name: "Open actions for DFIntClientPacketMaxFrameMicroseconds options"
    });

    expect(within(action_menu).getByRole("option", { name: "Copy as JSON" })).toBeTruthy();
    expect(within(action_menu).getByRole("option", { name: "Delete" })).not.toBeDisabled();
    expect(within(action_menu).getByRole("option", { name: "Edit" })).not.toBeDisabled();
    fireEvent.click(within(action_menu).getByRole("option", { name: "Edit" }));

    const edit_dialog = within(document.body).getByRole("dialog", { name: "Edit FFlag" });

    fireEvent.change(within(edit_dialog).getByRole("textbox", { name: "Value" }), { target: { value: "333" } });
    fireEvent.click(within(edit_dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(within(document.body).queryByRole("dialog", { name: "Edit FFlag" })).toBeNull());
    expect(port.update_settings).not.toHaveBeenCalled();
    await waitFor(() =>
      expect(page.getByRole("row", { name: /DFIntClientPacketMaxFrameMicroseconds 333/ })).toBeTruthy()
    );
    const edit_actions = page.getByRole("contentinfo", { name: "Unsaved settings actions" });

    fireEvent.click(within(edit_actions).getByRole("button", { name: "Save settings" }));
    await waitFor(() =>
      expect(port.update_settings).toHaveBeenCalledWith({
        universal: { fastflags: { custom_values: { DFIntClientPacketMaxFrameMicroseconds: 333 }, excluded_flags: [] } }
      })
    );
    await waitFor(() => expect(page.queryByRole("contentinfo", { name: "Unsaved settings actions" })).toBeNull(), {
      timeout: 1500
    });

    fireEvent.click(page.getByRole("button", { name: "Open actions for DFIntClientPacketMaxFrameMicroseconds" }));
    const reopened_action_menu = within(document.body).getByRole("listbox", {
      name: "Open actions for DFIntClientPacketMaxFrameMicroseconds options"
    });

    fireEvent.click(within(reopened_action_menu).getByRole("option", { name: "View" }));

    const detail_dialog = within(document.body).getByRole("dialog", { name: "FFlag details" });

    expect(within(detail_dialog).getByText("DFIntClientPacketMaxFrameMicroseconds")).toBeTruthy();
    expect(within(detail_dialog).getByText("333")).toBeTruthy();
    expect(within(detail_dialog).getByText("number")).toBeTruthy();
    fireEvent.click(within(detail_dialog).getByRole("button", { name: "Close" }));

    fireEvent.click(page.getByRole("button", { name: "Open actions for DFIntClientPacketMaxFrameMicroseconds" }));
    fireEvent.click(within(document.body).getByRole("option", { name: "Delete" }));
    await waitFor(() =>
      expect(page.queryByRole("row", { name: /DFIntClientPacketMaxFrameMicroseconds 333/ })).toBeNull()
    );
    expect(port.update_settings).toHaveBeenCalledTimes(1);
    fireEvent.click(
      within(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).getByRole("button", {
        name: "Undo unsaved settings"
      })
    );
    await waitFor(() =>
      expect(page.getByRole("row", { name: /DFIntClientPacketMaxFrameMicroseconds 333/ })).toBeTruthy()
    );

    fireEvent.click(page.getByRole("button", { name: "Export" }));

    const confirm_dialog = within(document.body).getByRole("dialog", { name: "Export FFlags" });

    expect(
      within(confirm_dialog).getByText("Would you like to copy all 8 configured FFlags to your clipboard?")
    ).toBeTruthy();
    expect(within(confirm_dialog).queryByRole("button", { name: /Download/ })).toBeNull();
    expect(within(confirm_dialog).getByRole("button", { name: "Copy to clipboard" })).toHaveTextContent("Copy");
    fireEvent.click(within(confirm_dialog).getByRole("button", { name: "Copy to clipboard" }));
    expect(write_text).toHaveBeenCalledWith(expect.stringContaining('"DFIntClientPacketMaxFrameMicroseconds": 333'));
    await waitFor(() =>
      expect(on_notify).toHaveBeenCalledWith({
        description: "8 configured FFlags copied to your clipboard.",
        kind: "success",
        title: "FFlags copied"
      })
    );
    await waitFor(() =>
      expect(within(confirm_dialog).getByRole("button", { name: "Copied to clipboard" })).toHaveTextContent(/^Copied$/)
    );
    fireEvent.click(within(confirm_dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(within(document.body).queryByRole("dialog", { name: "Export FFlags" })).toBeNull());

    fireEvent.click(page.getByRole("button", { name: "Import" }));

    const dialog = within(document.body).getByRole("dialog", { name: "Import FFlags" });

    expect(within(dialog).getByRole("tab", { name: "Add Single" })).toHaveAttribute("aria-selected", "true");
    expect(within(dialog).getByRole("tab", { name: "Import JSON" })).toBeTruthy();
    expect(within(dialog).getByRole("textbox", { name: "Name" })).toBeTruthy();
    expect(within(dialog).getByRole("textbox", { name: "Value" })).toBeTruthy();
    expect(within(dialog).queryByText(/"DFIntClientPacketMaxFrameMicroseconds": 333/)).toBeNull();
    expect(within(dialog).getByRole("button", { name: "Cancel" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "Import" })).toHaveClass(
      "bg-settings-text-primary",
      "text-settings-full"
    );
    fireEvent.click(within(dialog).getByRole("tab", { name: "Import JSON" }));
    const json_input = await within(dialog).findByRole("textbox", { name: "FastFlag JSON" });

    fireEvent.change(json_input, { target: { value: '{"DFFlagDebugImported":true}' } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Import" }));
    await waitFor(() => expect(within(document.body).queryByRole("dialog", { name: "Import FFlags" })).toBeNull());
    expect(port.update_settings).toHaveBeenCalledTimes(1);
    fireEvent.click(
      within(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).getByRole("button", {
        name: "Save settings"
      })
    );
    await waitFor(() => expect(port.update_settings).toHaveBeenCalledTimes(2));
    expect(port.update_settings).toHaveBeenLastCalledWith({
      universal: {
        fastflags: {
          custom_values: { DFIntClientPacketMaxFrameMicroseconds: 333, DFFlagDebugImported: true },
          excluded_flags: []
        }
      }
    });
    expect(dialog.querySelector(".font-mono")).toBeNull();

  });

  it("removes the out-of-scope settings tabs", async () => {

    const { view } = render_settings();
    const page     = within(view.container);
    await page.findByRole("region", { name: "Account profile" });
    const navigation = within(page.getByRole("navigation", { name: "Settings sections" }));

    expect(navigation.queryByRole("button", { name: "Overview" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Behavior" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Keybinds" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Runtime" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Launch" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Design System" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Notifications" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Diagnostics" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Updates" })).toBeNull();

  });

  it("keeps removed placeholder rows out of the functional interface page", async () => {

    const { view } = render_settings();
    const page     = within(view.container);

    await page.findByRole("region", { name: "Account profile" });
    expect(page.queryByText("Authentication")).toBeNull();
    fireEvent.click(page.getByRole("button", { name: "Interface" }));
    expect(await page.findByText("Theme")).toBeTruthy();
    expect(page.getByText("Interface scale")).toBeTruthy();
    expect(page.queryByText("Interface motion")).toBeNull();
    expect(page.getByText("Background dimming")).toBeTruthy();
    expect(page.getByText("Dimming strength")).toBeTruthy();
    expect(page.getByText("Menu key")).toBeTruthy();
    expect(page.getByText("Panic key")).toBeTruthy();
    expect(page.queryByText("Compact dock")).toBeNull();
    expect(page.queryByText("Wallpaper source")).toBeNull();
    expect(page.queryByText("Accent color")).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Security" }));
    expect(await page.findByText("Streamproof")).toBeTruthy();
    const security_content = view.container.querySelector('[data-settings-scroll="content"]') as HTMLElement | null;

    expect(security_content).not.toBeNull();
    expect(page.queryByText("V2 menu")).toBeNull();
    expect(within(security_content!).queryByText("Overlay")).toBeNull();
    expect(page.queryByText("Active session")).toBeNull();
    expect(page.queryByText("Remember device")).toBeNull();
    expect(page.queryByText("Clear saved login")).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Alerts" }));
    expect(await page.findByText("Alert engine")).toBeTruthy();
    expect(page.queryByText("Active alerts")).toBeNull();
    expect(page.queryByText("Runtime status")).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Client" }));
    expect(await page.findByText("Discovery")).toBeTruthy();
    expect(page.queryByText("Detected client")).toBeNull();
    expect(page.queryByText("Client log policy")).toBeNull();

  });

});
