import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { auth_state } from "../../../../src/lib/bridge/__auth";
import { __root as __Root } from "../../../../src/landing/shell/__root";

vi.mock("motion/react", async () => {

  const __actual = await vi.importActual<typeof import("motion/react")>("motion/react");

  return {
    ...__actual,
    AnimatePresence: ({ children }: { children: ReactNode }) => <>{children}</>
  };

});

const __auth = vi.hoisted(() => ({
  get_auth_state: vi.fn(),
  listen_auth_state: vi.fn(),
  login_with_license: vi.fn(),
  restore_saved_login: vi.fn()
}));

const __launch = vi.hoisted(() => ({
  report_launch_ready: vi.fn()
}));

const __sizing = vi.hoisted(() => ({
  use_auto_size: vi.fn()
}));

vi.mock("../../../../src/lib/bridge/__auth", async () => {

  const __actual = await vi.importActual<typeof import("../../../../src/lib/bridge/__auth")>(
    "../../../../src/lib/bridge/__auth"
  );

  return {
    ...__actual,
    get_auth_state: __auth.get_auth_state,
    listen_auth_state: __auth.listen_auth_state,
    login_with_license: __auth.login_with_license,
    restore_saved_login: __auth.restore_saved_login
  };

});

vi.mock("../../../../src/lib/bridge/__launch", () => ({
  report_launch_ready: __launch.report_launch_ready
}));

vi.mock("../../../../src/components/effects/__laser", () => ({
  __laser_effect: () => <div data-testid="laser-effect" />
}));

vi.mock("../../../../src/landing/shell/__window_controls", () => ({
  __window_controls: () => null
}));

vi.mock("../../../../src/lib/__window", () => ({
  use_auto_size: __sizing.use_auto_size,
  use_frame_fit: (width: number, height: number) => ({ height, scale: 1, width }),
  use_hit_regions: () => undefined
}));

vi.mock("../../../../src/landing/shell/__app", () => ({
  __app: () => <main aria-label="V2 application" />
}));

vi.mock("../../../../src/landing/notifications/__notification_page", () => ({
  __notification_page: () => <aside aria-label="Desktop notification host" />
}));

function make_auth(status: auth_state["status"], failure_code: string | null = null, retryable = false): auth_state {

  const __active = status === "active";

  return {
    build_id: __active ? "a7mc-v2-test" : null,
    device_id: __active ? "device-test" : null,
    expires_at_s: __active ? "1787418090" : null,
    failure_code,
    generation: __active ? "1" : null,
    release_id: __active ? "release-test" : null,
    retryable,
    session_id: __active ? "session-test" : null,
    status
  };

}

describe("v2 auth root", () => {

  afterEach(() => {

    cleanup();
    vi.useRealTimers();
    delete (window as Window & { __A7MC_V2_DOCKED__?: boolean }).__A7MC_V2_DOCKED__;

  });

  beforeEach(() => {

    vi.useRealTimers();
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {}
    });

    __auth.get_auth_state.mockReset();
    __auth.listen_auth_state.mockReset();
    __auth.login_with_license.mockReset();
    __auth.restore_saved_login.mockReset();
    __launch.report_launch_ready.mockReset();
    __sizing.use_auto_size.mockReset();
    delete (window as Window & { __A7MC_V2_DOCKED__?: boolean }).__A7MC_V2_DOCKED__;
    __launch.report_launch_ready.mockResolvedValue(false);
    __auth.restore_saved_login.mockImplementation(() => __auth.get_auth_state());
    __auth.listen_auth_state.mockResolvedValue(() => undefined);
    window.history.replaceState(null, "", "/");

  });

  it("opens the native notification view without waiting for authentication", async () => {

    window.history.replaceState(null, "", "/?view=notifications");
    __auth.restore_saved_login.mockImplementation(() => new Promise(() => undefined));

    render(<__Root />);

    expect(await screen.findByLabelText("Desktop notification host")).toBeTruthy();
    expect(screen.queryByRole("main", { name: "V2 application" })).toBeNull();
    expect(__auth.restore_saved_login).not.toHaveBeenCalled();
    expect(__auth.listen_auth_state).not.toHaveBeenCalled();

  });

  it("restores the saved device login before showing the license screen", async () => {

    __auth.get_auth_state.mockResolvedValue(make_auth("signed_out"));
    __auth.restore_saved_login.mockResolvedValue(make_auth("active"));

    render(<__Root />);

    expect(await screen.findByRole("main", { name: "V2 application" })).toBeTruthy();
    expect(__auth.restore_saved_login).toHaveBeenCalledTimes(1);
    expect(__auth.login_with_license).not.toHaveBeenCalled();
    expect(screen.queryByLabelText("License key")).toBeNull();

  });

  it("reports ready once after the authenticated application mounts", async () => {

    __auth.get_auth_state.mockResolvedValue(make_auth("active"));

    render(<__Root />);

    expect(await screen.findByRole("main", { name: "V2 application" })).toBeTruthy();
    expect(__launch.report_launch_ready).toHaveBeenCalledTimes(1);

  });

  it.each([false, true])("only sizes the auth loader before the dock is ready: docked=%s", (docked) => {

    Object.defineProperty(window, "__A7MC_V2_DOCKED__", { configurable: true, value: docked });
    __auth.restore_saved_login.mockImplementation(() => new Promise(() => undefined));

    render(<__Root />);

    expect(screen.getByRole("main", { name: "Checking authentication" })).toBeTruthy();
    expect(__sizing.use_auto_size).toHaveBeenCalledWith(expect.anything(), "auth_checking", !docked, 88);

  });

  it("shows the static login view for the template login query", async () => {

    delete (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    window.history.replaceState({}, "", "/?login=true");

    render(<__Root />);

    expect(await screen.findByRole("heading", { name: "Welcome back." })).toBeTruthy();
    expect(screen.queryByRole("main", { name: "V2 application" })).toBeNull();
    expect(screen.getByText("Powered by")).toBeTruthy();
    expect(screen.getByRole("link", { name: "LuaAegis" }).getAttribute("href")).toBe("https://luaegis.net");
    expect(__auth.restore_saved_login).not.toHaveBeenCalled();
    expect(__auth.listen_auth_state).not.toHaveBeenCalled();

  });

  it("keeps the bootstrap loader visible until the initial auth state returns", async () => {

    let __finish_bootstrap!: (state: auth_state) => void;
    let __emit_auth!: (state: auth_state) => void;

    __auth.get_auth_state.mockImplementation(
      () =>
        new Promise((resolve) => {

          __finish_bootstrap = resolve;

        })
    );
    __auth.listen_auth_state.mockImplementation(async (callback: (state: auth_state) => void) => {

      __emit_auth = callback;
      return () => undefined;

    });

    render(<__Root />);

    expect(screen.getByRole("region", { name: "A7OMIC bootstrap status" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Welcome back." })).toBeNull();

    act(() => __emit_auth(make_auth("signed_out")));

    await act(async () => {

      await new Promise((resolve) => window.setTimeout(resolve, 400));

    });

    expect(screen.getByRole("region", { name: "A7OMIC bootstrap status" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Welcome back." })).toBeNull();

    __finish_bootstrap(make_auth("signed_out"));

    expect(await screen.findByRole("heading", { name: "Welcome back." })).toBeTruthy();

  });

  it("blocks the WebView context menu across the v2 surface", async () => {

    __auth.get_auth_state.mockResolvedValue(make_auth("signed_out"));

    const { container } = render(<__Root />);
    const __surface     = container.querySelector("[data-context-menu-guard]");

    expect(__surface).not.toBeNull();
    expect(fireEvent.contextMenu(__surface!)).toBe(false);

  });

  it("opens the v2 application only after native authentication becomes active", async () => {

    __auth.get_auth_state.mockResolvedValue(make_auth("signed_out"));
    __auth.login_with_license.mockResolvedValue(make_auth("active"));

    render(<__Root />);

    fireEvent.change(await screen.findByLabelText("License key"), { target: { value: "test-license" } });
    fireEvent.click(screen.getByRole("button", { name: "Sign in" }));

    expect(__auth.login_with_license).toHaveBeenCalledWith("test-license");
    expect(await screen.findByRole("main", { name: "V2 application" })).toBeTruthy();
    expect(screen.queryByText("The new shell is ready.")).toBeNull();

  });

  it("shows the safe backend reason when authentication is denied", async () => {

    __auth.get_auth_state.mockResolvedValue(make_auth("denied", "AUTH_DENIED"));

    render(<__Root />);

    expect(await screen.findByText("This license is invalid or is not assigned to this client.")).toBeTruthy();

  });

  it("does not expose the raw authentication service error during sign in", async () => {

    __auth.get_auth_state.mockResolvedValue(make_auth("signed_out"));
    __auth.login_with_license.mockRejectedValue(new Error("Authentication service is unavailable."));

    render(<__Root />);

    fireEvent.change(await screen.findByLabelText("License key"), { target: { value: "test-license" } });
    fireEvent.click(screen.getByRole("button", { name: "Sign in" }));

    expect(await screen.findByText("Could not sign in. Please try again.")).toBeTruthy();
    expect(screen.queryByText("Authentication service is unavailable.")).toBeNull();

  });

  it("returns to the login screen when the auth session becomes signed out", async () => {

    let __emit_auth!: (state: auth_state) => void;
    __auth.get_auth_state.mockResolvedValue(make_auth("active"));
    __auth.listen_auth_state.mockImplementation(async (callback: (state: auth_state) => void) => {

      __emit_auth = callback;
      return () => undefined;

    });

    render(<__Root />);

    expect(await screen.findByRole("main", { name: "V2 application" })).toBeTruthy();

    act(() => __emit_auth(make_auth("signed_out")));

    expect(await screen.findByRole("heading", { name: "Welcome back." })).toBeTruthy();

  });

  it("keeps retrying a saved login during a temporary auth outage", async () => {

    vi.useFakeTimers();
    __auth.get_auth_state.mockResolvedValue(make_auth("unavailable", "AUTH_UNAVAILABLE", true));
    __auth.restore_saved_login
      .mockRejectedValueOnce(new Error("Authentication service is unavailable."))
      .mockResolvedValueOnce(make_auth("active"));

    render(<__Root />);

    await act(async () => {

      await Promise.resolve();
      await Promise.resolve();

    });

    expect(screen.getByRole("region", { name: "A7OMIC bootstrap status" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Welcome back." })).toBeNull();

    await act(async () => {

      await vi.advanceTimersByTimeAsync(2_000);

    });

    expect(__auth.restore_saved_login).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("heading", { name: "Welcome back." })).toBeNull();

  });

  it("returns to login after the saved session retry limit", async () => {

    let __emit_auth!: (state: auth_state) => void;
    vi.useFakeTimers();
    __auth.get_auth_state.mockResolvedValue(make_auth("unavailable", "AUTH_UNAVAILABLE", true));
    __auth.listen_auth_state.mockImplementation(async (callback: (state: auth_state) => void) => {

      __emit_auth = callback;
      return () => undefined;

    });
    __auth.restore_saved_login.mockRejectedValue(new Error("Authentication service is unavailable."));

    render(<__Root />);

    await act(async () => {

      await Promise.resolve();
      await Promise.resolve();

    });

    expect(screen.getByRole("region", { name: "A7OMIC bootstrap status" })).toBeTruthy();

    await act(async () => {

      await vi.advanceTimersByTimeAsync(4_000);
      await Promise.resolve();
      await Promise.resolve();

    });

    expect(__auth.restore_saved_login).toHaveBeenCalledTimes(3);

    await act(async () => {

      await vi.advanceTimersByTimeAsync(10_000);
      await vi.runAllTimersAsync();
      await Promise.resolve();

    });

    expect(__auth.restore_saved_login).toHaveBeenCalledTimes(3);
    expect(screen.getByRole("heading", { name: "Welcome back." })).toBeTruthy();
    expect(screen.queryByText("Authentication service is unavailable.")).toBeNull();
    expect(screen.queryByText("Could not sign in. Please try again.")).toBeNull();

    act(() => __emit_auth(make_auth("unavailable", "AUTH_UNAVAILABLE", true)));

    expect(screen.queryByText("Could not sign in. Please try again.")).toBeNull();

  });

});
