import { describe, expect, it } from "vitest";

import { get_icon } from "./__icon_services";

describe("icon services", () => {

  it("normalizes central icon component names", () => {

    expect(get_icon("IconArrowBoxLeft")).toMatch(/central-icons-reversed\/arrow-box-left\.svg$/);
    expect(get_icon("IconKey2")).toMatch(/central-icons-reversed\/key-2\.svg$/);

  });

  it("selects the fill collection", () => {

    expect(get_icon("arrow_box_left.svg", "fill")).toMatch(/central-icons-fill\/arrow-box-left\.svg$/);

  });

  it("rejects invalid icon paths", () => {

    expect(() => get_icon("../arrow-box-left")).toThrow("Invalid icon name");

  });

});
