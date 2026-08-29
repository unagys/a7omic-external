import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __NotificationCard, __NotificationHost, __NotificationStack } from "./__notifications";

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

      payload: { enabled: true, label: "Universal Aimbot" },

    }));

    const __notification = screen.getByRole("status", { name: "Desktop notification" });

    expect(__notification.textContent).toContain("Universal Aimbot");
    expect(__notification.textContent).toContain("Enabled");
    expect(__notification.classList.contains("v2-notification-glass")).toBe(false);
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("show_notification_window"));

    const __card = screen.getByRole("button", { name: "Dismiss desktop notification" });

    fireEvent.pointerEnter(__card);
    expect(__card.dataset.notificationExpanded).toBe("true");
    expect(__card.textContent).toContain("Enabled");
    fireEvent.pointerLeave(__card);
    expect(__card.dataset.notificationExpanded).toBe("false");

  });

  it("renders performance warnings with a warning icon and motion shell", async () => {

    render(<__NotificationHost />);
    await waitFor(() => expect(__events.listeners.has("app://test-notification")).toBe(true));

    act(() => __events.listeners.get("app://test-notification")?.({

      payload: {

        description: "Present FPS is 90.0; threshold 120.0",
        kind: "warning",
        title: "Performance warning",

      },

    }));

    const __notification = screen.getByRole("status", { name: "Desktop notification" });
    const __icon         = __notification.querySelector<HTMLElement>('[data-notification-icon="warning"] > span');

    expect(__icon?.style.maskImage).toContain("central-icons-fill/warning-sign.svg");
    expect(__notification.querySelector("img")).toBeNull();
    expect(__notification.style.transform).not.toBe("");

  });

  it("expands stacked notifications on hover", () => {

    render(<__NotificationStack visible />);

    const __notification = screen.getByRole("button", { name: "Dismiss Roblox connected" });

    fireEvent.pointerEnter(__notification);
    expect(__notification.dataset.notificationExpanded).toBe("true");

    fireEvent.pointerLeave(__notification);
    expect(__notification.dataset.notificationExpanded).toBe("false");

  });

  it("auto-sizes notification height from expanded content", async () => {

    const __height_change = vi.fn();

    render(<__NotificationCard
      aria_label="Auto-sized notification"
      class_name="bg-black"
      description="This description wraps across enough lines to need its natural content height."
      on_click={vi.fn()}
      on_height_change={__height_change}
      title="Dynamic height"
    />);

    const __notification = screen.getByRole("button", { name: "Auto-sized notification" });

    Object.defineProperty(__notification, "scrollHeight", { configurable: true, value: 116 });
    fireEvent.pointerEnter(__notification);

    await waitFor(() => expect(__notification.dataset.notificationHeight).toBe("116"));
    expect(__height_change).toHaveBeenLastCalledWith(116, true);

  });

  it("dismisses the desktop notification instead of clicking the app behind it", async () => {

    render(<__NotificationHost />);
    await waitFor(() => expect(__events.listeners.has("app://feature-notice")).toBe(true));

    act(() => __events.listeners.get("app://feature-notice")?.({

      payload: { enabled: true, label: "Universal Aimbot" },

    }));
    fireEvent.click(screen.getByRole("button", { name: "Dismiss desktop notification" }));

    await waitFor(() => expect(screen.queryByRole("status", { name: "Desktop notification" })).toBeNull());
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("hide_notification_window"));

  });

});
