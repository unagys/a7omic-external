import { fireEvent, render, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  create_settings_store,
  type app_state,
  type settings_port,
} from "../lib/__settings_state";
import { __Settings } from "./__settings";

function state(): app_state {

  const affinity = { affinity: 17, applied: true, error: null, requested: true };

  return {

    connection: "searching",
    error: null,
    menu_open: true,
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: { application: structuredClone(__application_defaults) },
    settings_revision: 3,
    streamproof: { menu: affinity, notifications: affinity, overlay: affinity },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null,

  };

}

function render_settings() {

  const current = state();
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

    expect(await page.findByText("Authentication")).toBeTruthy();
    fireEvent.click(page.getByRole("button", { name: /Preferences/ }));

    expect(await page.findByRole("heading", { name: "Preferences" })).toBeTruthy();
    fireEvent.click(page.getByRole("button", { name: "Interface" }));

    expect(await page.findByRole("heading", { name: "Interface", level: 2 })).toBeTruthy();

  });

  it("keeps the existing sidebar sections without settings search", async () => {

    const { view } = render_settings();
    const page = within(view.container);
    await page.findByText("Authentication");
    const navigation = within(page.getByRole("navigation", { name: "Settings sections" }));

    expect(navigation.queryByRole("textbox")).toBeNull();
    expect(navigation.getByText("Settings")).toBeTruthy();
    expect(navigation.getByText("Roblox")).toBeTruthy();
    expect(navigation.getByText("Application")).toBeTruthy();

  });

  it("renders section labels without section descriptions", async () => {

    const { view } = render_settings();
    const page = within(view.container);

    expect(await page.findByText("Authentication")).toBeTruthy();
    expect(page.getByText("Session controls")).toBeTruthy();
    expect(page.queryByText("Only verified lease metadata is shown. Credentials and secrets never enter this page.")).toBeNull();

  });

});
