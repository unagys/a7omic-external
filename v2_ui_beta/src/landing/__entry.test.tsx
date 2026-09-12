import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const __loads = {

  app: vi.fn(),
  notifications: vi.fn(),
  preview: vi.fn(),

};

describe("window entry loading", () => {

  beforeEach(() => {

    vi.resetModules();
    vi.clearAllMocks();
    window.history.replaceState(null, "", "/app");
    vi.doMock("./__root", () => {

      __loads.app();
      return { __Root: () => <main aria-label="Application" /> };

    });
    vi.doMock("./__notification_page", () => {

      __loads.notifications();
      return { __NotificationPage: () => <aside aria-label="Notifications" /> };

    });
    vi.doMock("./__violence_district_preview_page", () => {

      __loads.preview();
      return { __ViolenceDistrictPreviewPage: () => <main aria-label="3D preview" /> };

    });

  });

  it("loads only the notification page in the native notification window", async () => {

    window.history.replaceState(null, "", "/index.html?view=notifications");
    const { __Entry } = await import("./__entry");

    expect(__loads.app).not.toHaveBeenCalled();
    expect(__loads.preview).not.toHaveBeenCalled();
    render(<__Entry />);

    expect(await screen.findByLabelText("Notifications")).toBeInTheDocument();
    expect(__loads.notifications).toHaveBeenCalledTimes(1);
    expect(__loads.app).not.toHaveBeenCalled();
    expect(__loads.preview).not.toHaveBeenCalled();

  });

  it("does not load notification or preview pages for the main application", async () => {

    const { __Entry } = await import("./__entry");

    render(<__Entry />);

    expect(await screen.findByLabelText("Application")).toBeInTheDocument();
    expect(__loads.app).toHaveBeenCalledTimes(1);
    expect(__loads.notifications).not.toHaveBeenCalled();
    expect(__loads.preview).not.toHaveBeenCalled();

  });

  it("keeps the 3D development preview independent of the application", async () => {

    window.history.replaceState(null, "", "/vd-preview/");
    const { __Entry } = await import("./__entry");

    render(<__Entry />);

    expect(await screen.findByLabelText("3D preview")).toBeInTheDocument();
    expect(__loads.preview).toHaveBeenCalledTimes(1);
    expect(__loads.app).not.toHaveBeenCalled();
    expect(__loads.notifications).not.toHaveBeenCalled();

  });

});
