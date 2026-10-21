import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { __blade_ball_swords as __BladeBallSwords } from "../../../../../src/landing/games/bladeball/__swords";

describe("Blade Ball sword preview", () => {

  beforeEach(() => {

    window.localStorage.clear();

  });

  afterEach(() => {

    cleanup();

  });

  it("keeps the selection in the dropdown without a separate preview card", () => {

    const view = render(<__BladeBallSwords />);
    expect(screen.queryByText("Illustrative preview saved in A7OMIC. In-game sword is unchanged.")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Sword preview" }));
    expect(screen.getByRole("option", { name: "Baseball Bat" }).querySelector("img")).toBeTruthy();
    fireEvent.click(screen.getByRole("option", { name: "Baseball Bat" }));

    expect(screen.getByRole("button", { name: "Sword preview" }).querySelector("img")).toBeTruthy();
    expect(window.localStorage.getItem("a7omic.bladeball.sword_preview")).toBe("Baseball Bat");

    view.unmount();
    render(<__BladeBallSwords />);
    expect(screen.getByRole("button", { name: "Sword preview" }).textContent).toContain("Baseball Bat");

  });

});
