import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __Features } from "./__features";

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn().mockResolvedValue(() => undefined),

}));

describe("Universal v2 Combat", () => {

  afterEach(cleanup);

  it("opens Combat as a rounded parent and routes its icon children", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Dismiss Blade Ball prompt" }));

    const __combat  = screen.getByRole("button", { name: "Combat" });
    const __aimbot  = screen.getByRole("button", { name: "Aimbot" });
    const __silent  = screen.getByRole("button", { name: "Silent Aim" });
    const __trigger = screen.getByRole("button", { name: "Trigger Bot" });

    expect(__combat.getAttribute("aria-expanded")).toBe("true");
    expect(__aimbot.getAttribute("aria-current")).toBe("page");
    expect(__aimbot.querySelector("svg")).not.toBeNull();
    expect(__silent.querySelector("svg")).not.toBeNull();
    expect(__trigger.querySelector("svg")).not.toBeNull();
    expect(screen.getByRole("heading", { name: "Aimbot" })).not.toBeNull();

    const __layout = container.querySelector<HTMLElement>("[data-layout='grouped-rows']");
    const __groups = Array.from(__layout?.children ?? []).filter((node) => node.tagName === "SECTION");
    const __labels = __groups.map((group) => group.querySelector("p")?.textContent);

    expect(__labels).toEqual([

      "Combat V2",
      "Aimbot Presets",
      "Aimbot",
      "Aimbot Prediction",
      "Aimbot Smoothing",
      "Aimbot FOV",
      "Advanced Aimbot",

    ]);
    expect(__layout?.classList.contains("flex")).toBe(true);
    expect(__layout?.classList.contains("flex-col")).toBe(true);
    expect(__layout?.classList.contains("grid")).toBe(false);

    fireEvent.click(__silent);

    expect(screen.getByRole("heading", { name: "Silent Aim" })).not.toBeNull();
    expect(__silent.getAttribute("aria-current")).toBe("page");
    await waitFor(() => {

      const __next_layout = container.querySelector<HTMLElement>("[data-layout='grouped-rows']");

      expect(__next_layout?.textContent).toContain("Silent Aim Prediction");
      expect(__next_layout?.textContent).toContain("Advanced Silent Aim");
      expect(__next_layout?.textContent).not.toContain("Aimbot Smoothing");

    });

    fireEvent.click(__combat);

    expect(__combat.getAttribute("aria-expanded")).toBe("false");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull());

  });

  it("routes Visuals to the persisted Universal ESP surface", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Dismiss Blade Ball prompt" }));
    fireEvent.click(screen.getByRole("button", { name: "Visuals" }));

    expect(screen.getByRole("heading", { name: "Visuals" })).not.toBeNull();

    await waitFor(() => {

      expect(screen.getByRole("switch", { name: "ESP enabled" })).not.toBeNull();
      expect(screen.getByRole("switch", { name: "ESP wall check" })).not.toBeNull();
      expect(screen.getByRole("switch", { name: "Player line" })).not.toBeNull();

    });

    const __layout = container.querySelector<HTMLElement>("[data-layout='grouped-rows']");

    expect(__layout?.textContent).toContain("Elements");
    expect(__layout?.textContent).toContain("Colors");

  });

  it("shows username and ability ESP settings on Blade Ball Visuals", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    fireEvent.click(screen.getByRole("button", { name: "Visuals" }));

    expect(await screen.findByRole("switch", { name: "Blade Ball ESP enabled" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Blade Ball username" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Blade Ball ability" })).not.toBeNull();

  });

});
