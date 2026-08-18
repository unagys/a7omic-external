import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __App } from "./__app";

const { __invoke, __start_dragging } = vi.hoisted(() => ({ __invoke: vi.fn(), __start_dragging: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: __invoke,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: vi.fn().mockResolvedValue(undefined),
    startDragging: __start_dragging,
    toggleMaximize: vi.fn().mockResolvedValue(undefined),
  }),
}));

async function unlock() {

  fireEvent.click(await screen.findByRole("button", { name: "Get started" }));
  fireEvent.click(await screen.findByRole("button", { name: "Enter license key" }));
  fireEvent.change(await screen.findByLabelText("License key"), { target: { value: "test-license" } });
  fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
  await screen.findByLabelText("Workspace canvas");

}

describe("app", () => {

  beforeEach(() => {

    __invoke.mockReset();
    __invoke.mockResolvedValue(undefined);
    __start_dragging.mockReset();
    __start_dragging.mockResolvedValue(undefined);

  });

  it("shows the login gate and validates the license key", async () => {

    render(<__App />);

    expect(screen.getByRole("heading", { name: "Atomic" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Get started" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));
    expect(await screen.findByRole("button", { name: "Continue with Discord" })).toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: "Enter license key" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Enter a license key to continue.")).toBeInTheDocument();

  });

  it("shows Auto Parry by default and settings only on the settings tab", async () => {

    render(<__App />);
    await unlock();

    expect(screen.getByRole("heading", { name: "Auto Parry", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByLabelText("Workspace canvas")).not.toBeEmptyDOMElement();
    expect(screen.getByRole("heading", { name: "Settings", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Menu" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Streamproof" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("switch", { name: "Streamproof" }));
    const warning_dialog = screen.getByRole("dialog", { name: "Turn off Streamproof?" });
    const app_shell      = screen.getByRole("main");

    expect(warning_dialog).toBeInTheDocument();
    expect(app_shell).toHaveAttribute("data-app-shell");
    expect(app_shell).toContainElement(warning_dialog);
    expect(screen.getByLabelText("Workspace canvas")).not.toContainElement(warning_dialog);
    expect(warning_dialog.parentElement).toHaveClass("absolute", "inset-0");
    expect(warning_dialog.parentElement?.parentElement).toBe(app_shell);
    expect(screen.getByRole("switch", { name: "Streamproof" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("button", { name: "Keep enabled" }));
    fireEvent.click(screen.getByRole("switch", { name: "Streamproof" }));
    fireEvent.click(screen.getByRole("button", { name: "Turn off" }));
    expect(screen.getByRole("switch", { name: "Streamproof" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("button", { name: "Insert" })).toHaveClass("w-fit");
    expect(screen.getByRole("button", { name: "Rescan" })).toHaveClass("h-7", "border-0", "bg-transparent");
    expect(screen.getByRole("button", { name: "Rescan" })).toHaveClass("text-[12px]");
    expect(screen.getByRole("button", { name: "Rescan" }).querySelector("img")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Eject" })).toHaveClass("h-7", "border-0", "bg-transparent", "text-[12px]");
    expect(screen.getByRole("button", { name: "Eject" }).querySelector("img")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign out" })).toHaveClass("h-7", "text-[12px]");
    expect(screen.getByRole("switch", { name: "Display FPS" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("switch", { name: "Display Ping" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("switch", { name: "Staff Detector" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("heading", { name: "About Atomic" })).toBeInTheDocument();
    expect(screen.getByText("Current Version")).toBeInTheDocument();
    expect(screen.getByText("Current Roblox Version")).toBeInTheDocument();
    expect(screen.getByText("Background service")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for updates" })).toHaveClass("h-8");
    expect(screen.queryByRole("combobox", { name: "Appearance" })).not.toBeInTheDocument();
    expect(screen.getByText("Copyright © 2026 Atomic LancarJaya")).toBeInTheDocument();
    expect(screen.getByText("Made with love by 7Kim")).toBeInTheDocument();
    expect(screen.queryByText("Authorized test target")).not.toBeInTheDocument();
    for (const tab of ["Autoparry", "Triggerbot", "Auto Spam", "Manual Spam", "Ball Stats", "ESP", "Player", "Fastflags", "Settings", "Configs", "Cloud", "Design Playground"]) {
      expect(screen.getByRole("button", { name: tab })).toBeInTheDocument();
    }
    expect(screen.getByRole("button", { name: "Settings" })).toHaveClass("h-8");
    expect(screen.getByRole("button", { name: "Account" })).toBeInTheDocument();
    expect(screen.getByAltText("Account avatar")).toBeInTheDocument();
    expect(screen.getAllByText("{Display_Name}")).toHaveLength(2);
    expect(screen.getAllByText("Expire until...")).toHaveLength(2);

  });

  it("controls Auto Parry features and shows status notifications", async () => {

    render(<__App />);
    await unlock();

    expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Configuration" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Humanizer" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Auto Curve" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Auto Parry" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("button", { name: "Auto Parry activation mode: Toggle" })).toBeInTheDocument();
    const auto_parry_keybind = screen.getByRole("button", { name: "Auto Parry keybind: Q" });

    expect(auto_parry_keybind).toHaveClass("w-fit", "min-w-0");
    expect(auto_parry_keybind.querySelector('[data-slot="cmd-box-icon"]')).toBeInTheDocument();
    expect(screen.getByText("Automatically parries incoming ball attacks.")).toBeInTheDocument();
    expect(screen.getByText("Choose the input method used to send a parry.")).toBeInTheDocument();
    expect(screen.getByText("Randomizes each parry within the configured accuracy range.")).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Parry Accuracy" })).toHaveValue("86");
    expect(screen.getByRole("slider", { name: "Parry Accuracy Range minimum" })).toHaveValue("78");
    expect(screen.getByRole("slider", { name: "Parry Accuracy Range maximum" })).toHaveValue("94");

    fireEvent.click(screen.getByRole("switch", { name: "Auto Parry" }));
    expect(screen.getByRole("switch", { name: "Auto Parry" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("status", { name: "Auto Parry disabled" })).toHaveTextContent("Auto Parry");
    expect(screen.getByRole("status", { name: "Auto Parry disabled" })).toHaveTextContent("Disabled");

    fireEvent.click(screen.getByRole("button", { name: "Auto Curve activation mode: Hold" }));
    fireEvent.click(screen.getByRole("option", { name: "Toggle" }));
    expect(screen.getByRole("button", { name: "Auto Curve activation mode: Toggle" })).toBeInTheDocument();

  });

  it("shows the reusable components in the design playground", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Design Playground" }));

    expect(screen.getByRole("heading", { name: "Design Playground", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Settings rows" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Form controls" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Status feedback" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Icon library" })).not.toBeInTheDocument();
    const playground_content = screen.getByRole("heading", { name: "Design Playground", level: 1 }).parentElement;

    expect(playground_content).toHaveClass("w-[82%]", "max-w-[760px]", "pt-10");
    expect(playground_content?.querySelector(".grid-cols-2")).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Standard Toggle" })).toBeInTheDocument();
    const slider        = screen.getByRole("slider", { name: "Slider" });
    const range_minimum = screen.getByRole("slider", { name: "Range Slider minimum" });
    const range_maximum = screen.getByRole("slider", { name: "Range Slider maximum" });
    const select_button = screen.getByRole("button", { name: "Select: Balanced" });

    expect(slider).toBeInTheDocument();
    expect(slider.closest("label")).toHaveClass("min-h-[64px]", "py-2");
    expect(slider.closest("label")?.querySelector('[data-slot="slider-track"]')).toBeInTheDocument();
    expect(slider.closest("label")?.querySelector('[data-slot="slider-thumb"]')).toBeInTheDocument();
    expect(slider.closest("label")?.querySelector('[data-slot="slider-value"]')).toHaveTextContent("64%");
    expect(slider.closest("label")?.querySelector('[data-slot="slider-popover"]')).not.toBeInTheDocument();
    expect(range_minimum).toHaveValue("24");
    expect(range_maximum).toHaveValue("76");
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-value"]')).toHaveTextContent("24% – 76%");
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-lower-thumb"]')).toBeInTheDocument();
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-upper-thumb"]')).toBeInTheDocument();
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-popover"]')).not.toBeInTheDocument();
    fireEvent.change(range_minimum, { target: { value: "38" } });
    fireEvent.change(range_maximum, { target: { value: "68" } });
    expect(range_minimum).toHaveValue("38");
    expect(range_maximum).toHaveValue("68");
    const color_trigger = screen.getByRole("button", { name: "Color Picker: #2FD4B1" });

    expect(color_trigger).toHaveAttribute("aria-haspopup", "dialog");
    fireEvent.click(color_trigger);
    const color_dialog = screen.getByRole("dialog", { name: "Color Picker picker" });

    expect(color_dialog).toHaveClass("w-[230px]");
    expect(screen.getByRole("slider", { name: "Color Picker hue" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Color Picker saturation" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Color Picker brightness" })).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Color Picker hex value" })).toHaveValue("#2FD4B1");
    fireEvent.click(screen.getByRole("button", { name: "Use color #FF6B6B" }));
    expect(color_trigger).toHaveTextContent("#FF6B6B");
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Color Picker picker" })).not.toBeInTheDocument());
    expect(select_button).toHaveAttribute("aria-haspopup", "listbox");
    fireEvent.click(select_button);
    const select_listbox = screen.getByRole("listbox", { name: "Select" });
    const performance    = screen.getByRole("option", { name: "Performance" });

    expect(select_listbox).toHaveClass("w-[170px]", "gap-1");
    expect(performance).toHaveClass("min-h-8");
    fireEvent.click(performance);
    expect(select_button).toHaveTextContent("Performance");
    expect(screen.queryByText("Attached · PID 7421")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Stream proof diagnostics")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Open dialog" }));
    expect(screen.getByRole("dialog", { name: "Dialog preview" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Dialog preview" })).not.toBeInTheDocument());

  });

  it("removes the annotated toolbar actions, logo stroke, and sidebar divider", async () => {

    render(<__App />);
    await unlock();

    const top_bar = screen.getByRole("banner", { name: "Window toolbar" });

    expect(within(top_bar).queryByRole("button", { name: "Toggle maximize" })).not.toBeInTheDocument();
    expect(within(top_bar).queryByRole("button", { name: "Send feedback" })).not.toBeInTheDocument();

    const brand_mark = screen.getByText("Atomic").previousElementSibling;
    const sidebar    = screen.getByRole("navigation", { name: "Feature sections" }).closest("aside");

    expect(brand_mark).not.toHaveClass("border");
    expect(sidebar).not.toHaveClass("border-r");

  });

  it("navigates and filters settings", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Next section" }));
    expect(screen.getByLabelText("Workspace canvas")).toBeEmptyDOMElement();

    fireEvent.change(screen.getByRole("searchbox", { name: "Search settings" }), { target: { value: "configs" } });
    expect(screen.getByRole("button", { name: "Configs" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Autoparry" })).not.toBeInTheDocument();

  });

  it("collapses the Board UI sidebar and opens search from the shortcut", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Collapse sidebar" }));
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();

    fireEvent.keyDown(window, { ctrlKey: true, key: "k" });
    await waitFor(() => expect(screen.getByRole("searchbox", { name: "Search settings" })).toHaveFocus());

  });

  it("starts native window dragging from the glass top bar", async () => {

    render(<__App />);
    await unlock();

    const top_bar = screen.getByRole("banner", { name: "Window toolbar" });
    expect(top_bar).toHaveAttribute("data-tauri-drag-region");
    fireEvent.mouseDown(top_bar, { button: 0 });

    await waitFor(() => expect(__start_dragging).toHaveBeenCalledTimes(1));

  });

});
