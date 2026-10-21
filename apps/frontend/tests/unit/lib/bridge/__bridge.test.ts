import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

describe("local backend bridge", () => {

  beforeEach(() => {

    vi.resetModules();
    vi.restoreAllMocks();

  });

  it("refreshes the bridge token once after a backend restart", async () => {

    const __fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response(JSON.stringify({ mode: "local", port: 1112, token: "old" }), { status: 200 }))
      .mockResolvedValueOnce(new Response("invalid bridge token", { status: 401 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({ mode: "local", port: 1112, token: "new" }), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({ commands: [] }), { status: 200 }));

    vi.stubGlobal("fetch", __fetch);

    const { invoke_preview_backend } = await import("../../../../src/lib/bridge/__bridge");
    const __result                   = await invoke_preview_backend<{ commands: unknown[] }>("get_esp_preview_frame", { request: {} });

    expect(__result).toEqual({ commands: [] });
    expect(__fetch).toHaveBeenCalledTimes(4);
    expect(__fetch.mock.calls[1]?.[1]).toMatchObject({
      headers: expect.objectContaining({ "x-atomic-bridge-token": "old" })
    });
    expect(__fetch.mock.calls[3]?.[1]).toMatchObject({
      headers: expect.objectContaining({ "x-atomic-bridge-token": "new" })
    });

  });

});
