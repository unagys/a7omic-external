import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __Notifications } from "./__notifications";

const { __listeners } = vi.hoisted(() => ({

  __listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, callback: (event: { payload: unknown }) => void) => {

    __listeners.set(event, callback);
    return Promise.resolve(() => __listeners.delete(event));

  }),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(() => Promise.resolve([])),
}));

describe("notifications", () => {

  beforeEach(() => {

    __listeners.clear();

  });

  it("matches the three-card reference preview", () => {

    render(<__Notifications preview />);

    expect(screen.getAllByRole("status")).toHaveLength(3);
    expect(screen.getByText("Update 3")).toBeInTheDocument();
    expect(screen.getAllByText("Update description")).toHaveLength(3);
    expect(document.querySelector("[data-notification-card]")).toHaveClass(
      "h-[62px]",
      "w-[275px]",
      "bg-transparent",
    );

  });

  it("shows the newest native feature notice", async () => {

    render(<__Notifications />);
    await waitFor(() => expect(__listeners.has("app://feature-notice")).toBe(true));
    const send_notice = __listeners.get("app://feature-notice")!;

    act(() => {

      for (const label of ["Auto Parry", "Auto Spam", "Triggerbot", "Menu"]) {
        send_notice({ payload: { enabled: true, label } });
      }

    });

    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(screen.queryByText("Auto Parry")).not.toBeInTheDocument();
    expect(screen.getByText("Menu")).toBeInTheDocument();
    expect(screen.getAllByText("Enabled")).toHaveLength(1);

  });

  it("shows notification test payloads from the command endpoint", async () => {

    render(<__Notifications />);
    await waitFor(() => expect(__listeners.has("app://test-notification")).toBe(true));

    act(() => {

      __listeners.get("app://test-notification")?.({
        payload: { description: "Ready to parry", title: "Combat Core" },
      });

    });

    expect(screen.getByText("Combat Core")).toBeInTheDocument();
    expect(screen.getByText("Ready to parry")).toBeInTheDocument();

  });

});
