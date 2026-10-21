import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __lua_vm_controls as __LuaVmControls } from "../../../../src/landing/scripting/__luavm_controls";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "native" as "native" | "app" | "template"
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: (...args: unknown[]) => __bridge.invoke(...args)
}));

function widget(id: string, kind: string, value: unknown) {

  return {
    id,
    kind,
    value,
    scope: `scope-${id}`,
    label: id,
    minimum: 0,
    maximum: 10,
    format: null,
    options: ["North", "South"],
    key: 70,
    mode: "hold",
    tip: null,
    parentId: null,
    hotkeyLabel: null,
    width: null,
    height: null
  };

}

function menu(generation = "target-one") {

  return {
    runId: "run-one",
    name: "Script one",
    targetGeneration: generation,
    revision: 1,
    closed: false,
    tabs: [
      {
        id: "Tools",
        label: "Tools",
        sections: [
          {
            id: "options",
            scope: "section-one",
            label: "Options",
            side: "left",
            pages: ["First", "Second"],
            page: 0,
            maxHeight: 400,
            widgets: [
              widget("Enabled", "toggle", false),
              widget("Choice", "combo", 0),
              widget("Name", "input", "original"),
              widget("Apply", "button", null)
            ]
          }
        ]
      }
    ]
  };

}

describe("LuaVM script controls", () => {

  let reads: ((value: unknown) => void)[] = [];

  async function publish(value: unknown) {

    await waitFor(() => expect(reads.length).toBeGreaterThan(0));

    await act(async () => {

      reads.shift()!(value);

    });

  }

  beforeEach(() => {

    reads = [];
    __bridge.mode = "native";
    __bridge.invoke.mockReset();
    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_external_luavm_ui") return new Promise((resolve) => reads.push(resolve));
      if (command === "set_external_luavm_ui") return Promise.resolve();
      throw new Error(`Unexpected command: ${command}`);

    });

  });

  afterEach(() => cleanup());

  it.each(["native", "app"] as const)(
    "renders controls and sends scoped values through the %s command shape",
    async (mode) => {

      __bridge.mode = mode;
      render(<__LuaVmControls generation="target-one" />);
      await publish({ revision: 1, menus: [menu()] });
      fireEvent.click(await screen.findByRole("switch", { name: "Enabled" }));
      const request = {

        runId: "run-one",
        targetGeneration: "target-one",
        action: { kind: "value", id: "Enabled", scope: "scope-Enabled", value: true }

      };
      await waitFor(() =>
        expect(__bridge.invoke).toHaveBeenCalledWith("set_external_luavm_ui", mode === "native" ? { request } : request)
      );
      fireEvent.change(screen.getByRole("combobox", { name: "Choice" }), { target: { value: "1" } });
      fireEvent.click(screen.getByRole("button", { name: "Apply" }));
      await waitFor(() =>
        expect(__bridge.invoke.mock.calls.filter(([command]) => command === "set_external_luavm_ui")).toHaveLength(3)
      );
      await publish({ revision: 2, menus: [] });
      await waitFor(() => expect(screen.queryByRole("switch", { name: "Enabled" })).not.toBeInTheDocument());
      expect(screen.getByText(/Controls appear here/)).toBeInTheDocument();

    }
  );

  it("commits text on lost focus and sends zero-based page selection", async () => {

    render(<__LuaVmControls generation="target-one" />);
    await publish({ revision: 1, menus: [menu()] });
    const input = await screen.findByRole("textbox", { name: "Name" });
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "updated" } });
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "set_external_luavm_ui")).toHaveLength(0);
    fireEvent.blur(input);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_external_luavm_ui", {
        request: {
          runId: "run-one",
          targetGeneration: "target-one",
          action: { kind: "value", id: "Name", scope: "scope-Name", value: "updated" }
        }
      })
    );
    fireEvent.change(screen.getByRole("combobox", { name: "Options page" }), { target: { value: "1" } });
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_external_luavm_ui", {
        request: {
          runId: "run-one",
          targetGeneration: "target-one",
          action: { kind: "page", id: "options", scope: "section-one", value: 1 }
        }
      })
    );

  });

  it("drops replies from the previous target and displays backend rejection", async () => {

    const view = render(<__LuaVmControls generation="target-one" />);
    await publish({ revision: 1, menus: [menu()] });
    await screen.findByRole("switch", { name: "Enabled" });
    await waitFor(() => expect(reads.length).toBe(1));
    view.rerender(<__LuaVmControls generation="target-two" />);
    await publish({ revision: 2, menus: [menu()] });
    expect(screen.queryByRole("switch", { name: "Enabled" })).not.toBeInTheDocument();
    await publish({ revision: 3, menus: [menu("target-two")] });
    const toggle = await screen.findByRole("switch", { name: "Enabled" });
    __bridge.invoke.mockImplementationOnce(() => Promise.reject(new Error("Script controls are closed")));
    fireEvent.click(toggle);
    expect(await screen.findByRole("alert")).toHaveTextContent("Script controls are closed");

  });

  it("does not connect without an active target", () => {

    render(<__LuaVmControls generation={null} />);
    expect(__bridge.invoke).not.toHaveBeenCalled();
    expect(screen.getByText(/Attach a target/)).toBeInTheDocument();

  });

});
