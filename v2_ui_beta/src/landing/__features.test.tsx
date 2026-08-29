import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __Features } from "./__features";

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn().mockResolvedValue(() => undefined),

}));

vi.mock("./__esp_preview", () => ({

  __UniversalPreview: () => <div aria-label="Local 3D avatar preview" />,

}));

describe("Universal v2 Combat", () => {

  afterEach(cleanup);

  it("shows the game select notification before any game-specific navigation", () => {

    render(<__Features on_close={vi.fn()} />);

    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Run" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();

  });

  it("reveals only the detected Blade Ball profile after Run", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    expect(screen.getByRole("button", { name: "Ability ESP" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
    await waitFor(() => expect(container.querySelector("[data-v2-frame='game-notice']")).toBeNull());

  });

  it("does not expose Universal visuals for a Blade Ball selection", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    expect(container.querySelector("[data-v2-frame='universal-visuals-preview']")).toBeNull();
    expect(screen.queryByRole("button", { name: "Visuals" })).toBeNull();

  });

  it("keeps Blade Ball Ability ESP as a V2-only feature", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    fireEvent.click(screen.getByRole("button", { name: "Ability ESP" }));

    expect(screen.getByRole("heading", { name: "Ability ESP" })).not.toBeNull();
    await waitFor(() => {

      expect(screen.getByRole("switch", { name: "Blade Ball ability" })).not.toBeNull();

    });
    expect(screen.queryByRole("button", { name: "Combat" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Automation" })).toBeNull();

  });

  it("shows only the selected Blade Ball navigation after Run", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    await waitFor(() => {

      expect(screen.getByRole("button", { name: "Ability ESP" })).not.toBeNull();
      expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull();

    });

  });

});
