import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __universal_avatar as UniversalAvatar } from "../../../../../src/landing/games/universal/visuals/__avatar";

afterEach(cleanup);

describe("avatar controls", () => {

  it("changes Headless and keeps unsupported replacements unavailable", () => {

    const on_change = vi.fn();
    render(<UniversalAvatar attached disabled={false} headless={false} on_change={on_change} state={undefined} />);
    fireEvent.click(screen.getByRole("switch", { name: "Headless" }));
    expect(on_change).toHaveBeenCalledWith(true);
    expect(screen.getAllByRole("switch")).toHaveLength(1);
    expect(screen.getByText("Korblox")).toBeInTheDocument();
    expect(screen.getByText("Avatar Changer")).toBeInTheDocument();
    expect(screen.getAllByText("Unavailable", { selector: "span" })).toHaveLength(2);

  });

  it("shows write confirmation with the remaining visual verification", () => {

    render(
      <UniversalAvatar
        attached
        disabled={false}
        headless
        on_change = {vi.fn()}
        state     = {{ last_error: null, status: "write_confirmed", writes: 1 }}
      />
    );
    expect(screen.getByText("Visibility write confirmed")).toBeInTheDocument();
    expect(screen.getByText("A confirmed write still requires visual verification in the target.")).toBeInTheDocument();

  });

  it("keeps a failed restore visible after the setting is disabled", () => {

    render(
      <UniversalAvatar
        attached
        disabled  = {false}
        headless  = {false}
        on_change = {vi.fn()}
        state     = {{ last_error: "Headless restore was not confirmed", status: "error", writes: 1 }}
      />
    );
    expect(screen.getByText("Apply or restore failed")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Headless restore was not confirmed");
    expect(screen.getByRole("switch", { name: "Headless" })).not.toBeChecked();

  });

  it("disables writes while settings are unavailable", () => {

    const on_change = vi.fn();
    render(<UniversalAvatar attached={false} disabled headless={false} on_change={on_change} state={undefined} />);
    fireEvent.click(screen.getByRole("switch", { name: "Headless" }));
    expect(on_change).not.toHaveBeenCalled();
    expect(screen.getByText("Not attached")).toBeInTheDocument();

  });

});
