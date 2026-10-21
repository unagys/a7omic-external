import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { __loader_panel as LoaderPanel } from "../../../../src/components/feedback/__loader";

describe("v2 loader panel", () => {

  afterEach(cleanup);

  it("exposes a native drag region across the loader header", () => {

    render(
      <LoaderPanel brand="A7OMIC" discord_icon="discord.svg" logo="logo.svg" progress={0.2} status="Checking..." />
    );

    const __loader = screen.getByRole("region", { name: "A7OMIC bootstrap status" });

    expect(screen.getByRole("banner").hasAttribute("data-tauri-drag-region")).toBe(true);
    expect(__loader).toHaveClass("bg-v2-loader-shell", "ring-v2-loader-border");
    expect(screen.getByRole("progressbar")).toHaveClass("bg-v2-loader-track");

  });

  it("leaves the outer frame in charge of the shadow when embedded", () => {

    render(
      <LoaderPanel
        brand        = "A7OMIC"
        discord_icon = "discord.svg"
        embedded
        logo     = "logo.svg"
        progress = {0.2}
        status   = "Checking..."
      />
    );

    expect(screen.getByRole("region", { name: "A7OMIC bootstrap status" }).className).not.toContain("0_18px_44px");

  });

  it("shows the Roblox version hash supplied by the bootstrap state", () => {

    render(
      <LoaderPanel
        brand        = "A7OMIC"
        discord_icon = "discord.svg"
        logo         = "logo.svg"
        progress     = {0.2}
        status       = "Checking..."
        version      = "version-ddf602d9cfe44005"
      />
    );

    expect(screen.getByText("version-ddf602d9cfe44005")).toBeTruthy();
    expect(screen.queryByText("0.734.0.7340917")).toBeNull();

  });

});
