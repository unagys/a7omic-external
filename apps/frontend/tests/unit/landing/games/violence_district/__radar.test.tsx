import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __universal_radar as __UniversalRadar } from "../../../../../src/landing/games/violence_district/__radar";
import { __radar_defaults, type vd_radar_settings } from "../../../../../src/lib/__vd_radar";

const __invoke = vi.hoisted(() => vi.fn());
vi.mock("../../../../../src/lib/bridge/__bridge", () => ({ invoke_backend: __invoke }));

afterEach(() => {

  cleanup();
  vi.clearAllMocks();

});

describe("minimap settings", () => {

  it("matches the circle diameter across native window sizes", () => {

    const on_change    = vi.fn();
    const { rerender } = render(
      <__UniversalRadar value={{ ...__radar_defaults, enabled: true, width: 240, height: 280 }} on_change={on_change} />
    );
    fireEvent.click(screen.getByRole("button", { name: "VD Radar Settings" }));
    fireEvent.click(screen.getByRole("option", { name: "Layout" }));
    expect(screen.getByRole("slider", { name: "VD Radar Diameter" })).toHaveValue("142");
    rerender(
      <__UniversalRadar
        value     = {{ ...__radar_defaults, enabled: true, width: 1200, height: 1200 }}
        on_change = {on_change}
      />
    );
    expect(screen.getByRole("slider", { name: "VD Radar Diameter" })).toHaveValue("1102");
    fireEvent.change(screen.getByRole("slider", { name: "VD Radar Diameter" }), { target: { value: "300" } });
    expect(on_change).toHaveBeenLastCalledWith({ width: 398, height: 310 });

  });

  it("selects stable accounts and preserves them when hiding the player layer", async () => {

    let current: vd_radar_settings = { ...__radar_defaults, enabled: true };
    __invoke.mockResolvedValue({
      player_roster: { status: "ready", players: [{ user_id: 42, name: "runner", display_name: "Runner" }] }
    });
    function __host() {

      const [value, set_value] = useState(current);
      return (

        <__UniversalRadar
          value={value}
          on_change={(patch) =>
            set_value((old) => {

              current = { ...old, ...patch };
              return current;

            })
          }
        />

      );

    }

    const __Host = __host;

    render(<__Host />);
    await act(async () => {

      fireEvent.click(screen.getByRole("button", { name: "Refresh radar players" }));

    });
    fireEvent.click(screen.getByRole("button", { name: "VD Radar Player" }));
    fireEvent.click(screen.getByRole("option", { name: "Runner (@runner)" }));
    expect(current.selected_players).toEqual(["42"]);
    expect(current.player_filter).toBe("selected");
    expect(current.pinned_player).toBe("42");
    fireEvent.click(screen.getByRole("switch", { name: "VD Radar Players" }));
    expect(current.players).toBe(false);
    expect(current.selected_players).toEqual(["42"]);
    fireEvent.click(screen.getByRole("switch", { name: "VD Radar Players" }));
    expect(current.players).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "VD Radar Player" }));
    fireEvent.click(screen.getByRole("option", { name: "None" }));
    expect(current.selected_players).toEqual([]);
    expect(current.pinned_player).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "VD Radar Settings" }));
    fireEvent.click(screen.getByRole("option", { name: "Appearance" }));
    expect(screen.queryByText("Map opacity")).toBeNull();

  });

});
