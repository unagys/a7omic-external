import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { settings_store } from "../../../../../src/lib/settings/__store";
import type { universal_npc_settings } from "../../../../../src/lib/__universal";
import { __universal_npcs as __UniversalNpcs } from "../../../../../src/landing/games/universal/__npcs";

const __npc: universal_npc_settings = {

  id: "abcdef12-3456-4789-abcd-ef1234567890",
  name: "Guard",
  path: "Workspace/Enemies/Guard",
  enabled: true,
  source: "model",
  match_mode: "exact_path",
  allow_multiple: false,
  ignore_players: true,
  hostile: true,
  visuals: {
    enabled: false,
    box_enabled: true,
    name: true,
    distance: true,
    health_bar: true,
    tracers: false,
    skeleton: false,
    chams: false,
    color: "#FF4D5A",
    max_distance: 1000
  }

};

function create_store(npcs: universal_npc_settings[] = [__npc]) {

  const update       = vi.fn().mockResolvedValue(undefined);
  const queue_slider = vi.fn();
  const snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: { settings: { universal: { npcs } } }

  };
  const store = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: () => () => undefined,
    update

  } as unknown as settings_store;

  return { queue_slider, store, update };

}

describe("Universal custom NPC editor", () => {

  afterEach(() => cleanup());

  it("edits source identity and visual settings as one validated NPC array", async () => {

    const { store, update } = create_store();

    render(<__UniversalNpcs store={store} />);

    expect(screen.getByRole("table", { name: "NPC sources" })).toBeInTheDocument();
    expect(screen.queryByLabelText("Custom NPC path")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open Guard settings" }));
    const path_input = await screen.findByLabelText("Custom NPC path");
    for (const description of [
      "Scan this source in the roster worker.",
      "Use Workspace/Folder/Model or game.Workspace.Folder.Model.",
      "Exact Path traverses direct children. Name searches bounded Workspace descendants.",
      "Track every matching model instead of the first valid one.",
      "Skip character models already owned by Roblox Players.",
      "Hostile NPCs participate as enemies in team-aware targeting.",
      "Render this profile independently from Player ESP.",
      "Render exact cached avatar meshes through world depth."
    ])
      expect(screen.queryByText(description)).toBeNull();
    await act(async () => {

      fireEvent.change(path_input, { target: { value: "game.Workspace.Bots.Guard" } });

    });
    await act(async () => {

      fireEvent.blur(path_input);

    });

    expect(update).toHaveBeenLastCalledWith({
      universal: { npcs: [{ ...__npc, path: "game.Workspace.Bots.Guard" }] }
    });

    fireEvent.click(screen.getByLabelText("Custom NPC ESP"));
    expect(update).toHaveBeenLastCalledWith({
      universal: { npcs: [{ ...__npc, visuals: { ...__npc.visuals, enabled: true } }] }
    });

  });

  it("creates, duplicates, and removes profiles with canonical UUIDs", async () => {

    const random_uuid = vi
      .spyOn(globalThis.crypto, "randomUUID")
      .mockReturnValueOnce("12345678-1234-4789-abcd-ef1234567890")
      .mockReturnValueOnce("87654321-4321-4789-abcd-ef1234567890");
    const empty       = create_store([]);
    const view        = render(<__UniversalNpcs store={empty.store} />);

    fireEvent.click(screen.getByRole("button", { name: "Add NPC source" }));
    expect(screen.getByRole("dialog", { name: "Add NPC Source" })).toBeInTheDocument();
    fireEvent.change(screen.getByRole("textbox", { name: "Name" }), { target: { value: "Sentinel" } });
    fireEvent.change(screen.getByRole("textbox", { name: "Path" }), {
      target: { value: "Workspace/Enemies/Sentinel" }
    });
    fireEvent.click(screen.getByRole("button", { name: "Add Source" }));
    expect(empty.update.mock.calls[0]?.[0].universal.npcs[0]).toMatchObject({
      id: "12345678-1234-4789-abcd-ef1234567890",
      name: "Sentinel",
      path: "Workspace/Enemies/Sentinel",
      source: "model"
    });

    view.unmount();
    const filled = create_store();
    render(<__UniversalNpcs store={filled.store} />);
    fireEvent.click(screen.getByRole("button", { name: "Open Guard settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Duplicate" }));
    expect(filled.update.mock.calls[0]?.[0].universal.npcs[1]).toMatchObject({
      id: "87654321-4321-4789-abcd-ef1234567890",
      name: "Guard Copy"
    });
    cleanup();
    render(<__UniversalNpcs store={filled.store} />);
    fireEvent.click(screen.getByRole("button", { name: "Open Guard settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Remove" }));
    expect(filled.update).toHaveBeenLastCalledWith({ universal: { npcs: [] } });
    random_uuid.mockRestore();

  });

  it("keeps the source picker and settings on separate surfaces", async () => {

    const { store } = create_store();

    render(<__UniversalNpcs store={store} />);
    expect(screen.getByText("Workspace/Enemies/Guard")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Duplicate" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Add NPC source" }));
    expect(screen.getByRole("tab", { name: "Model", selected: true })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Directory", selected: false })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "NPC source match mode" })).toHaveClass("w-full", "justify-between");
    fireEvent.click(screen.getByRole("button", { name: "Close NPC source picker" }));

    fireEvent.click(screen.getByRole("button", { name: "Open Guard settings" }));
    const back_button = await screen.findByRole("button", { name: "NPC Sources" });
    await waitFor(() => expect(screen.queryByRole("table", { name: "NPC sources" })).toBeNull());
    fireEvent.click(back_button);
    expect(await screen.findByRole("table", { name: "NPC sources" })).toBeInTheDocument();

  });

});
