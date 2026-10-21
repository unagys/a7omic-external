import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  __vd_external_features as __VdExternalFeatures,
  type vd_external_feature_settings
} from "../../../../../src/landing/games/violence_district/__external_features";

const __defaults: vd_external_feature_settings = {

  round_status: false,
  ability_hazard_esp: false,
  scp_esp: false,
  chase_assist: false,
  cure_predictor: false,
  hidden_assist: false,
  hidden_key: 0,
  stalker_assist: false,
  stalker_key: 0

};

describe("Violence District verified external features", () => {

  it("sends only the round setting and explains missing HUD values", () => {

    const on_change = vi.fn();
    render(
      <__VdExternalFeatures
        on_change={on_change}
        ready
        section = "visuals"
        status  = {{ round_status: "Generators 5 · Time unknown" }}
        value   = {{ ...__defaults, round_status: true }}
      />
    );

    expect(screen.getByText(/Hidden or unreadable values stay unknown/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Round Status" }));
    expect(on_change).toHaveBeenCalledWith({ round_status: false });

  });

  it("keeps every killer feature off by default without long descriptions", () => {

    render(<__VdExternalFeatures on_change={vi.fn()} ready section="combat" value={__defaults} />);

    expect(screen.getByRole("switch", { name: "Violence District Stalker Assist" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Violence District Cure Potion Predictor" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Violence District Hidden Mark / Leap Assist" })).not.toBeChecked();
    expect(screen.queryByText(/observable progress and resource state/i)).toBeNull();
    expect(screen.queryByText(/never borrows Veil projectile constants/i)).toBeNull();
    expect(screen.getByRole("button", { name: /^Violence District Stalker request key:/ })).toBeVisible();

  });

  it("changes request bindings without changing the feature toggles", () => {

    const on_change = vi.fn();
    render(
      <__VdExternalFeatures
        on_change={on_change}
        ready
        section = "combat"
        value   = {{ ...__defaults, hidden_assist: true, stalker_assist: true }}
      />
    );

    fireEvent.click(screen.getByRole("button", { name: /^Violence District Stalker request key:/ }));
    fireEvent.keyDown(window, { code: "KeyF", key: "f", keyCode: 70 });
    fireEvent.click(screen.getByRole("button", { name: /^Violence District Hidden request key:/ }));
    fireEvent.keyDown(window, { code: "KeyH", key: "h", keyCode: 72 });

    expect(on_change.mock.calls).toEqual([[{ stalker_key: 70 }], [{ hidden_key: 72 }]]);
    expect(screen.getByRole("switch", { name: "Violence District Stalker Assist" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "Violence District Hidden Mark / Leap Assist" })).toBeChecked();

  });

  it("publishes scoped patches", () => {

    const on_change = vi.fn();
    render(<__VdExternalFeatures on_change={on_change} ready section="world" value={__defaults} />);

    fireEvent.click(screen.getByRole("switch", { name: "Violence District Chase Route" }));

    expect(on_change).toHaveBeenCalledWith({ chase_assist: true });

  });

  it("shows current unavailable state without hiding the contract", () => {

    render(
      <__VdExternalFeatures
        on_change={vi.fn()}
        ready
        section = "visuals"
        status  = {{ ability_hazard_esp: "waiting for verified lifecycle schema" }}
        value   = {{ ...__defaults, ability_hazard_esp: true }}
      />
    );

    expect(screen.getByText(/Runtime: waiting for verified lifecycle schema\./)).toBeInTheDocument();
    expect(
      screen.getByText(/stable identity, class, attributes, owner, lifecycle, and exact geometry/i)
    ).toBeInTheDocument();

  });

});
