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

  it("captures and labels the semicolon virtual key", () => {

    const __change = vi.fn();

    render(<__SettingsKeybind label="Menu key" on_change={__change} value={186} />);

    const __button = screen.getByRole("button", { name: "Menu key: ;" });

    fireEvent.click(__button);
    fireEvent.keyDown(window, { code: "Semicolon", key: ";", keyCode: 186 });

    expect(__change).toHaveBeenLastCalledWith(186);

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

  it("anchors Select before its opening frame", () => {

    render(<__SettingsSelect label="Aim type" options={["Mouse", "Camera"]} value="Mouse" />);

    const __trigger = screen.getByRole("button", { name: "Aim type" });

    vi.spyOn(__trigger, "getBoundingClientRect").mockReturnValue({

      bottom: 120,
      height: 32,
      left: 200,
      right: 300,
      toJSON: () => ({}),
      top: 88,
      width: 100,
      x: 200,
      y: 88,

    });

    fireEvent.click(__trigger);

    const __menu = screen.getByRole("listbox", { name: "Aim type options" });

    expect(__menu).toHaveStyle({ left: "34px", maxHeight: "288px", top: "124px" });
    expect(__menu.classList.contains("overflow-y-auto")).toBe(true);
    expect(__menu.classList.contains("[scrollbar-gutter:stable]")).toBe(false);

  });

  it("opens a constrained Select above when the viewport bottom is tight", () => {

    render(<__SettingsSelect label="Aim type" options={Array.from({ length: 20 }, (_, index) => `Option ${index + 1}`)} value="Option 1" />);

    const __trigger = screen.getByRole("button", { name: "Aim type" });

    vi.spyOn(__trigger, "getBoundingClientRect").mockReturnValue({

      bottom: 732,
      height: 32,
      left: 200,
      right: 300,
      toJSON: () => ({}),
      top: 700,
      width: 100,
      x: 200,
      y: 700,

    });

    fireEvent.click(__trigger);

    const __menu = screen.getByRole("listbox", { name: "Aim type options" });

    expect(__menu).toHaveStyle({ bottom: "72px", maxHeight: "288px" });
    expect(__menu.classList.contains("origin-bottom-right")).toBe(true);

  });

  it("prevents disabled controls from dispatching changes", () => {

    const __change = vi.fn();

    render(<__SettingsToggle checked={false} disabled label="Dependent option" on_change={__change} />);
    fireEvent.click(screen.getByRole("switch", { name: "Dependent option" }));

    expect(__change).not.toHaveBeenCalled();

  });

});
