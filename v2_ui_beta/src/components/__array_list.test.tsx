import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { __universal_defaults } from "../lib/__universal";
import { __ArrayList } from "./__array_list";

describe("array list", () => {

  afterEach(cleanup);

  it("lists only Universal features that are currently enabled", () => {

    const settings = structuredClone(__universal_defaults);

    settings.combat_v2.aimbot.binding.enabled = true;
    settings.player_mods.fly.binding.enabled = true;
    settings.player_mods.click_tp.enabled = true;
    settings.player_mods.backtrack.binding.enabled = true;
    settings.player_mods.desync.binding.enabled = true;
    settings.player_mods.timer.binding.enabled = true;
    settings.world.sky.enabled = true;
    settings.npcs = [{

      id: "abcdef12-3456-4789-abcd-ef1234567890",
      name: "Guards",
      path: "Workspace/Guards",
      enabled: true,
      source: "directory",
      match_mode: "exact_path",
      allow_multiple: true,
      ignore_players: true,
      hostile: true,
      visuals: {

        enabled: true,
        box_enabled: true,
        name: true,
        distance: true,
        health_bar: true,
        tracers: false,
        skeleton: false,
        chams: false,
        color: "#FF4D5A",
        max_distance: 1000,

      },

    }];
    settings.utilities.damage_reticles_enabled = true;
    settings.utilities.lag_notifier_enabled = true;
    settings.utilities.music_player_enabled = true;
    settings.utilities.array_list_enabled = true;
    settings.esp.enabled = false;
    render(<__ArrayList settings={settings} visible />);

    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Aimbot");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Fly");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Click TP");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Backtrack");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Desync");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Timer");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Custom Sky");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Custom NPCs");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Damage Reticles");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Lag Notifier");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Music Player");
    expect(screen.getByRole("complementary", { name: "Active feature array list" })).toHaveTextContent("Array List");
    expect(screen.queryByText("Player ESP")).toBeNull();

  });

});
