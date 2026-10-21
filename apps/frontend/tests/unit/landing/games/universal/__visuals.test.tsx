import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Profiler, type ReactNode } from "react";

import {
  create_settings_port,
  create_settings_store,
  type app_state as settings_app_state,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../../src/lib/__universal";
import {
  __universal_visuals as UniversalVisuals,
  type universal_visual_page
} from "../../../../../src/landing/games/universal/visuals/__visuals";

const __preview = vi.hoisted(() => ({
  dispose: vi.fn(),
  mount: vi.fn(),
  render: vi.fn()
}));

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template"
}));

const __preview_host_id = "universal-visuals-preview-test";

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined)
}));

vi.mock("../../../../../src/landing/previews/__esp_preview", async () => {

  const { useEffect } = await import("react");

  return {
    __esp_preview: ({
      controls,
      preview_state,
      settings
    }: {
      controls?: ReactNode;
      preview_state?: string;
      settings?: Record<string, unknown>;
    }) => {

      __preview.render({ preview_state, settings });

      useEffect(() => {

        __preview.mount();
        return __preview.dispose;

      }, []);

      return <div aria-label="Local 3D avatar preview">{controls}</div>;

    }
  };

});

let __store: settings_store | null = null;

function shared_store() {

  if (!__store) {
    __store = create_settings_store(create_settings_port());
    void __store.start();
  }

  return __store;

}

function app_state(): settings_app_state {

  return structuredClone({
    state_epoch: "test",
    state_revision: 1,
    settings_revision: 1,
    settings: { universal: __universal_defaults }
  }) as settings_app_state;

}

function connect(state = app_state()) {

  __bridge.invoke.mockImplementation(async (command: string) => {

    if (command === "get_app_state" || command === "update_settings") return structuredClone(state);
    throw new Error(`unexpected command ${command}`);

  });
  return state;

}

function render_visuals(page: universal_visual_page = "universal_player_esp") {

  return render(
    <>
      <aside data-testid="preview-frame" id={__preview_host_id} />
      <UniversalVisuals page={page} preview_host_id={__preview_host_id} store={shared_store()} />
    </>
  );

}

describe("Universal Visuals leaf pages", () => {

  it("persists Headless from the Avatar page without mounting an ESP preview", async () => {

    const state = connect();
    state.connection = "attached";
    state.profile_status = "active";
    render_visuals("universal_avatar");
    await waitFor(() => expect(screen.getByRole("switch", { name: "Headless" })).not.toBeDisabled());
    fireEvent.click(screen.getByRole("switch", { name: "Headless" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { avatar_visuals: { headless: true } } }
      })
    );
    expect(__preview.mount).not.toHaveBeenCalled();

  });

  it("renders Headless status from the canonical app snapshot", async () => {

    const state = connect();
    state.connection = "attached";
    state.profile_status = "active";
    const store = shared_store();
    render_visuals("universal_avatar");
    await waitFor(() => expect(screen.getByRole("switch", { name: "Headless" })).not.toBeDisabled());
    act(() =>
      store.install?.({
        ...state,
        avatar_visuals_state: { last_error: null, status: "write_confirmed", writes: 1 },
        state_revision: 2
      })
    );
    expect(screen.getByText("Visibility write confirmed")).toBeInTheDocument();

  });

  it("ignores 100 unrelated runtime snapshots without a visuals commit", async () => {

    connect();
    const store = shared_store();

    await store.start();
    store.install?.(app_state());
    const commits = vi.fn();

    render(
      <Profiler id="visuals" onRender={commits}>
        <UniversalVisuals page="universal_crosshair" preview_host_id={__preview_host_id} store={store} />
      </Profiler>
    );
    commits.mockClear();
    for (let index = 0; index < 100; index += 1) {
      const state = app_state();

      state.state_revision = index + 2;
      act(() => store.install?.(state));
    }
    console.info("settings runtime commits", { component: "visuals", commits: commits.mock.calls.length });
    expect(commits.mock.calls.length).toBe(0);

  });

  afterEach(() => {

    cleanup();
    __store?.stop();
    __store = null;

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "native";
    __preview.mount.mockClear();
    __preview.dispose.mockClear();
    __preview.render.mockClear();

  });

  it("renders the complete Player ESP contract and persists scoped fields", async () => {

    const __state = connect();

    __state.settings.universal.esp.enabled = true;
    const { container } = render_visuals();

    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Player ESP" }).getAttribute("aria-checked")).toBe("true")
    );
    const __page = container.querySelector<HTMLElement>("[data-visual-page='player-esp']")!;

    expect(
      Array.from(__page.querySelectorAll(":scope > section")).map((section) => section.querySelector("p")?.textContent)
    ).toEqual([
      "General",
      "Box",
      "Skeleton",
      "Name",
      "Health",
      "Indicators",
      "Tracers",
      "Look Direction",
      "Offscreen",
      "Target",
      "ESP Style"
    ]);
    for (const label of [
      "Enemy ESP",
      "ESP ignore team",
      "ESP ignore friends",
      "Filled ESP box",
      "ESP box outline",
      "ESP skeleton",
      "ESP head dot",
      "ESP joint dots",
      "ESP username",
      "ESP display name",
      "ESP health bar",
      "ESP profile picture",
      "ESP equipped tool",
      "ESP tracer",
      "ESP snapline",
      "ESP look direction",
      "ESP offscreen arrow",
      "ESP target highlight",
      "ESP prediction dot",
      "ESP text outline",
      "ESP text shadow",
      "ESP text gradient",
      "ESP text background"
    ])
      expect(within(__page).getByRole("switch", { name: label })).not.toBeNull();

    expect(within(__page).getByRole("button", { name: "ESP box type" })).not.toBeNull();
    const __box_section = Array.from(__page.querySelectorAll<HTMLElement>(":scope > section")).find(
      (section) => section.querySelector("p")?.textContent === "Box"
    )!;
    const __box_enabled = within(__box_section).getByText("Enabled");
    const __box_type    = within(__box_section).getByText("Type");
    expect(__box_enabled.compareDocumentPosition(__box_type) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    for (const label of ["Skeleton", "Tracers", "Look Direction", "Offscreen"]) {
      const section = Array.from(__page.querySelectorAll<HTMLElement>(":scope > section")).find(
        (candidate) => candidate.querySelector("p")?.textContent === label
      )!;

      expect(within(section).getByText("Enabled")).not.toBeNull();
      expect(section.querySelector(":scope > div > [role='switch']")).toBeNull();
    }
    expect(within(__page).getByRole("button", { name: "ESP tracer origin" })).not.toBeNull();
    expect(within(__page).getByRole("button", { name: "ESP offscreen style" })).not.toBeNull();
    expect(within(__page).getByRole("button", { name: "ESP font" })).not.toBeNull();
    expect(within(__page).getByRole("button", { name: /^ESP text gradient color:/ })).not.toBeNull();
    expect(within(__page).getByRole("button", { name: /^ESP text background color:/ })).not.toBeNull();
    expect(await screen.findByRole("button", { name: "ESP preview target state" })).toHaveClass("rounded-full");
    const __ignore_friends = within(__page).getByRole("switch", { name: "ESP ignore friends" });
    const __ignore_team    = within(__page).getByRole("switch", { name: "ESP ignore team" });
    expect(__ignore_friends.getAttribute("aria-checked")).toBe("true");
    expect(__ignore_friends.getAttribute("aria-disabled")).not.toBe("true");
    expect(__ignore_team.getAttribute("aria-checked")).toBe("true");
    expect(__ignore_team.getAttribute("aria-disabled")).not.toBe("true");

    fireEvent.click(within(__page).getByRole("switch", { name: "ESP box" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { box_enabled: false } } }
      })
    );

    fireEvent.click(__ignore_friends);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { ignore_friends: false } } }
      })
    );

    fireEvent.change(within(__page).getByRole("slider", { name: "ESP box fill opacity" }), { target: { value: "40" } });
    fireEvent.change(within(__page).getByRole("slider", { name: "ESP arrow opacity" }), { target: { value: "65" } });
    fireEvent.click(__ignore_team);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { arrow_opacity: 0.65, box_fill_opacity: 0.4, team_check: false, team_esp: true } } }
      })
    );

    fireEvent.click(within(__page).getByRole("button", { name: "ESP offscreen style" }));
    fireEvent.click(screen.getByRole("option", { name: "Avatar Chip" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { offscreen_style: "avatar_chip" } } }
      })
    );

    fireEvent.click(within(__page).getByRole("switch", { name: "ESP profile picture" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { profile_picture: true } } }
      })
    );
    fireEvent.click(within(__page).getByRole("switch", { name: "ESP text gradient" }));
    fireEvent.click(within(__page).getByRole("switch", { name: "ESP text background" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { text_gradient: true } } }
      })
    );
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { text_background: true } } }
      })
    );

  });

  it("makes every preview target state visible without changing saved ESP settings", async () => {

    const __state = connect();

    __state.settings.universal.esp.enabled = false;
    __state.settings.universal.esp.enemy_esp = false;
    __state.settings.universal.esp.ignore_friends = true;
    __state.settings.universal.esp.indicator = false;
    __state.settings.universal.esp.target_highlight = false;
    __state.settings.universal.esp.team_check = true;
    __state.settings.universal.esp.team_esp = false;
    __state.settings.universal.esp.wallcheck = false;

    render_visuals();
    const __select = await screen.findByRole("button", { name: "ESP preview target state" });

    const select_state = async (label: string) => {

      fireEvent.click(__select);
      fireEvent.click(screen.getByRole("option", { name: label }));
      await waitFor(() => expect(__preview.render.mock.calls.at(-1)?.[0].preview_state).toBe(label.toLowerCase()));
      return __preview.render.mock.calls.at(-1)?.[0].settings;

    };

    expect(await select_state("Friend")).toMatchObject({ enabled: true, enemy_esp: true, ignore_friends: false });
    expect(await select_state("Hidden")).toMatchObject({ enabled: true, enemy_esp: true, wallcheck: true });
    expect(await select_state("Offscreen")).toMatchObject({ enabled: true, enemy_esp: true, indicator: true });
    expect(await select_state("Target")).toMatchObject({
      enabled: true,
      enemy_esp: true,
      target_highlight: true,
      target_line: true,
      target_part_dot: true
    });
    expect(await select_state("Team")).toMatchObject({ enabled: true, team_check: false, team_esp: true });
    expect(__state.settings.universal.esp.enabled).toBe(false);
    expect(__bridge.invoke).toHaveBeenCalledTimes(1);

  });

  it("keeps Chams controls separate and enables the existing through-wall pipeline", async () => {

    const __state = connect();

    __state.settings.universal.esp.chams_through_walls = false;
    const { container } = render_visuals("universal_chams");

    await waitFor(() => expect(screen.getByRole("switch", { name: "Player chams" })).not.toBeNull());
    const __page = container.querySelector<HTMLElement>("[data-visual-page='chams']")!;

    expect(
      Array.from(__page.querySelectorAll(":scope > section")).map((section) => section.querySelector("p")?.textContent)
    ).toEqual(["General", "Colors"]);
    expect(within(__page).getByRole("switch", { name: "Chams fill" })).not.toBeNull();
    expect(within(__page).getByRole("switch", { name: "Chams outline" })).not.toBeNull();
    const __through_walls = within(__page).getByRole("switch", { name: "Chams through walls" });
    expect(__through_walls.getAttribute("aria-checked")).toBe("false");
    expect(__through_walls.getAttribute("aria-disabled")).not.toBe("true");
    expect(__page.textContent).toContain("Turning this off disables Chams");
    expect(within(__page).getByRole("button", { name: /^Hidden chams fill:/ })).toBeEnabled();
    expect(within(__page).getByRole("button", { name: /^Team chams fill:/ })).toBeEnabled();
    expect(within(__page).getByRole("button", { name: /^Target chams fill:/ })).toBeEnabled();
    expect(within(__page).queryByRole("button", { name: /^Visible chams fill unavailable:/ })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Player ESP" })).toBeNull();

    fireEvent.click(within(__page).getByRole("switch", { name: "Player chams" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { chams_enabled: true } } }
      })
    );

    fireEvent.change(within(__page).getByRole("slider", { name: "Chams fill opacity" }), { target: { value: "60" } });
    fireEvent.change(within(__page).getByRole("slider", { name: "Chams outline opacity" }), {
      target: { value: "75" }
    });
    fireEvent.click(__through_walls);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: {
          universal: { esp: { chams_fill_opacity: 0.6, chams_outline_opacity: 0.75, chams_through_walls: true } }
        }
      })
    );

    fireEvent.click(within(__page).getByRole("button", { name: /^Hidden chams fill:/ }));
    const __hidden_fill = screen.getByRole("textbox", { name: "Hidden chams fill hex value" });
    fireEvent.change(__hidden_fill, { target: { value: "#123456" } });
    fireEvent.blur(__hidden_fill);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { esp: { chams_hidden_fill_color: "#123456" } } }
      })
    );

  });

  it("shows only working indicator controls", async () => {

    connect();
    const { container } = render_visuals("universal_indicators");

    await waitFor(() => expect(screen.getByRole("switch", { name: "Indicator head dot" })).not.toBeNull());
    const __page = container.querySelector<HTMLElement>("[data-visual-page='indicators']")!;

    expect(within(__page).getByRole("switch", { name: "Target indicator" })).not.toBeNull();
    expect(within(__page).getByRole("switch", { name: "Target line indicator" })).not.toBeNull();
    expect(within(__page).getByRole("switch", { name: "Target part indicator" })).not.toBeNull();
    expect(within(__page).getByRole("switch", { name: "Distance indicator" })).not.toBeNull();
    expect(within(__page).queryByRole("switch", { name: "Player trails unavailable" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "ESP box" })).toBeNull();

  });

  it("maps the working radar controls", async () => {

    connect();
    const { container } = render_visuals("universal_radar");

    await waitFor(() => expect(screen.getByRole("switch", { name: "Universal radar" })).not.toBeNull());
    const __page = container.querySelector<HTMLElement>("[data-visual-page='radar']")!;

    expect(
      Array.from(__page.querySelectorAll(":scope > section")).map((section) => section.querySelector("p")?.textContent)
    ).toEqual(["General"]);
    expect(within(__page).getByRole("slider", { name: "Universal radar range" })).not.toBeNull();
    expect(within(__page).getByRole("button", { name: "Radar orientation" })).toHaveTextContent("Camera");
    expect(within(__page).getByRole("switch", { name: "Radar enemies" })).toBeEnabled();
    expect(await screen.findByRole("img", { name: "Universal radar preview" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "A7OMIC radar controls" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Toggle players" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Toggle generators" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Toggle pallets" })).toBeNull();
    expect(
      screen.getByTestId("preview-frame").contains(screen.getByRole("img", { name: "Universal radar preview" }))
    ).toBe(true);
    expect(within(__page).queryByRole("slider", { name: "Universal radar zoom unavailable" })).toBeNull();
    expect(within(__page).queryByRole("switch", { name: "Radar current target unavailable" })).toBeNull();

    fireEvent.click(within(__page).getByRole("button", { name: "Radar orientation" }));
    fireEvent.click(screen.getByRole("option", { name: "North" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { radar: { orientation: "north" } } }
      })
    );

    fireEvent.click(within(__page).getByRole("button", { name: "Radar orientation" }));
    fireEvent.click(screen.getByRole("option", { name: "Camera" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { radar: { orientation: "camera" } } }
      })
    );

  });

  it("renders the Crosshair contract and writes through utilities.crosshair", async () => {

    connect();
    const { container } = render_visuals("universal_crosshair");

    await waitFor(() => expect(screen.getByRole("switch", { name: "Universal crosshair" })).not.toBeNull());
    const __page = container.querySelector<HTMLElement>("[data-visual-page='crosshair']")!;

    for (const label of [
      "Crosshair dot",
      "Crosshair lines",
      "Crosshair outline",
      "Crosshair target color",
      "Crosshair follow target"
    ]) {
      expect(within(__page).getByRole("switch", { name: label })).not.toBeNull();
    }
    for (const label of [
      "Crosshair gap",
      "Crosshair length",
      "Crosshair thickness",
      "Crosshair dot size",
      "Crosshair outline thickness",
      "Crosshair opacity",
      "Crosshair rotation",
      "Crosshair segments",
      "Crosshair rotation speed"
    ]) {
      expect(within(__page).getByRole("slider", { name: label })).not.toBeNull();
    }
    expect(within(__page).getByRole("button", { name: "Crosshair preset" })).toHaveTextContent("Custom");
    expect(within(__page).getByRole("button", { name: "Crosshair style" })).toHaveTextContent("Static");
    expect(within(__page).queryByRole("switch", { name: "Dynamic crosshair unavailable" })).toBeNull();
    expect(within(__page).getByRole("button", { name: /^Crosshair target color picker:/ })).not.toBeNull();
    expect(await screen.findByRole("img", { name: "Universal crosshair preview" })).toBeInTheDocument();
    expect(
      screen.getByTestId("preview-frame").contains(screen.getByRole("img", { name: "Universal crosshair preview" }))
    ).toBe(true);
    expect(screen.getByRole("button", { name: "Crosshair preview state" })).toHaveTextContent("Normal");

    fireEvent.click(within(__page).getByRole("button", { name: "Crosshair style" }));
    fireEvent.click(screen.getByRole("option", { name: "Spin" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { utilities: { crosshair: { spin_enabled: true } } } }
      })
    );

    fireEvent.change(within(__page).getByRole("slider", { name: "Crosshair opacity" }), { target: { value: "25" } });
    fireEvent.click(within(__page).getByRole("switch", { name: "Crosshair dot" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { utilities: { crosshair: { dot: true, opacity: 0.25 } } } }
      })
    );

    fireEvent.click(within(__page).getByRole("button", { name: "Crosshair preset" }));
    fireEvent.click(screen.getByRole("option", { name: "Precision" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: {
          universal: {
            utilities: {
              crosshair: {
                dot: true,
                dot_scale: 0.75,
                gap: 4,
                lines: true,
                outline: true,
                outline_thickness: 1,
                rotation: 0,
                segments: 4,
                size: 5,
                spin_enabled: false,
                thickness: 1
              }
            }
          }
        }
      })
    );

  });

  it("switches from the avatar preview to the radar preview", async () => {

    connect();
    const __store      = shared_store();
    const { rerender } = render(
      <>
        <aside data-testid="preview-frame" id={__preview_host_id} />
        <UniversalVisuals page="universal_player_esp" preview_host_id={__preview_host_id} store={__store} />
      </>
    );

    await screen.findByLabelText("Local 3D avatar preview");
    expect(screen.getByTestId("preview-frame").contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(true);

    rerender(
      <>
        <aside data-testid="preview-frame" id={__preview_host_id} />
        <UniversalVisuals page="universal_radar" preview_host_id={__preview_host_id} store={__store} />
      </>
    );

    expect(screen.queryByLabelText("Local 3D avatar preview")).toBeNull();
    expect(__preview.dispose).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("img", { name: "Universal radar preview" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "A7OMIC radar controls" })).toBeInTheDocument();
    expect(
      screen.getByTestId("preview-frame").contains(screen.getByRole("img", { name: "Universal radar preview" }))
    ).toBe(true);
    expect(screen.getByRole("switch", { name: "Universal radar" })).not.toBeNull();

  });

});
