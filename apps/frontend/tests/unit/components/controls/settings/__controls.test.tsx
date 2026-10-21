import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  __settings_collapsible_controls as __SettingsCollapsibleControls,
  __settings_keybind as __SettingsKeybind,
  __settings_notify as __SettingsNotify,
  __settings_range_slider as __SettingsRangeSlider,
  __settings_select as __SettingsSelect,
  __settings_slider as __SettingsSlider,
  __settings_toggle as __SettingsToggle
} from "../../../../../src/components/controls/settings/__controls";

function pointer_event(type: string, client_x: number, pointer_id: number) {

  const __event = new MouseEvent(type, { bubbles: true, button: 0, clientX: client_x });

  Object.defineProperty(__event, "pointerId", { value: pointer_id });

  return __event;

}

describe("settings controls", () => {

  it("keeps the inactive dark toggle thumb distinct from its track", () => {

    render(<__SettingsToggle checked={false} label="Inactive feature" on_change={vi.fn()} />);

    const __toggle = screen.getByRole("switch", { name: "Inactive feature" });
    const __thumb  = __toggle.lastElementChild;

    expect(__toggle).toHaveClass("bg-v2-toggle-track");
    expect(__thumb).toHaveClass("bg-v2-toggle-thumb");
    expect(__thumb).not.toHaveClass("border-settings-border");

  });

  it("reveals binding controls horizontally from an unframed chevron", async () => {

    const __change = vi.fn();

    render(
      <__SettingsCollapsibleControls checked={false} label="Aimbot" on_change={__change}>
        <button type="button">Binding detail</button>
      </__SettingsCollapsibleControls>
    );

    const __toggle = screen.getByRole("button", { name: "Aimbot keybind settings" });

    expect(__toggle).toHaveAttribute("aria-expanded", "false");
    expect(__toggle).toHaveClass("border-0", "bg-transparent");
    expect(screen.queryByRole("button", { name: "Binding detail" })).toBeNull();
    expect(screen.getByRole("switch", { name: "Aimbot enabled" })).toBeInTheDocument();

    fireEvent.click(__toggle);

    expect(__toggle).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByLabelText("Aimbot binding controls")).toHaveClass("gap-2.5");
    expect(screen.getByLabelText("Aimbot keybind settings panel")).toHaveClass(
      "flex",
      "h-8",
      "items-stretch",
      "gap-1.5"
    );
    expect(screen.getByRole("button", { name: "Binding detail" })).toBeInTheDocument();

    fireEvent.click(__toggle);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Binding detail" })).toBeNull());

  });

  it("supports collapsible standalone keybind controls without adding a switch", () => {

    render(
      <__SettingsCollapsibleControls label="Menu Key">
        <button type="button">Menu binding</button>
      </__SettingsCollapsibleControls>
    );

    expect(screen.queryByRole("switch")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Menu Key keybind settings" }));
    expect(screen.getByRole("button", { name: "Menu binding" })).toBeInTheDocument();

  });

  it("renders expanded binding controls as a soft segmented stack", () => {

    render(
      <>
        <__SettingsNotify checked={false} label="Stack notification" on_change={vi.fn()} shape="start" />
        <__SettingsSelect label="Stack mode" options={["Hold"]} shape="middle" value="Hold" />
        <__SettingsKeybind label="Stack keybind" on_change={vi.fn()} shape="end" value={69} />
      </>
    );

    expect(screen.getByRole("button", { name: "Stack notification" })).toHaveClass(
      "h-8",
      "w-10",
      "rounded-full",
      "v2-round-corners"
    );
    expect(screen.getByRole("button", { name: "Stack mode" })).toHaveClass("rounded-md");
    expect(screen.getByRole("button", { name: "Stack keybind: E" })).toHaveClass("rounded-l-[10px]");
    expect(screen.getByRole("button", { name: "Clear Stack keybind" })).toHaveClass("rounded-r-full");

  });

  it("captures numeric keyboard and mouse keybinds", async () => {

    const __change     = vi.fn();
    const { rerender } = render(<__SettingsKeybind label="Combat binding" on_change={__change} value={69} />);

    fireEvent.click(screen.getByRole("button", { name: "Combat binding: E" }));
    fireEvent.keyDown(window, { key: "K", keyCode: 75 });

    expect(__change).toHaveBeenLastCalledWith(75);

    rerender(<__SettingsKeybind label="Combat binding" on_change={__change} value={75} />);
    fireEvent.click(screen.getByRole("button", { name: "Combat binding: K" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Combat binding: press a shortcut" })).not.toBeNull()
    );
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

  it("removes an assigned keybind without entering capture mode", () => {

    const __change = vi.fn();

    render(<__SettingsKeybind label="Combat binding" on_change={__change} value={69} />);
    fireEvent.click(screen.getByRole("button", { name: "Clear Combat binding" }));

    expect(__change).toHaveBeenCalledWith(0);
    expect(screen.queryByRole("button", { name: "Combat binding: press a shortcut" })).toBeNull();

  });

  it("uses the local filled bell as a pressed notification control", () => {

    const __change = vi.fn();

    render(<__SettingsNotify checked={false} label="Aimbot notifications" on_change={__change} />);
    const __button = screen.getByRole("button", { name: "Aimbot notifications" });

    expect(__button).toHaveAttribute("aria-pressed", "false");
    expect(__button.querySelector("img")?.getAttribute("src")).toContain("central-icons-fill/bell-off.svg");
    fireEvent.click(__button);
    expect(__change).toHaveBeenCalledWith(true);

  });

  it("keeps Select controlled by its value prop", () => {

    const __change     = vi.fn();
    const { rerender } = render(
      <__SettingsSelect label="Aim type" on_change={__change} options={["Mouse", "Camera"]} value="Mouse" />
    );

    fireEvent.click(screen.getByRole("button", { name: "Aim type" }));
    fireEvent.click(screen.getByRole("option", { name: "Camera" }));

    expect(__change).toHaveBeenCalledWith("Camera");
    expect(screen.getByRole("button", { name: "Aim type" }).textContent).toContain("Mouse");

    rerender(<__SettingsSelect label="Aim type" on_change={__change} options={["Mouse", "Camera"]} value="Camera" />);

    expect(screen.getByRole("button", { name: "Aim type" }).textContent).toContain("Camera");

  });

  it("pins a full-width Select chevron to the field edge", () => {

    render(<__SettingsSelect full_width label="Match mode" options={["Exact Path", "Name"]} value="Exact Path" />);

    expect(screen.getByRole("button", { name: "Match mode" })).toHaveClass("w-full", "justify-between");

  });

  it("renders descriptive flat Select rows with only a check marking the selection", () => {

    render(
      <__SettingsSelect
        label               = "Aim type"
        option_descriptions = {{ Camera: "Follow the game camera", Mouse: "Move the cursor toward the target" }}
        options             = {["Mouse", "Camera"]}
        value               = "Mouse"
      />
    );
    fireEvent.click(screen.getByRole("button", { name: "Aim type" }));

    const __menu     = screen.getByRole("listbox", { name: "Aim type options" });
    const __selected = screen.getByRole("option", { name: "Mouse" });

    expect(screen.getByText("Move the cursor toward the target")).not.toBeNull();
    expect(__menu.classList.contains("w-[218px]")).toBe(true);
    expect(__menu.classList.contains("rounded-[14px]")).toBe(true);
    expect(__menu.classList.contains("ring-1")).toBe(true);
    expect(__menu.classList.contains("[scrollbar-width:none]")).toBe(true);
    expect(__selected).toHaveAttribute("aria-selected", "true");
    expect(__selected.classList.contains("h-auto")).toBe(true);
    expect(__selected.classList.contains("py-1.5")).toBe(true);
    expect(__selected.classList.contains("rounded-[11px]")).toBe(true);
    expect(__selected.classList.contains("bg-settings-primary-hover")).toBe(false);
    expect(__selected.querySelector('img[src$="central-icons-fill/checkmark-1-small.svg"]')).not.toBeNull();

  });

  it("shows capability reasons only while their options are disabled", () => {

    const __reasons = {

      Camera: "Camera capability is unavailable",
      Mouse: "Mouse capability is unavailable"

    };
    const { rerender } = render(
      <__SettingsSelect label="Aim type" option_reasons={__reasons} options={["Mouse", "Camera"]} value="Mouse" />
    );

    fireEvent.click(screen.getByRole("button", { name: "Aim type" }));
    expect(screen.queryByText("Camera capability is unavailable")).toBeNull();
    expect(screen.queryByText("Mouse capability is unavailable")).toBeNull();

    rerender(
      <__SettingsSelect
        disabled_options = {["Camera"]}
        label            = "Aim type"
        option_reasons   = {__reasons}
        options          = {["Mouse", "Camera"]}
        value            = "Mouse"
      />
    );
    expect(screen.getByText("Camera capability is unavailable")).not.toBeNull();
    expect(screen.queryByText("Mouse capability is unavailable")).toBeNull();

  });

  it("reuses Select behavior for icon-only action menus", () => {

    const __change = vi.fn();

    render(
      <__SettingsSelect
        appearance   = "icon"
        icon_name    = "circle-dots-center-2"
        label        = "Row actions"
        on_change    = {__change}
        option_icons = {{ "Copy as JSON": "clipboard-2", View: "eye-open" }}
        options      = {["View", "Copy as JSON"]}
        value        = "Actions"
      />
    );

    const __trigger = screen.getByRole("button", { name: "Row actions" });

    expect(__trigger).toHaveClass("bg-transparent", "size-7");
    expect(__trigger.textContent).toBe("");
    expect(__trigger.querySelector('[style*="central-icons-fill/circle-dots-center-2.svg"]')).not.toBeNull();
    fireEvent.click(__trigger);
    expect(screen.getByRole("listbox", { name: "Row actions options" })).toHaveClass(
      "bg-settings-primary",
      "text-settings-text-primary",
      "backdrop-blur-xl"
    );
    expect(document.querySelector('[style*="central-icons-fill/eye-open.svg"]')).not.toBeNull();
    expect(document.querySelector('[style*="central-icons-fill/clipboard-2.svg"]')).not.toBeNull();
    fireEvent.click(screen.getByRole("option", { name: "Copy as JSON" }));
    expect(__change).toHaveBeenCalledWith("Copy as JSON");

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
      y: 88
    });

    fireEvent.click(__trigger);

    const __menu = screen.getByRole("listbox", { name: "Aim type options" });

    expect(__menu).toHaveStyle({ left: "82px", maxHeight: "196px", top: "124px" });
    expect(screen.getByRole("option", { name: "Mouse" }).classList.contains("min-h-7")).toBe(true);
    expect(__menu.classList.contains("overflow-y-auto")).toBe(true);
    expect(__menu.classList.contains("[scrollbar-gutter:stable]")).toBe(false);

  });

  it("opens a constrained Select above when the viewport bottom is tight", () => {

    render(
      <__SettingsSelect
        label   = "Aim type"
        options = {Array.from({ length: 20 }, (_, index) => `Option ${index + 1}`)}
        value   = "Option 1"
      />
    );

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
      y: 700
    });

    fireEvent.click(__trigger);

    const __menu = screen.getByRole("listbox", { name: "Aim type options" });

    expect(__menu).toHaveStyle({ bottom: "72px", maxHeight: "196px" });
    expect(__menu.classList.contains("origin-bottom-right")).toBe(true);

  });

  it("prevents disabled controls from dispatching changes", () => {

    const __change = vi.fn();

    render(<__SettingsToggle checked={false} disabled label="Dependent option" on_change={__change} />);
    fireEvent.click(screen.getByRole("switch", { name: "Dependent option" }));

    expect(__change).not.toHaveBeenCalled();

  });

  it("reuses Select as a cursor-anchored action menu", () => {

    const __change = vi.fn();
    const __close  = vi.fn();

    render(
      <__SettingsSelect
        context_position = {{ x: 240, y: 180 }}
        label            = "Camera context menu"
        on_change        = {__change}
        on_close         = {__close}
        option_icons     = {{ Copy: "clipboard-2" }}
        options          = {["Copy", "Copy Path"]}
        value            = "Actions"
      />
    );

    expect(screen.queryByRole("button", { name: "Camera context menu" })).toBeNull();
    const __menu = screen.getByRole("menu", { name: "Camera context menu" });

    expect(__menu).toHaveClass("bg-settings-primary", "text-settings-text-primary", "origin-top-left");
    expect(__menu).toHaveStyle({ left: "240px", top: "180px" });
    expect(
      screen.getByRole("menuitem", { name: "Copy" }).querySelector('[style*="central-icons-fill/clipboard-2.svg"]')
    ).not.toBeNull();
    fireEvent.click(screen.getByRole("menuitem", { name: "Copy Path" }));
    expect(__change).toHaveBeenCalledWith("Copy Path");
    expect(__close).toHaveBeenCalledOnce();

  });

  it("renders the compact value-only Slider and dispatches native range changes", () => {

    const __change = vi.fn();

    render(<__SettingsSlider label="Aim FOV" max={100} min={0} on_change={__change} value={34} />);

    const __slider  = screen.getByRole("slider", { name: "Aim FOV" });
    const __surface = __slider.parentElement;

    expect(__surface).toHaveAttribute("data-slider-kind", "single");
    expect(__surface).toHaveClass("h-8", "w-[218px]", "rounded-[10px]");
    expect(__surface).not.toHaveClass("focus-within:ring-2");
    expect(__surface).toHaveTextContent("34%");
    expect(__surface).not.toHaveTextContent("Aim FOV");
    expect(__surface?.querySelector("[data-slider-fill]")).toHaveClass("bg-settings-text-primary/14");
    expect(__surface?.querySelector('[data-slider-thumb="single"]')).toHaveClass(
      "h-[18px]",
      "bg-settings-text-primary/48"
    );

    fireEvent.change(__slider, { target: { value: "60" } });
    expect(__change).toHaveBeenCalledWith(60);

    const __value_button = screen.getByRole("button", { name: "Set Aim FOV custom value" });

    vi.spyOn(__surface as HTMLElement, "getBoundingClientRect").mockReturnValue({
      bottom: 32,
      height: 32,
      left: 0,
      right: 200,
      top: 0,
      width: 200,
      x: 0,
      y: 0,
      toJSON: () => ({})
    });
    fireEvent(__value_button, pointer_event("pointerdown", 200, 1));
    fireEvent(__value_button, pointer_event("pointerup", 200, 1));
    expect(__change).toHaveBeenLastCalledWith(100);

    fireEvent(__value_button, pointer_event("pointerdown", 150, 1));
    fireEvent(__value_button, pointer_event("pointermove", 180, 1));
    fireEvent(__value_button, pointer_event("pointerup", 180, 1));
    expect(__change).toHaveBeenLastCalledWith(90);

    fireEvent.doubleClick(__value_button);

    const __custom_value = screen.getByRole("textbox", { name: "Aim FOV custom value" });

    fireEvent.change(__custom_value, { target: { value: "73" } });
    fireEvent.keyDown(__custom_value, { key: "Enter" });
    expect(__change).toHaveBeenLastCalledWith(73);

  });

  it("supports ordered two-thumb ranges with a shared value readout", () => {

    const __change = vi.fn();

    render(<__SettingsRangeSlider label="Reaction window" max={100} min={0} on_change={__change} value={[20, 80]} />);

    const __minimum = screen.getByRole("slider", { name: "Reaction window minimum" });
    const __maximum = screen.getByRole("slider", { name: "Reaction window maximum" });
    const __surface = __minimum.parentElement;

    expect(__surface).toHaveAttribute("data-slider-kind", "range");
    expect(__surface).not.toHaveClass("focus-within:ring-2");
    expect(__surface).toHaveTextContent("20 – 80%");
    expect(__surface?.querySelector("[data-slider-fill]")).toHaveClass("bg-settings-text-primary/14");
    expect(__surface?.querySelector('[data-slider-thumb="lower"]')).toHaveClass(
      "h-[18px]",
      "bg-settings-text-primary/48"
    );
    expect(__surface?.querySelector('[data-slider-thumb="upper"]')).toHaveClass(
      "h-[18px]",
      "bg-settings-text-primary/48"
    );

    fireEvent.change(__minimum, { target: { value: "90" } });
    expect(__change).toHaveBeenLastCalledWith([80, 80]);

    fireEvent.change(__maximum, { target: { value: "10" } });
    expect(__change).toHaveBeenLastCalledWith([20, 20]);

    const __range_button = screen.getByRole("button", { name: "Set Reaction window custom range" });

    vi.spyOn(__surface as HTMLElement, "getBoundingClientRect").mockReturnValue({
      bottom: 32,
      height: 32,
      left: 0,
      right: 200,
      top: 0,
      width: 200,
      x: 0,
      y: 0,
      toJSON: () => ({})
    });
    fireEvent(__range_button, pointer_event("pointerdown", 150, 2));
    fireEvent(__range_button, pointer_event("pointermove", 190, 2));
    fireEvent(__range_button, pointer_event("pointerup", 190, 2));
    expect(__change).toHaveBeenLastCalledWith([20, 95]);

    fireEvent.doubleClick(__range_button);

    const __custom_range = screen.getByRole("textbox", { name: "Reaction window custom range" });

    fireEvent.change(__custom_range, { target: { value: "90 - 10" } });
    fireEvent.keyDown(__custom_range, { key: "Enter" });
    expect(__change).toHaveBeenLastCalledWith([10, 90]);

  });

});
