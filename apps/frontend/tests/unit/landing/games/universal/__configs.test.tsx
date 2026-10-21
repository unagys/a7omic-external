import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  type app_state,
  type settings_snapshot,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../../src/lib/__universal";
import { active_universal_preset, __universal_presets } from "../../../../../src/landing/games/universal/__presets";
import { __universal_configs as __UniversalConfigs } from "../../../../../src/landing/games/universal/__configs";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "template" as "native" | "template"
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: (...args: unknown[]) => __bridge.invoke(...args)
}));

function create_store() {

  const state = {

    connection: "attached",
    profile_error: null,
    profile_status: "active",
    selected_game: "universal",
    settings: {
      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults)
    },
    state_epoch: "configs-test",
    state_revision: 1,
    target_pid: 7

  } as app_state;

  let snapshot: settings_snapshot = {
    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state
  };
  const update                    = vi.fn().mockResolvedValue({ error: null, state, status: "saved" });
  const barrier                   = vi.fn().mockResolvedValue({ error: null, state, status: "saved" });
  const install                   = vi.fn();
  const listeners                 = new Set<() => void>();
  const store = {

    barrier,
    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    install,
    queue_slider: vi.fn(),
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe: (listener: () => void) => {

      listeners.add(listener);
      return () => {

        listeners.delete(listener);

      };

    },
    update

  } satisfies settings_store;

  function publish(next: settings_snapshot) {

    snapshot = next;
    for (const listener of listeners) listener();

  }

  return { barrier, install, publish, state, store, update };

}

function merge_patch(target: Record<string, unknown>, patch: Record<string, unknown>) {

  for (const [key, value] of Object.entries(patch)) {
    if (typeof value === "object" && value !== null && !Array.isArray(value)) {
      const current = target[key];

      if (typeof current === "object" && current !== null && !Array.isArray(current)) {
        merge_patch(current as Record<string, unknown>, value as Record<string, unknown>);
        continue;
      }
    }
    target[key] = structuredClone(value);
  }

}

function config_file(content: string, name = "imported.json") {

  const file = new File([content], name, { type: "application/json" });

  Object.defineProperty(file, "text", { configurable: true, value: vi.fn().mockResolvedValue(content) });

  return file;

}

const __entry = {

  auto_load: false,
  modified_at_ms: 1,
  name: "legit",
  profile: "universal" as const,
  scope: "universal",
  size: 128,
  version: 3

};

describe("Universal Configs", () => {

  it.each(["universal_configs", "universal_presets", "universal_keybinds"] as const)(
    "skips runtime-only commits on %s and applies readiness immediately",
    async (page) => {

      __bridge.mode = "native";
      __bridge.invoke.mockResolvedValue([]);
      const { publish, store } = create_store();
      let commits              = 0;

      render(
        <Profiler
          id={page}
          onRender={() => {

            commits += 1;

          }}
        >
          <__UniversalConfigs page={page} store={store} />
        </Profiler>
      );
      const control =
        page === "universal_configs"
          ? screen.getByLabelText("Universal Config Name")
          : page === "universal_keybinds"
            ? screen.getByRole("button", { name: "Clear All" })
            : screen.getByRole("button", { name: "Aiming Preset" });

      await waitFor(() => expect(control).not.toBeDisabled());
      commits = 0;
      for (let index = 0; index < 100; index += 1) {
        act(() => {

          const current = store.get_snapshot();

          publish({
            ...current,
            revision: current.revision + 1,
            state: { ...current.state!, state_revision: index + 2, error: `runtime ${index}` }
          });

        });
      }
      expect(commits).toBe(0);
      act(() => publish({ ...store.get_snapshot(), loading: true }));
      expect(control).toBeDisabled();
      act(() => publish({ ...store.get_snapshot(), loading: false }));
      expect(control).not.toBeDisabled();
      if (page !== "universal_configs") {
        const current  = store.get_snapshot();
        const settings = structuredClone(current.state!.settings);

        if (page === "universal_presets")
          merge_patch(
            settings as unknown as Record<string, unknown>,
            __universal_presets.visuals.standard.patch as Record<string, unknown>
          );
        else settings.universal.combat_v2.aimbot.binding.enabled = true;
        act(() => publish({ ...current, state: { ...current.state!, settings } }));
        if (page === "universal_presets") {
          expect(screen.getByRole("button", { name: "Visuals Preset" })).toHaveTextContent("Standard");
        } else expect(screen.getByRole("switch", { name: "Aimbot enabled" })).toBeChecked();
      }

    }
  );

  afterEach(() => {

    cleanup();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "template";

  });

  it("applies named presets through one authoritative settings update", () => {

    const { store, update } = create_store();

    render(<__UniversalConfigs page="universal_presets" store={store} />);
    fireEvent.click(screen.getByRole("button", { name: "Visuals Preset" }));
    fireEvent.click(screen.getByRole("option", { name: "Standard" }));
    expect(update).toHaveBeenCalledTimes(1);
    expect(update).toHaveBeenCalledWith(__universal_presets.visuals.standard.patch);

  });

  it("applies the blatant preset to every combat channel", () => {

    const { store, update } = create_store();

    render(<__UniversalConfigs page="universal_presets" store={store} />);
    fireEvent.click(screen.getByRole("button", { name: "Aiming Preset" }));
    fireEvent.click(screen.getByRole("option", { name: "Blatant" }));
    expect(update).toHaveBeenCalledTimes(1);
    expect(update).toHaveBeenCalledWith(__universal_presets.aiming.blatant.patch);

  });

  it("keeps aiming presets generic", () => {

    expect(Object.keys(__universal_presets.aiming)).toEqual(["balanced", "blatant", "smooth"]);

  });

  it("renders the complete working keybind table", () => {

    const { store, update } = create_store();

    render(<__UniversalConfigs page="universal_keybinds" store={store} />);
    for (const label of [
      "Aimbot",
      "Silent Aim",
      "Triggerbot",
      "Speed",
      "Fly",
      "Float",
      "Noclip",
      "Infinite Jump",
      "Click TP",
      "Backtrack",
      "Target Hovering",
      "Anti-Fling",
      "Freecam",
      "Auto Clicker"
    ]) {
      expect(screen.getByText(label)).toBeInTheDocument();
    }
    expect(screen.queryByText("Sprint")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Aimbot keybind settings" }));
    fireEvent.click(screen.getByRole("button", { name: "Aimbot Mode" }));
    expect(screen.getAllByRole("option").map((option) => option.getAttribute("aria-label"))).toEqual([
      "Hold",
      "Toggle"
    ]);
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot enabled" }));
    expect(update).toHaveBeenCalledWith({
      universal: { combat_v2: { aimbot: { binding: { enabled: true } }, runtime_mode: "v2" } }
    });
    fireEvent.click(screen.getByRole("button", { name: "Clear All" }));
    expect(update).toHaveBeenCalledTimes(2);
    const cleared = { enabled: false, keybind: 0 };

    expect(update).toHaveBeenLastCalledWith({
      universal: {
        combat_v2: {
          aimbot: { binding: cleared },
          runtime_mode: "v2",
          silent: { binding: cleared },
          trigger: { binding: cleared }
        },
        player_mods: {
          anti_fling: cleared,
          backtrack: { binding: cleared },
          click_tp: cleared,
          fly: { binding: cleared },
          float: { binding: cleared },
          noclip: cleared,
          infinite_jump: cleared,
          target_hovering: { binding: cleared },
          walkspeed: { binding: cleared }
        },
        utilities: {
          auto_clicker: { binding: cleared },
          freecam: { binding: cleared }
        }
      }
    });

  });

  it("uses existing config commands and hides missing mutations", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => (command === "list_configs" ? [] : undefined));
    const { store } = create_store();

    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("list_configs"));
    fireEvent.change(screen.getByRole("textbox", { name: "Universal Config Name" }), { target: { value: "legit" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("save_config", { name: "legit", scope: "universal" })
    );
    for (const label of ["Save", "Duplicate", "Rename", "Auto Save", "Reset Current Tab", "Reset All"])
      expect(screen.queryByText(label, { exact: true })).toBeNull();

  });

  it("keeps named preset status exact after controlled values change", () => {

    const envelope = { universal: structuredClone(__universal_defaults) };

    merge_patch(
      envelope as unknown as Record<string, unknown>,
      __universal_presets.aiming.balanced.patch as unknown as Record<string, unknown>
    );
    expect(active_universal_preset("aiming", envelope.universal)).toBe("balanced");
    envelope.universal.combat_v2.aimbot.output.sensitivity += 0.1;
    expect(active_universal_preset("aiming", envelope.universal)).toBe("custom");

  });

  it("rejects foreign config content before calling import", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => (command === "list_configs" ? [] : undefined));
    const { store } = create_store();
    const content   = JSON.stringify({
      application: {},
      created_at_ms: 1,
      format: "a7omic_config",
      name: "foreign",
      profiles: { universal: null, violence_district: null },
      scope: "settings",
      version: 3
    });

    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("list_configs"));
    fireEvent.change(screen.getByLabelText("Import Universal Config File"), {
      target: { files: [config_file(content, "foreign.json")] }
    });
    await waitFor(() =>
      expect(screen.getByText("Only version 3 Universal config exports can be imported here.")).toBeInTheDocument()
    );
    expect(store.barrier).not.toHaveBeenCalled();
    expect(__bridge.invoke.mock.calls.some(([command]) => command === "import_config")).toBe(false);

  });

  it("imports traced Universal export content with the authoritative payload", async () => {

    __bridge.mode = "native";
    const content = JSON.stringify({
      application: null,
      created_at_ms: 1,
      format: "a7omic_config",
      name: "legit",
      profiles: { universal: {}, violence_district: null },
      scope: "universal",
      version: 3
    });

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [];
      if (command === "import_config") return { entry: __entry, migrated: false, replaced: false };
      throw new Error(`unexpected command ${command}`);

    });
    const { store } = create_store();

    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("list_configs"));
    fireEvent.change(screen.getByLabelText("Import Universal Config File"), {
      target: { files: [config_file(content)] }
    });
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("import_config", { content, replace: false }));

  });

  it("previews scoped loads and sends exact auto-load and export commands", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [__entry];
      if (command === "preview_config") return { affected_scopes: ["universal"] };
      if (command === "load_config") return create_store().state;
      if (command === "set_config_auto_load") return undefined;
      if (command === "export_config") return "{}";
      throw new Error(`unexpected command ${command}`);

    });
    const create_url = vi.fn().mockReturnValue("blob:config");
    const revoke_url = vi.fn();
    const click      = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);

    vi.stubGlobal("URL", { createObjectURL: create_url, revokeObjectURL: revoke_url });
    const { install, state, store } = create_store();

    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Load" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Load" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("preview_config", { name: "legit", scope: "universal" })
    );
    expect(__bridge.invoke).toHaveBeenCalledWith("load_config", { name: "legit", scope: "universal" });
    expect(install).toHaveBeenCalledWith(state);
    expect(store.retry).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("switch", { name: "Auto Load" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_config_auto_load", { name: "legit", scope: "universal" })
    );
    fireEvent.click(screen.getByRole("button", { name: "Export" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("export_config", { name: "legit", scope: "universal" })
    );
    expect(create_url).toHaveBeenCalledTimes(1);
    expect(click).toHaveBeenCalledTimes(1);
    expect(revoke_url).toHaveBeenCalledWith("blob:config");

  });

  it("requires explicit confirmation before permanent deletion", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [__entry];
      if (command === "delete_config") return undefined;
      throw new Error(`unexpected command ${command}`);

    });
    const { store } = create_store();

    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Delete" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(__bridge.invoke.mock.calls.some(([command]) => command === "delete_config")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Cancel Delete" }));
    expect(screen.queryByRole("button", { name: "Confirm Delete legit" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm Delete legit" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("delete_config", { name: "legit", scope: "universal" })
    );

  });

  it("routes row edits and one complete bulk request through the supplied owner", () => {

    const on_hotkey_batch_change = vi.fn();
    const on_hotkey_change       = vi.fn();
    const { store, update }      = create_store();

    render(
      <__UniversalConfigs
        on_hotkey_batch_change = {on_hotkey_batch_change}
        on_hotkey_change       = {on_hotkey_change}
        page                   = "universal_keybinds"
        store                  = {store}
      />
    );
    const aimbot = screen.getByLabelText("Aimbot binding controls");

    fireEvent.click(within(aimbot).getByRole("button", { name: "Aimbot keybind settings" }));
    fireEvent.click(within(aimbot).getByRole("button", { name: "Reset Keybind" }));
    expect(on_hotkey_change).toHaveBeenCalledWith("aimbot", __universal_defaults.combat_v2.aimbot.binding.keybind);
    expect(update).not.toHaveBeenCalled();
    on_hotkey_change.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Clear All" }));
    expect(on_hotkey_change).not.toHaveBeenCalled();
    expect(on_hotkey_batch_change).toHaveBeenCalledTimes(1);
    expect(on_hotkey_batch_change.mock.calls[0]?.[0].changes).toEqual([
      { id: "aimbot", keybind: 0 },
      { id: "silent", keybind: 0 },
      { id: "trigger", keybind: 0 },
      { id: "walkspeed", keybind: 0 },
      { id: "fly", keybind: 0 },
      { id: "float", keybind: 0 },
      { id: "noclip", keybind: 0 },
      { id: "infinite_jump", keybind: 0 },
      { id: "click_tp", keybind: 0 },
      { id: "backtrack", keybind: 0 },
      { id: "target_hovering", keybind: 0 },
      { id: "anti_fling", keybind: 0 },
      { id: "freecam", keybind: 0 },
      { id: "auto_clicker", keybind: 0 }
    ]);
    expect(JSON.stringify(on_hotkey_batch_change.mock.calls[0]?.[0].patch)).toContain("keybind");
    expect(update).not.toHaveBeenCalled();
    on_hotkey_batch_change.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Reset Defaults" }));
    expect(on_hotkey_batch_change).toHaveBeenCalledTimes(1);
    expect(on_hotkey_batch_change.mock.calls[0]?.[0].changes).toEqual([
      { id: "aimbot", keybind: __universal_defaults.combat_v2.aimbot.binding.keybind },
      { id: "silent", keybind: __universal_defaults.combat_v2.silent.binding.keybind },
      { id: "trigger", keybind: __universal_defaults.combat_v2.trigger.binding.keybind },
      { id: "walkspeed", keybind: __universal_defaults.player_mods.walkspeed.binding.keybind },
      { id: "fly", keybind: __universal_defaults.player_mods.fly.binding.keybind },
      { id: "float", keybind: __universal_defaults.player_mods.float.binding.keybind },
      { id: "noclip", keybind: __universal_defaults.player_mods.noclip.keybind },
      { id: "infinite_jump", keybind: __universal_defaults.player_mods.infinite_jump.keybind },
      { id: "click_tp", keybind: __universal_defaults.player_mods.click_tp.keybind },
      { id: "backtrack", keybind: __universal_defaults.player_mods.backtrack.binding.keybind },
      { id: "target_hovering", keybind: __universal_defaults.player_mods.target_hovering.binding.keybind },
      { id: "anti_fling", keybind: __universal_defaults.player_mods.anti_fling.keybind },
      { id: "freecam", keybind: __universal_defaults.utilities.freecam.binding.keybind },
      { id: "auto_clicker", keybind: __universal_defaults.utilities.auto_clicker.binding.keybind }
    ]);
    expect(on_hotkey_batch_change.mock.calls[0]?.[0].patch).toMatchObject({
      universal: {
        combat_v2: {
          aimbot: { binding: __universal_defaults.combat_v2.aimbot.binding },
          runtime_mode: "v2"
        },
        player_mods: { fly: { binding: __universal_defaults.player_mods.fly.binding } }
      }
    });

  });

  it("aborts config creation on a barrier failure and preserves the retry name", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => (command === "list_configs" ? [] : undefined));
    const { barrier, store } = create_store();

    barrier.mockResolvedValueOnce({ error: "disk is read-only", state: store.get_snapshot().state, status: "failed" });
    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("list_configs"));
    const name = screen.getByRole("textbox", { name: "Universal Config Name" });

    fireEvent.change(name, { target: { value: "retry-me" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(screen.getByText("disk is read-only")).toBeInTheDocument());
    expect(name).toHaveValue("retry-me");
    expect(__bridge.invoke.mock.calls.some(([command]) => command === "save_config")).toBe(false);

  });

  it("preserves Create and Save As names when the backend rejects", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "list_configs") return [];
      if (command === "save_config") throw new Error("name is unavailable");
      return undefined;

    });
    const { store } = create_store();

    render(<__UniversalConfigs store={store} />);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("list_configs"));
    const name = screen.getByRole("textbox", { name: "Universal Config Name" });

    for (const label of ["Create", "Save As"]) {
      fireEvent.change(name, { target: { value: `${label.toLowerCase()}-retry` } });
      fireEvent.click(screen.getByRole("button", { name: label }));
      await waitFor(() => expect(screen.getByText("name is unavailable")).toBeInTheDocument());
      expect(name).toHaveValue(`${label.toLowerCase()}-retry`);
    }

  });

});
