import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  __violence_district_defaults,
  create_settings_store,
  type app_state,
  type settings_port,
  type settings_snapshot,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import {
  __violence_district as __ViolenceDistrict,
  type violence_district_page
} from "../../../../../src/landing/games/violence_district/__profile";

const __bridge = vi.hoisted(() => ({
  invoke_backend: vi.fn(),
  mode: "template" as "app" | "native" | "template"
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke_backend
}));

type page_contract = {
  actionable: number;
  disabled: number;
  labels: readonly string[];
  notes: readonly (readonly [string, number])[];
};

const __page_contract: Record<violence_district_page, page_contract> = {

  vd_combat: {
    actionable: 55,
    disabled: 0,
    labels: [
      "Flashlight Save",
      "Auto Parry",
      "Parry Mode",
      "Parry Distance",
      "Targeting",
      "Target Mode",
      "Max Distance",
      "Target FOV",
      "Ignore Downed",
      "Target Indicator",
      "Killer",
      "Auto Attack",
      "Attack Range",
      "Lunge Assist",
      "Auto Carry",
      "Auto Hook",
      "Auto Generator Kick",
      "Auto Pallet Break",
      "Killer Abilities",
      "Stalker Assist",
      "Cure Potion Predictor",
      "Hidden Mark / Leap Assist"
    ],
    notes: []
  },
  vd_misc: {
    actionable: 13,
    disabled: 0,
    labels: [
      "Visual",
      "Full Bright",
      "No Fog",
      "No Blur",
      "Alerts",
      "Killer Nearby",
      "Nearby Range",
      "Rearm Distance",
      "Generator Completed",
      "Exit Gates Powered",
      "Survivor Downed",
      "Performance",
      "Presentation Cadence",
      "Entity Sampling",
      "Distance Culling"
    ],
    notes: [
      ["Latest backend notification receipt: app state unavailable", 2],
      ["Display Refresh", 1],
      ["Latest State", 1]
    ]
  },
  vd_player: {
    actionable: 26,
    disabled: 4,
    labels: [
      "Movement",
      "Walk Speed",
      "Speed",
      "Jump Mode",
      "Jump Power",
      "Jump Height",
      "Movement Assist",
      "No Slow",
      "No Stun",
      "Auto Sprint",
      "Auto Crouch",
      "Crouch Detection",
      "Carried",
      "Auto Wiggle",
      "Camera",
      "Mouse Free",
      "Mouse Free Status",
      "FOV",
      "No Camera Shake",
      "Third Person"
    ],
    notes: [
      ["Runtime state unavailable", 1],
      ["Disabled", 2]
    ]
  },
  vd_settings: {
    actionable: 0,
    disabled: 1,
    labels: ["Game", "Unselect Game"],
    notes: []
  },
  vd_visuals: {
    actionable: 57,
    disabled: 0,
    labels: [
      "ESP Presets",
      "Players",
      "ESP",
      "Survivor ESP",
      "Show Avatar",
      "Show Display Name",
      "Box",
      "Name",
      "Distance",
      "Health Bar",
      "Skeleton",
      "Tracer",
      "Role",
      "Equipped Item",
      "Item Readiness",
      "Survivor Status",
      "Max Distance",
      "Killer",
      "Killer ESP",
      "Show Killer Avatar",
      "Show Killer Display Name",
      "Facing Direction",
      "World",
      "Generators",
      "Pallets",
      "Windows",
      "Exit Gates",
      "Hooks",
      "Hatch",
      "Generator Progress",
      "Round Status",
      "SCP ESP",
      "Ability & Hazard ESP",
      "ESP Settings",
      "Occluded Fill",
      "Fade During Interactions",
      "Box Thickness",
      "Skeleton Thickness",
      "Tracer Thickness",
      "Text Size",
      "Text Outline",
      "ESP Opacity",
      "Fade by Distance"
    ],
    notes: []
  },
  vd_world: {
    actionable: 42,
    disabled: 0,
    labels: [
      "Generator",
      "Auto Generator",
      "Auto Skill Check",
      "Skill Check Delay",
      "Skill Check Mode",
      "Generator Range",
      "Healing",
      "Auto Self Heal",
      "Auto Heal Teammates",
      "Heal Range",
      "Auto Heal Skill Check",
      "Rescue",
      "Auto Unhook",
      "Auto Self Unhook",
      "Unhook Range",
      "Pallets",
      "Auto Pallet",
      "Pallet Range",
      "Windows",
      "Auto Vault",
      "Vault Range",
      "Exit",
      "Auto Open Exit Gate",
      "Exit Gate Range",
      "Chase Assist",
      "Chase Route"
    ],
    notes: [
      [
        "Uses a visible self-heal or recovery prompt first, then one configured input attempt per current recovery cycle",
        1
      ],
      ["Attempts only an offered self-rescue; does not guarantee escape", 1]
    ]
  }

};

describe("Violence District V2 structure", () => {

  it.each(["vd_combat", "vd_misc", "vd_player", "vd_settings", "vd_visuals", "vd_world"] as const)(
    "skips irrelevant runtime churn on %s and preserves live receipts",
    (page) => {

      __bridge.mode = "template";
      const district = structuredClone(__violence_district_defaults);

      district.player.jump_mode = "power";
      let snapshot    = {
        error: null,
        loading: false,
        pending_fields: [],
        revision: 1,
        save_state: "idle",
        state: {
          connection: "attached",
          profile_status: "active",
          profile_error: null,
          selected_game: "violence_district",
          target_generation: "vd-session",
          target_identity_verified: true,
          state_revision: 1,
          settings: { violence_district: district },
          player_mods_state: { last_error: null, requested_jump: "power", jump_applied: false, updated_at_ms: 1 },
          notification_receipt: {
            status: "idle",
            notification_id: null,
            reason: null,
            source_key: null,
            source_sequence: null,
            observed_at_ms: null,
            visible: false,
            focused: false
          }
        }
      } as unknown as settings_snapshot;
      const listeners = new Set<() => void>();
      const store = {

        get_snapshot: () => snapshot,
        subscribe: (listener: () => void) => {

          listeners.add(listener);
          return () => {

            listeners.delete(listener);

          };

        },
        update: vi.fn()

      } as unknown as settings_store;

      function install(patch: Partial<app_state>) {

        snapshot = { ...snapshot, revision: snapshot.revision + 1, state: { ...snapshot.state!, ...patch } };
        for (const listener of listeners) listener();

      }

      let commits = 0;

      render(
        <Profiler
          id={page}
          onRender={() => {

            commits += 1;

          }}
        >
          <__ViolenceDistrict page={page} store={store} />
        </Profiler>
      );
      commits = 0;
      for (let index = 0; index < 100; index += 1) {
        act(() =>
          install({
            state_revision: index + 2,
            error: `unrelated runtime ${index}`,
            player_mods_state: { ...snapshot.state!.player_mods_state!, updated_at_ms: index + 2 },
            notification_receipt: { ...snapshot.state!.notification_receipt! }
          })
        );
      }
      expect(commits).toBe(0);
      if (page === "vd_player") {
        act(() => install({ player_mods_state: { ...snapshot.state!.player_mods_state!, last_error: "jump failed" } }));
        expect(screen.getByText("jump failed")).toBeInTheDocument();
        act(() =>
          install({
            player_mods_state: { ...snapshot.state!.player_mods_state!, last_error: null, jump_applied: true }
          })
        );
        expect(screen.getByText("Applied")).toBeInTheDocument();
      } else if (page === "vd_misc") {
        act(() =>
          install({
            notification_receipt: {
              ...snapshot.state!.notification_receipt!,
              status: "presented",
              observed_at_ms: 42,
              visible: true
            }
          })
        );
        expect(
          screen.getAllByText(/Latest backend notification receipt: presented.*observed 42 ms.*visible true/)
        ).toHaveLength(2);
      } else if (page === "vd_combat") {
        const next = structuredClone(district);

        __bridge.mode = "native";
        __bridge.invoke_backend.mockReturnValue(new Promise(() => undefined));
        next.combat.auto_parry = true;
        act(() => install({ settings: { ...snapshot.state!.settings, violence_district: next } }));
        expect(screen.getByRole("switch", { name: "Violence District Auto Parry" })).toBeChecked();
        act(() => install({ target_identity_verified: false }));
        expect(screen.getByRole("switch", { name: "Violence District Auto Parry" })).toBeDisabled();
        act(() => install({ target_identity_verified: true, profile_error: "profile failed" }));
        expect(screen.getByRole("switch", { name: "Violence District Auto Parry" })).toBeDisabled();
        act(() => install({ profile_error: null }));
        expect(screen.getByRole("switch", { name: "Violence District Auto Parry" })).not.toBeDisabled();
      }

    }
  );

  it("enables experimental silent aim with profile-local configuration", () => {

    const update   = vi.fn().mockResolvedValue(undefined);
    const snapshot = { state: { settings: { violence_district: structuredClone(__violence_district_defaults) } } };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    render(<__ViolenceDistrict page="vd_combat" store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "VD Silent Aim enabled" }));
    expect(update).toHaveBeenLastCalledWith({
      violence_district: { silent_aim: { binding: { enabled: true } }, aim: { mode: "off" } }
    });
    update.mockClear();
    fireEvent.change(screen.getByRole("slider", { name: "VD Silent Aim FOV radius" }), { target: { value: "220" } });
    expect(update).toHaveBeenCalledTimes(1);
    expect(update).toHaveBeenCalledWith({
      violence_district: { silent_aim: { targeting: { fov: { radius: 220, unit: "pixels" } } } }
    });
    fireEvent.click(screen.getByRole("switch", { name: "VD Silent Aim show FOV" }));
    expect(update).toHaveBeenLastCalledWith({
      violence_district: { silent_aim: { targeting: { fov: { circle_visible: true } } } }
    });
    fireEvent.click(screen.getByRole("switch", { name: "VD Silent Aim target ESP" }));
    expect(update).toHaveBeenLastCalledWith({ violence_district: { visuals: { silent_target_esp: false } } });

  });

  it("publishes verified external feature changes through the profile section", () => {

    const update   = vi.fn().mockResolvedValue(undefined);
    const snapshot = { state: { settings: { violence_district: structuredClone(__violence_district_defaults) } } };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    render(<__ViolenceDistrict page="vd_combat" store={store} />);

    fireEvent.click(screen.getByRole("switch", { name: "Violence District Stalker Assist" }));

    expect(update).toHaveBeenLastCalledWith({ violence_district: { external: { stalker_assist: true } } });

  });

  afterEach(() => {

    cleanup();
    __bridge.invoke_backend.mockReset();
    __bridge.mode = "template";

  });

  it.each(["vd_combat", "vd_world", "vd_player"] as const)("does not add runtime status rows on %s", (page) => {

    render(<__ViolenceDistrict page={page} />);

    expect(screen.queryByText("Runtime")).toBeNull();
    expect(screen.queryByText("Select Violence District to run these actions")).toBeNull();

  });

  it.each(Object.entries(__page_contract) as [violence_district_page, page_contract][])(
    "renders %s with its complete control contract",
    (page, contract) => {

      const update = vi.fn().mockResolvedValue(undefined);
      const store = {

        get_snapshot: () => null,
        subscribe: () => () => undefined,
        update

      } as unknown as settings_store;
      const { container, rerender } = render(<__ViolenceDistrict page={page} store={store} />);
      const __surface               = container.querySelector(`[data-vd-page='${page.replace("vd_", "")}']`);
      const __text                  = __surface?.textContent ?? "";
      const __controls              = Array.from(
        __surface?.querySelectorAll<HTMLButtonElement | HTMLInputElement>("button, input[type='range']") ?? []
      );
      const __disabled              = __controls.filter((control) => control.disabled);
      const __totals                = Object.values(__page_contract).reduce(
        (current, entry) => ({
          actionable: current.actionable + entry.actionable,
          disabled: current.disabled + entry.disabled
        }),
        { actionable: 0, disabled: 0 }
      );

      expect(__surface).not.toBeNull();
      for (const __label of contract.labels) expect(__text).toContain(__label);
      for (const [__note, __count] of contract.notes) {
        expect(screen.getAllByText(__note, { exact: true }), __note).toHaveLength(__count);
      }
      expect(__controls).toHaveLength(contract.disabled + contract.actionable);
      expect(__disabled).toHaveLength(contract.disabled);
      expect(__controls.length - __disabled.length).toBe(contract.actionable);
      expect(__totals).toEqual({ actionable: 193, disabled: 5 });

      for (const __control of __disabled) {
        if (__control instanceof HTMLInputElement) fireEvent.change(__control, { target: { value: __control.value } });
        else fireEvent.click(__control);
      }
      expect(update).not.toHaveBeenCalled();

      if (page === "vd_combat") {
        expect(screen.getByRole("button", { name: "Violence District Parry Mode" })).toHaveTextContent("Normal");
        expect(screen.getByRole("slider", { name: "Violence District Parry Distance" })).toHaveValue("18");
        expect(screen.getByRole("button", { name: "Violence District Target Mode" })).toHaveTextContent("Nearest");
        expect(screen.getByRole("slider", { name: "Violence District Max Distance" })).toHaveValue("150");
        expect(screen.getByRole("slider", { name: "Violence District Target FOV" })).toHaveValue("120");
        expect(screen.getByRole("slider", { name: "Violence District Attack Range" })).toHaveValue("12");
        expect(screen.queryByRole("slider", { name: "Violence District Lunge Distance" })).toBeNull();
        expect(screen.getByRole("button", { name: "Violence District Auto Parry Toggle: Unbound" })).toBeEnabled();
      }

      if (page === "vd_visuals") {
        expect(screen.getByRole("button", { name: "Violence District Box Mode" })).toHaveTextContent("Full");
        expect(screen.getByRole("slider", { name: "Violence District Max Distance" })).toHaveValue("1000");
        expect(screen.getByRole("slider", { name: "Violence District Box Thickness" })).toHaveValue("1.5");
        expect(screen.getByRole("slider", { name: "Violence District Text Size" })).toHaveValue("14");
        expect(screen.getByRole("slider", { name: "Violence District ESP Opacity" })).toHaveValue("100");
      }

      if (page === "vd_misc") {
        expect(screen.queryByRole("slider", { name: "Violence District ESP Update Rate" })).toBeNull();
        expect(screen.queryByRole("slider", { name: "Violence District Entity Update Rate" })).toBeNull();
        expect(screen.getByRole("slider", { name: "Violence District Distance Culling" })).toHaveValue("1500");
      }

      if (page === "vd_settings") {
        const on_unselect_game = vi.fn();
        rerender(<__ViolenceDistrict on_unselect_game={on_unselect_game} page={page} />);
        fireEvent.click(screen.getByRole("button", { name: "Unselect Game" }));

        expect(on_unselect_game).toHaveBeenCalledOnce();
        expect(screen.queryByText("Runtime")).toBeNull();
        expect(screen.queryByText("Application")).toBeNull();
      }

    }
  );

  it("wires supported Player ESP controls to the shared settings read-back", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      state: {
        settings: {
          violence_district: {
            visuals: {
              box_enabled: true,
              box_mode: "corner",
              box_thickness: 2.5,
              downed_indicator: true,
              downed_survivor_color: "#E5AC55",
              esp: true,
              esp_opacity: 65,
              exit_gate_color: "#478AF7",
              exit_gates: true,
              facing_direction: true,
              full_bright: false,
              generator_color: "#E5AC55",
              generator_progress: true,
              generators: true,
              hatch: true,
              hatch_color: "#A77BFF",
              health_bar: true,
              hook_color: "#E66B61",
              hooks: true,
              killer_color: "#8A3B43",
              killer_esp: true,
              name: true,
              no_blur: false,
              no_fog: false,
              pallet_color: "#35D7B3",
              pallets: true,
              player_distance: true,
              player_max_distance: 2350,
              role: true,
              skeleton: true,
              skeleton_thickness: 2.5,
              survivor_color: "#2C9B68",
              survivor_esp: true,
              text_outline: true,
              text_size: 18,
              tracer: true,
              tracer_thickness: 3,
              window_color: "#F2F2F2",
              windows: true,
              world_distance: true
            }
          }
        }
      }

    };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    const __inline_colors = [

      ["Survivor Color", "Survivor ESP"],
      ["Killer Color", "Killer ESP"],
      ["Downed Survivor Color", "Survivor Status"],
      ["Generator Color", "Generators"],
      ["Pallet Color", "Pallets"],
      ["Window Color", "Windows"],
      ["Exit Gate Color", "Exit Gates"],
      ["Hook Color", "Hooks"],
      ["Hatch Color", "Hatch"]

    ] as const;

    render(<__ViolenceDistrict page="vd_visuals" store={store} />);

    expect(screen.queryByText("ESP Colors")).toBeNull();
    const box_mode = screen.getByRole("button", { name: "Violence District Box Mode" });
    expect(box_mode).toHaveTextContent("Corner");
    expect(box_mode).toBeEnabled();
    expect(screen.getByRole("slider", { name: "Violence District Max Distance" })).toHaveValue("2350");
    expect(screen.getByRole("slider", { name: "Violence District Box Thickness" })).toHaveValue("2.5");
    expect(screen.getByRole("slider", { name: "Violence District Skeleton Thickness" })).toHaveValue("2.5");
    expect(screen.getByRole("slider", { name: "Violence District Tracer Thickness" })).toHaveValue("3");
    expect(screen.getByRole("slider", { name: "Violence District Text Size" })).toHaveValue("18");
    expect(screen.getByRole("slider", { name: "Violence District ESP Opacity" })).toHaveValue("65");

    for (const label of [
      "ESP",
      "Survivor ESP",
      "Killer ESP",
      "Facing Direction",
      "Box",
      "Name",
      "Health Bar",
      "Skeleton",
      "Tracer",
      "Role",
      "Survivor Status",
      "Generators",
      "Pallets",
      "Windows",
      "Exit Gates",
      "Hooks",
      "Hatch",
      "Generator Progress",
      "Text Outline"
    ]) {
      const toggle = screen.getByRole("switch", { name: `Violence District ${label}` });
      expect(toggle).toBeChecked();
      expect(toggle).toBeEnabled();
    }

    const __distance_toggles = screen.getAllByRole("switch", { name: "Violence District Distance" });
    expect(__distance_toggles).toHaveLength(2);
    for (const __toggle of __distance_toggles) {
      expect(__toggle).toBeChecked();
      expect(__toggle).toBeEnabled();
    }

    for (const [color, toggle] of __inline_colors) {
      const __picker = screen.getByRole("button", { name: new RegExp(`^Violence District ${color}: #`) });
      const __toggle = screen.getByRole("switch", { name: `Violence District ${toggle}` });

      expect(__picker.textContent).toBe("");
      expect(__picker.parentElement).toBe(__toggle.parentElement);
      expect(__picker.compareDocumentPosition(__toggle) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
      expect(__picker).toBeEnabled();
      expect(__toggle).toBeChecked();
      expect(__toggle).toBeEnabled();
    }

    expect(screen.queryByRole("dialog", { name: "Violence District Survivor Color picker" })).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Violence District ESP" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Facing Direction" }));
    fireEvent.click(box_mode);
    fireEvent.click(screen.getByRole("option", { name: "Full" }));
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Max Distance" }), {
      target: { value: "2400" }
    });
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Health Bar" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Skeleton" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Tracer" }));
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Skeleton Thickness" }), {
      target: { value: "3" }
    });
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Tracer Thickness" }), {
      target: { value: "3.5" }
    });
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Text Outline" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Survivor Status" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Generators" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Pallets" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Windows" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Exit Gates" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Hooks" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Hatch" }));
    fireEvent.click(__distance_toggles[1]!);
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Generator Progress" }));
    fireEvent.click(screen.getByRole("button", { name: "Violence District Generator Color: #E5AC55" }));
    fireEvent.click(screen.getByRole("button", { name: "Use color #35D7B3" }));
    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { visuals: { esp: false } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { visuals: { facing_direction: false } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { visuals: { box_mode: "full" } } });
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { visuals: { player_max_distance: 2400 } } });
    expect(update).toHaveBeenNthCalledWith(5, { violence_district: { visuals: { health_bar: false } } });
    expect(update).toHaveBeenNthCalledWith(6, { violence_district: { visuals: { skeleton: false } } });
    expect(update).toHaveBeenNthCalledWith(7, { violence_district: { visuals: { tracer: false } } });
    expect(update).toHaveBeenNthCalledWith(8, { violence_district: { visuals: { skeleton_thickness: 3 } } });
    expect(update).toHaveBeenNthCalledWith(9, { violence_district: { visuals: { tracer_thickness: 3.5 } } });
    expect(update).toHaveBeenNthCalledWith(10, { violence_district: { visuals: { text_outline: false } } });
    expect(update).toHaveBeenNthCalledWith(11, { violence_district: { visuals: { downed_indicator: false } } });
    expect(update).toHaveBeenNthCalledWith(12, { violence_district: { visuals: { generators: false } } });
    expect(update).toHaveBeenNthCalledWith(13, { violence_district: { visuals: { pallets: false } } });
    expect(update).toHaveBeenNthCalledWith(14, { violence_district: { visuals: { windows: false } } });
    expect(update).toHaveBeenNthCalledWith(15, { violence_district: { visuals: { exit_gates: false } } });
    expect(update).toHaveBeenNthCalledWith(16, { violence_district: { visuals: { hooks: false } } });
    expect(update).toHaveBeenNthCalledWith(17, { violence_district: { visuals: { hatch: false } } });
    expect(update).toHaveBeenNthCalledWith(18, { violence_district: { visuals: { world_distance: false } } });
    expect(update).toHaveBeenNthCalledWith(19, { violence_district: { visuals: { generator_progress: false } } });
    expect(update).toHaveBeenNthCalledWith(20, { violence_district: { visuals: { generator_color: "#35D7B3" } } });
    expect(update).toHaveBeenCalledTimes(20);

  });

  it("writes each misc visual toggle through the shared settings store", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {
        settings: {
          violence_district: {
            alerts: {
              generator_completed: true,
              survivor_downed: true
            },
            visuals: {
              full_bright: false,
              no_blur: false,
              no_fog: false
            }
          }
        },
        notification_receipt: {
          focused: false,
          notification_id: 41,
          observed_at_ms: 1_010,
          reason: null,
          source_key: "0000000000001000:7",
          source_sequence: 2,
          status: "presented",
          visible: true
        }
      }

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_misc" store={store} />);

    fireEvent.click(screen.getByRole("switch", { name: "Violence District Full Bright" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District No Fog" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District No Blur" }));

    const __generator_completed = screen.getByRole("switch", { name: "Violence District Generator Completed" });
    const __survivor_downed     = screen.getByRole("switch", { name: "Violence District Survivor Downed" });

    expect(__generator_completed).toBeChecked();
    expect(__generator_completed).not.toBeDisabled();
    expect(__survivor_downed).toBeChecked();
    expect(__survivor_downed).not.toBeDisabled();
    expect(
      screen.getAllByText(
        "Latest backend notification receipt: presented · id 41 · source 0000000000001000:7 · sequence 2 · observed 1010 ms · visible true · focused false"
      )
    ).toHaveLength(2);
    fireEvent.click(__generator_completed);
    fireEvent.click(__survivor_downed);

    const __nearby = screen.getByRole("switch", { name: "Violence District Killer Nearby" });
    expect(__nearby).toBeEnabled();
    expect(__nearby).not.toBeChecked();
    fireEvent.click(__nearby);
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Nearby Range" }), {
      target: { value: "35" }
    });
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Rearm Distance" }), {
      target: { value: "70" }
    });

    for (const __label of ["Exit Gates Powered"]) {
      const __toggle = screen.getByRole("switch", { name: `Violence District ${__label}` });

      expect(__toggle).not.toBeChecked();
      expect(__toggle).toBeEnabled();
      fireEvent.click(__toggle);
    }

    for (const __label of ["ESP Update Rate", "Entity Update Rate"]) {
      expect(screen.queryByRole("slider", { name: `Violence District ${__label}` })).toBeNull();
    }

    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { visuals: { full_bright: true } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { visuals: { no_fog: true } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { visuals: { no_blur: true } } });
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { alerts: { generator_completed: false } } });
    expect(update).toHaveBeenNthCalledWith(5, { violence_district: { alerts: { survivor_downed: false } } });
    expect(update).toHaveBeenNthCalledWith(6, { violence_district: { alerts: { killer_nearby: true } } });
    expect(update).toHaveBeenNthCalledWith(7, {
      violence_district: { alerts: { killer_nearby_range: 35, killer_nearby_rearm_range: 60 } }
    });
    expect(update).toHaveBeenNthCalledWith(8, { violence_district: { alerts: { killer_nearby_rearm_range: 70 } } });
    expect(update).toHaveBeenNthCalledWith(9, { violence_district: { alerts: { exit_gates_powered: true } } });
    expect(update).toHaveBeenCalledTimes(9);

  });

  it("updates every VD player modifier including the carried action", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 2,
      save_state: "idle",
      state: {
        settings: {
          violence_district: {
            player: {
              auto_crouch: false,
              crouch_distance: 11,
              crouch_key: 0x43,
              auto_sprint: false,
              auto_wiggle: true,
              fov: 82,
              fov_override: true,
              jump_height: 64,
              jump_mode: "power",
              jump_power: 72,
              no_camera_shake: false,
              no_fall_damage: true,
              no_slow: true,
              no_stun: true,
              speed: 48,
              third_person: true,
              walk_speed: true
            },
            visuals: {
              full_bright: false,
              no_blur: false,
              no_fog: false
            }
          }
        },
        player_mods_state: {
          jump_applied: true,
          fall_guard_ready: true,
          last_error: null,
          requested_jump: "power",
          stun_applied: true,
          walkspeed_applied: true
        }
      }

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_player" store={store} />);

    const walk_speed = screen.getByRole("switch", { name: "Violence District Walk Speed" });
    expect(walk_speed).toBeChecked();
    expect(walk_speed).not.toBeDisabled();

    const no_slow = screen.getByRole("switch", { name: "Violence District No Slow" });
    expect(no_slow).toBeChecked();
    expect(no_slow).toBeEnabled();
    const auto_sprint = screen.getByRole("switch", { name: "Violence District Auto Sprint" });
    expect(auto_sprint).not.toBeChecked();
    expect(auto_sprint).toBeEnabled();
    const auto_crouch = screen.getByRole("switch", { name: "Violence District Auto Crouch" });
    expect(auto_crouch).not.toBeChecked();
    expect(auto_crouch).toBeEnabled();
    const crouch_distance = screen.getByRole("slider", { name: "Violence District Crouch Detection" });
    expect(crouch_distance).toHaveValue("11");
    const no_stun = screen.getByRole("switch", { name: "Violence District No Stun" });
    expect(no_stun).toBeChecked();
    expect(no_stun).toBeEnabled();

    expect(screen.queryByRole("switch", { name: "Violence District No Fall Damage" })).toBeNull();
    const speed = screen.getByRole("slider", { name: "Violence District Speed" });
    expect(speed).toHaveValue("48");
    expect(speed).not.toBeDisabled();
    const jump_mode = screen.getByRole("button", { name: "Violence District Jump Mode" });
    expect(jump_mode).toHaveTextContent("Power");
    expect(jump_mode).toBeEnabled();
    expect(screen.getByText("Applied")).toBeTruthy();
    expect(screen.queryByText(/WalkSpeed floor only/)).toBeNull();
    expect(screen.queryByText(/PlatformStand and AutoRotate assist/)).toBeNull();
    expect(screen.queryByText("Ready")).toBeNull();
    const jump_power = screen.getByRole("slider", { name: "Violence District Jump Power" });
    expect(jump_power).toHaveValue("72");
    expect(jump_power).toBeEnabled();
    const jump_height = screen.getByRole("slider", { name: "Violence District Jump Height" });
    expect(jump_height).toHaveValue("64");
    expect(jump_height).toBeDisabled();
    const fov = screen.getByRole("slider", { name: "Violence District FOV" });
    expect(fov).toHaveValue("82");
    expect(fov).not.toBeDisabled();
    const revert_fov = screen.getByRole("button", { name: "Revert FOV to default" });
    expect(revert_fov).toBeEnabled();
    expect(revert_fov).toHaveAttribute("title", "Revert");
    expect(screen.getByText("Custom override")).toBeTruthy();
    const auto_wiggle = screen.getByRole("switch", { name: "Violence District Auto Wiggle" });
    expect(auto_wiggle).toBeChecked();
    expect(auto_wiggle).toBeEnabled();
    expect(screen.getByRole("button", { name: "Violence District Wiggle input mode" })).toBeEnabled();
    const no_camera_shake = screen.getByRole("switch", { name: "Violence District No Camera Shake" });
    expect(no_camera_shake).not.toBeChecked();
    expect(no_camera_shake).toBeEnabled();
    const third_person = screen.getByRole("switch", { name: "Violence District Third Person" });
    expect(third_person).toBeChecked();
    expect(third_person).toBeEnabled();

    fireEvent.click(no_stun);
    fireEvent.click(no_slow);
    fireEvent.click(auto_sprint);
    fireEvent.click(auto_crouch);
    fireEvent.change(crouch_distance, { target: { value: "14" } });
    fireEvent.click(walk_speed);
    fireEvent.change(speed, { target: { value: "56" } });
    fireEvent.change(jump_power, { target: { value: "80" } });
    fireEvent.click(jump_mode);
    fireEvent.click(screen.getByRole("option", { name: "Height" }));
    fireEvent.change(fov, { target: { value: "90" } });
    fireEvent.click(revert_fov);
    fireEvent.click(no_camera_shake);
    fireEvent.click(third_person);
    fireEvent.click(auto_wiggle);
    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { player: { no_stun: false } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { player: { no_slow: false } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { player: { auto_sprint: true } } });
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { player: { auto_crouch: true } } });
    expect(update).toHaveBeenNthCalledWith(5, { violence_district: { player: { crouch_distance: 14 } } });
    expect(update).toHaveBeenNthCalledWith(6, { violence_district: { player: { walk_speed: false } } });
    expect(update).toHaveBeenNthCalledWith(7, { violence_district: { player: { speed: 56 } } });
    expect(update).toHaveBeenNthCalledWith(8, { violence_district: { player: { jump_power: 80 } } });
    expect(update).toHaveBeenNthCalledWith(9, { violence_district: { player: { jump_mode: "height" } } });
    expect(update).toHaveBeenNthCalledWith(10, { violence_district: { player: { fov: 90, fov_override: true } } });
    expect(update).toHaveBeenNthCalledWith(11, { violence_district: { player: { fov_override: false } } });
    expect(update).toHaveBeenNthCalledWith(12, { violence_district: { player: { no_camera_shake: true } } });
    expect(update).toHaveBeenNthCalledWith(13, { violence_district: { player: { third_person: false } } });
    expect(update).toHaveBeenNthCalledWith(14, { violence_district: { player: { auto_wiggle: false } } });
    expect(update).toHaveBeenCalledTimes(14);

  });

  it("writes every world action and range through the settings port", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 3,
      save_state: "idle",
      state: {
        settings: {
          violence_district: {
            player: {},
            visuals: {},
            world: {
              auto_generator: true,
              auto_heal_skill_check: true,
              auto_heal_teammates: true,
              auto_open_exit_gate: true,
              auto_pallet: true,
              auto_self_heal: true,
              auto_self_unhook: true,
              auto_skill_check: true,
              auto_unhook: true,
              auto_vault: true,
              exit_gate_range: 15,
              generator_range: 12,
              heal_range: 10,
              pallet_range: 10,
              perfect_skill_check: true,
              skill_check_delay_ms: 40,
              unhook_range: 10,
              vault_range: 8
            }
          }
        }
      }

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_world" store={store} />);

    const __action_toggles = [

      ["Auto Self Heal", "auto_self_heal"],
      ["Auto Heal Teammates", "auto_heal_teammates"],
      ["Auto Heal Skill Check", "auto_heal_skill_check"],
      ["Auto Unhook", "auto_unhook"],
      ["Auto Pallet", "auto_pallet"],
      ["Auto Vault", "auto_vault"],
      ["Auto Open Exit Gate", "auto_open_exit_gate"]

    ] as const;
    for (const [__label, __key] of __action_toggles) {
      const __toggle = screen.getByRole("switch", { name: `Violence District ${__label}` });

      expect(__toggle).toBeChecked();
      expect(__toggle).toBeEnabled();
      fireEvent.click(__toggle);
      expect(update).toHaveBeenLastCalledWith({ violence_district: { world: { [__key]: false } } });
    }

    const __auto_generator    = screen.getByRole("switch", { name: "Violence District Auto Generator" });
    const __auto_skill_check  = screen.getByRole("switch", { name: "Violence District Auto Skill Check" });
    const __perfect_check     = screen.getByRole("button", { name: "Violence District Skill Check Mode" });
    const __auto_self_unhook  = screen.getByRole("switch", { name: "Violence District Auto Self Unhook" });
    const __skill_check_delay = screen.getByRole("slider", { name: "Violence District Skill Check Delay" });
    const __generator_range   = screen.getByRole("slider", { name: "Violence District Generator Range" });
    const __heal_range        = screen.getByRole("slider", { name: "Violence District Heal Range" });
    const __unhook_range      = screen.getByRole("slider", { name: "Violence District Unhook Range" });
    const __pallet_range      = screen.getByRole("slider", { name: "Violence District Pallet Range" });
    const __vault_range       = screen.getByRole("slider", { name: "Violence District Vault Range" });
    const __exit_gate_range   = screen.getByRole("slider", { name: "Violence District Exit Gate Range" });

    expect(__auto_generator).toBeChecked();
    expect(__auto_generator).toBeEnabled();
    expect(__auto_skill_check).toBeChecked();
    expect(__auto_skill_check).toBeEnabled();
    expect(__perfect_check).toHaveTextContent("Perfect");
    expect(__perfect_check).toBeEnabled();
    fireEvent.click(__perfect_check);
    expect(screen.getByRole("option", { name: "Perfect" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Legit" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Randomize" })).toBeInTheDocument();
    fireEvent.click(__perfect_check);

    expect(__auto_self_unhook).toBeChecked();
    expect(__auto_self_unhook).toBeEnabled();

    for (const __slider of [__skill_check_delay, __generator_range]) {
      expect(__slider).toBeEnabled();
    }

    for (const __slider of [__heal_range, __unhook_range, __pallet_range, __vault_range, __exit_gate_range]) {
      expect(__slider).toBeEnabled();
    }

    expect((__skill_check_delay as HTMLInputElement).value).toBe("40");
    expect((__generator_range as HTMLInputElement).value).toBe("12");
    expect((__heal_range as HTMLInputElement).value).toBe("10");
    expect((__unhook_range as HTMLInputElement).value).toBe("10");
    expect((__pallet_range as HTMLInputElement).value).toBe("10");
    expect((__vault_range as HTMLInputElement).value).toBe("8");
    expect((__exit_gate_range as HTMLInputElement).value).toBe("15");

    expect(
      screen.queryByText("Unavailable: Generator range is not needed for the live GeneratorRepair action")
    ).not.toBeInTheDocument();
    expect(
      screen.queryByText("Unavailable: SkillCheckPromptGui is separate from Auto Generator")
    ).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Violence District Generator Repair input mode" })).toBeEnabled();
    expect(
      screen.getByText(
        "Uses a visible self-heal or recovery prompt first, then one configured input attempt per current recovery cycle"
      )
    ).toBeVisible();
    expect(screen.getByText("Attempts only an offered self-rescue; does not guarantee escape")).toBeVisible();
    expect(update).toHaveBeenCalledTimes(7);

    fireEvent.click(__auto_generator);
    fireEvent.click(__auto_skill_check);
    fireEvent.click(__perfect_check);
    fireEvent.click(screen.getByRole("option", { name: "Legit" }));
    fireEvent.click(__auto_self_unhook);
    fireEvent.change(__skill_check_delay, { target: { value: "75" } });
    fireEvent.change(__generator_range, { target: { value: "18" } });
    fireEvent.change(__heal_range, { target: { value: "14" } });
    fireEvent.change(__unhook_range, { target: { value: "16" } });
    fireEvent.change(__pallet_range, { target: { value: "11" } });
    fireEvent.change(__vault_range, { target: { value: "9" } });
    fireEvent.change(__exit_gate_range, { target: { value: "20" } });

    expect(update.mock.calls.slice(7)).toEqual([
      [{ violence_district: { world: { auto_generator: false } } }],
      [{ violence_district: { world: { auto_skill_check: false } } }],
      [{ violence_district: { world: { skill_check_mode: "legit" } } }],
      [{ violence_district: { world: { auto_self_unhook: false } } }],
      [{ violence_district: { world: { skill_check_delay_ms: 75 } } }],
      [{ violence_district: { world: { generator_range: 18 } } }],
      [{ violence_district: { world: { heal_range: 14 } } }],
      [{ violence_district: { world: { unhook_range: 16 } } }],
      [{ violence_district: { world: { pallet_range: 11 } } }],
      [{ violence_district: { world: { vault_range: 9 } } }],
      [{ violence_district: { world: { exit_gate_range: 20 } } }]
    ]);

  });

  it.each([
    ["survivor", "Show Avatar", "Show Display Name", "survivor_avatar", "survivor_display_name"],
    ["killer", "Show Killer Avatar", "Show Killer Display Name", "killer_avatar", "killer_display_name"]
  ] as const)(
    "persists independent %s avatar and display name switches",
    async (role, avatar_label, name_label, avatar_key, name_key) => {

      let backend              = {
        state_epoch: `vd-${role}-identity`,
        state_revision: 1,
        settings_revision: 1,
        settings: { violence_district: structuredClone(__violence_district_defaults) }
      } as app_state;
      const patches: unknown[] = [];
      const port: settings_port = {

        get_state: async () => backend,
        subscribe: async () => () => undefined,
        update_settings: async (patch) => {

          patches.push(patch);
          backend = {
            ...backend,
            state_revision: backend.state_revision + 1,
            settings_revision: backend.settings_revision + 1,
            settings: {
              ...backend.settings,
              violence_district: {
                ...backend.settings.violence_district,
                visuals: { ...backend.settings.violence_district.visuals, ...patch.violence_district?.visuals }
              }
            }
          };
          return backend;

        }

      };
      const store = create_settings_store(port);
      await store.start();
      const view         = render(<__ViolenceDistrict page="vd_visuals" store={store} />);
      const avatar       = () => screen.getByRole("switch", { name: `Violence District ${avatar_label}` });
      const display_name = () => screen.getByRole("switch", { name: `Violence District ${name_label}` });

      expect(avatar()).toBeChecked();
      expect(display_name()).toBeChecked();
      await act(async () => {

        fireEvent.click(avatar());

      });
      expect(avatar()).not.toBeChecked();
      expect(display_name()).toBeChecked();
      await act(async () => {

        fireEvent.click(display_name());

      });
      expect(display_name()).not.toBeChecked();
      await act(async () => {

        fireEvent.click(avatar());

      });
      expect(avatar()).toBeChecked();
      expect(display_name()).not.toBeChecked();
      view.unmount();
      store.stop();

      const reloaded = create_settings_store(port);
      await reloaded.start();
      render(<__ViolenceDistrict page="vd_visuals" store={reloaded} />);
      expect(avatar()).toBeChecked();
      expect(display_name()).not.toBeChecked();
      expect(backend.settings.violence_district.visuals.name).toBe(true);
      expect(backend.settings.violence_district.visuals.player_distance).toBe(true);
      expect(screen.getByRole("switch", { name: "Violence District Facing Direction" })).toBeChecked();
      const other_role = role === "killer" ? "survivor" : "killer";
      expect(backend.settings.violence_district.visuals[`${other_role}_avatar`]).toBe(true);
      expect(backend.settings.violence_district.visuals[`${other_role}_display_name`]).toBe(true);
      expect(patches).toEqual([
        { violence_district: { visuals: { [avatar_key]: false } } },
        { violence_district: { visuals: { [name_key]: false } } },
        { violence_district: { visuals: { [avatar_key]: true } } }
      ]);
      reloaded.stop();

    }
  );

  it("persists target selection through backend read-back and remount", async () => {

    let backend = {
      state_epoch: "vd-targeting",
      state_revision: 1,
      settings_revision: 1,
      settings: { violence_district: __violence_district_defaults }
    } as app_state;
    const port: settings_port = {

      get_state: async () => backend,
      subscribe: async () => () => undefined,
      update_settings: async (patch) => {

        backend = {
          ...backend,
          state_revision: backend.state_revision + 1,
          settings_revision: backend.settings_revision + 1,
          settings: {
            ...backend.settings,
            violence_district: {
              ...backend.settings.violence_district,
              combat: { ...backend.settings.violence_district.combat, ...patch.violence_district?.combat }
            }
          }
        };
        return backend;

      }

    };
    const store = create_settings_store(port);
    await store.start();
    const view = render(<__ViolenceDistrict page="vd_combat" store={store} />);

    expect(screen.getByRole("switch", { name: "Violence District Target Indicator" })).toBeEnabled();
    await act(async () => {

      fireEvent.click(screen.getByRole("switch", { name: "Violence District Target Indicator" }));

    });
    fireEvent.click(screen.getByRole("button", { name: "Violence District Target Mode" }));
    await act(async () => {

      fireEvent.click(screen.getByRole("option", { name: "Closest to Crosshair" }));

    });
    await act(async () => {

      fireEvent.change(screen.getByRole("slider", { name: "Violence District Max Distance" }), {
        target: { value: "200" }
      });

    });
    await act(async () => {

      fireEvent.change(screen.getByRole("slider", { name: "Violence District Target FOV" }), {
        target: { value: "90" }
      });

    });
    await act(async () => {

      fireEvent.click(screen.getByRole("switch", { name: "Violence District Ignore Downed" }));

    });
    view.unmount();
    render(<__ViolenceDistrict page="vd_combat" store={store} />);

    expect(screen.getByRole("switch", { name: "Violence District Target Indicator" })).toBeChecked();
    expect(screen.getByRole("button", { name: "Violence District Target Mode" })).toHaveTextContent(
      "Closest to Crosshair"
    );
    expect(screen.getByRole("slider", { name: "Violence District Max Distance" })).toHaveValue("200");
    expect(screen.getByRole("slider", { name: "Violence District Target FOV" })).toHaveValue("90");
    expect(screen.getByRole("switch", { name: "Violence District Ignore Downed" })).not.toBeChecked();
    expect(store.get_snapshot().save_state).toBe("saved");
    expect(backend.settings.violence_district.combat).toMatchObject({
      target_indicator: true,
      target_mode: "closest_to_crosshair",
      target_max_distance: 200,
      target_fov: 90,
      ignore_downed: false
    });
    store.stop();

  });

  it("persists distance culling and fade through backend read-back and reload", async () => {

    let backend = {
      state_epoch: "vd-visibility",
      state_revision: 1,
      settings_revision: 1,
      settings: {
        violence_district: {
          ...__violence_district_defaults,
          visuals: { ...__violence_district_defaults.visuals, distance_culling: 700, fade_by_distance: true }
        }
      }
    } as app_state;
    const port: settings_port = {

      get_state: async () => backend,
      subscribe: async () => () => undefined,
      update_settings: async (patch) => {

        backend = {
          ...backend,
          state_revision: backend.state_revision + 1,
          settings_revision: backend.settings_revision + 1,
          settings: {
            ...backend.settings,
            violence_district: {
              ...backend.settings.violence_district,
              visuals: { ...backend.settings.violence_district.visuals, ...patch.violence_district?.visuals }
            }
          }
        };
        return backend;

      }

    };
    const store = create_settings_store(port);
    await store.start();
    const view    = render(<__ViolenceDistrict page="vd_misc" store={store} />);
    const culling = screen.getByRole("slider", { name: "Violence District Distance Culling" });

    expect(culling).toBeEnabled();
    expect(culling).toHaveValue("700");
    await act(async () => {

      fireEvent.change(culling, { target: { value: "800" } });

    });
    expect(backend.settings.violence_district.visuals.distance_culling).toBe(800);

    view.rerender(<__ViolenceDistrict page="vd_visuals" store={store} />);
    const fade = screen.getByRole("switch", { name: "Violence District Fade by Distance" });
    expect(fade).toBeEnabled();
    expect(fade).toBeChecked();
    await act(async () => {

      fireEvent.click(fade);

    });
    expect(backend.settings.violence_district.visuals.fade_by_distance).toBe(false);
    await act(async () => {

      fireEvent.click(screen.getByRole("switch", { name: "Violence District Occluded Fill" }));
      fireEvent.click(screen.getByRole("switch", { name: "Violence District Fade During Interactions" }));

    });
    expect(backend.settings.violence_district.visuals.character_wallcheck).toBe(true);
    expect(backend.settings.violence_district.visuals.fade_during_interactions).toBe(false);

    expect(store.get_snapshot().save_state).toBe("saved");
    view.unmount();
    store.stop();

    const reloaded_store = create_settings_store(port);
    await reloaded_store.start();
    const reloaded = render(<__ViolenceDistrict page="vd_misc" store={reloaded_store} />);
    expect(screen.getByRole("slider", { name: "Violence District Distance Culling" })).toHaveValue("800");
    reloaded.rerender(<__ViolenceDistrict page="vd_visuals" store={reloaded_store} />);
    expect(screen.getByRole("switch", { name: "Violence District Fade by Distance" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Violence District Occluded Fill" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "Violence District Fade During Interactions" })).not.toBeChecked();
    reloaded_store.stop();

  });

  it("sends flashlight save controls to native settings", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      state: {
        settings: {
          violence_district: {
            ...__violence_district_defaults,
            combat: {
              ...__violence_district_defaults.combat,
              flashlight_assist: true,
              flashlight_key: 0x46
            }
          }
        }
      }

    };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_combat" store={store} />);
    const enabled = screen.getByRole("switch", { name: "Violence District Flashlight Save" });
    expect(enabled).toBeChecked();
    expect(screen.queryByText(/Only an observed carrier release is reported as a save/)).toBeNull();
    expect(screen.getByRole("button", { name: "Violence District Flashlight Activation: F" })).toHaveTextContent("F");

    fireEvent.click(enabled);
    expect(update).toHaveBeenLastCalledWith({ violence_district: { combat: { flashlight_assist: false } } });

  });

  it("keeps readiness separate from equipped-item display", () => {

    const update   = vi.fn().mockResolvedValue(undefined);
    const district = structuredClone(__violence_district_defaults);
    district.visuals.equipped_item = true;
    const snapshot = { state: { settings: { violence_district: district } } };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    render(<__ViolenceDistrict page="vd_visuals" store={store} />);
    expect(screen.getByRole("switch", { name: "Violence District Equipped Item" })).toBeChecked();
    const readiness = screen.getByRole("switch", { name: "Violence District Item Readiness" });
    expect(readiness).not.toBeChecked();
    fireEvent.click(readiness);
    expect(update).toHaveBeenCalledWith({ violence_district: { visuals: { item_readiness: true } } });
    expect(update).toHaveBeenCalledTimes(1);

  });

  it("sends killer attack controls to native settings", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      state: {
        settings: {
          violence_district: {
            ...__violence_district_defaults,
            combat: {
              ...__violence_district_defaults.combat,
              auto_attack: true,
              attack_range: 9,
              attack_range_indicator: true,
              attack_interval_ms: 2400
            }
          }
        }
      }

    };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    render(<__ViolenceDistrict page="vd_combat" store={store} />);
    const attack = screen.getByRole("switch", { name: "Violence District Auto Attack" });
    expect(attack).toBeEnabled();
    expect(attack).toBeChecked();
    expect(screen.getByRole("slider", { name: "Violence District Attack Range" })).toHaveValue("9");
    expect(screen.queryByRole("slider", { name: "Violence District Click Interval" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Violence District Attack Range Indicator" })).toBeNull();
    fireEvent.click(attack);
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Attack Range" }), {
      target: { value: "11" }
    });
    expect(update.mock.calls).toEqual([
      [{ violence_district: { combat: { auto_attack: false } } }],
      [{ violence_district: { combat: { attack_range: 11 } } }]
    ]);

  });

  it("persists active auto parry controls", () => {

    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 4,
      save_state: "idle",
      state: {
        settings: {
          violence_district: {
            alerts: {},
            combat: {
              auto_parry: true,
              parry_cooldown_ms: 700,
              parry_distance: 16,
              parry_key: 0x46,
              parry_mode: "aggressive",
              prediction: true,
              prediction_strength: 80,
              reaction_delay_ms: 25,
              require_facing: true
            },
            player: {},
            visuals: {},
            world: {}
          }
        }
      }

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_combat" store={store} />);

    const auto_parry = screen.getByRole("switch", { name: "Violence District Auto Parry" });
    const distance   = screen.getByRole("slider", { name: "Violence District Parry Distance" });
    expect(auto_parry).toBeChecked();
    expect(auto_parry).toBeEnabled();
    expect(
      screen.queryByText("Keybind toggles Auto Parry. Uses right-click with an equipped Parrying Dagger.")
    ).toBeNull();
    expect(screen.getByRole("button", { name: "Violence District Auto Parry Toggle: F" })).toBeEnabled();
    expect(distance).toHaveValue("16");
    expect(screen.queryByRole("slider", { name: "Violence District Reaction Delay" })).toBeNull();
    expect(screen.getByRole("button", { name: "Violence District Parry Mode" })).toHaveTextContent("Aggressive");

    fireEvent.click(auto_parry);
    fireEvent.change(distance, { target: { value: "20" } });

    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { combat: { auto_parry: false } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { combat: { parry_distance: 20 } } });

    fireEvent.click(screen.getByRole("button", { name: "Violence District Auto Parry Toggle: F" }));
    fireEvent.keyDown(window, { key: "G", keyCode: 71 });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { combat: { parry_key: 71 } } });
    fireEvent.click(screen.getByRole("button", { name: "Clear Violence District Auto Parry Toggle" }));
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { combat: { parry_key: 0 } } });

  });

  it("keeps runtime receipts out of VD settings", () => {

    const snapshot = {

      state: {
        connection: "attached",
        profile_error: null,
        profile_note: "Actions: Holding the current action input",
        profile_status: "active",
        selected_game: "violence_district",
        settings: { violence_district: structuredClone(__violence_district_defaults) },
        target_identity_verified: true,
        target_version: "version-test"
      }

    };
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update: vi.fn()

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_settings" store={store} />);

    expect(screen.queryByText(/Actions: Holding the current action input/)).toBeNull();
    expect(screen.queryByText("Runtime")).toBeNull();

  });

  it("keeps automation switches inert until the target and profile are verified", () => {

    __bridge.mode = "native";
    let snapshot = {
      state: {
        connection: "searching" as app_state["connection"],
        profile_error: null,
        profile_status: "idle" as app_state["profile_status"],
        selected_game: null as app_state["selected_game"],
        settings: { violence_district: structuredClone(__violence_district_defaults) },
        target_identity_verified: false
      }
    };
    const update = vi.fn();
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update

    } as unknown as settings_store;
    const view           = render(<__ViolenceDistrict page="vd_world" store={store} />);
    const auto_generator = screen.getByRole("switch", { name: "Violence District Auto Generator" });

    expect(auto_generator).toBeDisabled();
    expect(screen.getByRole("slider", { name: "Violence District Generator Range" })).toBeEnabled();
    expect(screen.queryByText(/Select Violence District to run these actions/)).toBeNull();
    fireEvent.click(auto_generator);
    expect(update).not.toHaveBeenCalled();

    snapshot = {
      state: {
        ...snapshot.state,
        connection: "attached",
        profile_status: "active",
        selected_game: "violence_district",
        target_identity_verified: true
      }
    };
    view.rerender(<__ViolenceDistrict page="vd_world" store={store} />);
    expect(screen.getByRole("switch", { name: "Violence District Auto Generator" })).toBeEnabled();

  });

});
