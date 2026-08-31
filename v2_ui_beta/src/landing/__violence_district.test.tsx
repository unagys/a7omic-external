import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { settings_store } from "../lib/__settings_state";
import { __ViolenceDistrict, type violence_district_page } from "./__violence_district";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),
  mode: "template" as "app" | "native" | "template",

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke_backend,

}));

type page_contract = {

  actionable: number;
  disabled: number;
  labels: readonly string[];
  notes: readonly (readonly [string, number])[];

};

const __page_contract: Record<violence_district_page, page_contract> = {

  vd_combat: {

    actionable: 0,
    disabled: 21,
    labels: [

      "Auto Parry", "Parry Mode", "Parry Distance", "Reaction Delay", "Require Facing", "Prediction", "Prediction Strength", "Parry Cooldown", "Parry Key",
      "Targeting", "Target Mode", "Max Distance", "Target FOV", "Ignore Downed", "Target Indicator",
      "Killer", "Auto Attack", "Attack Range", "Attack Range Indicator", "Lunge Assist", "Lunge Distance", "Auto Carry", "Auto Hook",

    ],
    notes: [

      ["Unavailable: parry binding, attack threat, and gameplay receipt are not calibrated", 9],
      ["Unavailable: target selection and runtime receipt are not calibrated", 5],
      ["Unavailable: killer action bindings and gameplay receipts are not calibrated", 7],

    ],

  },
  vd_misc: {

    actionable: 5,
    disabled: 5,
    labels: [

      "Visual", "Full Bright", "No Fog", "No Blur",
      "Alerts", "Killer Nearby", "Generator Completed", "Exit Gates Powered", "Survivor Downed",
      "Performance", "ESP Update Rate", "Entity Update Rate", "Distance Culling",

    ],
    notes: [

      ["Unavailable: alert event sources and notification receipts are not connected", 2],
      ["Latest backend notification receipt: app state unavailable", 2],
      ["Unavailable: VD ESP and entity performance controls are not connected to runtime", 3],

    ],

  },
  vd_player: {

    actionable: 10,
    disabled: 3,
    labels: [

      "Movement", "Walk Speed", "Speed", "Jump Mode", "Jump Power", "Jump Height",
      "Movement Assist", "No Slow", "No Stun", "No Fall Damage", "Auto Sprint",
      "Hooked", "Auto Wiggle", "Camera", "FOV", "No Camera Shake", "Third Person",

    ],
    notes: [

      ["Runtime state unavailable", 1],
      ["Disabled", 8],
      ["Unavailable: exact Carried binding is not calibrated", 1],

    ],

  },
  vd_settings: {

    actionable: 5,
    disabled: 9,
    labels: [

      "Menu", "Menu Key", "UI Scale", "Menu Opacity", "Accent Color",
      "Config", "Save Config", "Load Config", "Delete Config", "Reset Config",
      "Application", "Auto Attach", "Auto Reattach", "Start Minimized", "Always On Top", "Unload",

    ],
    notes: [

      ["Unavailable: VD menu settings persistence and application receipts are not connected", 1],
      ["Unavailable: VD config persistence and config receipts are not connected", 5],
      ["Unavailable: VD application settings and lifecycle receipts are not connected", 3],

    ],

  },
  vd_visuals: {

    actionable: 36,
    disabled: 1,
    labels: [

      "Players", "ESP", "Survivor ESP", "Killer ESP", "Box", "Name", "Distance", "Health Bar", "Skeleton", "Tracer", "Role", "Downed Indicator", "Max Distance",
      "World", "Generators", "Pallets", "Windows", "Exit Gates", "Hooks", "Hatch", "Generator Progress",
      "ESP Settings", "Box Thickness", "Skeleton Thickness", "Tracer Thickness", "Text Size", "Text Outline", "ESP Opacity", "Fade by Distance",

    ],
    notes: [

      ["Unavailable: this ESP setting is not supported by the VD renderer", 1],

    ],

  },
  vd_world: {

    actionable: 0,
    disabled: 18,
    labels: [

      "Generator", "Auto Generator", "Auto Skill Check", "Skill Check Delay", "Perfect Skill Check", "Generator Range",
      "Healing", "Auto Self Heal", "Auto Heal Teammates", "Heal Range", "Auto Heal Skill Check",
      "Rescue", "Auto Unhook", "Auto Self Unhook", "Unhook Range",
      "Pallets", "Auto Pallet", "Pallet Range", "Windows", "Auto Vault", "Vault Range", "Exit", "Auto Open Exit Gate", "Exit Gate Range",

    ],
    notes: [

      ["Unavailable: GeneratorRepair binding and runtime receipt are not calibrated", 2],
      ["Unavailable: GeneratorRepair source and skill-check runtime receipt are not calibrated", 3],
      ["Unavailable: SelfHeal binding and runtime receipt are not calibrated", 1],
      ["Unavailable: PlayerHeal binding and target receipt are not calibrated", 2],
      ["Unavailable: SelfHeal/PlayerHeal source and skill-check runtime receipt are not calibrated", 1],
      ["Unavailable: FreePlayer binding and target receipt are not calibrated", 2],
      ["Unavailable: FreeYourself binding and runtime receipt are not integrated", 1],
      ["Unavailable: PalletDropPromptGui binding and pallet receipt are not calibrated", 2],
      ["Unavailable: VaultPromptGui binding and crossing receipt are not calibrated", 2],
      ["Unavailable: Exit binding and gate state receipt are not calibrated", 2],

    ],

  },

};

describe("Violence District V2 structure", () => {

  afterEach(() => {

    cleanup();
    __bridge.invoke_backend.mockReset();
    __bridge.mode = "template";

  });

  it.each(Object.entries(__page_contract) as [violence_district_page, page_contract][])("renders %s with its complete control contract", (page, contract) => {

    const update         = vi.fn().mockResolvedValue(undefined);
    const store          = {

      get_snapshot: () => null,
      subscribe: () => () => undefined,
      update,

    } as unknown as settings_store;
    const { container, rerender } = render(<__ViolenceDistrict page={page} store={store} />);
    const __surface      = container.querySelector(`[data-vd-page='${page.replace("vd_", "")}']`);
    const __text         = __surface?.textContent ?? "";
    const __controls     = Array.from(__surface?.querySelectorAll<HTMLButtonElement | HTMLInputElement>("button, input[type='range']") ?? []);
    const __disabled     = __controls.filter((control) => control.disabled);
    const __totals       = Object.values(__page_contract).reduce((current, entry) => ({

      actionable: current.actionable + entry.actionable,
      disabled: current.disabled + entry.disabled,

    }), { actionable: 0, disabled: 0 });

    expect(__surface).not.toBeNull();
    for (const __label of contract.labels) expect(__text).toContain(__label);
    for (const [__note, __count] of contract.notes) {

      expect(Array.from(__surface?.querySelectorAll("*") ?? []).filter((element) => element.textContent === __note)).toHaveLength(__count);

    }
    expect(__controls).toHaveLength(contract.disabled + contract.actionable);
    expect(__disabled).toHaveLength(contract.disabled);
    expect(__controls.length - __disabled.length).toBe(contract.actionable);
    expect(__totals).toEqual({ actionable: 56, disabled: 57 });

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
      expect(screen.getByRole("slider", { name: "Violence District Lunge Distance" })).toHaveValue("18");
      expect(screen.getByRole("button", { name: "Violence District Parry Key: F" })).toBeDisabled();

    }

    if (page === "vd_visuals") {

      expect(screen.getByRole("button", { name: "Violence District Box Mode" })).toHaveTextContent("Full");
      expect(screen.getByRole("slider", { name: "Violence District Max Distance" })).toHaveValue("1000");
      expect(screen.getByRole("slider", { name: "Violence District Box Thickness" })).toHaveValue("1.5");
      expect(screen.getByRole("slider", { name: "Violence District Text Size" })).toHaveValue("14");
      expect(screen.getByRole("slider", { name: "Violence District ESP Opacity" })).toHaveValue("100");

    }

    if (page === "vd_misc") {

      expect(screen.getByRole("slider", { name: "Violence District ESP Update Rate" })).toHaveValue("120");
      expect(screen.getByRole("slider", { name: "Violence District Entity Update Rate" })).toHaveValue("60");
      expect(screen.getByRole("slider", { name: "Violence District Distance Culling" })).toHaveValue("1500");

    }

    if (page === "vd_settings") {

      const __settings_snapshot = {

        state: {

          settings: {

            application: {

              launch: { auto_attach: false },
              preferences: {

                behavior: { auto_reconnect: true },
                interface: { accent_color: "#35D7B3", scale: 1.25 },
                keybinds: { menu_keybind: 75 },

              },
            },
            violence_district: {},

          },
        },

      } as const;
      const __settings_store    = {

        get_snapshot: () => __settings_snapshot,
        subscribe: () => () => undefined,
        update,

      } as unknown as settings_store;

      rerender(<__ViolenceDistrict page={page} store={__settings_store} />);

      const menu_key = screen.getByRole("button", { name: "Violence District Menu Key: K" });
      expect(menu_key).toBeEnabled();
      const ui_scale = screen.getByRole("slider", { name: "Violence District UI Scale" });
      expect(ui_scale).toHaveValue("125");
      expect(ui_scale).toBeEnabled();
      expect(screen.getByRole("slider", { name: "Violence District Menu Opacity" })).toHaveValue("96");
      const accent_color = screen.getByRole("button", { name: "Violence District Accent Color: #35D7B3" });
      expect(accent_color).toBeEnabled();
      expect(screen.getByRole("button", { name: "Violence District Config" })).toHaveTextContent("Default");
      const auto_attach = screen.getByRole("switch", { name: "Violence District Auto Attach" });
      expect(auto_attach).not.toBeChecked();
      expect(auto_attach).toBeEnabled();
      const auto_reattach = screen.getByRole("switch", { name: "Violence District Auto Reattach" });
      expect(auto_reattach).toBeChecked();
      expect(auto_reattach).toBeEnabled();
      const unload_template = screen.getByRole("button", { name: "Unload" });
      expect(unload_template).toBeDisabled();
      fireEvent.click(unload_template);
      expect(__bridge.invoke_backend).not.toHaveBeenCalled();

      fireEvent.click(menu_key);
      fireEvent.keyDown(window, { key: "M", keyCode: 77 });
      fireEvent.change(ui_scale, { target: { value: "130" } });
      fireEvent.click(accent_color);
      fireEvent.click(screen.getByRole("button", { name: "Use color #E66B61" }));
      fireEvent.click(auto_attach);
      fireEvent.click(auto_reattach);

      expect(update).toHaveBeenNthCalledWith(1, { application: { preferences: { keybinds: { menu_keybind: 77 } } } });
      expect(update).toHaveBeenNthCalledWith(2, { application: { preferences: { interface: { scale: 1.3 } } } });
      expect(update).toHaveBeenNthCalledWith(3, { application: { preferences: { interface: { accent_color: "#E66B61" } } } });
      expect(update).toHaveBeenNthCalledWith(4, { application: { launch: { auto_attach: true } } });
      expect(update).toHaveBeenNthCalledWith(5, { application: { preferences: { behavior: { auto_reconnect: false } } } });
      expect(update).toHaveBeenCalledTimes(5);

      __bridge.mode = "app";
      rerender(<__ViolenceDistrict page={page} store={__settings_store} />);
      const unload_app = screen.getByRole("button", { name: "Unload" });
      expect(unload_app).toBeDisabled();

      __bridge.mode = "native";
      rerender(<__ViolenceDistrict page={page} store={__settings_store} />);
      const unload_native = screen.getByRole("button", { name: "Unload" });
      expect(unload_native).toBeDisabled();
      fireEvent.click(unload_native);
      expect(__bridge.invoke_backend).not.toHaveBeenCalled();

    }

  });

  it("wires supported Player ESP controls to the shared settings read-back", () => {

    const update          = vi.fn().mockResolvedValue(undefined);
    const snapshot        = {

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
              world_distance: true,

            },

          },

        },

      },

    };
    const store           = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update,

    } as unknown as settings_store;
    const __inline_colors = [

      ["Survivor Color", "Survivor ESP"],
      ["Killer Color", "Killer ESP"],
      ["Downed Survivor Color", "Downed Indicator"],
      ["Generator Color", "Generators"],
      ["Pallet Color", "Pallets"],
      ["Window Color", "Windows"],
      ["Exit Gate Color", "Exit Gates"],
      ["Hook Color", "Hooks"],
      ["Hatch Color", "Hatch"],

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

    for (const label of ["ESP", "Survivor ESP", "Killer ESP", "Box", "Name", "Health Bar", "Skeleton", "Tracer", "Role", "Downed Indicator", "Generators", "Pallets", "Windows", "Exit Gates", "Hooks", "Hatch", "Generator Progress", "Text Outline"]) {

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
    fireEvent.click(box_mode);
    fireEvent.click(screen.getByRole("option", { name: "Full" }));
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Max Distance" }), { target: { value: "2400" } });
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Health Bar" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Skeleton" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Tracer" }));
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Skeleton Thickness" }), { target: { value: "3" } });
    fireEvent.change(screen.getByRole("slider", { name: "Violence District Tracer Thickness" }), { target: { value: "3.5" } });
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Text Outline" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District Downed Indicator" }));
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
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { visuals: { box_mode: "full" } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { visuals: { player_max_distance: 2400 } } });
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { visuals: { health_bar: false } } });
    expect(update).toHaveBeenNthCalledWith(5, { violence_district: { visuals: { skeleton: false } } });
    expect(update).toHaveBeenNthCalledWith(6, { violence_district: { visuals: { tracer: false } } });
    expect(update).toHaveBeenNthCalledWith(7, { violence_district: { visuals: { skeleton_thickness: 3 } } });
    expect(update).toHaveBeenNthCalledWith(8, { violence_district: { visuals: { tracer_thickness: 3.5 } } });
    expect(update).toHaveBeenNthCalledWith(9, { violence_district: { visuals: { text_outline: false } } });
    expect(update).toHaveBeenNthCalledWith(10, { violence_district: { visuals: { downed_indicator: false } } });
    expect(update).toHaveBeenNthCalledWith(11, { violence_district: { visuals: { generators: false } } });
    expect(update).toHaveBeenNthCalledWith(12, { violence_district: { visuals: { pallets: false } } });
    expect(update).toHaveBeenNthCalledWith(13, { violence_district: { visuals: { windows: false } } });
    expect(update).toHaveBeenNthCalledWith(14, { violence_district: { visuals: { exit_gates: false } } });
    expect(update).toHaveBeenNthCalledWith(15, { violence_district: { visuals: { hooks: false } } });
    expect(update).toHaveBeenNthCalledWith(16, { violence_district: { visuals: { hatch: false } } });
    expect(update).toHaveBeenNthCalledWith(17, { violence_district: { visuals: { world_distance: false } } });
    expect(update).toHaveBeenNthCalledWith(18, { violence_district: { visuals: { generator_progress: false } } });
    expect(update).toHaveBeenNthCalledWith(19, { violence_district: { visuals: { generator_color: "#35D7B3" } } });
    expect(update).toHaveBeenCalledTimes(19);

  });

  it("writes each misc visual toggle through the shared settings store", () => {

    const update   = vi.fn().mockResolvedValue(undefined);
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
              survivor_downed: true,

            },
            visuals: {

              full_bright: false,
              no_blur: false,
              no_fog: false,

            },

          },

        },
        notification_receipt: {

          focused: false,
          notification_id: 41,
          observed_at_ms: 1_010,
          reason: null,
          source_key: "0000000000001000:7",
          source_sequence: 2,
          status: "presented",
          visible: true,

        },

      },

    } as const;
    const store    = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update,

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
    expect(screen.getAllByText("Latest backend notification receipt: presented · id 41 · source 0000000000001000:7 · sequence 2 · observed 1010 ms · visible true · focused false")).toHaveLength(2);
    fireEvent.click(__generator_completed);
    fireEvent.click(__survivor_downed);

    for (const __label of ["Killer Nearby", "Exit Gates Powered"]) {

      const __toggle = screen.getByRole("switch", { name: `Violence District ${__label}` });

      expect(__toggle).not.toBeChecked();
      expect(__toggle).toBeDisabled();
      fireEvent.click(__toggle);

    }

    for (const __label of ["ESP Update Rate", "Entity Update Rate", "Distance Culling"]) {

      const __slider = screen.getByRole("slider", { name: `Violence District ${__label}` });

      expect(__slider).toBeDisabled();
      fireEvent.change(__slider, { target: { value: (__slider as HTMLInputElement).value } });

    }

    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { visuals: { full_bright: true } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { visuals: { no_fog: true } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { visuals: { no_blur: true } } });
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { alerts: { generator_completed: false } } });
    expect(update).toHaveBeenNthCalledWith(5, { violence_district: { alerts: { survivor_downed: false } } });
    expect(update).toHaveBeenCalledTimes(5);

  });

  it("updates only supported VD player modifiers", () => {

    const update   = vi.fn().mockResolvedValue(undefined);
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

              auto_sprint: false,
              auto_wiggle: true,
              fov: 82,
              jump_height: 64,
              jump_mode: "power",
              jump_power: 72,
              no_camera_shake: false,
              no_fall_damage: true,
              no_slow: true,
              no_stun: true,
              speed: 48,
              third_person: true,
              walk_speed: true,

            },
            visuals: {

              full_bright: false,
              no_blur: false,
              no_fog: false,

            },

          },

        },
        player_mods_state: {

          jump_applied: true,
          fall_guard_ready: true,
          last_error: null,
          requested_jump: "power",
          stun_applied: true,
          walkspeed_applied: true,

        },

      },

    } as const;
    const store    = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update,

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
    const no_stun = screen.getByRole("switch", { name: "Violence District No Stun" });
    expect(no_stun).toBeChecked();
    expect(no_stun).toBeEnabled();

    const no_fall_damage = screen.getByRole("switch", { name: "Violence District No Fall Damage" });
    expect(no_fall_damage).toBeChecked();
    expect(no_fall_damage).toBeEnabled();
    const speed = screen.getByRole("slider", { name: "Violence District Speed" });
    expect(speed).toHaveValue("48");
    expect(speed).not.toBeDisabled();
    const jump_mode = screen.getByRole("button", { name: "Violence District Jump Mode" });
    expect(jump_mode).toHaveTextContent("Power");
    expect(jump_mode).toBeEnabled();
    expect(screen.getAllByText("Applied")).toHaveLength(3);
    expect(screen.getByText("Ready")).toBeTruthy();
    expect(screen.getByText("Disabled")).toBeTruthy();
    const jump_power = screen.getByRole("slider", { name: "Violence District Jump Power" });
    expect(jump_power).toHaveValue("72");
    expect(jump_power).toBeEnabled();
    const jump_height = screen.getByRole("slider", { name: "Violence District Jump Height" });
    expect(jump_height).toHaveValue("64");
    expect(jump_height).toBeDisabled();
    const fov = screen.getByRole("slider", { name: "Violence District FOV" });
    expect(fov).toHaveValue("82");
    expect(fov).not.toBeDisabled();
    const auto_wiggle = screen.getByRole("switch", { name: "Violence District Auto Wiggle" });
    expect(auto_wiggle).not.toBeChecked();
    expect(auto_wiggle).toBeDisabled();
    expect(screen.getByText("Unavailable: exact Carried binding is not calibrated")).toBeTruthy();
    const no_camera_shake = screen.getByRole("switch", { name: "Violence District No Camera Shake" });
    expect(no_camera_shake).not.toBeChecked();
    expect(no_camera_shake).toBeEnabled();
    const third_person = screen.getByRole("switch", { name: "Violence District Third Person" });
    expect(third_person).toBeChecked();
    expect(third_person).toBeEnabled();

    fireEvent.click(auto_wiggle);
    fireEvent.click(no_stun);
    fireEvent.click(no_fall_damage);
    fireEvent.click(no_slow);
    fireEvent.click(auto_sprint);
    fireEvent.click(walk_speed);
    fireEvent.change(speed, { target: { value: "56" } });
    fireEvent.change(jump_power, { target: { value: "80" } });
    fireEvent.click(jump_mode);
    fireEvent.click(screen.getByRole("option", { name: "Height" }));
    fireEvent.change(fov, { target: { value: "90" } });
    fireEvent.click(no_camera_shake);
    fireEvent.click(third_person);
    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { player: { no_stun: false } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { player: { no_fall_damage: false } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { player: { no_slow: false } } });
    expect(update).toHaveBeenNthCalledWith(4, { violence_district: { player: { auto_sprint: true } } });
    expect(update).toHaveBeenNthCalledWith(5, { violence_district: { player: { walk_speed: false } } });
    expect(update).toHaveBeenNthCalledWith(6, { violence_district: { player: { speed: 56 } } });
    expect(update).toHaveBeenNthCalledWith(7, { violence_district: { player: { jump_power: 80 } } });
    expect(update).toHaveBeenNthCalledWith(8, { violence_district: { player: { jump_mode: "height" } } });
    expect(update).toHaveBeenNthCalledWith(9, { violence_district: { player: { fov: 90 } } });
    expect(update).toHaveBeenNthCalledWith(10, { violence_district: { player: { no_camera_shake: true } } });
    expect(update).toHaveBeenNthCalledWith(11, { violence_district: { player: { third_person: false } } });
    expect(update).toHaveBeenCalledTimes(11);

  });

  it("keeps unavailable world controls read-only", () => {

    const update   = vi.fn().mockResolvedValue(undefined);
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
              vault_range: 8,

            },

          },

        },

      },

    } as const;
    const store    = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update,

    } as unknown as settings_store;

    render(<__ViolenceDistrict page="vd_world" store={store} />);

    const __unavailable_toggles = [

      "Auto Generator",
      "Auto Skill Check",
      "Perfect Skill Check",
      "Auto Self Heal",
      "Auto Heal Teammates",
      "Auto Heal Skill Check",
      "Auto Unhook",
      "Auto Pallet",
      "Auto Vault",
      "Auto Open Exit Gate",

    ];
    for (const __label of __unavailable_toggles) {

      const __toggle = screen.getByRole("switch", { name: `Violence District ${__label}` });

      expect(__toggle).not.toBeChecked();
      expect(__toggle).toBeDisabled();
      fireEvent.click(__toggle);

    }

    const __auto_self_unhook  = screen.getByRole("switch", { name: "Violence District Auto Self Unhook" });
    const __skill_check_delay = screen.getByRole("slider", { name: "Violence District Skill Check Delay" });
    const __generator_range   = screen.getByRole("slider", { name: "Violence District Generator Range" });
    const __heal_range        = screen.getByRole("slider", { name: "Violence District Heal Range" });
    const __unhook_range      = screen.getByRole("slider", { name: "Violence District Unhook Range" });
    const __pallet_range      = screen.getByRole("slider", { name: "Violence District Pallet Range" });
    const __vault_range       = screen.getByRole("slider", { name: "Violence District Vault Range" });
    const __exit_gate_range   = screen.getByRole("slider", { name: "Violence District Exit Gate Range" });

    expect(__auto_self_unhook).not.toBeChecked();
    expect(__auto_self_unhook).toBeDisabled();

    for (const __slider of [__skill_check_delay, __generator_range, __heal_range, __unhook_range, __pallet_range, __vault_range, __exit_gate_range]) {

      expect(__slider).toBeDisabled();

    }

    expect((__skill_check_delay as HTMLInputElement).value).toBe("40");
    expect((__generator_range as HTMLInputElement).value).toBe("12");
    expect((__heal_range as HTMLInputElement).value).toBe("10");
    expect((__unhook_range as HTMLInputElement).value).toBe("10");
    expect((__pallet_range as HTMLInputElement).value).toBe("10");
    expect((__vault_range as HTMLInputElement).value).toBe("8");
    expect((__exit_gate_range as HTMLInputElement).value).toBe("15");

    expect(screen.getAllByText("Unavailable: GeneratorRepair binding and runtime receipt are not calibrated")).toHaveLength(2);
    expect(screen.getAllByText("Unavailable: GeneratorRepair source and skill-check runtime receipt are not calibrated")).toHaveLength(3);
    expect(screen.getAllByText("Unavailable: SelfHeal binding and runtime receipt are not calibrated")).toHaveLength(1);
    expect(screen.getAllByText("Unavailable: PlayerHeal binding and target receipt are not calibrated")).toHaveLength(2);
    expect(screen.getAllByText("Unavailable: SelfHeal/PlayerHeal source and skill-check runtime receipt are not calibrated")).toHaveLength(1);
    expect(screen.getAllByText("Unavailable: FreePlayer binding and target receipt are not calibrated")).toHaveLength(2);
    expect(screen.getAllByText("Unavailable: FreeYourself binding and runtime receipt are not integrated")).toHaveLength(1);
    expect(screen.getAllByText("Unavailable: PalletDropPromptGui binding and pallet receipt are not calibrated")).toHaveLength(2);
    expect(screen.getAllByText("Unavailable: VaultPromptGui binding and crossing receipt are not calibrated")).toHaveLength(2);
    expect(screen.getAllByText("Unavailable: Exit binding and gate state receipt are not calibrated")).toHaveLength(2);

    fireEvent.click(__auto_self_unhook);
    fireEvent.change(__skill_check_delay, { target: { value: "75" } });
    fireEvent.change(__generator_range, { target: { value: "18" } });
    fireEvent.change(__heal_range, { target: { value: "14" } });
    fireEvent.change(__unhook_range, { target: { value: "16" } });
    fireEvent.change(__pallet_range, { target: { value: "11" } });
    fireEvent.change(__vault_range, { target: { value: "9" } });
    fireEvent.change(__exit_gate_range, { target: { value: "20" } });

    expect(update).not.toHaveBeenCalled();

  });

});
