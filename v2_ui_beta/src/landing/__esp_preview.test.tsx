import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type * as three from "three";
import type { preview_view } from "./__esp_preview";

const __gpu = {

  dispose: vi.fn(),
  render: vi.fn(),
  set_clear_color: vi.fn(),
  set_animation_loop: vi.fn(),
  set_pixel_ratio: vi.fn(),
  set_size: vi.fn(),

};

const __vd_loader = {

  load_async: vi.fn().mockReturnValue(new Promise(() => undefined)),

};

const __texture = {

  colorSpace: "",
  dispose: vi.fn(),

};

const __texture_loader = {

  load: vi.fn(() => __texture),

};

let __intersection_callback: IntersectionObserverCallback | null = null;
let __resize_callback: ResizeObserverCallback | null = null;

vi.doMock("three", async (import_original) => {

  const __actual = await import_original<typeof import("three")>();

  return {

    ...__actual,
    WebGLRenderer: class {

      shadowMap = {};
      dispose = __gpu.dispose;
      render = __gpu.render;
      setClearColor = __gpu.set_clear_color;
      setAnimationLoop = __gpu.set_animation_loop;
      setPixelRatio = __gpu.set_pixel_ratio;
      setSize = __gpu.set_size;

    },
    TextureLoader: class {

      load = __texture_loader.load;

    },

  };

});

vi.doMock("../lib/__bridge", () => ({

  has_backend: () => false,
  invoke_backend: vi.fn(),

}));

vi.doMock("three/examples/jsm/loaders/OBJLoader.js", () => ({

  OBJLoader: class {

    loadAsync = __vd_loader.load_async;

  },

}));

const THREE = await import("three");
const { __universal_defaults } = await import("../lib/__universal");
const { __EspPreview: __UniversalPreview } = await import("./__esp_preview");
const { __violence_district_defaults } = await import("../lib/__settings_state");
const { __ViolenceDistrictPreview } = await import("./__violence_district_preview");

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

        color: [234, 184, 146, 255],
        index_count: 3,
        indices: encoded(new Uint32Array([0, 1, 2])),
        normals: encoded(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1])),
        positions: encoded(new Float32Array([-1, 0, 0, 1, 0, 0, 0, 2, 0])),
        texture: "face",
        transparent: false,
        uvs: encoded(new Float32Array([0, 0, 1, 0, 0.5, 1])),
        vertex_count: 3,

      }],
      user_id: 7,
      username: "Local player",
      weapon: null,

    }],
    format: 2,
    source: "exact_local_cache",
    textures: [{

      data: "iVBORw0KGgo=",
      key: "face",
      mime: "image/png",

    }],

  };

}

describe("3D preview resource lifetime", () => {

  beforeEach(() => {

    vi.clearAllMocks();
    __texture.colorSpace = "";
    __intersection_callback = null;
    __resize_callback       = null;
    __vd_loader.load_async.mockReturnValue(new Promise(() => undefined));
    vi.stubGlobal("ResizeObserver", class {

      constructor(callback: ResizeObserverCallback) {

        __resize_callback = callback;

      }

      observe = vi.fn();
      disconnect = vi.fn();

    });
    vi.stubGlobal("IntersectionObserver", class {

      constructor(callback: IntersectionObserverCallback) {

        __intersection_callback = callback;

      }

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
    const { container, unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    const __reset = await screen.findByRole("button", { name: "Reset preview camera" });

    expect(__reset.classList.contains("bg-settings-primary")).toBe(true);
    expect(__reset.classList.contains("border-settings-border")).toBe(true);
    expect(__reset.classList.contains("bg-black/42")).toBe(false);
    expect(screen.getByText("Used ur avatar")).toBeVisible();
    expect(screen.queryByText("Drag to rotate")).toBeNull();
    expect(screen.queryByText("ESP off")).toBeNull();
    expect(container.querySelector("header > span")).toBeNull();

    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(__render);

    const __scene = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;
    const __mesh = __scene.getObjectByName("local_mesh_0") as three.Mesh;
    const __key = __scene.children.find((object) => object instanceof THREE.DirectionalLight && object.castShadow) as three.DirectionalLight;
    const __shadow_dispose = vi.spyOn(__key.shadow, "dispose");

    expect(Array.from(__mesh.geometry.getAttribute("position").array)).toEqual([-1, 0, 0, 1, 0, 0, 0, 2, 0]);
    expect(Array.from(__mesh.geometry.getAttribute("normal").array)).toEqual([0, 0, 1, 0, 0, 1, 0, 0, 1]);
    expect(Array.from(__mesh.geometry.getAttribute("uv").array)).toEqual([0, 0, 1, 0, 0.5, 1]);
    expect(Array.from(__mesh.geometry.index!.array)).toEqual([0, 1, 2]);
    expect((__mesh.material as three.MeshStandardMaterial).color.getHex()).toBe(0xffffff);
    expect((__mesh.material as three.MeshStandardMaterial).map).toBe(__texture);
    expect(__texture_loader.load).toHaveBeenCalledWith("data:image/png;base64,iVBORw0KGgo=");
    expect(__texture.colorSpace).toBe(THREE.SRGBColorSpace);

    unmount();

    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);
    expect(__gpu.dispose).toHaveBeenCalledTimes(1);
    expect(__geometry_dispose).toHaveBeenCalledTimes(2);
    expect(__texture.dispose).toHaveBeenCalledOnce();
    expect(__shadow_dispose).toHaveBeenCalledTimes(1);
    expect(__scene.children).toHaveLength(0);

  });

  it("keeps the ground below off-center avatar geometry", async () => {

    const __scene_data = scene();

    __scene_data.avatars[0]!.meshes[0]!.positions = encoded(new Float32Array([-1, -2, 0, 1, -2, 0, 0, 2, 0]));
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => __scene_data }));
    render(<__UniversalPreview settings={__universal_defaults.esp} />);
    await screen.findByRole("button", { name: "Reset preview camera" });
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);
    const __scene  = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;
    const __avatar = __scene.getObjectByName("local_avatar") as three.Group;
    const __ground = __scene.children.find((object) => object instanceof THREE.Mesh && object.geometry instanceof THREE.CircleGeometry) as three.Mesh;
    const __floor  = new THREE.Box3().setFromObject(__avatar).min.y;

    expect(__ground.position.y).toBeLessThan(__floor);

  });

  it("restores the preview camera without retaining a mesh or renderer", async () => {

    const __view: { current: preview_view | null } = { current: null };
    const { unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} view={__view} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);

    const __camera = __gpu.render.mock.calls.at(-1)?.[1] as three.PerspectiveCamera;

    __camera.position.set(3, 2, 5);
    unmount();

    expect(__view.current?.position).toEqual([3, 2, 5]);
    expect(Object.keys(__view.current!)).toEqual(["position", "target"]);

    render(<__UniversalPreview settings={__universal_defaults.esp} view={__view} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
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

  it("starts the universal preview after a hidden initial mount", () => {

    const __hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);

    render(<__UniversalPreview settings={__universal_defaults.esp} />);
    expect(__gpu.set_animation_loop).not.toHaveBeenCalled();

    __hidden.mockReturnValue(false);
    act(() => document.dispatchEvent(new Event("visibilitychange")));
    expect(__gpu.set_animation_loop).toHaveBeenCalledTimes(1);
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(expect.any(Function));

  });

  it("pauses the universal preview while hidden and resumes its existing loop", () => {

    render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;
    const __hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);

    act(() => document.dispatchEvent(new Event("visibilitychange")));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

    __hidden.mockReturnValue(false);
    act(() => document.dispatchEvent(new Event("visibilitychange")));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

  });

  it("does not restart the universal preview from an observer entry after dispose", () => {

    const { unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    unmount();
    const __loop_calls = __gpu.set_animation_loop.mock.calls.length;

    act(() => __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenCalledTimes(__loop_calls);
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

  });

  it("stops unseen rendering and skips duplicate canvas resizes", () => {

    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __host = container.querySelector("canvas")?.parentElement as HTMLDivElement;

    Object.defineProperties(__host, {

      clientHeight: { configurable: true, value: 180 },
      clientWidth: { configurable: true, value: 320 },

    });
    __gpu.set_size.mockClear();
    act(() => __resize_callback?.([], {} as ResizeObserver));
    expect(__gpu.set_size).toHaveBeenCalledTimes(1);

    act(() => __resize_callback?.([], {} as ResizeObserver));
    expect(__gpu.set_size).toHaveBeenCalledTimes(1);

    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(() => __intersection_callback?.([{ isIntersecting: false }] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

    act(() => __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

  });

  it.each(["universal", "violence district"])("uses the latest queued intersection for the %s preview", (profile) => {

    render(profile === "universal"
      ? <__UniversalPreview settings={__universal_defaults.esp} />
      : <__ViolenceDistrictPreview settings={__violence_district_defaults.visuals} />);
    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(() => __intersection_callback?.([

      { isIntersecting: false, time: 1 },
      { isIntersecting: true, time: 2 },

    ] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

    act(() => __intersection_callback?.([

      { isIntersecting: true, time: 3 },
      { isIntersecting: false, time: 4 },

    ] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

  });

  it("updates the capped DPR without resizing unchanged CSS geometry", () => {

    const __dpr = vi.spyOn(window, "devicePixelRatio", "get").mockReturnValue(1);
    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __host = container.querySelector("canvas")?.parentElement as HTMLDivElement;

    Object.defineProperties(__host, {

      clientHeight: { configurable: true, value: 180 },
      clientWidth: { configurable: true, value: 320 },

    });
    act(() => __resize_callback?.([], {} as ResizeObserver));
    __gpu.set_pixel_ratio.mockClear();
    __gpu.set_size.mockClear();

    __dpr.mockReturnValue(3);
    act(() => __resize_callback?.([], {} as ResizeObserver));
    expect(__gpu.set_pixel_ratio).toHaveBeenCalledOnce();
    expect(__gpu.set_pixel_ratio).toHaveBeenLastCalledWith(2);
    expect(__gpu.set_size).not.toHaveBeenCalled();

  });

  it("does not reset the pixel ratio for a universal preview geometry resize", () => {

    const __dpr = vi.spyOn(window, "devicePixelRatio", "get").mockReturnValue(1.5);
    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __host = container.querySelector("canvas")?.parentElement as HTMLDivElement;

    Object.defineProperties(__host, {

      clientHeight: { configurable: true, value: 180 },
      clientWidth: { configurable: true, value: 320 },

    });
    act(() => __resize_callback?.([], {} as ResizeObserver));
    __gpu.set_pixel_ratio.mockClear();
    __gpu.set_size.mockClear();

    Object.defineProperty(__host, "clientWidth", { configurable: true, value: 321 });
    act(() => __resize_callback?.([], {} as ResizeObserver));
    expect(__gpu.set_pixel_ratio).not.toHaveBeenCalled();
    expect(__gpu.set_size).toHaveBeenCalledOnce();

  });

  it("applies the unseen lifecycle to the Violence District preview too", () => {

    const { unmount } = render(<__ViolenceDistrictPreview settings={__violence_district_defaults.visuals} />);
    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(() => __intersection_callback?.([{ isIntersecting: false }] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

    act(() => __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

    unmount();
    const __loop_calls = __gpu.set_animation_loop.mock.calls.length;

    act(() => __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver));
    expect(__gpu.set_animation_loop).toHaveBeenCalledTimes(__loop_calls);
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

  });

});
