import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __violence_district_defaults, create_settings_port, create_settings_store, type settings_patch, type settings_port } from "../lib/__settings_state";
import { __ViolenceDistrict } from "./__violence_district";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),
  mode: "template" as "app" | "native" | "template",

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke_backend,

}));

async function fixture(reject_reset = false) {

  __bridge.mode = "template";
  let backend = await create_settings_port().get_state();
  backend.settings.violence_district.combat.auto_parry = true;
  backend.settings.violence_district.visuals.generator_color = "#E66B61";
  backend.settings.violence_district.world.auto_generator = true;
  backend.settings.application.preferences.interface.scale = 1.25;
  const unchanged = structuredClone(backend.settings);
  const update_settings = vi.fn(async (patch: settings_patch) => {

    if (reject_reset) throw new Error("Settings could not be saved");
    backend = {

      ...backend,
      settings: { ...backend.settings, violence_district: structuredClone(patch.violence_district) as typeof backend.settings.violence_district },
      settings_revision: backend.settings_revision + 1,
      state_revision: backend.state_revision + 1,

    };
    backend.settings.violence_district.player.jump_height = Math.fround(backend.settings.violence_district.player.jump_height);
    return backend;

  });
  const port: settings_port = {

    get_state: async () => backend,
    subscribe: async () => () => undefined,
    update_settings,

  };
  const store = create_settings_store(port);
  await store.start();
  __bridge.mode = "app";
  __bridge.invoke_backend.mockImplementation(async (command: string) => {

    if (command === "list_configs") return [];
    throw new Error(`Unexpected backend command: ${command}`);

  });
  return { port, store, unchanged, update_settings };

}

describe("Violence District application actions", () => {

  afterEach(() => {

    cleanup();
    vi.restoreAllMocks();
    __bridge.invoke_backend.mockReset();
    __bridge.mode = "template";

  });

  it("confirms and persists a VD-only reset through the settings backend", async () => {

    const { port, store, unchanged, update_settings } = await fixture();
    const confirm = vi.spyOn(window, "confirm");
    const view = render(<__ViolenceDistrict page="vd_settings" store={store} />);
    const reset = screen.getByRole("button", { name: "Reset Config" });

    expect(reset).toBeEnabled();
    await act(async () => fireEvent.click(reset));
    expect(screen.getByRole("group", { name: "Confirm Violence District reset" })).toBeVisible();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Cancel" })));
    expect(update_settings).not.toHaveBeenCalled();
    await act(async () => fireEvent.click(reset));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Confirm Reset" })));
    expect(confirm).not.toHaveBeenCalled();

    expect(update_settings).toHaveBeenCalledExactlyOnceWith({ violence_district: __violence_district_defaults });
    expect(screen.getByText("Violence District settings reset")).toHaveAttribute("role", "status");
    view.unmount();
    store.stop();
    const reloaded = create_settings_store(port);
    await reloaded.start();
    expect(reloaded.get_snapshot().state?.settings.violence_district).toEqual({

      ...__violence_district_defaults,
      player: { ...__violence_district_defaults.player, jump_height: Math.fround(7.2) },

    });
    expect(reloaded.get_snapshot().state?.settings.application).toEqual(unchanged.application);
    expect(reloaded.get_snapshot().state?.settings.universal).toEqual(unchanged.universal);
    reloaded.stop();

  });

  it("reports a rejected reset without claiming saved defaults", async () => {

    const { store, unchanged } = await fixture(true);
    render(<__ViolenceDistrict page="vd_settings" store={store} />);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Reset Config" })));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Confirm Reset" })));

    expect(screen.getByRole("alert")).toHaveTextContent("Settings could not be saved");
    expect(screen.queryByText("Violence District settings reset")).toBeNull();
    expect(store.get_snapshot().state?.settings).toEqual(unchanged);
    store.stop();

  });

  it("unloads only after confirmation in the native app and reports backend errors", async () => {

    const { store } = await fixture();
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    const view = render(<__ViolenceDistrict page="vd_settings" store={store} />);
    expect(screen.getByRole("button", { name: "Unload" })).toBeDisabled();
    __bridge.mode = "native";
    view.rerender(<__ViolenceDistrict page="vd_settings" store={store} />);
    const unload = screen.getByRole("button", { name: "Unload" });
    expect(unload).toBeEnabled();
    await act(async () => fireEvent.click(unload));
    expect(screen.getByRole("group", { name: "Confirm application unload" })).toBeVisible();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Cancel" })));
    expect(__bridge.invoke_backend).toHaveBeenCalledExactlyOnceWith("list_configs");
    __bridge.invoke_backend.mockRejectedValueOnce(new Error("Shutdown was rejected"));
    await act(async () => fireEvent.click(unload));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Confirm Unload" })));
    expect(confirm).not.toHaveBeenCalled();
    expect(__bridge.invoke_backend.mock.calls).toEqual([["list_configs"], ["shutdown"]]);
    expect(screen.getByRole("alert")).toHaveTextContent("Shutdown was rejected");
    expect(unload).toBeEnabled();
    store.stop();

  });

  it("keeps reset and unload locked while a config mutation is pending", async () => {

    const { store, update_settings } = await fixture();
    let finish_save!: () => void;
    const saved = new Promise<void>((resolve) => { finish_save = resolve; });
    __bridge.mode = "native";
    __bridge.invoke_backend.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [];
      if (command === "save_config") return saved;
      throw new Error(`Unexpected backend command: ${command}`);

    });
    await act(async () => { render(<__ViolenceDistrict page="vd_settings" store={store} />); });
    fireEvent.change(screen.getByRole("textbox", { name: "Violence District Config Name" }), { target: { value: "Chase" } });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save Config" })));
    expect(screen.getByRole("button", { name: "Reset Config" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Unload" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Reset Config" }));
    expect(update_settings).not.toHaveBeenCalled();
    expect(__bridge.invoke_backend).toHaveBeenCalledWith("save_config", { name: "Chase", scope: "violence_district" });
    await act(async () => finish_save());
    expect(screen.getByRole("button", { name: "Reset Config" })).toBeEnabled();
    store.stop();

  });

  it("does not load a config after its preview view has unmounted", async () => {

    const { store } = await fixture();
    let finish_preview!: (value: { affected_scopes: string[] }) => void;
    const preview = new Promise<{ affected_scopes: string[] }>((resolve) => { finish_preview = resolve; });
    __bridge.invoke_backend.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [{ name: "Chase", scope: "violence_district", version: 3, auto_load: false }];
      if (command === "preview_config") return preview;
      throw new Error(`Unexpected backend command: ${command}`);

    });
    const view = render(<__ViolenceDistrict page="vd_settings" store={store} />);
    await act(async () => undefined);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Load Config" })));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Confirm Load" })));
    expect(__bridge.invoke_backend).toHaveBeenCalledWith("preview_config", { name: "Chase", scope: "violence_district" });
    view.unmount();
    await act(async () => finish_preview({ affected_scopes: ["violence_district"] }));
    expect(__bridge.invoke_backend.mock.calls.some(([command]) => command === "load_config")).toBe(false);
    store.stop();

  });

  it("rejects a config preview that includes another profile", async () => {

    const { store } = await fixture();
    __bridge.invoke_backend.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [{ name: "Mixed", scope: "violence_district", version: 3, auto_load: false }];
      if (command === "preview_config") return { affected_scopes: ["violence_district", "universal"] };
      throw new Error(`Unexpected backend command: ${command}`);

    });
    await act(async () => { render(<__ViolenceDistrict page="vd_settings" store={store} />); });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Load Config" })));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Confirm Load" })));
    expect(screen.getByRole("alert")).toHaveTextContent("only Violence District settings");
    expect(__bridge.invoke_backend.mock.calls.some(([command]) => command === "load_config")).toBe(false);
    store.stop();

  });

  it("does not reset a previous view after its pending settings flush resolves", async () => {

    const { store, update_settings } = await fixture();
    let finish_flush!: () => void;
    const flushed = new Promise<void>((resolve) => { finish_flush = resolve; });
    vi.spyOn(store, "flush_slider").mockReturnValue(flushed);
    const view = render(<__ViolenceDistrict page="vd_settings" store={store} />);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Reset Config" })));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Confirm Reset" })));
    expect(update_settings).not.toHaveBeenCalled();
    view.unmount();
    await act(async () => finish_flush());
    expect(update_settings).not.toHaveBeenCalled();
    store.stop();

  });

  it("persists menu opacity through application settings and reverts it to the application default", async () => {

    const port = create_settings_port();
    const store = create_settings_store(port);
    await store.start();
    const vd = structuredClone(store.get_snapshot().state?.settings.violence_district);
    __bridge.mode = "app";
    __bridge.invoke_backend.mockResolvedValue([]);
    const view = render(<__ViolenceDistrict page="vd_settings" store={store} />);
    await act(async () => fireEvent.change(screen.getByRole("slider", { name: "Violence District Menu Opacity" }), { target: { value: "55" } }));
    expect(store.get_snapshot().state?.settings.application.preferences.interface.menu_opacity).toBe(55);
    expect(store.get_snapshot().state?.settings.violence_district).toEqual(vd);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Revert Menu Opacity to default" })));
    expect(store.get_snapshot().state?.settings.application.preferences.interface.menu_opacity).toBe(100);
    view.unmount();
    store.stop();
    const reloaded = create_settings_store(port);
    await reloaded.start();
    expect(reloaded.get_snapshot().state?.settings.application.preferences.interface.menu_opacity).toBe(100);
    reloaded.stop();

  });

});
