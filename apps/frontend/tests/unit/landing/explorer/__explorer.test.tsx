import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __explorer as __Explorer } from "../../../../src/landing/explorer/__explorer";

const __bridge = vi.hoisted(() => ({
  invoke_backend: vi.fn()
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  has_backend: () => true,
  invoke_backend: __bridge.invoke_backend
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
          path: "game.Workspace.LivePart"
        }
      ],
      class_name: "Workspace",
      id: "0000000000001000",
      name: "Workspace",
      path: "game.Workspace"
    }
  ],
  properties: [
    { category: "Data", name: "Name", readable: true, value: "LivePart", value_type: "string" },
    { category: "Transform", name: "Position", readable: true, value: "1, 2, 3", value_type: "Vector3" }
  ],
  selected_id: "0000000000002000",
  truncated: false

};

describe("v2 explorer", () => {

  beforeEach(() => {

    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockResolvedValue(__state);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: vi.fn().mockResolvedValue(undefined) }
    });

  });

  it("renders the live hierarchy and class properties from the backend", async () => {

    render(<__Explorer on_close={() => undefined} />);

    const __part = await screen.findByRole("button", { name: "LivePart" });

    expect(__part.querySelector('[style*="central-icons-fill/3d-box-top.svg"]')).not.toBeNull();
    expect(__part.querySelector('[style*="chevron-"]')).toBeNull();
    const __actions = screen.getByRole("button", { name: "Explorer actions" });

    expect(__actions.className).not.toContain("rounded-full");
    expect(__actions.querySelector('[style*="central-icons-reversed/dot-grid-1x3-vertical-tight.svg"]')).not.toBeNull();
    expect(
      screen
        .getByRole("textbox", { name: "Search explorer" })
        .parentElement?.querySelector('[style*="central-icons-reversed/magnifying-glass.svg"]')
    ).not.toBeNull();
    expect(screen.getByText("Position")).not.toBeNull();
    expect(screen.getByText("1, 2, 3")).not.toBeNull();
    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_explorer_state", {
        request: expect.objectContaining({ query: "" })
      })
    );

    fireEvent.change(screen.getByRole("textbox", { name: "Search explorer" }), { target: { value: "part" } });
    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_explorer_state", {
        request: expect.objectContaining({ query: "part" })
      })
    );

    fireEvent.contextMenu(__part, { clientX: 280, clientY: 220 });
    const __menu = screen.getByRole("menu", { name: "LivePart context menu" });

    expect(__menu).toHaveClass("bg-settings-primary", "backdrop-blur-xl");
    expect(
      screen.getByRole("menuitem", { name: "Copy" }).querySelector('[style*="central-icons-reversed/clipboard-2.svg"]')
    ).not.toBeNull();
    expect(screen.getByRole("menuitem", { name: "Copy Path" })).not.toBeNull();
    expect(screen.getByRole("menuitem", { name: "Copy Class Name" })).not.toBeNull();
    fireEvent.pointerDown(document.body);
    await waitFor(() => expect(screen.queryByRole("menu", { name: "LivePart context menu" })).toBeNull());

  });

  it.each(["Script", "LocalScript", "ModuleScript"])(
    "decompiles a %s on double click and opens the source panel",
    async (class_name) => {

      const script_state = {

        ...__state,
        nodes: [
          {
            child_count: 0,
            children: [],
            class_name,
            id: "0000000000002000",
            name: "Bootstrap",
            path: "game.ServerScriptService.Bootstrap"
          }
        ],
        properties: []

      };

      const source = "local ready = true\nreturn ready";

      __bridge.invoke_backend.mockImplementation((command: string) =>
        Promise.resolve(
          command === "get_v2_explorer_state"
            ? script_state
            : {
                bytecodeBytes: 96,
                decompiler: "A7OMIC Luau Decompiler",
                hash: "12345",
                source,
                sourceBytes: source.length
              }
        )
      );
      render(<__Explorer on_close={() => undefined} target_generation="generation-1" />);

      fireEvent.doubleClick(await screen.findByRole("button", { name: "Bootstrap" }));
      await waitFor(() =>
        expect(__bridge.invoke_backend).toHaveBeenCalledWith("decompile_external_luavm_script", {
          scriptAddress: "0x0000000000002000",
          targetGeneration: "generation-1"
        })
      );
      const panel = await screen.findByLabelText("Decompiled script Bootstrap");

      expect(within(panel).queryByText(class_name)).toBeNull();
      expect(within(panel).queryByText("A7OMIC Luau Decompiler")).toBeNull();
      expect(await screen.findByLabelText("Decompiled script source")).toHaveValue(source);
      const copy = within(panel).getByRole("button", { name: "Copy to clipboard" });
      const save = within(panel).getByRole("button", { name: "Save decompiled source" });

      expect(copy.parentElement).toHaveClass("absolute", "right-4", "bottom-4", "gap-2");
      expect(copy.parentElement).not.toHaveClass("rounded-[14px]", "border", "bg-[#1b1b1b]", "px-3", "py-2");
      expect(copy).toHaveClass("rounded-full");
      expect(copy.querySelector("svg")).not.toBeNull();
      expect(save.querySelector("svg")).not.toBeNull();
      expect(copy.compareDocumentPosition(save) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);

      fireEvent.click(copy);
      await waitFor(() => expect(within(panel).getByRole("button", { name: "Copied to clipboard" })).toBeTruthy());
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith(source);

    }
  );

  it("refreshes the open explorer automatically", async () => {

    __bridge.invoke_backend.mockResolvedValue({
      ...__state,
      nodes: [{ ...__state.nodes[0], child_count: 0, children: [] }],
      selected_id: "workspace"
    });
    render(<__Explorer on_close={() => undefined} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(__bridge.invoke_backend.mock.calls.length).toBeGreaterThanOrEqual(2), {
      timeout: 1_500
    });

  });

  it("discards an in-flight hierarchy response when the target changes", async () => {

    let finish_old!: (value: typeof __state) => void;
    const old_request = new Promise<typeof __state>((resolve) => {

      finish_old = resolve;

    });
    const current = {

      ...__state,
      nodes: [
        {
          child_count: 0,
          children: [],
          class_name: "Folder",
          id: "current",
          name: "CurrentTarget",
          path: "game.CurrentTarget"
        }
      ],
      properties: [],
      selected_id: "current"

    };

    __bridge.invoke_backend.mockResolvedValue(current).mockReturnValueOnce(old_request);
    const view = render(<__Explorer on_close={() => undefined} target_generation="old-target" />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledTimes(1));
    view.rerender(<__Explorer on_close={() => undefined} target_generation="new-target" />);
    await screen.findByRole("button", { name: "CurrentTarget" });
    await act(async () => {

      finish_old(__state);
      await old_request;

    });

    expect(screen.queryByRole("button", { name: "LivePart" })).toBeNull();
    expect(screen.getByRole("button", { name: "CurrentTarget" })).not.toBeNull();

  });

  it("clears target-owned scripts and ignores a late decompile result after detaching", async () => {

    const detached_commits: { panel: boolean; tree: boolean }[] = [];

    function __target_view({ generation }: { generation: string | null }) {

      useLayoutEffect(() => {

        if (generation === null) {
          detached_commits.push({
            panel: screen.queryByLabelText("Decompiled script OldScript") !== null,
            tree: screen.queryByRole("button", { name: "OldScript" }) !== null
          });
        }

      }, [generation]);

      return <__Explorer on_close={() => undefined} target_generation={generation} />;

    }

    const __TargetView = __target_view;

    let finish_script!: (value: { source: string }) => void;
    const script_request = new Promise<{ source: string }>((resolve) => {

      finish_script = resolve;

    });
    const script_state = {

      ...__state,
      nodes: [
        {
          child_count: 0,
          children: [],
          class_name: "Script",
          id: "0000000000002000",
          name: "OldScript",
          path: "game.OldScript"
        }
      ],
      properties: []

    };

    __bridge.invoke_backend.mockImplementation((command: string) =>
      command === "get_v2_explorer_state" ? Promise.resolve(script_state) : script_request
    );
    const view = render(<__TargetView generation="old-target" />);

    fireEvent.doubleClick(await screen.findByRole("button", { name: "OldScript" }));
    await screen.findByLabelText("Decompiled script OldScript");
    __bridge.invoke_backend.mockResolvedValue({ ...__state, nodes: [], properties: [], selected_id: null });
    view.rerender(<__TargetView generation={null} />);
    expect(detached_commits).toEqual([{ panel: false, tree: false }]);
    await waitFor(() => expect(screen.queryByLabelText("Decompiled script OldScript")).toBeNull());
    await act(async () => {

      finish_script({ source: "old target source" });
      await script_request;

    });

    expect(screen.queryByLabelText("Decompiled script OldScript")).toBeNull();
    expect(screen.queryByRole("button", { name: "OldScript" })).toBeNull();

  });

});
