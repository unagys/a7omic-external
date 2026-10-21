import { describe, expect, it } from "vitest";

import { __violence_district_defaults } from "../../../../src/lib/settings/__store";
import {
  get_player_hud_style,
  get_player_pill_width,
  get_preview_model_options,
  get_world_label
} from "../../../../src/landing/previews/__violence_district_preview";

describe("Violence District web ESP contract", () => {

  it("lists every selectable preview model", () => {

    expect(get_preview_model_options()).toEqual([
      "Survivor",
      "Killer",
      "Generator",
      "Pallet",
      "Dropped Pallet",
      "Window",
      "Exit Gate",
      "Hook",
      "Hatch"
    ]);

  });

  it("matches the native player pill sizing math", () => {

    expect(get_player_hud_style(200)).toEqual({
      avatar_gap: 18,
      font_size: 12,
      gap: 5,
      height: 24,
      icon_gap: 4.800000000000001,
      icon_size: 13.440000000000001,
      padding: 8.16
    });
    expect(get_player_hud_style(100)).toEqual({
      avatar_gap: 12,
      font_size: 10,
      gap: 4,
      height: 18,
      icon_gap: 3.6,
      icon_size: 10.080000000000002,
      padding: 6.12
    });
    expect(get_player_pill_width("200", get_player_hud_style(200))).toBeCloseTo(54.72, 5);

  });

  it("matches native world labels and visibility gates", () => {

    const __settings = {

      ...__violence_district_defaults.visuals,
      generator_progress: true,
      generators: true,
      hatch: true,
      hooks: true,
      pallets: true,
      windows: true,
      world_distance: true

    };

    expect(get_world_label("generator", __settings)).toEqual({ color: "#478AF7", detail: "63%", text: "Generator" });
    expect(get_world_label("pallet", __settings)).toEqual({ color: "#57C786", detail: null, text: "5m" });
    expect(get_world_label("pallet_dropped", __settings)).toEqual({ color: "#E66B61", detail: null, text: "6m" });
    expect(get_world_label("hook", __settings)).toEqual({ color: "#9867E8", detail: null, text: "30m" });
    expect(get_world_label("window", __settings)).toEqual({ color: "#35D4FF", detail: null, text: "" });
    expect(get_world_label("hatch", __settings)).toEqual({ color: "#A77BFF", detail: null, text: "Hatch · 12 studs" });
    expect(get_world_label("survivor", __settings)).toBeNull();

  });

});
