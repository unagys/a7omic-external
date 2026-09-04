import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type * as three from "three";
import type { preview_view } from "./__esp_preview";

const __gpu = {

  dispose: vi.fn(),
  render: vi.fn(),
  set_animation_loop: vi.fn(),
  set_pixel_ratio: vi.fn(),
  set_size: vi.fn(),

};

vi.doMock("three", async (import_original) => {

  const __actual = await import_original<typeof import("three")>();

  return {

    ...__actual,
    WebGLRenderer: class {

      shadowMap = {};
      dispose = __gpu.dispose;
      render = __gpu.render;
      setAnimationLoop = __gpu.set_animation_loop;
      setPixelRatio = __gpu.set_pixel_ratio;
      setSize = __gpu.set_size;

    },

  };

});

vi.doMock("../lib/__bridge", () => ({

  has_backend: () => false,
  invoke_backend: vi.fn(),

}));

const THREE = await import("three");
const { __universal_defaults } = await import("../lib/__universal");
const { __UniversalPreview } = await import("./__esp_preview");

function encoded(values: Float32Array | Uint32Array) {

  return window.btoa(String.fromCharCode(...new Uint8Array(values.buffer)));

}

function scene() {

  return {

    avatars: [{

      distance: 19,
      health: 100,
      is_local: true,
      max_health: 100,
      meshes: [{

        index_count: 3,
        indices: encoded(new Uint32Array([0, 1, 2])),
        normals: encoded(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1])),
        positions: encoded(new Float32Array([-1, 0, 0, 1, 0, 0, 0, 2, 0])),
        vertex_count: 3,

      }],
      user_id: 7,
      username: "Local player",
      weapon: null,

    }],

  };

}

describe("3D preview resource lifetime", () => {

  beforeEach(() => {

    vi.clearAllMocks();
    vi.stubGlobal("ResizeObserver", class {

      observe = vi.fn();
      disconnect = vi.fn();

    });
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => scene() }));

  });

  afterEach(() => {

    vi.restoreAllMocks();
    vi.unstubAllGlobals();

  });

  it("keeps exact mesh data and releases GPU resources when the preview closes", async () => {

    const __geometry_dispose = vi.spyOn(THREE.BufferGeometry.prototype, "dispose");
    const { unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    await screen.findByText("Local avatar · GPU");

    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(__render);

    const __scene = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;
    const __mesh = __scene.getObjectByName("local_mesh_0") as three.Mesh;
    const __key = __scene.children.find((object) => object instanceof THREE.DirectionalLight && object.castShadow) as three.DirectionalLight;
    const __shadow_dispose = vi.spyOn(__key.shadow, "dispose");

    expect(Array.from(__mesh.geometry.getAttribute("position").array)).toEqual([-1, 0, 0, 1, 0, 0, 0, 2, 0]);
    expect(Array.from(__mesh.geometry.getAttribute("normal").array)).toEqual([0, 0, 1, 0, 0, 1, 0, 0, 1]);
    expect(Array.from(__mesh.geometry.index!.array)).toEqual([0, 1, 2]);

    unmount();

    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);
    expect(__gpu.dispose).toHaveBeenCalledTimes(1);
    expect(__geometry_dispose).toHaveBeenCalledTimes(2);
    expect(__shadow_dispose).toHaveBeenCalledTimes(1);
    expect(__scene.children).toHaveLength(0);

  });

  it("restores the preview camera without retaining a mesh or renderer", async () => {

    const __view: { current: preview_view | null } = { current: null };
    const { unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} view={__view} />);

    await screen.findByText("Local avatar · GPU");
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);

    const __camera = __gpu.render.mock.calls.at(-1)?.[1] as three.PerspectiveCamera;

    __camera.position.set(3, 2, 5);
    unmount();

    expect(__view.current?.position).toEqual([3, 2, 5]);
    expect(Object.keys(__view.current!)).toEqual(["position", "target"]);

    render(<__UniversalPreview settings={__universal_defaults.esp} view={__view} />);

    await screen.findByText("Local avatar · GPU");
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);
    const __restored = __gpu.render.mock.calls.at(-1)?.[1] as three.PerspectiveCamera;

    expect(__restored).not.toBe(__camera);
    expect(__restored.position.x).toBeCloseTo(3);
    expect(__restored.position.y).toBeCloseTo(2);
    expect(__restored.position.z).toBeCloseTo(5);

  });

  it("aborts an unfinished preview download when the panel closes", () => {

    const __fetch = vi.fn().mockReturnValue(new Promise(() => undefined));

    vi.stubGlobal("fetch", __fetch);
    const { unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __signal = __fetch.mock.calls[0]?.[1].signal as AbortSignal;

    expect(__signal.aborted).toBe(false);
    unmount();

    expect(__signal.aborted).toBe(true);
    expect(__gpu.dispose).toHaveBeenCalledTimes(1);

  });

});
