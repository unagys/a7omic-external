import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Profiler } from "react";

import { __features as __Features } from "../../../src/landing/__features";
import {
  __application_defaults,
  __violence_district_defaults,
  type app_state,
  type settings_snapshot,
  type settings_store
} from "../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../src/lib/__universal";
import {
  __ability_trigger_defaults,
  __auto_parry_defaults,
  __auto_spam_defaults,
  __ball_stats_defaults,
  __esp_defaults,
  __manual_spam_defaults,
  __player_bindings_defaults,
  __player_mods_defaults,
  __ranked_tracker_defaults,
  __trigger_defaults
} from "../../../src/lib/__bladeball";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "template" as "native" | "template"
}));

vi.mock("../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined)
}));

vi.mock("../../../src/landing/previews/__esp_preview", () => ({
  __esp_preview: () => <div aria-label="Local 3D avatar preview" />
}));

function deferred<value>() {

  let resolve!: (value: value) => void;
  let reject!: (error: unknown) => void;

  const promise = new Promise<value>((on_resolve, on_reject) => {

    resolve = on_resolve;
    reject = on_reject;

  });

  return { promise, reject, resolve };

}

function feature_state(selected_game: app_state["selected_game"], state_revision: number): app_state {

  return {
    connection: selected_game ? "attached" : "searching",
    error: null,
    menu_open: true,
    profile_error: null,
    profile_status: selected_game ? "active" : "idle",
    selected_game,
    settings: {
      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults)
    },
    settings_revision: state_revision,
    state_epoch: "feature-recovery",
    state_revision,
    target_generation: selected_game ? `target-${state_revision}` : null
  } as app_state;

}

function create_feature_store(initial: app_state) {

  const listeners                 = new Set<() => void>();
  let current                     = initial;
  let snapshot: settings_snapshot = {
    error: null,
    loading: false,
    pending_fields: [],
    revision: current.settings_revision,
    save_state: "idle",
    state: current
  };

  function publish(next: app_state) {

    current = next;
    snapshot = { ...snapshot, revision: next.settings_revision, state: next };
    for (const listener of listeners) listener();

  }

  const install = vi.fn((next: app_state) => {

    if (next.state_epoch === current.state_epoch && next.state_revision < current.state_revision) return;
    publish(next);

  });
  const store = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    install,
    queue_slider: vi.fn(),
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe(listener: () => void) {

      listeners.add(listener);
      return () => listeners.delete(listener);

    },
    update: vi.fn()

  } as unknown as settings_store;

  return { emit: publish, install, store };

}

describe("Universal v2 Combat", () => {

  it("ignores 100 unrelated runtime snapshots without a feature commit", () => {

    const state           = feature_state(null, 1);
    const { emit, store } = create_feature_store(state);
    const commits         = vi.fn();

    render(
      <Profiler id="features" onRender={commits}>
        <__Features on_close={() => undefined} store={store} />
      </Profiler>
    );
    commits.mockClear();
    for (let index = 0; index < 100; index += 1) {
      act(() => emit({ ...state, state_revision: index + 2 }));
    }
    console.info("settings runtime commits", { component: "features", commits: commits.mock.calls.length });
    expect(commits.mock.calls.length).toBe(0);

  });

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "template";

  });

  it("shows the game select notification before any game-specific navigation", () => {

    render(<__Features on_close={vi.fn()} />);

    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Run" })).not.toBeNull();
    expect(screen.getAllByRole("button", { name: /^Run/ })).toHaveLength(1);
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();

  });

  it("stages game prompt content on enter and reverses the order on exit", () => {

    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=universal");
    try {
      render(<__Features on_close={vi.fn()} />);
      const __prompt = screen.getByRole("complementary", { name: "Universal supported game" });
      const __items  = Array.from(__prompt.querySelectorAll("[data-motion-item]"));

      expect(__prompt).toHaveAttribute("data-motion-stage", "staggered-enter-reverse-exit");
      expect(__prompt).toHaveAttribute("data-motion-count", "4");
      expect(__items.map((item) => item.getAttribute("data-motion-order"))).toEqual(["0", "1", "2", "3"]);
      expect(__items.map((item) => item.getAttribute("data-motion-exit-order"))).toEqual(["3", "2", "1", "0"]);
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  });

  it("reports the game prompt exit before a dock tab switch continues", async () => {

    const __finished   = vi.fn();
    const { rerender } = render(<__Features on_close={vi.fn()} on_prompt_exit_complete={__finished} prompt_active />);

    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    rerender(<__Features on_close={vi.fn()} on_prompt_exit_complete={__finished} prompt_active={false} />);

    expect(__finished).not.toHaveBeenCalled();
    await waitFor(() => expect(__finished).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("complementary", { name: "Blade Ball supported game" })).toBeNull();

  });

  it("returns a mounted profile to the selector after authoritative state clears and can recover", async () => {

    __bridge.mode = "native";
    const owner = create_feature_store(feature_state(null, 1));
    let selects = 0;

    __bridge.invoke.mockImplementation((command, args) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: null, thumbnail_url: null });
      if (command === "select_game_profile") {
        selects += 1;
        return Promise.resolve(feature_state(args?.profile ?? null, selects === 1 ? 2 : 4));
      }

      return Promise.resolve(null);

    });
    render(<__Features on_close={vi.fn()} store={owner.store} />);

    fireEvent.click(await screen.findByRole("button", { name: "Run" }));
    await screen.findByRole("dialog", { name: "Universal features" });
    expect(owner.install).toHaveBeenCalledTimes(1);

    act(() => owner.emit(feature_state(null, 3)));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Universal features" })).toBeNull());
    await waitFor(() => expect(screen.getByRole("complementary", { name: "Universal supported game" })).toBeVisible());

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await screen.findByRole("dialog", { name: "Universal features" });
    expect(owner.install).toHaveBeenCalledTimes(2);

  });

  it("does not reopen a profile when an older selection receipt settles after a clear event", async () => {

    __bridge.mode = "native";
    const owner  = create_feature_store(feature_state(null, 1));
    const select = deferred<app_state>();

    __bridge.invoke.mockImplementation((command) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: null, thumbnail_url: null });
      if (command === "select_game_profile") return select.promise;
      return Promise.resolve(null);

    });
    render(<__Features on_close={vi.fn()} store={owner.store} />);

    fireEvent.click(await screen.findByRole("button", { name: "Run" }));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("select_game_profile", { profile: "universal" }));
    act(() => owner.emit(feature_state(null, 3)));
    await act(async () => {

      select.resolve(feature_state("universal", 2));
      await select.promise;

    });

    expect(screen.queryByRole("dialog", { name: "Universal features" })).toBeNull();
    await waitFor(() => expect(screen.getByRole("complementary", { name: "Universal supported game" })).toBeVisible());

  });

  it("selects the dedicated Blade Ball runtime profile", async () => {

    __bridge.mode = "native";
    const owner = create_feature_store(feature_state(null, 1));

    __bridge.invoke.mockImplementation((command, args) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "Blade Ball", thumbnail_url: null });
      if (command === "select_game_profile") return Promise.resolve(feature_state(args?.profile ?? null, 2));
      return Promise.resolve(null);

    });
    render(<__Features on_close={vi.fn()} store={owner.store} />);

    await screen.findByRole("complementary", { name: "Blade Ball supported game" });
    expect(screen.queryByRole("dialog", { name: "Blade Ball features" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await screen.findByRole("dialog", { name: "Blade Ball features" });
    expect(__bridge.invoke).toHaveBeenCalledWith("select_game_profile", { profile: "blade_ball" });

    act(() => owner.emit(feature_state("blade_ball", 3)));
    expect(screen.getByRole("dialog", { name: "Blade Ball features" })).toBeInTheDocument();

  });

  it("routes Combat Assist to the manual parry controls", async () => {

    __bridge.mode = "native";
    const owner = create_feature_store(feature_state("blade_ball", 1));
    __bridge.invoke.mockResolvedValue({ game_name: "Blade Ball", thumbnail_url: null });
    render(<__Features on_close={vi.fn()} store={owner.store} />);
    await screen.findByRole("dialog", { name: "Blade Ball features" });
    fireEvent.click(screen.getByRole("button", { name: "Assist" }));
    expect(await screen.findByRole("switch", { name: "Assist enabled" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Assist Timing Cue" })).toHaveTextContent("Visual + Sound");

  });

  it("opens an externally selected Blade Ball profile without another Run click", async () => {

    __bridge.mode = "native";
    const owner = create_feature_store(feature_state(null, 1));
    __bridge.invoke.mockImplementation((command) => {

      if (command === "get_v2_home_state") return Promise.resolve({ game_name: "Blade Ball", thumbnail_url: null });
      return Promise.resolve(null);

    });

    render(<__Features on_close={vi.fn()} store={owner.store} />);
    await screen.findByRole("complementary", { name: "Blade Ball supported game" });
    act(() => owner.emit(feature_state("blade_ball", 2)));

    await screen.findByRole("dialog", { name: "Blade Ball features" });
    await waitFor(() => expect(screen.queryByRole("complementary", { name: "Blade Ball supported game" })).toBeNull());
    expect(__bridge.invoke).not.toHaveBeenCalledWith("select_game_profile", { profile: "blade_ball" });

  });

  it("refreshes Universal detection when the same process joins another session", async () => {

    __bridge.mode = "native";
    const first = { ...feature_state(null, 1), target_generation: "pid:42:model:100:universe:0:place:0" };
    const owner = create_feature_store(first);
    __bridge.invoke.mockResolvedValueOnce({ game_name: null, thumbnail_url: null });
    render(<__Features on_close={vi.fn()} store={owner.store} />);
    await screen.findByRole("complementary", { name: "Universal supported game" });
    __bridge.invoke.mockResolvedValueOnce({ game_name: "Blade Ball", thumbnail_url: null });
    act(() => owner.emit({ ...first, target_generation: "pid:42:model:200:universe:1:place:2" }));
    await screen.findByRole("complementary", { name: "Blade Ball supported game" });
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_v2_home_state")).toHaveLength(2);

  });

  it("switches between every game from the persistent web preview picker", async () => {

    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=bb");
    try {
      render(<__Features on_close={vi.fn()} />);

      expect(screen.getByRole("toolbar", { name: "UI preview game" })).not.toBeNull();
      expect(screen.getByRole("button", { name: "Preview Blade Ball" })).toHaveAttribute("aria-pressed", "true");

      fireEvent.click(screen.getByRole("button", { name: "Preview Violence District" }));
      await screen.findByRole("dialog", { name: "Violence District features" });
      expect(screen.getByRole("button", { name: "Preview Violence District" })).toHaveAttribute("aria-pressed", "true");
      expect(new URLSearchParams(window.location.search).get("game")).toBe("vd");

      fireEvent.click(screen.getByRole("button", { name: "Preview Blade Ball" }));
      await screen.findByRole("dialog", { name: "Blade Ball features" });
      expect(new URLSearchParams(window.location.search).get("game")).toBe("bb");

      fireEvent.click(screen.getByRole("button", { name: "Preview Hypershot" }));
      await screen.findByRole("dialog", { name: "Hypershot features" });
      expect(screen.getByRole("navigation", { name: "Hypershot feature sections" })).not.toBeNull();
      expect(new URLSearchParams(window.location.search).get("game")).toBe("hypershot");

      fireEvent.click(screen.getByRole("button", { name: "Preview Universal" }));
      await screen.findByRole("dialog", { name: "Universal features" });
      expect(new URLSearchParams(window.location.search).get("game")).toBe("universal");
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  });

  it("uses the live Roblox thumbnail endpoint for the Universal preview", () => {

    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=universal");
    try {
      render(<__Features on_close={vi.fn()} />);
      const __prompt = screen.getByRole("complementary", { name: "Universal supported game" });

      expect(Array.from(__prompt.querySelectorAll("img")).map((image) => new URL(image.src).pathname)).toEqual([
        "/__current-game-thumbnail",
        "/__current-game-thumbnail"
      ]);
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  });

  it("unselects Violence District and returns to its game prompt", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", { configurable: true, value: vi.fn() });
    __bridge.mode = "native";
    __bridge.invoke.mockImplementation((command, args) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({
          game_name: "Violence District",
          thumbnail_url: null
        });
      if (command === "select_game_profile") return Promise.resolve({ selected_game: args?.profile ?? null });

      return Promise.resolve(null);

    });
    render(<__Features on_close={vi.fn()} />);
    await screen.findByRole("complementary", { name: "Violence District supported game" });
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    fireEvent.click(await screen.findByRole("button", { name: "Violence District Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Unselect Game" }));

    await waitFor(() =>
      expect(screen.getByRole("complementary", { name: "Violence District supported game" })).toBeVisible()
    );
    expect(__bridge.invoke).toHaveBeenCalledWith("select_game_profile", { profile: null });
    expect(screen.queryByRole("dialog", { name: "Violence District features" })).toBeNull();

  });

  it("renders the exact Universal tree and routes every child to its real leaf", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", { configurable: true, value: vi.fn() });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;
    const __tree = [

      ["Aiming", ["Aimbot", "Silent Aim", "Triggerbot"]],
      ["Visuals", ["Player ESP", "NPC", "Chams", "Avatar", "Indicators", "Radar", "Crosshair"]],
      ["World", ["Lighting", "Camera"]],
      ["Player", ["Movement", "Character"]],
      ["Misc", ["Automation", "Server"]],
      ["Configs", ["Configs", "Presets"]]

    ] as const;

    window.history.replaceState({}, "", "/?game=universal");
    try {
      const { container } = render(<__Features on_close={vi.fn()} />);
      const __prompt      = screen.getByRole("complementary", { name: "Universal supported game" });

      expect(Array.from(__prompt.querySelectorAll("img")).map((image) => new URL(image.src).pathname)).toEqual([
        "/__current-game-thumbnail",
        "/__current-game-thumbnail"
      ]);
      expect(__prompt).toHaveAttribute("data-motion-stage", "staggered-enter-reverse-exit");
      expect(__prompt).toHaveAttribute("data-motion-count", "4");
      expect(__prompt.querySelector('[data-motion-item="title"]')).toHaveAttribute("data-motion-order", "0");
      expect(__prompt.querySelector('[data-motion-item="title"]')).toHaveTextContent("Universal");
      expect(__prompt.querySelector('[data-motion-item="description"]')).toHaveAttribute("data-motion-order", "1");
      expect(__prompt.querySelector('[data-motion-item="description"]')).toHaveTextContent(
        "Run the Universal profile to continue."
      );
      expect(__prompt.querySelector('[data-motion-item="close"]')).toHaveAttribute("data-motion-order", "2");
      expect(__prompt.querySelector('[data-motion-item="run"]')).toHaveAttribute("data-motion-order", "3");
      expect(__prompt.querySelector('[data-motion-item="run"]')).toHaveTextContent("Run");
      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      const __nav = screen.getByRole("navigation", { name: "Universal feature sections" });

      const __sidebar_toggle = screen.getByRole("button", { name: "Hide Universal feature sections" });

      expect(__sidebar_toggle.querySelector('svg[data-sidebar-hidden-left-wide][fill="none"]')).not.toBeNull();
      fireEvent.click(__sidebar_toggle);
      expect(__nav).toHaveAttribute("aria-hidden", "true");
      expect(screen.getByRole("heading", { name: "Aimbot" })).toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "Show Universal feature sections" }));
      expect(__nav).toHaveAttribute("aria-hidden", "false");

      const __parents = Array.from(__nav.querySelectorAll<HTMLButtonElement>("button[aria-expanded]"));

      expect(__parents.map((button) => button.textContent?.trim())).toEqual(__tree.map(([parent]) => parent));
      for (const [index, [, children]] of __tree.entries()) {
        const parent = __parents[index]!;

        if (parent.getAttribute("aria-expanded") !== "true") fireEvent.click(parent);
        expect(
          within(parent.parentElement!)
            .getAllByRole("button")
            .slice(1)
            .map((button) => button.textContent?.trim())
        ).toEqual(children);
      }

      const open = async (label: string, proof: () => Element | null) => {

        const leaf = within(__nav)
          .getAllByRole("button", { name: label })
          .find((button) => !button.hasAttribute("aria-expanded"));

        if (!leaf) throw new Error(`${label} leaf is missing`);
        fireEvent.click(leaf);
        await screen.findByRole("heading", { name: label });
        await waitFor(() => {

          if (!proof()) throw new Error(`${label} did not render its leaf`);

        });
        expect(screen.queryByText("Scheduled")).toBeNull();

      };

      await open("Aimbot", () => screen.queryByRole("switch", { name: "Aimbot enabled" }));
      await open("Silent Aim", () => screen.queryByRole("switch", { name: "Silent Aim enabled" }));
      await open("Triggerbot", () => screen.queryByRole("switch", { name: "Trigger Bot enabled" }));
      await open("Player ESP", () => container.querySelector("[data-visual-page='player-esp']"));
      await open("Chams", () => container.querySelector("[data-visual-page='chams']"));
      await open("Avatar", () => screen.queryByRole("switch", { name: "Headless" }));
      await open("Indicators", () => container.querySelector("[data-visual-page='indicators']"));
      await open("Radar", () => container.querySelector("[data-visual-page='radar']"));
      await open("Crosshair", () => container.querySelector("[data-visual-page='crosshair']"));
      await open("Lighting", () => container.querySelector("[data-world-page='lighting']"));
      await open("Camera", () => container.querySelector("[data-world-page='camera']"));
      await open("Movement", () => screen.queryByRole("switch", { name: "Speed enabled" }));
      await open("Character", () => screen.queryByRole("switch", { name: "Fly enabled" }));
      await open("Automation", () => container.querySelector("[data-misc-page='automation']"));
      await open("Server", () => container.querySelector("[data-misc-page='server']"));
      await open("Configs", () => screen.queryByRole("textbox", { name: "Universal Config Name" }));
      await open("Presets", () => screen.queryByText("Aiming Presets"));
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  }, 15_000);

  it("shows the matching preview beside every previewed visual leaf", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", { configurable: true, value: vi.fn() });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=universal");
    try {
      const { container } = render(<__Features on_close={vi.fn()} />);

      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      fireEvent.click(screen.getByRole("button", { name: "Visuals" }));
      for (const label of ["Player ESP", "Chams", "Indicators", "Radar", "Crosshair"]) {
        fireEvent.click(await screen.findByRole("button", { name: label }));
        await screen.findByRole("heading", { name: label });
        expect(container.querySelector("[data-v2-frame='universal-visuals-preview']")).not.toBeNull();
      }
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  });

  it("keeps duplicate utility pages out of the tree and forwards the Camera hotkey", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", { configurable: true, value: vi.fn() });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;
    const update         = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: { settings: {} }

    } as const;
    const store = {

      flush_slider: vi.fn().mockResolvedValue(undefined),
      get_snapshot: () => snapshot,
      queue_slider: vi.fn(),
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    const on_hotkey_change = vi.fn();

    window.history.replaceState({}, "", "/?game=universal");
    try {
      const { container } = render(<__Features on_close={vi.fn()} on_hotkey_change={on_hotkey_change} store={store} />);

      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      const __nav = screen.getByRole("navigation", { name: "Universal feature sections" });

      expect(within(__nav).queryByRole("button", { name: "Player List" })).toBeNull();
      expect(within(__nav).queryByRole("button", { name: "Keybinds" })).toBeNull();
      expect(within(__nav).queryByRole("button", { name: "FastFlags" })).toBeNull();

      fireEvent.click(screen.getByRole("button", { name: "World" }));
      fireEvent.click(await screen.findByRole("button", { name: "Camera" }));
      await waitFor(() => expect(container.querySelector("[data-world-page='camera']")).not.toBeNull());
      fireEvent.click(screen.getByRole("button", { name: "Freecam keybind settings" }));
      fireEvent.click(screen.getByRole("button", { name: "Freecam keybind: Unbound" }));
      fireEvent.keyDown(window, { code: "KeyK", key: "k" });
      expect(on_hotkey_change).toHaveBeenCalledWith("freecam", 75);
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  });

  it("opens Violence District World through the template game prompt", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=violence_district");
    try {
      const { container } = render(<__Features on_close={vi.fn()} />);

      expect(screen.getByRole("complementary", { name: "Violence District supported game" })).not.toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      fireEvent.click(screen.getByRole("button", { name: "Violence District World" }));

      await waitFor(() => expect(container.querySelector("[data-vd-page='world']")).not.toBeNull());
    } finally {
      window.history.replaceState({}, "", __previous_url);
    }

  });

  it("reveals only the detected Blade Ball profile after Run", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    expect(screen.getByRole("button", { name: "Ability ESP" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
    await waitFor(() => expect(container.querySelector("[data-v2-frame='game-notice']")).toBeNull());

  });

  it("renders the parented Blade Ball combat navigation", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });
    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {
        settings: {
          ability_triggerbot: structuredClone(__ability_trigger_defaults),
          auto_parry: structuredClone(__auto_parry_defaults),
          auto_spam: structuredClone(__auto_spam_defaults),
          ball_stats: structuredClone(__ball_stats_defaults),
          esp: structuredClone(__esp_defaults),
          manual_spam: structuredClone(__manual_spam_defaults),
          player_bindings: structuredClone(__player_bindings_defaults),
          player_mods: structuredClone(__player_mods_defaults),
          ranked_tracker: structuredClone(__ranked_tracker_defaults),
          triggerbot: structuredClone(__trigger_defaults)
        }
      }

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    const { container } = render(<__Features on_close={vi.fn()} store={store} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    expect(screen.getByRole("button", { expanded: true, name: "Auto Parry" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Ability Detection" })).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { expanded: false, name: "Triggerbot" }));
    expect(screen.getByRole("button", { name: "Ability Triggerbot" })).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Ability Triggerbot" }));
    expect(screen.getByRole("heading", { name: "Ability Triggerbot" })).not.toBeNull();
    await waitFor(() => expect(container.querySelector("[data-blade-ball-page='ability-triggerbot']")).not.toBeNull());
    fireEvent.click(screen.getByRole("button", { name: "Ball Stats" }));
    await waitFor(() => expect(container.querySelector("[data-blade-ball-page='ball-stats']")).not.toBeNull());
    expect(container.querySelector("[data-blade-ball-page='ability-triggerbot']")).toBeNull();
    for (const label of [
      "Ball Targeting",
      "Ball Speed",
      "Ball Peak Speed",
      "Ball Distance",
      "Ball Dot",
      "Ball Curve Check"
    ]) {
      expect(screen.getByRole("switch", { name: `${label} enabled` }).getAttribute("aria-checked")).toBe("false");
    }
    fireEvent.click(screen.getByRole("switch", { name: "Ball Targeting enabled" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith({ ball_stats: { targeting: true } }));
    fireEvent.click(screen.getByRole("button", { expanded: false, name: "Spam" }));
    fireEvent.click(screen.getByRole("button", { name: "Auto Spam" }));
    await waitFor(() => expect(screen.queryByText("Dribble Detection")).toBeNull());

  });

  it("keeps the game prompt closed over the profile when selection fails", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_v2_home_state") return { game_name: "Blade Ball", thumbnail_url: null };
      if (command === "select_game_profile") throw new Error("profile switch failed");
      throw new Error(`unexpected command ${command}`);

    });

    render(<__Features on_close={vi.fn()} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Run" })).not.toBeNull());

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("profile switch failed"));
    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();

  });

  it("does not expose Universal visuals for a Blade Ball selection", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    expect(container.querySelector("[data-v2-frame='universal-visuals-preview']")).toBeNull();
    expect(screen.queryByRole("button", { name: "Visuals" })).toBeNull();

  });

  it("keeps Blade Ball Ability ESP as a V2-only feature", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });
    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {
        settings: {
          ability_triggerbot: structuredClone(__ability_trigger_defaults),
          auto_parry: structuredClone(__auto_parry_defaults),
          auto_spam: structuredClone(__auto_spam_defaults),
          ball_stats: structuredClone(__ball_stats_defaults),
          esp: structuredClone(__esp_defaults),
          manual_spam: structuredClone(__manual_spam_defaults),
          player_bindings: structuredClone(__player_bindings_defaults),
          player_mods: structuredClone(__player_mods_defaults),
          ranked_tracker: structuredClone(__ranked_tracker_defaults),
          triggerbot: structuredClone(__trigger_defaults)
        }
      }

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;

    render(<__Features on_close={vi.fn()} store={store} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    fireEvent.click(screen.getByRole("button", { name: "Ability ESP" }));

    expect(screen.getByRole("heading", { name: "Ability ESP" })).not.toBeNull();
    await waitFor(() => {

      expect(screen.getByRole("switch", { name: "Ability ESP enabled" })).not.toBeNull();

    });
    fireEvent.click(screen.getByRole("switch", { name: "Ability ESP enabled" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith({ esp: { ability_esp: true, enabled: true } }));
    expect(screen.queryByRole("button", { name: "Combat" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Automation" })).toBeNull();

  });

  it("shows only the selected Blade Ball navigation after Run", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: vi.fn()
    });
    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    await waitFor(() => {

      expect(screen.getByRole("button", { name: "Ability ESP" })).not.toBeNull();
      expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull();

    });

  });

});
