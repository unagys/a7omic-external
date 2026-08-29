import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { settings_store } from "../lib/__settings_state";
import { __ViolenceDistrict, type violence_district_page } from "./__violence_district";

const __page_contract: Record<violence_district_page, readonly string[]> = {

  vd_combat: [

    "Auto Parry", "Parry Mode", "Parry Distance", "Reaction Delay", "Require Facing", "Prediction", "Prediction Strength", "Parry Cooldown", "Parry Key",
    "Targeting", "Target Mode", "Max Distance", "Target FOV", "Ignore Downed", "Target Indicator",
    "Killer", "Auto Attack", "Attack Range", "Attack Range Indicator", "Lunge Assist", "Lunge Distance", "Auto Carry", "Auto Hook",

  ],
  vd_misc: [

    "Visual", "Full Bright", "No Fog", "No Blur",
    "Alerts", "Killer Nearby", "Generator Completed", "Exit Gates Powered", "Survivor Downed",
    "Performance", "ESP Update Rate", "Entity Update Rate", "Distance Culling",

  ],
  vd_player: [

    "Movement", "Walk Speed", "Speed", "Jump Power", "Jump Height",
    "Movement Assist", "No Slow", "No Stun", "No Fall Damage", "Auto Sprint",
    "Hooked", "Auto Wiggle", "Camera", "FOV", "No Camera Shake", "Third Person",

  ],
  vd_settings: [

    "Menu", "Menu Key", "UI Scale", "Menu Opacity", "Accent Color",
    "Config", "Save Config", "Load Config", "Delete Config", "Reset Config",
    "Application", "Auto Attach", "Auto Reattach", "Start Minimized", "Always On Top", "Unload",

  ],
  vd_visuals: [

    "Players", "ESP", "Survivor ESP", "Killer ESP", "Box", "Name", "Distance", "Health Bar", "Skeleton", "Tracer", "Role", "Downed Indicator", "Max Distance",
    "World", "Generators", "Pallets", "Windows", "Exit Gates", "Hooks", "Hatch", "Generator Progress",
    "ESP Settings", "Box Thickness", "Skeleton Thickness", "Tracer Thickness", "Text Size", "Text Outline", "ESP Opacity", "Fade by Distance",

  ],
  vd_world: [

    "Generator", "Auto Generator", "Auto Skill Check", "Skill Check Delay", "Perfect Skill Check", "Generator Range",
    "Healing", "Auto Self Heal", "Auto Heal Teammates", "Heal Range", "Auto Heal Skill Check",
    "Rescue", "Auto Unhook", "Auto Self Unhook", "Unhook Range",
    "Pallets", "Auto Pallet", "Pallet Range", "Windows", "Auto Vault", "Vault Range", "Exit", "Auto Open Exit Gate", "Exit Gate Range",

  ],

};

describe("Violence District V2 structure", () => {

  afterEach(cleanup);

  it.each(Object.entries(__page_contract) as [violence_district_page, readonly string[]][])("renders %s with its complete control contract", (page, labels) => {

    const { container } = render(<__ViolenceDistrict page={page} />);
    const __surface      = container.querySelector(`[data-vd-page='${page.replace("vd_", "")}']`);
    const __text         = __surface?.textContent ?? "";

    expect(__surface).not.toBeNull();
    for (const __label of labels) expect(__text).toContain(__label);

  });

  it("keeps ESP colors inline before their switches without visible hex text", () => {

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

    render(<__ViolenceDistrict page="vd_visuals" />);

    expect(screen.queryByText("ESP Colors")).toBeNull();

    for (const [color, toggle] of __inline_colors) {

      const __picker = screen.getByRole("button", { name: new RegExp(`^Violence District ${color}: #`) });
      const __toggle = screen.getByRole("switch", { name: `Violence District ${toggle}` });

      expect(__picker.textContent).toBe("");
      expect(__picker.parentElement).toBe(__toggle.parentElement);
      expect(__picker.compareDocumentPosition(__toggle) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);

    }

    fireEvent.click(screen.getByRole("button", { name: /^Violence District Survivor Color: #/ }));
    expect(screen.getByRole("dialog", { name: "Violence District Survivor Color picker" })).toBeTruthy();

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

            visuals: {

              full_bright: false,
              no_blur: false,
              no_fog: false,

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

    render(<__ViolenceDistrict page="vd_misc" store={store} />);

    fireEvent.click(screen.getByRole("switch", { name: "Violence District Full Bright" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District No Fog" }));
    fireEvent.click(screen.getByRole("switch", { name: "Violence District No Blur" }));

    expect(update).toHaveBeenNthCalledWith(1, { violence_district: { visuals: { full_bright: true } } });
    expect(update).toHaveBeenNthCalledWith(2, { violence_district: { visuals: { no_fog: true } } });
    expect(update).toHaveBeenNthCalledWith(3, { violence_district: { visuals: { no_blur: true } } });

  });

});
