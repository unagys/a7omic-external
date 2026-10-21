import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __violence_district as __ViolenceDistrict } from "../../../../../src/landing/games/violence_district/__profile";

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({ get_runtime_mode: () => "template" }));

afterEach(cleanup);

describe("Violence District settings", () => {

  it("keeps only the game unselect action", () => {

    const on_unselect_game = vi.fn();
    render(<__ViolenceDistrict on_unselect_game={on_unselect_game} page="vd_settings" />);
    fireEvent.click(screen.getByRole("button", { name: "Unselect Game" }));

    expect(on_unselect_game).toHaveBeenCalledOnce();
    expect(screen.queryByText("Runtime")).toBeNull();
    expect(screen.queryByText("Menu")).toBeNull();
    expect(screen.queryByText("Config")).toBeNull();
    expect(screen.queryByText("Application")).toBeNull();
    expect(screen.queryByRole("button", { name: "Unload" })).toBeNull();

  });

  it("locks the action while unselecting and shows a failure", () => {

    render(
      <__ViolenceDistrict
        on_unselect_game = {vi.fn()}
        page             = "vd_settings"
        unselect_error   = "Profile could not be unselected"
        unselecting
      />
    );

    expect(screen.getByRole("button", { name: "Unselecting..." })).toBeDisabled();
    expect(screen.getByRole("alert")).toHaveTextContent("Profile could not be unselected");

  });

});
