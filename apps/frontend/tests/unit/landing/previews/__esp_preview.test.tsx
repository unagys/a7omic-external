import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type * as three from "three";
import type { preview_view } from "../../../../src/landing/previews/__esp_preview";
import type { esp_draw_frame } from "../../../../src/components/__esp_draw_frame";

const __shadows: { autoUpdate: boolean; needsUpdate: boolean; enabled?: boolean; type?: number }[] = [];

const __gpu = {

  dispose: vi.fn(),
  render: vi.fn(),
  set_clear_color: vi.fn(),
  set_animation_loop: vi.fn(),
  set_pixel_ratio: vi.fn(),
  set_size: vi.fn()

};

const __vd_loader = {

  load_async: vi.fn().mockReturnValue(new Promise(() => undefined))

};

const __texture = {

  colorSpace: "",
  dispose: vi.fn(),
  isTexture: true,
  onUpdate: null as ((texture: three.Texture) => void) | null

};

const __texture_loader = {

  load: vi.fn(() => __texture)

};

const __invoke_backend         = vi.fn();
const __invoke_preview_backend = vi.fn();

let __intersection_callback: IntersectionObserverCallback | null = null;
let __resize_callback: ResizeObserverCallback | null             = null;

vi.doMock("three", async (import_original) => {

  const __actual = await import_original<typeof import("three")>();

  return {
    ...__actual,
    WebGLRenderer: class {
      shadowMap = { autoUpdate: true, needsUpdate: false };

      constructor() {

        __shadows.push(this.shadowMap);

      }
      dispose = __gpu.dispose;
      render = __gpu.render;
      setClearColor = __gpu.set_clear_color;
      setAnimationLoop = __gpu.set_animation_loop;
      setPixelRatio = __gpu.set_pixel_ratio;
      setSize = __gpu.set_size;
    },
    TextureLoader: class {
      load = __texture_loader.load;
    }
  };

});

vi.doMock("../../../../src/lib/bridge/__bridge", () => ({
  has_backend: () => false,
  invoke_backend: __invoke_backend,
  invoke_preview_backend: __invoke_preview_backend,
  get_runtime_mode: () => "template"
}));

vi.doMock("three/examples/jsm/loaders/OBJLoader.js", () => ({
  OBJLoader: class {
    loadAsync = __vd_loader.load_async;
  }
}));

const __three                                                    = await import("three");
const { __universal_defaults }                                   = await import("../../../../src/lib/__universal");
const { __esp_preview: __UniversalPreview }                      = await import("../../../../src/landing/previews/__esp_preview");
const { __violence_district_defaults }                           = await import("../../../../src/lib/settings/__store");
const { __violence_district_preview: __ViolenceDistrictPreview } =
  await import("../../../../src/landing/previews/__violence_district_preview");

function encoded(values: Float32Array | Uint32Array) {

  return window.btoa(String.fromCharCode(...new Uint8Array(values.buffer)));

}

function scene() {

  return {
    avatars: [
      {
        distance: 19,
        health: 100,
        is_local: true,
        max_health: 100,
        meshes: [
          {
            color: [234, 184, 146, 255],
            index_count: 3,
            indices: encoded(new Uint32Array([0, 1, 2])),
            name: undefined as string | undefined,
            normals: encoded(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1])),
            positions: encoded(new Float32Array([-1, 0, 0, 1, 0, 0, 0, 2, 0])),
            texture: "face",
            transparent: false,
            uvs: encoded(new Float32Array([0, 0, 1, 0, 0.5, 1])),
            vertex_count: 3
          }
        ],
        display_name: "7IAN",
        user_id: 8131952550,
        username: "x28bian",
        weapon: null
      }
    ],
    format: 3,
    source: "static_asset",
    textures: [
      {
        data: "iVBORw0KGgo=",
        key: "face",
        mime: "image/png"
      }
    ]
  };

}

function rig_scene() {

  const __scene = scene();
  const __mesh  = __scene.avatars[0]!.meshes[0]!;

  __scene.avatars[0]!.meshes = [
    [
      "Head",
      [
        [-0.1, 4.4, -0.3],
        [0.1, 4.4, 0.7],
        [0, 4.7, 0.2]
      ]
    ],
    [
      "Torso",
      [
        [-0.1, 2.8, 0],
        [0.1, 2.8, 0],
        [0, 3.2, 0]
      ]
    ],
    [
      "Left_Arm",
      [
        [1.05, 3.9, 0],
        [1.1, 2.8, 0],
        [1.7, 1.7, 0]
      ]
    ],
    [
      "Right_Arm",
      [
        [-1.05, 3.9, 0],
        [-1.1, 2.8, 0],
        [-1.7, 1.7, 0]
      ]
    ],
    [
      "Left_Leg",
      [
        [0.55, 1.6, 0],
        [0.75, 1.6, 0],
        [0.65, 0.8, 0]
      ]
    ],
    [
      "Right_Leg",
      [
        [-0.55, 1.6, 0],
        [-0.75, 1.6, 0],
        [-0.65, 0.8, 0]
      ]
    ]
  ].map(([name, points]) => ({
    ...__mesh,
    name: name as string,
    positions: encoded(new Float32Array((points as number[][]).flat()))
  }));
  return __scene;

}

describe("3D preview resource lifetime", () => {

  beforeEach(() => {

    vi.clearAllMocks();
    __shadows.length = 0;
    __invoke_preview_backend.mockRejectedValue(new Error("preview renderer unavailable"));
    __texture.colorSpace = "";
    __texture.onUpdate = null;
    __intersection_callback = null;
    __resize_callback = null;
    __vd_loader.load_async.mockReturnValue(new Promise(() => undefined));
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: ResizeObserverCallback) {

          __resize_callback = callback;

        }

        observe = vi.fn();
        disconnect = vi.fn();
      }
    );
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(callback: IntersectionObserverCallback) {

          __intersection_callback = callback;

        }

        observe = vi.fn();
        disconnect = vi.fn();
      }
    );
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => scene() }));

  });

  afterEach(() => {

    vi.restoreAllMocks();
    vi.unstubAllGlobals();

  });

  it.each(["r6", "r15"])(
    "reuses %s world geometry while preserving camera projection and full rendering",
    async (rig) => {

      const data = rig_scene();

      if (rig === "r15") {
        const names = ["Head", "UpperTorso", "LeftUpperArm", "RightUpperArm", "LeftUpperLeg", "RightUpperLeg"];

        data.avatars[0]!.meshes.forEach((mesh, index) => {

          mesh.name = names[index];

        });
      }
      vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => data }));
      __invoke_preview_backend.mockResolvedValue({ commands: [], height: 300, width: 400 });
      const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

      await screen.findByRole("button", { name: "Reset preview camera" });
      const host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

      Object.defineProperties(host, {
        clientHeight: { configurable: true, value: 300 },
        clientWidth: { configurable: true, value: 400 }
      });
      await act(async () => __resize_callback?.([], {} as ResizeObserver));
      const tick = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

      act(tick);
      const camera             = __gpu.render.mock.calls.at(-1)?.[1] as three.PerspectiveCamera;
      const vertices           = vi.spyOn(__three.Vector3.prototype, "fromBufferAttribute");
      const bounds             = vi.spyOn(__three.Box3.prototype, "setFromObject");
      const samples: unknown[] = [];

      __gpu.render.mockClear();
      for (let index = 0; index < 24; index += 1) {
        const angle = (index * Math.PI) / 12;

        camera.position.set(Math.sin(angle) * 8, 3 + index / 24, Math.cos(angle) * 8);
        camera.lookAt(0, 2, 0);
        camera.updateMatrixWorld(true);
        Object.defineProperty(host, "clientWidth", { configurable: true, value: 400 + (index % 2) });
        if (index === 0) Object.defineProperty(host, "clientHeight", { configurable: true, value: 301 });
        await act(async () => __resize_callback?.([], {} as ResizeObserver));
        act(tick);
        samples.push(__invoke_preview_backend.mock.calls.at(-1)?.[1].request);
      }
      const serialized = JSON.stringify(samples, (_key, value) =>
        typeof value === "number" ? Math.round(value * 1e6) / 1e6 : value
      );
      let hash         = 2166136261;

      for (const character of serialized) hash = Math.imul(hash ^ character.charCodeAt(0), 16777619) >>> 0;
      console.info("preview operations", {
        rig,
        hash,
        vertices: vertices.mock.calls.length,
        bounds: bounds.mock.calls.length,
        renders: __gpu.render.mock.calls.length
      });
      // captured from the uncached projection request at the same 24 camera poses
      expect(hash).toBe(rig === "r6" ? 2253004207 : 842043163);
      expect(__gpu.render).toHaveBeenCalledTimes(24);
      expect(vertices.mock.calls.length).toBe(0);
      expect(bounds.mock.calls.length).toBe(0);

    }
  );

  it("invalidates static shadows once and keeps full visible frame rendering", async () => {

    render(<__UniversalPreview settings={__universal_defaults.esp} />);
    await screen.findByRole("button", { name: "Reset preview camera" });
    const shadow = __shadows[0]!;
    const tick   = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    expect(shadow.enabled).toBe(true);
    expect(shadow.type).toBe(__three.PCFSoftShadowMap);
    expect(shadow.autoUpdate).toBe(false);
    expect(shadow.needsUpdate).toBe(true);
    shadow.needsUpdate = false;
    for (let index = 0; index < 120; index += 1) act(tick);
    expect(__gpu.render).toHaveBeenCalledTimes(120);
    expect(shadow.needsUpdate).toBe(false);
    const scene = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;
    const light = scene.children.find(
      (child) => child instanceof __three.DirectionalLight && child.castShadow
    ) as three.DirectionalLight;

    expect(light.shadow.mapSize.toArray()).toEqual([1024, 1024]);

  });

  it("refreshes cutout shadows after texture upload and ignores disposed scenes", async () => {

    const data = scene();

    data.avatars[0]!.meshes[0]!.transparent = true;
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => data }));
    const { unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
    const shadow = __shadows[0]!;

    shadow.needsUpdate = false;
    expect(typeof __texture.onUpdate).toBe("function");
    __texture.onUpdate?.(__texture as unknown as three.Texture);
    expect(shadow.needsUpdate).toBe(true);
    unmount();
    shadow.needsUpdate = false;
    __texture.onUpdate?.(__texture as unknown as three.Texture);
    expect(shadow.needsUpdate).toBe(false);

  });

  it("presents completed frames during sustained camera changes with a latest pending request", async () => {

    const frame: esp_draw_frame = { commands: [], height: 300, width: 400 };

    __invoke_preview_backend.mockResolvedValue(frame);
    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
    const host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

    Object.defineProperties(host, {
      clientHeight: { configurable: true, value: 300 },
      clientWidth: { configurable: true, value: 400 }
    });
    await act(async () => __resize_callback?.([], {} as ResizeObserver));
    await screen.findByTestId("native-esp-frame");
    const resolve: ((frame: esp_draw_frame) => void)[] = [];

    __invoke_preview_backend.mockClear();
    __invoke_preview_backend.mockImplementation(() => new Promise<esp_draw_frame>((done) => resolve.push(done)));
    for (let cycle = 0; cycle < 4; cycle += 1) {
      for (let index = 0; index < 5; index += 1) {
        Object.defineProperty(host, "clientWidth", { configurable: true, value: 401 + cycle * 5 + index });
        act(() => __resize_callback?.([], {} as ResizeObserver));
      }
      expect(__invoke_preview_backend.mock.calls.length).toBe(cycle + 1);
      await act(async () => resolve[cycle]!({ ...frame, width: 600 + cycle }));
      expect(screen.getByTestId("native-esp-frame").getAttribute("viewBox")).toBe(`0 0 ${600 + cycle} 300`);
      expect(__invoke_preview_backend.mock.calls.length).toBe(cycle + 2);
      expect(__invoke_preview_backend.mock.calls.at(-1)?.[1].request.width).toBe(405 + cycle * 5);
    }
    await act(async () => resolve[4]!({ ...frame, width: 700 }));
    expect(screen.getByTestId("native-esp-frame").getAttribute("viewBox")).toBe("0 0 700 300");

  });

  it("bounds context-change requests and rejects frames for stale settings", async () => {

    const frame: esp_draw_frame = { commands: [], height: 300, width: 400 };

    __invoke_preview_backend.mockResolvedValue(frame);
    const { container, rerender, unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
    const host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

    Object.defineProperties(host, {
      clientHeight: { configurable: true, value: 300 },
      clientWidth: { configurable: true, value: 400 }
    });
    await act(async () => __resize_callback?.([], {} as ResizeObserver));
    await screen.findByTestId("native-esp-frame");
    const resolve: ((frame: esp_draw_frame) => void)[] = [];

    __invoke_preview_backend.mockClear();
    __invoke_preview_backend.mockImplementation(() => new Promise<esp_draw_frame>((done) => resolve.push(done)));
    for (let index = 0; index < 100; index += 1) {
      rerender(<__UniversalPreview settings={{ ...__universal_defaults.esp, font_size: 10 + index }} />);
    }
    expect(__invoke_preview_backend).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId("native-esp-frame")).toBeNull();
    await act(async () => resolve[0]!({ ...frame, width: 999 }));
    expect(__invoke_preview_backend).toHaveBeenCalledTimes(2);
    expect(__invoke_preview_backend.mock.calls[1]?.[1].request.settings.font_size).toBe(109);
    expect(screen.queryByTestId("native-esp-frame")).toBeNull();
    await act(async () => resolve[1]!({ ...frame, width: 450 }));
    expect(screen.getByTestId("native-esp-frame").getAttribute("viewBox")).toBe("0 0 450 300");
    rerender(<__UniversalPreview settings={{ ...__universal_defaults.esp, font_size: 120 }} />);
    rerender(<__UniversalPreview settings={{ ...__universal_defaults.esp, font_size: 121 }} />);
    unmount();
    await act(async () => resolve[2]!(frame));
    expect(__invoke_preview_backend).toHaveBeenCalledTimes(3);

  });

  it("keeps exact mesh data and releases GPU resources when the preview closes", async () => {

    const __geometry_dispose     = vi.spyOn(__three.BufferGeometry.prototype, "dispose");
    const { container, unmount } = render(<__UniversalPreview settings={__universal_defaults.esp} />);

    const __reset = await screen.findByRole("button", { name: "Reset preview camera" });

    expect(__reset.classList.contains("bg-settings-primary")).toBe(true);
    expect(__reset.classList.contains("border-settings-border")).toBe(true);
    expect(__reset.classList.contains("bg-black/42")).toBe(false);
    expect(screen.queryByText("x28bian static avatar")).toBeNull();
    expect(__invoke_backend).not.toHaveBeenCalled();
    expect(screen.queryByText("Drag to rotate")).toBeNull();
    expect(screen.queryByText("ESP off")).toBeNull();
    expect(container.querySelector("header > span")).toBeNull();

    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(__render);

    const __scene          = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;
    const __mesh           = __scene.getObjectByName("local_mesh_0") as three.Mesh;
    const __key            = __scene.children.find(
      (object) => object instanceof __three.DirectionalLight && object.castShadow
    ) as three.DirectionalLight;
    const __shadow_dispose = vi.spyOn(__key.shadow, "dispose");

    expect(Array.from(__mesh.geometry.getAttribute("position").array)).toEqual([-1, 0, 0, 1, 0, 0, 0, 2, 0]);
    expect(Array.from(__mesh.geometry.getAttribute("normal").array)).toEqual([0, 0, 1, 0, 0, 1, 0, 0, 1]);
    expect(Array.from(__mesh.geometry.getAttribute("uv").array)).toEqual([0, 0, 1, 0, 0.5, 1]);
    expect(Array.from(__mesh.geometry.index!.array)).toEqual([0, 1, 2]);
    expect((__mesh.material as three.MeshStandardMaterial).color.getHex()).toBe(0xffffff);
    expect((__mesh.material as three.MeshStandardMaterial).map).toBe(__texture);
    expect(__texture_loader.load).toHaveBeenCalledWith("data:image/png;base64,iVBORw0KGgo=");
    expect(__texture.colorSpace).toBe(__three.SRGBColorSpace);

    unmount();

    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);
    expect(__gpu.dispose).toHaveBeenCalledTimes(1);
    expect(__geometry_dispose).toHaveBeenCalledTimes(2);
    expect(__texture.dispose).toHaveBeenCalledOnce();
    expect(__shadow_dispose).toHaveBeenCalledTimes(1);
    expect(__scene.children).toHaveLength(0);

  });

  it("renders the selected Universal box type instead of a fixed full box", async () => {

    const { container, rerender } = render(
      <__UniversalPreview settings={{ ...__universal_defaults.esp, box_type: "corner", enabled: true }} />
    );

    await screen.findByRole("button", { name: "Reset preview camera" });
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);
    const __overlay = container.querySelector("[aria-label='ESP overlay preview']") as HTMLDivElement;

    expect(__overlay.querySelector("svg[data-esp-box='corner']")).not.toBeNull();
    expect(__overlay.querySelector("[data-esp-box='full']")).toBeNull();

    rerender(<__UniversalPreview settings={{ ...__universal_defaults.esp, box_type: "full", enabled: true }} />);

    expect(__overlay.querySelector("svg[data-esp-box='corner']")).toBeNull();
    expect(__overlay.querySelector("[data-esp-box='full']")).not.toBeNull();

  });

  it("paints commands produced by the real ESP renderer instead of the local HUD", async () => {

    __invoke_preview_backend.mockResolvedValue({
      commands: [
        { color: [255, 96, 72, 255], end: { x: 180, y: 130 }, kind: "line", start: { x: 120, y: 80 }, thickness: 2 },
        {
          alpha: 255,
          center: { x: 120, y: 64 },
          fallback_color: [255, 255, 255, 180],
          kind: "avatar_circle",
          radius: 8
        }
      ],
      height: 300,
      width: 400
    });
    const { container } = render(
      <__UniversalPreview settings={{ ...__universal_defaults.esp, box_enabled: true, enabled: true }} />
    );

    await screen.findByRole("button", { name: "Reset preview camera" });
    const __host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 300 },
      clientWidth: { configurable: true, value: 400 }
    });
    act(() => __resize_callback?.([], {} as ResizeObserver));

    const __frame = await screen.findByTestId("native-esp-frame");

    expect(__frame.querySelector("[data-draw-command='line']")).not.toBeNull();
    expect(__frame.querySelector("image[data-esp-avatar]")?.getAttribute("href")).toContain("fuckin_mock.av.png");
    expect(container.querySelector("[data-esp-box]")).toBeNull();
    expect(__invoke_preview_backend).toHaveBeenLastCalledWith(
      "get_esp_preview_frame",
      expect.objectContaining({
        request: expect.objectContaining({ height: 300, state: "enemy", width: 400 })
      })
    );

  });

  it("requests a fresh real-renderer frame whenever ESP settings change", async () => {

    __invoke_preview_backend.mockResolvedValue({
      commands: [
        { color: [255, 96, 72, 255], end: { x: 180, y: 130 }, kind: "line", start: { x: 120, y: 80 }, thickness: 2 }
      ],
      height: 300,
      width: 400
    });
    const { container, rerender } = render(
      <__UniversalPreview settings={{ ...__universal_defaults.esp, box_type: "full", enabled: true }} />
    );

    await screen.findByRole("button", { name: "Reset preview camera" });
    const __host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 300 },
      clientWidth: { configurable: true, value: 400 }
    });
    act(() => __resize_callback?.([], {} as ResizeObserver));
    await screen.findByTestId("native-esp-frame");

    __invoke_preview_backend.mockClear();
    __invoke_preview_backend.mockResolvedValue({
      commands: [
        { color: [45, 220, 110, 255], end: { x: 180, y: 130 }, kind: "line", start: { x: 120, y: 80 }, thickness: 2 }
      ],
      height: 300,
      width: 400
    });
    rerender(<__UniversalPreview settings={{ ...__universal_defaults.esp, box_type: "corner", enabled: true }} />);

    await waitFor(() =>
      expect(__invoke_preview_backend).toHaveBeenCalledWith(
        "get_esp_preview_frame",
        expect.objectContaining({
          request: expect.objectContaining({ settings: expect.objectContaining({ box_type: "corner" }) })
        })
      )
    );
    await waitFor(() =>
      expect(
        screen.getByTestId("native-esp-frame").querySelector("[data-draw-command='line']")?.getAttribute("stroke")
      ).toBe("rgba(45, 220, 110, 1)")
    );

  });

  it("projects the skeleton and look direction from the static avatar parts", async () => {

    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => rig_scene() }));
    const __settings = {

      ...__universal_defaults.esp,
      direction_length: 36,
      enabled: true,
      joint_dots: true,
      look_direction: true,
      skeleton: true

    };
    const { container } = render(<__UniversalPreview settings={__settings} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
    const __host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 300 },
      clientWidth: { configurable: true, value: 400 }
    });
    act(() => __resize_callback?.([], {} as ResizeObserver));
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);
    const __scene  = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;
    const __camera = __gpu.render.mock.calls.at(-1)?.[1] as three.PerspectiveCamera;
    const __rig    = container.querySelector("[data-esp-rig]") as SVGElement;
    const __lines  = __rig.querySelectorAll("[data-esp-skeleton] line");

    function project_point(point: three.Vector3) {

      point.project(__camera);
      return [(0.5 + point.x * 0.5) * 400, (0.5 - point.y * 0.5) * 300] as const;

    }

    function project(name: string, offset_z = 0) {

      const __object = __scene.getObjectByName(name)!;
      const __point  = new __three.Box3().setFromObject(__object).getCenter(new __three.Vector3());

      __point.z += offset_z;
      return project_point(__point);

    }

    expect(__lines).toHaveLength(15);
    expect(__rig.querySelector("[data-esp-skeleton] line[data-from='Torso'][data-to='Left Arm']")).toBeNull();
    const __head_to_torso = __rig.querySelector("[data-esp-skeleton] line[data-from='Head'][data-to='Torso Top']")!;
    const __left_shoulder = __rig.querySelector(
      "[data-esp-skeleton] line[data-from='Torso Top'][data-to='Left Arm Top']"
    )!;
    const __left_upper    = __rig.querySelector(
      "[data-esp-skeleton] line[data-from='Left Arm Top'][data-to='Left Arm Elbow']"
    )!;
    const __left_lower    = __rig.querySelector(
      "[data-esp-skeleton] line[data-from='Left Arm Elbow'][data-to='Left Arm Bottom']"
    )!;
    const __head          = project("Head");
    const __torso_bounds  = new __three.Box3().setFromObject(__scene.getObjectByName("Torso")!);
    const __torso_top     = project_point(
      new __three.Vector3(
        (__torso_bounds.min.x + __torso_bounds.max.x) * 0.5,
        __torso_bounds.max.y,
        (__torso_bounds.min.z + __torso_bounds.max.z) * 0.5
      )
    );

    expect(Number(__head_to_torso.getAttribute("x1"))).toBeCloseTo(__head[0], 3);
    expect(Number(__head_to_torso.getAttribute("y1"))).toBeCloseTo(__head[1], 3);
    expect(Number(__head_to_torso.getAttribute("x2"))).toBeCloseTo(__torso_top[0], 3);
    expect(Number(__head_to_torso.getAttribute("y2"))).toBeCloseTo(__torso_top[1], 3);
    expect(__left_shoulder).not.toBeNull();
    expect(__left_upper).not.toBeNull();
    expect(__left_lower).not.toBeNull();
    const __upper_x = Number(__left_upper.getAttribute("x2")) - Number(__left_upper.getAttribute("x1"));
    const __upper_y = Number(__left_upper.getAttribute("y2")) - Number(__left_upper.getAttribute("y1"));
    const __lower_x = Number(__left_lower.getAttribute("x2")) - Number(__left_lower.getAttribute("x1"));
    const __lower_y = Number(__left_lower.getAttribute("y2")) - Number(__left_lower.getAttribute("y1"));

    expect(Math.abs(__upper_x * __lower_y - __upper_y * __lower_x)).toBeGreaterThan(10);
    const __direction   = __rig.querySelector("[data-esp-look-direction]")!;
    const __head_bounds = new __three.Box3().setFromObject(__scene.getObjectByName("Head")!);
    const __front       = project_point(
      new __three.Vector3(0, (__head_bounds.min.y + __head_bounds.max.y) * 0.5, __head_bounds.max.z)
    );
    const __forward     = project_point(
      new __three.Vector3(0, (__head_bounds.min.y + __head_bounds.max.y) * 0.5, __head_bounds.max.z + 1)
    );
    const __delta_x     = __forward[0] - __front[0];
    const __delta_y     = __forward[1] - __front[1];
    const __length      = Math.hypot(__delta_x, __delta_y);

    expect(Number(__direction.getAttribute("x1"))).toBeCloseTo(__front[0], 3);
    expect(Number(__direction.getAttribute("y1"))).toBeCloseTo(__front[1], 3);
    expect(Number(__direction.getAttribute("x2"))).toBeCloseTo(__front[0] + (__delta_x / __length) * 36, 3);
    expect(Number(__direction.getAttribute("y2"))).toBeCloseTo(__front[1] + (__delta_y / __length) * 36, 3);
    expect(__invoke_preview_backend.mock.calls.at(-1)?.[1].request.parts).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ name: "Left Arm Elbow" }),
        expect.objectContaining({ name: "__PreviewLookOrigin" })
      ])
    );

  });

  it("renders the complete static ESP sandbox without a Roblox session", async () => {

    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => rig_scene() }));
    const __settings = {

      ...__universal_defaults.esp,
      box_filled: true,
      chams_enabled: true,
      chams_outline: true,
      display_name: true,
      enabled: true,
      head_dot: true,
      health_text: true,
      joint_dots: true,
      look_direction: true,
      prediction_dot: true,
      profile_picture: true,
      skeleton: true,
      snapline: true,
      target_highlight: true,
      target_line: true,
      target_part_dot: true,
      team_label: true,
      text_outline: true,
      text_shadow: true,
      tracers: true,
      weapons: true

    };
    const { container, rerender } = render(<__UniversalPreview preview_state="target" settings={__settings} />);

    await screen.findByRole("button", { name: "Reset preview camera" });
    const __host = container.querySelector("[data-esp-preview] > div") as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 300 },
      clientWidth: { configurable: true, value: 400 }
    });
    act(() => __resize_callback?.([], {} as ResizeObserver));
    act(__gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void);
    const __overlay = container.querySelector("[aria-label='ESP overlay preview']") as HTMLDivElement;
    const __scene   = __gpu.render.mock.calls.at(-1)?.[0] as three.Scene;

    for (const __selector of [
      "[data-esp-box-fill]",
      "[data-esp-box='full']",
      "[data-esp-target-highlight]",
      "[data-esp-skeleton]",
      "[data-esp-joint-dots]",
      "[data-esp-head-dot]",
      "[data-esp-look-direction]",
      "[data-esp-target-part-dot]",
      "[data-esp-prediction-dot]",
      "[data-esp-tracer]",
      "[data-esp-snapline]",
      "[data-esp-target-line]",
      "[data-esp-health-bar]",
      "[data-esp-top-labels]",
      "[data-esp-bottom-labels]"
    ])
      expect(__overlay.querySelector(__selector)).not.toBeNull();
    const __identity_avatar = __overlay.querySelector("[data-esp-avatar]") as HTMLImageElement;
    const __identity_pill   = __identity_avatar?.closest("[data-esp-identity]");

    expect(__identity_avatar).not.toBeNull();
    expect(__identity_avatar.getAttribute("src")).toContain("fuckin_mock.av.png");
    expect(__identity_pill?.firstElementChild).toBe(__identity_avatar);
    expect(__identity_pill).toHaveTextContent("7IAN");
    expect(screen.getByText("7IAN")).toBeVisible();
    expect(screen.getByText("@x28bian")).toBeVisible();
    expect(screen.getByText("100")).toBeVisible();
    expect(screen.getByText("19 studs")).toBeVisible();
    expect(screen.getByText("Unarmed")).toBeVisible();
    expect(screen.getByText("Target")).toBeVisible();
    expect(__scene.getObjectByName("esp_chams_fill")).toBeDefined();
    expect(__scene.getObjectByName("esp_chams_outline")).toBeDefined();
    expect(__invoke_backend).not.toHaveBeenCalled();

    const offscreen_settings = (offscreen_style: string) =>
      ({
        ...__settings,
        indicator: true,
        offscreen_style
      }) as typeof __settings;

    rerender(<__UniversalPreview preview_state="offscreen" settings={offscreen_settings("minimal_chevron")} />);

    expect(container.querySelector("[data-esp-offscreen-arrow]")).not.toBeNull();
    expect(container.querySelector("[data-esp-offscreen-minimal]")).not.toBeNull();
    expect(container.querySelector("[data-esp-box='full']")).toBeNull();

    rerender(<__UniversalPreview preview_state="offscreen" settings={offscreen_settings("avatar_chip")} />);

    expect(container.querySelector("[data-esp-offscreen-avatar]")).not.toBeNull();
    expect(container.querySelector("[data-esp-offscreen-health]")).not.toBeNull();
    expect(container.querySelector("[data-esp-offscreen-avatar] img")?.getAttribute("src")).toContain(
      "fuckin_mock.av.png"
    );

    rerender(<__UniversalPreview preview_state="offscreen" settings={offscreen_settings("segmented_arc")} />);

    expect(container.querySelector("[data-esp-offscreen-segments]")?.children).toHaveLength(9);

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
    const __ground = __scene.children.find(
      (object) => object instanceof __three.Mesh && object.geometry instanceof __three.CircleGeometry
    ) as three.Mesh;
    const __floor  = new __three.Box3().setFromObject(__avatar).min.y;

    expect(__ground.position.y).toBeLessThan(__floor);

  });

  it("restores the preview camera without retaining a mesh or renderer", async () => {

    const __view: { current: preview_view | null } = { current: null };
    const { unmount }                              = render(<__UniversalPreview settings={__universal_defaults.esp} view={__view} />);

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
    const __signal    = __fetch.mock.calls[0]?.[1].signal as AbortSignal;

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

    act(() =>
      __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver)
    );
    expect(__gpu.set_animation_loop).toHaveBeenCalledTimes(__loop_calls);
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

  });

  it("stops unseen rendering and skips duplicate canvas resizes", () => {

    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __host        = container.querySelector("canvas")?.parentElement as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 180 },
      clientWidth: { configurable: true, value: 320 }
    });
    __gpu.set_size.mockClear();
    act(() => __resize_callback?.([], {} as ResizeObserver));
    expect(__gpu.set_size).toHaveBeenCalledTimes(1);

    act(() => __resize_callback?.([], {} as ResizeObserver));
    expect(__gpu.set_size).toHaveBeenCalledTimes(1);

    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(() =>
      __intersection_callback?.([{ isIntersecting: false }] as IntersectionObserverEntry[], {} as IntersectionObserver)
    );
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

    act(() =>
      __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver)
    );
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

  });

  it.each(["universal", "violence district"])("uses the latest queued intersection for the %s preview", (profile) => {

    render(
      profile === "universal" ? (
        <__UniversalPreview settings={__universal_defaults.esp} />
      ) : (
        <__ViolenceDistrictPreview settings={__violence_district_defaults.visuals} />
      )
    );
    const __render = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(() =>
      __intersection_callback?.(
        [
          { isIntersecting: false, time: 1 },
          { isIntersecting: true, time: 2 }
        ] as IntersectionObserverEntry[],
        {} as IntersectionObserver
      )
    );
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

    act(() =>
      __intersection_callback?.(
        [
          { isIntersecting: true, time: 3 },
          { isIntersecting: false, time: 4 }
        ] as IntersectionObserverEntry[],
        {} as IntersectionObserver
      )
    );
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

  });

  it("updates the capped DPR without resizing unchanged CSS geometry", () => {

    const __dpr         = vi.spyOn(window, "devicePixelRatio", "get").mockReturnValue(1);
    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __host        = container.querySelector("canvas")?.parentElement as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 180 },
      clientWidth: { configurable: true, value: 320 }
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

    const __dpr         = vi.spyOn(window, "devicePixelRatio", "get").mockReturnValue(1.5);
    const { container } = render(<__UniversalPreview settings={__universal_defaults.esp} />);
    const __host        = container.querySelector("canvas")?.parentElement as HTMLDivElement;

    Object.defineProperties(__host, {
      clientHeight: { configurable: true, value: 180 },
      clientWidth: { configurable: true, value: 320 }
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
    const __render    = __gpu.set_animation_loop.mock.calls.at(-1)?.[0] as () => void;

    act(() =>
      __intersection_callback?.([{ isIntersecting: false }] as IntersectionObserverEntry[], {} as IntersectionObserver)
    );
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

    act(() =>
      __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver)
    );
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(__render);

    unmount();
    const __loop_calls = __gpu.set_animation_loop.mock.calls.length;

    act(() =>
      __intersection_callback?.([{ isIntersecting: true }] as IntersectionObserverEntry[], {} as IntersectionObserver)
    );
    expect(__gpu.set_animation_loop).toHaveBeenCalledTimes(__loop_calls);
    expect(__gpu.set_animation_loop).toHaveBeenLastCalledWith(null);

  });

});
