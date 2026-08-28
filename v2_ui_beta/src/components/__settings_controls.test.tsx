import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { __SettingsKeybind, __SettingsSelect, __SettingsToggle } from "./__settings_controls";

describe("settings controls", () => {

  it("captures numeric keyboard and mouse keybinds", async () => {

    const __change = vi.fn();
    const { rerender } = render(<__SettingsKeybind label="Combat binding" on_change={__change} value={69} />);

    fireEvent.click(screen.getByRole("button", { name: "Combat binding: E" }));
    fireEvent.keyDown(window, { key: "K", keyCode: 75 });

    expect(__change).toHaveBeenLastCalledWith(75);

    rerender(<__SettingsKeybind label="Combat binding" on_change={__change} value={75} />);
    fireEvent.click(screen.getByRole("button", { name: "Combat binding: K" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Combat binding: press a shortcut" })).not.toBeNull());
    fireEvent.mouseDown(window, { button: 2 });

    expect(__change).toHaveBeenLastCalledWith(2);

  });

  it("keeps Select controlled by its value prop", () => {

    const __change = vi.fn();
    const { rerender } = render(<__SettingsSelect label="Aim type" on_change={__change} options={["Mouse", "Camera"]} value="Mouse" />);

    fireEvent.click(screen.getByRole("button", { name: "Aim type" }));
    fireEvent.click(screen.getByRole("option", { name: "Camera" }));

    expect(__change).toHaveBeenCalledWith("Camera");
    expect(screen.getByRole("button", { name: "Aim type" }).textContent).toContain("Mouse");

    rerender(<__SettingsSelect label="Aim type" on_change={__change} options={["Mouse", "Camera"]} value="Camera" />);

    expect(screen.getByRole("button", { name: "Aim type" }).textContent).toContain("Camera");

  });

  it("prevents disabled controls from dispatching changes", () => {

    const __change = vi.fn();

    render(<__SettingsToggle checked={false} disabled label="Dependent option" on_change={__change} />);
    fireEvent.click(screen.getByRole("switch", { name: "Dependent option" }));

    expect(__change).not.toHaveBeenCalled();

  });

});
