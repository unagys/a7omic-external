import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useEffect, useState } from "react";
import {
  __violence_district_defaults,
  create_settings_store,
  type app_state,
  type settings_port
} from "../../../../../src/lib/settings/__store";
import { __violence_district as __ViolenceDistrict } from "../../../../../src/landing/games/violence_district/__profile";
import {
  __vd_preview_hud as __VdPreviewHud,
  __vd_preview_identity as __VdPreviewIdentity
} from "../../../../../src/landing/previews/__vd_preview_hud";

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "template",
  invoke_backend: vi.fn()
}));
const __preview_lifecycle = vi.hoisted(() => ({ mounts: 0, disposals: 0 }));
vi.mock("../../../../../src/landing/previews/__esp_preview", () => ({
  __esp_preview: function __preview() {

    useEffect(() => {

      __preview_lifecycle.mounts += 1;
      return () => {

        __preview_lifecycle.disposals += 1;

      };

    }, []);
    return <div aria-label="Local 3D avatar preview" />;

  }
}));

afterEach(cleanup);

function __preview_page({ active = true }: { active?: boolean }) {

  const [open, set_open] = useState(false);
  return (

    <>
      <__ViolenceDistrict
        on_preview_change = {set_open}
        page              = "vd_visuals"
        preview_active    = {active}
        preview_host_id   = "vd-test-preview"
        preview_open      = {open}
      />
      {open && active ? <aside aria-label="Preview panel" id="vd-test-preview" /> : null}
    </>

  );

}

const __PreviewPage = __preview_page;

describe("VD ESP presets", () => {

  it("mounts the side preview only after opening and disposes it on close or hide", async () => {

    __preview_lifecycle.mounts = 0;
    __preview_lifecycle.disposals = 0;
    const view = render(<__PreviewPage />);
    expect(__preview_lifecycle.mounts).toBe(0);
    expect(screen.queryByRole("complementary", { name: "Preview panel" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open Preview" }));
    const preview = await screen.findByLabelText("Local 3D avatar preview");
    expect(screen.getByRole("complementary", { name: "Preview panel" })).toContainElement(preview);
    expect(__preview_lifecycle.mounts).toBe(1);
    fireEvent.click(screen.getByRole("button", { name: "Close Preview" }));
    expect(__preview_lifecycle.disposals).toBe(1);
    expect(screen.queryByRole("complementary", { name: "Preview panel" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open Preview" }));
    await screen.findByLabelText("Local 3D avatar preview");
    view.rerender(<__PreviewPage active={false} />);
    expect(__preview_lifecycle.mounts).toBe(2);
    expect(__preview_lifecycle.disposals).toBe(2);
    expect(screen.queryByLabelText("Local 3D avatar preview")).toBeNull();

  });

  it("persists each preset and reads it back after reopening the page", async () => {

    let backend              = {
      state_epoch: "vd-presets",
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
    for (const name of ["Minimal", "Contextual", "Focus", "Detailed"] as const) {
      const store = create_settings_store(port);
      await store.start();
      const view = render(<__ViolenceDistrict page="vd_visuals" store={store} />);
      await act(async () => {

        fireEvent.click(screen.getByRole("button", { name: "Violence District ESP Presets" }));

      });
      await act(async () => {

        fireEvent.click(screen.getByRole("option", { name }));

      });
      view.unmount();
      store.stop();
      const reloaded = create_settings_store(port);
      await reloaded.start();
      const reopened = render(<__ViolenceDistrict page="vd_visuals" store={reloaded} />);
      expect(screen.getByRole("button", { name: "Violence District ESP Presets" })).toHaveTextContent(name);
      expect(patches.at(-1)).toEqual({ violence_district: { visuals: { esp_preset: name.toLowerCase() } } });
      for (const label of [
        "Show Avatar",
        "Name",
        "Skeleton",
        "Tracer",
        "Role",
        "Show Killer Avatar",
        "Facing Direction"
      ]) {
        expect(screen.getByRole("switch", { name: `Violence District ${label}` })).toBeEnabled();
      }
      expect(screen.getByRole("button", { name: "Violence District Box Mode" })).toBeEnabled();
      for (const label of ["Box Thickness", "Skeleton Thickness", "Tracer Thickness"]) {
        expect(screen.getByRole("slider", { name: `Violence District ${label}` })).toBeEnabled();
      }
      const skeleton = backend.settings.violence_district.visuals.skeleton;
      await act(async () => {

        fireEvent.click(screen.getByRole("switch", { name: "Violence District Skeleton" }));

      });
      expect(patches.at(-1)).toEqual({ violence_district: { visuals: { skeleton: !skeleton } } });
      expect(backend.settings.violence_district.visuals.esp_preset).toBe(name.toLowerCase());
      reopened.unmount();
      reloaded.stop();
    }

  });

  it("shows far ordinary targets as icons and keeps downed targets readable", () => {

    const settings = {

      ...__violence_district_defaults.visuals,
      esp: true,
      survivor_esp: true,
      downed_indicator: true,
      esp_preset: "contextual" as const

    };
    const props = {

      box: { left: 100, right: 200, top: 100 },
      focused: false,
      id: "survivor",
      label: "Survivor",
      meters: 60,
      settings

    };
    const view = render(<__VdPreviewHud {...props} health="Healthy" />);
    expect(screen.queryByText(/Survivor/)).toBeNull();
    view.rerender(<__VdPreviewHud {...props} health="Downed" />);
    expect(screen.getByText(/Downed/)).toBeVisible();
    view.rerender(<__VdPreviewHud {...props} health="Downed" settings={{ ...settings, survivor_esp: false }} />);
    expect(screen.queryByLabelText("Preset ESP preview")).toBeNull();

  });

  it("keeps injured health in the lower half and honors independent identity switches", () => {

    const settings = {

      ...__violence_district_defaults.visuals,
      survivor_avatar: false,
      survivor_display_name: false,
      health_bar: true,
      downed_indicator: true

    };
    const props = {

      box: { left: 100, right: 200, top: 100, bottom: 300, height: 200 },
      id: "survivor" as const,
      meters: 18,
      settings

    };
    const view = render(<__VdPreviewIdentity {...props} health="Injured" />);
    const fill = view.container.querySelectorAll('line[stroke="#F2C45E"]');
    expect(fill).toHaveLength(14);
    expect(
      [...fill].every((line) => Number(line.getAttribute("y1")) >= 200 && Number(line.getAttribute("y2")) >= 200)
    ).toBe(true);
    expect(screen.queryByText("Survivor")).toBeNull();
    view.rerender(<__VdPreviewIdentity {...props} health="Downed" />);
    expect(screen.getByText("Downed")).toBeVisible();
    expect(view.container.querySelectorAll('line[stroke="#F2C45E"]')).toHaveLength(0);

  });

});
