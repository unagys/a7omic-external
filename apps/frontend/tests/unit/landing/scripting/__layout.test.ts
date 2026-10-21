import { describe, expect, it } from "vitest";

import {
  constrain_console_window,
  constrain_frame,
  pane_limits,
  resize_console_window,
  resize_frame
} from "../../../../src/landing/scripting/__layout";

describe("LuaVM window layout", () => {

  it("keeps the upper-left corner fixed while resizing and stops at the viewport edge", () => {

    const frame  = { x: 70, y: 45, width: 700, height: 480 };
    const result = resize_frame(frame, 1000, 1000, { width: 1100, height: 700 });

    expect(result).toEqual({ x: 70, y: 45, width: 1030, height: 655 });
    expect(resize_frame(frame, -1000, -1000, { width: 1100, height: 700 })).toEqual({
      x: 70,
      y: 45,
      width: 560,
      height: 420
    });

  });

  it("keeps controls reachable when the viewport becomes smaller than the normal minimum", () => {

    expect(constrain_frame({ x: 700, y: 400, width: 1120, height: 738 }, { width: 360, height: 370 })).toEqual({
      x: 0,
      y: 0,
      width: 360,
      height: 370
    });

  });

  it("reserves editor room when either internal divider is expanded", () => {

    expect(pane_limits({ width: 1120, height: 738 })).toEqual({ sidebar: 440, console: 405 });
    expect(pane_limits({ width: 560, height: 420 })).toEqual({ sidebar: 194, console: 110 });

  });

  it("resizes and constrains the detached console from its lower-right corner", () => {

    const console_window = { x: 140, y: 90, width: 520, height: 240 };
    const bounds         = { width: 900, height: 600 };

    expect(resize_console_window(console_window, 200, 180, bounds)).toEqual({ x: 140, y: 90, width: 720, height: 420 });
    expect(resize_console_window(console_window, -400, -200, bounds)).toEqual({
      x: 140,
      y: 90,
      width: 320,
      height: 160
    });
    expect(constrain_console_window({ x: 800, y: 500, width: 520, height: 240 }, bounds)).toEqual({
      x: 380,
      y: 360,
      width: 520,
      height: 240
    });

  });

});
