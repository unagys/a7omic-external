import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { __Keybind } from "./__keybind";
import { __Select } from "./__select";
import { __Slider } from "./__slider";
import { __Toggle } from "./__toggle";

describe("controls", () => {

  it("updates a toggle", () => {

    const on_change = vi.fn();
    render(<__Toggle checked={false} label="Enable ESP" on_change={on_change} />);

    const toggle = screen.getByRole("switch", { name: "Enable ESP" });

    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(toggle).toHaveAttribute("data-slot", "settings-toggle");
    fireEvent.click(toggle);
    expect(on_change).toHaveBeenCalledWith(true);

  });

  it("captures a keyboard binding", () => {

    const on_change = vi.fn();
    render(<__Keybind label="Aim key" on_change={on_change} value={2} />);

    fireEvent.click(screen.getByRole("button", { name: "RMB" }));
    fireEvent.keyDown(window, { key: "K", keyCode: 75 });
    expect(on_change).toHaveBeenCalledWith(75);

  });

  it("opens and selects a dropdown option", async () => {

    const on_change = vi.fn();
    const options   = [

      { label: "Balanced", value: 0 },
      { label: "Performance", value: 1 },

    ] as const;

    render(<__Select label="Mode" on_change={on_change} options={options} value={0} />);

    fireEvent.click(screen.getByRole("button", { name: "Mode: Balanced" }));
    expect(screen.getByRole("listbox", { name: "Mode" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("option", { name: "Performance" }));
    expect(on_change).toHaveBeenCalledWith(1);
    await waitFor(() => expect(screen.queryByRole("listbox", { name: "Mode" })).not.toBeInTheDocument());

  });

  it("updates a slider and only shows its popover while sliding", async () => {

    const on_change = vi.fn();
    render(<__Slider label="Intensity" max={100} min={0} on_change={on_change} suffix="%" value={64} />);

    const slider = screen.getByRole("slider", { name: "Intensity" });

    expect(slider.closest("label")?.querySelector('[data-slot="slider-value"]')).toHaveTextContent("64%");
    expect(slider.closest("label")?.querySelector('[data-slot="slider-popover"]')).not.toBeInTheDocument();
    fireEvent.pointerDown(slider);
    expect(slider.closest("label")?.querySelector('[data-slot="slider-popover"]')).toHaveTextContent("64%");
    fireEvent.pointerUp(slider);
    await waitFor(() => expect(slider.closest("label")?.querySelector('[data-slot="slider-popover"]')).not.toBeInTheDocument());
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    expect(on_change).toHaveBeenCalledWith(65);

  });

});
