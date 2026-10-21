import { describe, expect, it } from "vitest";

import { get_app_icon, get_icon } from "../../../../src/lib/icons/__services";

describe("icon services", () => {

  it("normalizes central icon component names", () => {

    expect(get_icon("IconArrowBoxLeft")).toMatch(/central-icons-fill\/arrow-box-left\.svg$/);
    expect(get_icon("IconKey2")).toMatch(/central-icons-fill\/key-2\.svg$/);
    expect(get_icon("IconDotGrid1x3VerticalTight", "reversed")).toMatch(
      /central-icons-reversed\/dot-grid-1x3-vertical-tight\.svg$/
    );

  });

  it("selects the fill collection", () => {

    expect(get_icon("arrow_box_left.svg", "fill")).toMatch(/central-icons-fill\/arrow-box-left\.svg$/);
    expect(get_app_icon("settings")).toMatch(/settings_gear_2\.svg$/);

  });

  it("selects the reversed collection for outline icons", () => {

    expect(get_icon("magnifying_glass.svg", "reversed")).toMatch(/central-icons-reversed\/magnifying-glass\.svg$/);

  });

  it("rejects invalid icon paths", () => {

    expect(() => get_icon("../arrow-box-left")).toThrow("Invalid icon name");

  });

});
