import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __NotificationHost } from "./__notifications";

const __events = vi.hoisted(() => ({

  listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn(async (event: string, callback: (event: { payload: unknown }) => void) => {

    __events.listeners.set(event, callback);

    return () => __events.listeners.delete(event);

  }),

}));

vi.mock("../lib/__bridge", () => ({

  invoke_backend: __bridge.invoke_backend,

}));

describe("desktop notifications", () => {

  afterEach(cleanup);

  beforeEach(() => {

    __events.listeners.clear();
    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockResolvedValue(undefined);

  });

  it("shows the regular v2 notification above desktop windows", async () => {

    render(<__NotificationHost />);
    await waitFor(() => expect(__events.listeners.has("app://feature-notice")).toBe(true));

    act(() => __events.listeners.get("app://feature-notice")?.({

      payload: { enabled: true, label: "Auto Parry" },

    }));

    const __notification = screen.getByRole("status", { name: "Desktop notification" });

    expect(__notification.textContent).toContain("Auto Parry");
    expect(__notification.textContent).toContain("Enabled");
    expect(__notification.classList.contains("v2-notification-glass")).toBe(false);
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("show_notification_window"));

  });

  it("dismisses the desktop notification instead of clicking the app behind it", async () => {

    render(<__NotificationHost />);
    await waitFor(() => expect(__events.listeners.has("app://feature-notice")).toBe(true));

    act(() => __events.listeners.get("app://feature-notice")?.({

      payload: { enabled: true, label: "Auto Parry" },

    }));
    fireEvent.click(screen.getByRole("button", { name: "Dismiss desktop notification" }));

    expect(screen.queryByRole("status", { name: "Desktop notification" })).toBeNull();
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("hide_notification_window"));

  });

});
