import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { __violence_district_defaults } from "../../../../../src/lib/settings/__store";
import { __vd_silent as __VdSilent } from "../../../../../src/landing/games/violence_district/__silent";

function view() {

  const value = structuredClone(__violence_district_defaults.silent_aim);
  value.binding.enabled = true;
  return render(<__VdSilent on_change={vi.fn()} ready value={value} />);

}

afterEach(() => {

  cleanup();

});

describe("VD silent aim controls", () => {

  it("keeps the supported aim controls without runtime noise", () => {

    view();
    expect(screen.getByRole("switch", { name: "VD Silent Aim enabled" })).toBeVisible();
    expect(screen.getByRole("button", { name: "VD Silent Aim target part" })).toBeVisible();
    expect(screen.queryByText("Status")).toBeNull();
    expect(screen.queryByText("Spear Passive")).toBeNull();
    expect(screen.queryByText("Limit Targets")).toBeNull();
    expect(screen.queryByText(/Experimental Veil spear aiming/)).toBeNull();

  });

});
