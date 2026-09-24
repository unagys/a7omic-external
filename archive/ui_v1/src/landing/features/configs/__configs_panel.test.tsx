import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __ConfigsPanel } from "./__configs_panel";

const {
  __delete_config,
  __list_configs,
  __load_config,
  __save_config,
  __set_config_auto_load,
} = vi.hoisted(() => ({

  __delete_config: vi.fn(),
  __list_configs: vi.fn(),
  __load_config: vi.fn(),
  __save_config: vi.fn(),
  __set_config_auto_load: vi.fn(),

}));

vi.mock("../../../lib/__api", () => ({

  delete_config: __delete_config,
  list_configs: __list_configs,
  load_config: __load_config,
  save_config: __save_config,
  set_config_auto_load: __set_config_auto_load,

}));

describe("configs panel", () => {

  beforeEach(() => {

    __delete_config.mockReset().mockResolvedValue(undefined);
    __list_configs.mockReset().mockResolvedValue([{
      auto_load: false,
      modified_at_ms: 1_777_777_777_000,
      name: "Default",
      profile: "blade_ball",
      size: 2048,
    }]);
    __load_config.mockReset().mockResolvedValue(undefined);
    __save_config.mockReset().mockResolvedValue(undefined);
    __set_config_auto_load.mockReset().mockResolvedValue(undefined);

  });

  it("runs every local config action through the backend", async () => {

    render(<__ConfigsPanel />);

    expect(await screen.findByText("Default")).toBeInTheDocument();
    expect(screen.getByText("2.0 KB", { exact: false })).toBeInTheDocument();

    fireEvent.change(screen.getByRole("textbox", { name: "Config name" }), { target: { value: "Clash Setup" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(__save_config).toHaveBeenCalledWith("Clash Setup"));

    fireEvent.click(screen.getByRole("button", { name: "Load" }));
    await waitFor(() => expect(__load_config).toHaveBeenCalledWith("Default"));

    fireEvent.click(screen.getByRole("switch", { name: "Auto load Default" }));
    await waitFor(() => expect(__set_config_auto_load).toHaveBeenCalledWith("Default"));

    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = screen.getByRole("dialog", { name: "Delete config?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(__delete_config).toHaveBeenCalledWith("Default"));
    expect(__list_configs.mock.calls.length).toBeGreaterThanOrEqual(5);

  });

  it("shows backend failures instead of leaving the panel blank", async () => {

    __list_configs.mockRejectedValue(new Error("config directory unavailable"));
    render(<__ConfigsPanel />);

    expect(await screen.findByRole("alert")).toHaveTextContent("config directory unavailable");
    expect(screen.getByText("No local configs yet.", { exact: false })).toBeInTheDocument();

  });

});
