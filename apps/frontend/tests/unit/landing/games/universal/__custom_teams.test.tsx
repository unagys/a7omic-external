import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";

import {
  __universal_custom_teams as __UniversalCustomTeams,
  type universal_custom_team
} from "../../../../../src/landing/games/universal/player/__custom_teams";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn()
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  invoke_backend: __bridge.invoke
}));

const __team: universal_custom_team = {

  allied: true,
  id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  members: [],
  name: "Squad"

};

const __player = {

  display_name: "Alpha",
  name: "alpha",
  player_generation: "40",
  user_id: 245

};

function __harness({ on_change }: { on_change: (teams: universal_custom_team[]) => void }) {

  const [teams, set_teams] = useState<universal_custom_team[]>([]);

  return (

    <__UniversalCustomTeams
      actions_ready
      on_change={(next) => {

        on_change(next);
        set_teams(next);

      }}
      selected          = {__player}
      target_generation = "session-one"
      teams             = {teams}
    />

  );

}

const __Harness = __harness;

describe("Universal custom teams", () => {

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.invoke.mockReset();

  });

  it("creates, edits, assigns, removes, and deletes custom teams through verified commands", async () => {

    const on_change = vi.fn();

    __bridge.invoke.mockImplementation((command: string, args?: { enabled?: boolean }) => {

      if (command === "save_v2_custom_team") return Promise.resolve(__team);
      if (command === "set_v2_custom_team_member")
        return Promise.resolve([
          { ...__team, members: args?.enabled ? [{ bot: false, name: "alpha", user_id: 245 }] : [] }
        ]);
      if (command === "delete_v2_custom_team") return Promise.resolve([]);

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    render(<__Harness on_change={on_change} />);

    fireEvent.change(screen.getByRole("textbox", { name: "Custom team name" }), { target: { value: "Squad" } });
    fireEvent.click(screen.getByRole("button", { name: "Create team" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("save_v2_custom_team", { allied: true, name: "Squad", teamId: null })
    );
    expect(on_change).toHaveBeenCalledWith([__team]);

    await waitFor(() => expect(screen.getByRole("button", { name: "Save team" })).toBeEnabled());
    fireEvent.click(screen.getByRole("switch", { name: "Selected player custom team membership" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_v2_custom_team_member", {
        enabled: true,
        player: {
          name: "alpha",
          player_generation: "40",
          target_generation: "session-one",
          user_id: 245
        },
        teamId: __team.id
      })
    );

    fireEvent.click(screen.getByRole("button", { name: "Delete team" }));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("delete_v2_custom_team", { teamId: __team.id }));
    expect(on_change).toHaveBeenCalledWith([]);

  });

});
