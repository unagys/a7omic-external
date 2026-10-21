import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { __notification_v2_glassed as NotificationV2Glassed } from "../../../../src/components/feedback/__glass";

describe("v2 glassed notifications", () => {

  afterEach(cleanup);

  it("keeps the glass surface isolated from the regular notification component", () => {

    render(<NotificationV2Glassed visible />);

    const __notification = screen.getByRole("button", { name: "Dismiss Roblox connected" });

    expect(__notification.classList.contains("v2-notification-glass")).toBe(true);
    expect(__notification.classList.contains("bg-[#292929]")).toBe(false);

    fireEvent.pointerEnter(__notification);
    expect(__notification.dataset.notificationExpanded).toBe("true");

  });

  it("dismisses a glass notification without changing the shell toggle", async () => {

    render(<NotificationV2Glassed visible />);

    fireEvent.click(screen.getByRole("button", { name: "Dismiss Roblox connected" }));

    await waitFor(() => expect(screen.queryByRole("button", { name: "Dismiss Roblox connected" })).toBeNull());
    expect(screen.getByRole("button", { name: "Dismiss Config applied" })).toBeTruthy();

  });

});
