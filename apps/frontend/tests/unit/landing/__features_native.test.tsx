import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __features as __Features } from "../../../src/landing/__features";

const __bridge = vi.hoisted(() => ({
  get_runtime_mode: vi.fn(),
  invoke_backend: vi.fn()
}));

vi.mock("../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: __bridge.get_runtime_mode,
  invoke_backend: __bridge.invoke_backend
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined)
}));

describe("v2 feature profile wiring", () => {

  beforeEach(() => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });

    __bridge.get_runtime_mode.mockReset();
    __bridge.get_runtime_mode.mockReturnValue("native");
    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") {
        return Promise.resolve({ game_name: null, thumbnail_url: null });
      }
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "universal" });

      return Promise.reject(new Error("not needed for this test"));

    });

  });

  afterEach(cleanup);

  it("waits for Run before activating the detected profile", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "Blade Ball", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "blade_ball" });

      return Promise.reject(new Error("not needed for this test"));

    });

    render(<__Features on_close={vi.fn()} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_home_state"));
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("select_game_profile", {
      profile: "blade_ball"
    });
    fireEvent.click(await screen.findByRole("button", { name: "Run" }));
    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", {
        profile: "blade_ball"
      })
    );

  });

  it("uses the current Roblox game thumbnail for Universal", async () => {

    const __thumbnail = "https://tr.rbxcdn.com/current-game/512/512/Image/Png/noFilter";

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({ game_name: "Current Experience", thumbnail_url: __thumbnail });

      return Promise.reject(new Error("not needed for this test"));

    });
    render(<__Features on_close={vi.fn()} />);

    const __prompt = await screen.findByRole("complementary", { name: "Universal supported game" });

    expect(Array.from(__prompt.querySelectorAll("img")).map((image) => image.src)).toEqual([__thumbnail, __thumbnail]);

  });

  it("applies the same gate through the local browser bridge", async () => {

    __bridge.get_runtime_mode.mockReturnValue("app");
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "Blade Ball", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "blade_ball" });

      return Promise.reject(new Error("not needed for this test"));

    });

    render(<__Features on_close={vi.fn()} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_home_state"));
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("select_game_profile", {
      profile: "blade_ball"
    });
    fireEvent.click(await screen.findByRole("button", { name: "Run" }));
    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", {
        profile: "blade_ball"
      })
    );

  });

  it("keeps Blade Ball Ability ESP on the dedicated profile", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "Blade Ball", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "blade_ball" });

      return Promise.reject(new Error("not needed for this test"));

    });
    render(<__Features on_close={vi.fn()} />);

    expect(await screen.findByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    fireEvent.click(await screen.findByRole("button", { name: "Ability ESP" }));

    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", {
        profile: "blade_ball"
      })
    );
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("select_game_profile", {
      profile: "universal"
    });

  });

  it("keeps the prompt over controls when the selected profile is not confirmed", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "Blade Ball", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "violence_district" });

      return Promise.reject(new Error("not needed for this test"));

    });
    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(await screen.findByRole("button", { name: "Run" }));

    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("did not confirm"));
    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();

  });

  it("shows one Run action and selects the detected profile", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({ game_name: "Violence District", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "violence_district" });
      return Promise.reject(new Error("not needed for this test"));

    });
    render(<__Features on_close={vi.fn()} />);

    const __prompt = await screen.findByRole("complementary", { name: "Violence District supported game" });

    expect(within(__prompt).getAllByRole("button", { name: /^Run/ })).toHaveLength(1);
    fireEvent.click(within(__prompt).getByRole("button", { name: "Run" }));
    await screen.findByRole("navigation", { name: "Violence District feature sections" });
    expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", { profile: "violence_district" });

  });

  it("selects the separate Hypershot profile with Universal controls", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "🔥Hypershot", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "hypershot" });

      return Promise.reject(new Error("not needed for this test"));

    });
    render(<__Features on_close={vi.fn()} />);

    expect(await screen.findByRole("complementary", { name: "Hypershot supported game" })).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await screen.findByRole("navigation", { name: "Hypershot feature sections" });

    expect(screen.getByRole("button", { name: "Aimbot" })).not.toBeNull();
    expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", { profile: "hypershot" });

  });

  it("selects Violence District when a VD tab opens", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({ game_name: "Violence District", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: "violence_district" });

      return Promise.reject(new Error("not needed for this test"));

    });
    render(<__Features on_close={vi.fn()} />);

    expect(await screen.findByRole("complementary", { name: "Violence District supported game" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    for (const __tab of ["Combat", "Visuals", "World", "Player", "Misc", "Settings"]) {
      expect(await screen.findByRole("button", { name: `Violence District ${__tab}` })).not.toBeNull();
    }
    fireEvent.click(screen.getByRole("button", { name: "Violence District Combat" }));

    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", {
        profile: "violence_district"
      })
    );

  });

});
