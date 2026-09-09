import { fireEvent, render, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  __violence_district_defaults,
  create_settings_store,
  type app_state,
  type settings_port,
} from "../lib/__settings_state";
import { __universal_defaults } from "../lib/__universal";
import { __Settings } from "./__settings";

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
      visible: false,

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
      writes: 0,

    },
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {

      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults),

    },
    settings_revision: 3,
    streamproof: { menu: affinity, notifications: affinity, overlay: affinity },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null,

  };

}

function render_settings(current = state()) {

  const port: settings_port = {

    get_state: vi.fn().mockResolvedValue(current),
    subscribe: vi.fn(async () => () => undefined),
    update_settings: vi.fn(async () => current),

  };

  const view = render(

    <__Settings
      hotkey_list_visible
      on_close={vi.fn()}
      on_hotkey_list_change={vi.fn()}
      on_notify={vi.fn()}
      store={create_settings_store(port)}
    />,

  );

  return { port, view };

}

describe("v2 settings", () => {

  it("opens on the real profile surface and routes nested parent overviews", async () => {

    const { view } = render_settings();
    const page = within(view.container);

    expect(await page.findByText("Account")).toBeTruthy();
    fireEvent.click(page.getByRole("button", { name: /Preferences/ }));

    expect(await page.findByRole("heading", { name: "Interface", level: 2 })).toBeTruthy();

  });

  it("keeps the existing sidebar sections without settings search", async () => {

    const { view } = render_settings();
    const page = within(view.container);
    await page.findByText("Account");
    const navigation = within(page.getByRole("navigation", { name: "Settings sections" }));

    expect(navigation.queryByRole("textbox")).toBeNull();
    expect(navigation.getByText("Settings")).toBeTruthy();
    expect(navigation.getByText("Roblox")).toBeTruthy();
    expect(navigation.getByText("Application")).toBeTruthy();

  });

  it("renders section labels without section descriptions", async () => {

    const { view } = render_settings();
    const page = within(view.container);

    expect(await page.findByText("Account")).toBeTruthy();
    expect(page.getByText("Discord Username")).toBeTruthy();
    expect(page.getByText("Key")).toBeTruthy();
    expect(page.getByText("Active Since")).toBeTruthy();
    expect(page.getByText("Session controls")).toBeTruthy();
    expect(page.queryByText("Status")).toBeNull();
    expect(page.queryByText("Session ID")).toBeNull();
    expect(page.queryByText("Clear saved login")).toBeNull();
    expect(page.queryByText("Sign out all devices")).toBeNull();

  });

  it("never uses monospace typography in settings", async () => {

    const { view } = render_settings();
    const page = within(view.container);

    await page.findByText("Account");

    expect(view.container.querySelector(".font-mono")).toBeNull();

  });

  it("lists typed FFlag values and opens an exportable JSON modal", async () => {

    const current = state();

    current.settings.universal = {

      ...structuredClone(__universal_defaults),
      fastflags: {

        ...structuredClone(__universal_defaults.fastflags),
        fps_boost: true,
        low_quality_value: 44,

      },

    };

    const { view } = render_settings(current);
    const page = within(view.container);

    await page.findByText("Account");
    fireEvent.click(page.getByRole("button", { name: "FFlags" }));

    expect(await page.findByRole("columnheader", { name: "FFlag" })).toBeTruthy();
    expect(page.getByRole("columnheader", { name: "Type" })).toBeTruthy();
    expect(page.getByRole("columnheader", { name: "Value" })).toBeTruthy();
    expect(page.getByRole("row", { name: "fps_boost boolean true" })).toBeTruthy();
    expect(page.getByRole("row", { name: "low_quality_value number 44" })).toBeTruthy();
    expect(page.queryByRole("textbox", { name: "Search FFlags" })).toBeNull();
    expect(page.queryByLabelText("FFlag pagination")).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Export FFlags" }));

    const dialog = within(document.body).getByRole("dialog", { name: "Export FFlags" });

    expect(within(dialog).getByText(/"fps_boost": true/)).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "Copy JSON" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "Download JSON" })).toBeTruthy();
    expect(dialog.querySelector(".font-mono")).toBeNull();

  });

  it("removes the out-of-scope settings tabs", async () => {

    const { view } = render_settings();
    const page = within(view.container);
    await page.findByText("Account");
    const navigation = within(page.getByRole("navigation", { name: "Settings sections" }));

    expect(navigation.queryByRole("button", { name: "Overview" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Behavior" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Keybinds" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Runtime" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Launch" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Design System" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Notifications" })).toBeNull();
    expect(navigation.queryByRole("button", { name: "Diagnostics" })).toBeNull();

  });

  it("removes the settings rows selected in the review", async () => {

    const { view } = render_settings();
    const page = within(view.container);

    await page.findByText("Account");
    expect(page.queryByText("Authentication")).toBeNull();
    fireEvent.click(page.getByRole("button", { name: /Preferences/ }));
    expect(await page.findByText("Theme")).toBeTruthy();
    expect(page.queryByText("Interface scale")).toBeNull();
    expect(page.queryByText("Interface motion")).toBeNull();
    expect(page.queryByText("Background dimming")).toBeNull();
    expect(page.queryByText("Dimming strength")).toBeNull();
    expect(page.queryByText("Compact dock")).toBeNull();
    expect(page.queryByText("Wallpaper source")).toBeNull();
    expect(page.queryByText("Accent color")).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Security" }));
    expect(await page.findByText("Streamproof")).toBeTruthy();
    expect(page.queryByText("V2 menu")).toBeNull();
    expect(page.queryByText("Overlay")).toBeNull();
    expect(page.queryByText("Active session")).toBeNull();
    expect(page.queryByText("Remember device")).toBeNull();
    expect(page.queryByText("Clear saved login")).toBeNull();

    fireEvent.click(page.getByRole("button", { name: "Performance" }));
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
