import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __Explorer } from "./__explorer";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),

}));

vi.mock("../lib/__bridge", () => ({

  has_backend: () => true,
  invoke_backend: __bridge.invoke_backend,

}));

const __state = {

  errors: [],
  generation: 7,
  nodes: [

    {

      child_count: 1,
      children: [

        {

          child_count: 0,
          children: [],
          class_name: "Part",
          id: "0000000000002000",
          name: "LivePart",
          path: "game.Workspace.LivePart",

        },

      ],
      class_name: "Workspace",
      id: "0000000000001000",
      name: "Workspace",
      path: "game.Workspace",

    },

  ],
  properties: [

    { category: "Data", name: "Name", readable: true, value: "LivePart", value_type: "string" },
    { category: "Transform", name: "Position", readable: true, value: "1, 2, 3", value_type: "Vector3" },

  ],
  selected_id: "0000000000002000",
  truncated: false,

};

describe("v2 explorer", () => {

  beforeEach(() => {

    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockResolvedValue(__state);

  });

  it("renders the live hierarchy and class properties from the backend", async () => {

    render(<__Explorer on_close={() => undefined} />);

    const __part = await screen.findByRole("button", { name: "LivePart" });

    expect(__part.querySelector('[style*="central-icons-fill/3d-box-top.svg"]')).not.toBeNull();
    expect(__part.querySelector('[style*="chevron-"]')).toBeNull();
    const __actions = screen.getByRole("button", { name: "Explorer actions" });

    expect(__actions.className).not.toContain("rounded-full");
    expect(__actions.querySelector('[style*="central-icons-reversed/dot-grid-1x3-vertical-tight.svg"]')).not.toBeNull();
    expect(screen.getByRole("textbox", { name: "Search explorer" }).parentElement?.querySelector('[style*="central-icons-reversed/magnifying-glass.svg"]')).not.toBeNull();
    expect(screen.getByText("Position")).not.toBeNull();
    expect(screen.getByText("1, 2, 3")).not.toBeNull();
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_explorer_state", {

      request: expect.objectContaining({ query: "" }),

    }));

    fireEvent.change(screen.getByRole("textbox", { name: "Search explorer" }), { target: { value: "part" } });
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_explorer_state", {

      request: expect.objectContaining({ query: "part" }),

    }));

    fireEvent.contextMenu(__part, { clientX: 280, clientY: 220 });
    const __menu = screen.getByRole("menu", { name: "LivePart context menu" });

    expect(__menu).toHaveClass("bg-[rgba(36,36,36,0.94)]", "backdrop-blur-xl");
    expect(screen.getByRole("menuitem", { name: "Copy" }).querySelector('[style*="central-icons-reversed/clipboard-2.svg"]')).not.toBeNull();
    expect(screen.getByRole("menuitem", { name: "Copy Path" })).not.toBeNull();
    expect(screen.getByRole("menuitem", { name: "Copy Class Name" })).not.toBeNull();
    fireEvent.pointerDown(document.body);
    await waitFor(() => expect(screen.queryByRole("menu", { name: "LivePart context menu" })).toBeNull());

  });

  it("refreshes the open explorer automatically", async () => {

    __bridge.invoke_backend.mockResolvedValue({

      ...__state,
      nodes: [{ ...__state.nodes[0], child_count: 0, children: [] }],
      selected_id: "workspace",

    });
    render(<__Explorer on_close={() => undefined} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(__bridge.invoke_backend.mock.calls.length).toBeGreaterThanOrEqual(2), { timeout: 1_500 });

  });

});
