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

    expect(await screen.findByRole("button", { name: "LivePart" })).not.toBeNull();
    expect(screen.getByText("Position")).not.toBeNull();
    expect(screen.getByText("1, 2, 3")).not.toBeNull();
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_explorer_state", {

      request: expect.objectContaining({ query: "" }),

    }));

    fireEvent.change(screen.getByRole("textbox", { name: "Search explorer" }), { target: { value: "part" } });
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_explorer_state", {

      request: expect.objectContaining({ query: "part" }),

    }));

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
