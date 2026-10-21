import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  __notification_card as __NotificationCard,
  __notification_host as __NotificationHost,
  __notification_stack as __NotificationStack
} from "../../../../src/components/feedback/__notifications";

const __bridge = vi.hoisted(() => ({
  invoke_backend: vi.fn()
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  invoke_backend: __bridge.invoke_backend
}));

describe("desktop notifications", () => {

  function submit_notice(
    notification_id: number,
    title: string,
    description: string,
    kind = "info",
    duration_ms?: number
  ) {

    document.documentElement.setAttribute(
      "data-a7mc-notification",
      JSON.stringify({
        description,
        duration_ms,
        kind,
        notification_id,
        title
      })
    );

  }

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockImplementation(async (command: string, args?: { notificationId?: number }) => {

      if (command === "show_notification_window") {
        return { notification_id: args?.notificationId ?? null, status: "presented" };
      }
      if (command === "hide_notification_window") {
        return { notification_id: args?.notificationId ?? null, status: "unavailable" };
      }
      return undefined;

    });
    document.documentElement.removeAttribute("data-a7mc-notification");

  });

  it("shows the regular v2 notification above desktop windows", async () => {

    render(<__NotificationHost />);

    act(() => submit_notice(41, "Universal Aimbot", "Enabled", "success"));

    const __notification = await screen.findByRole("status", { name: "Desktop notification" });

    expect(__notification.textContent).toContain("Universal Aimbot");
    expect(__notification.textContent).toContain("Enabled");
    expect(__notification.classList.contains("v2-notification-glass")).toBe(false);
    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("show_notification_window", { notificationId: 41 })
    );

    const __card = screen.getByRole("button", { name: "Dismiss desktop notification" });

    fireEvent.pointerEnter(__card);
    expect(__card.dataset.notificationExpanded).toBe("true");
    expect(__card.textContent).toContain("Enabled");
    fireEvent.pointerLeave(__card);
    expect(__card.dataset.notificationExpanded).toBe("false");

  });

  it("rejects a stale presentation acknowledgement", async () => {

    __bridge.invoke_backend.mockResolvedValueOnce({ notification_id: 99, status: "unavailable" });
    render(<__NotificationHost />);
    act(() => submit_notice(42, "Performance warning", "Present FPS is below target", "warning"));

    await waitFor(() => expect(screen.queryByRole("status", { name: "Desktop notification" })).toBeNull());

  });

  it("expands stacked notifications on hover", () => {

    render(<__NotificationStack visible />);

    const __notification = screen.getByRole("button", { name: "Dismiss Roblox connected" });

    fireEvent.pointerEnter(__notification);
    expect(__notification.dataset.notificationExpanded).toBe("true");

    fireEvent.pointerLeave(__notification);
    expect(__notification.dataset.notificationExpanded).toBe("false");

  });

  it("renders one custom A7OMIC notification", () => {

    render(
      <__NotificationStack
        notification={{
          description: "The config service is unavailable.",
          kind: "warning",
          title: "Configs could not be loaded"
        }}
        visible
      />
    );

    expect(screen.getByRole("button", { name: "Dismiss Configs could not be loaded" }).textContent).toContain(
      "The config service is unavailable."
    );
    expect(screen.queryByRole("button", { name: "Dismiss Roblox connected" })).toBeNull();

  });

  it("uses the duration carried by the backend notice", async () => {

    render(<__NotificationHost />);
    act(() => submit_notice(44, "LuaVM", "Script notification", "info", 1_250));

    expect((await screen.findByRole("status", { name: "Desktop notification" })).dataset.notificationDuration).toBe(
      "1250"
    );

  });

  it("renders plain notifications and appends each new one below", () => {

    const { rerender } = render(
      <__NotificationStack
        notification = {{ description: "First copy", kind: "success", title: "First" }}
        sequence     = {1}
        visible
      />
    );

    expect(screen.queryByRole("button", { name: "Close notifications" })).toBeNull();
    rerender(
      <__NotificationStack
        notification = {{ description: "Second copy", kind: "info", title: "Second" }}
        sequence     = {2}
        visible
      />
    );

    const __items = screen.getAllByRole("listitem");

    expect(__items).toHaveLength(2);
    expect(__items[0]?.textContent).toContain("First");
    expect(__items[1]?.textContent).toContain("Second");

  });

  it("auto-sizes notification height from expanded content", async () => {

    const __height_change = vi.fn();

    render(
      <__NotificationCard
        aria_label       = "Auto-sized notification"
        class_name       = "bg-black"
        description      = "This description wraps across enough lines to need its natural content height."
        on_click         = {vi.fn()}
        on_height_change = {__height_change}
        title            = "Dynamic height"
      />
    );

    const __notification = screen.getByRole("button", { name: "Auto-sized notification" });

    Object.defineProperty(__notification, "scrollHeight", { configurable: true, value: 116 });
    fireEvent.pointerEnter(__notification);

    await waitFor(() => expect(__notification.dataset.notificationHeight).toBe("116"));
    expect(__height_change).toHaveBeenLastCalledWith(116, true);

  });

  it("keeps the desktop notification visible when the screen is clicked", async () => {

    render(<__NotificationHost />);
    act(() => submit_notice(43, "Universal Aimbot", "Enabled", "success"));
    fireEvent.click(await screen.findByRole("status", { name: "Desktop notification" }));

    expect(screen.getByRole("status", { name: "Desktop notification" })).toBeTruthy();
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("hide_notification_window", { notificationId: 43 });

  });

});
