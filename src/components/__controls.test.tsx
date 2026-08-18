import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { __Keybind } from "./__keybind";
import { __Toggle } from "./__toggle";

describe("controls", () => {

  it("updates a toggle", () => {

    const on_change = vi.fn();
    render(<__Toggle checked={false} label="Enable ESP" on_change={on_change} />);

    fireEvent.click(screen.getByRole("checkbox", { name: "Enable ESP" }));
    expect(on_change).toHaveBeenCalledWith(true);

  });

  it("captures a keyboard binding", () => {

    const on_change = vi.fn();
    render(<__Keybind label="Aim key" on_change={on_change} value={2} />);

    fireEvent.click(screen.getByRole("button", { name: "RMB" }));
    fireEvent.keyDown(window, { key: "K", keyCode: 75 });
    expect(on_change).toHaveBeenCalledWith(75);

  });

});
