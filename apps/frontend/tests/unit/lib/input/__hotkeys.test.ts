import { describe, expect, it } from "vitest";

import { get_hotkeys } from "../../../../src/lib/input/__hotkeys";
import {
  __application_defaults,
  __violence_district_defaults,
  type app_state
} from "../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../src/lib/__universal";

function state(): app_state {

  return {
    selected_game: "universal",
    settings: {
      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults)
    }
  } as app_state;

}

describe("persistent hotkeys", () => {

  it("keeps core shortcuts and hides unbound optional rows", () => {

    const current = state();
    const visible = get_hotkeys(current);

    expect(visible.map(({ id }) => id)).toEqual(["menu", "panic", "aimbot", "silent"]);
    expect(visible.filter(({ id }) => id !== "menu" && id !== "panic").every(({ keybind }) => keybind !== 0)).toBe(
      true
    );
    expect(visible.some(({ label }) => label === "Camera FOV")).toBe(false);
    expect(get_hotkeys(current, true).some(({ label }) => label === "Camera FOV")).toBe(true);

    current.settings.universal.player_mods.walkspeed.binding.keybind = 70;

    expect(get_hotkeys(current).map(({ id }) => id)).toEqual(["menu", "panic", "aimbot", "silent", "walkspeed"]);

  });

});
