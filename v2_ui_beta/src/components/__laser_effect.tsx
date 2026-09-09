import {
  BufferAttribute,
  BufferGeometry,
  Mesh,
  OrthographicCamera,
  RawShaderMaterial,
  Scene,
  Vector3,
  Vector4,
  WebGLRenderer,
} from "three";

import { useEffect, useRef } from "react";

import {
  __laser_fragment_shader,
  __laser_vertex_shader,
} from "../lib/__laser_shaders";

type laser_effect_props = {
  class_name?: string;
  preset?:     "hero" | "nxtgen";
};

const __defaults = {

  beam_x_desktop:       0.06,
  beam_x_mobile:        0.01,
  beam_y:               -0.23,
  class_name:           "absolute inset-0 block h-full w-full",
  color:                [143 / 255, 223 / 255, 215 / 255] as const,
  decay:                0.6,
  fade_duration:        1,
  falloff_start:        0.6,
  flow_speed:           0.35,
  flow_strength:        0.25,
  fog_fall:             0.6,
  fog_intensity:        0.45,
  fog_scale:            0.1,
  horizontal_right_size: 0.75,
  horizontal_size:       0.55,
  nxtgen_beam_x:         0,
  nxtgen_beam_y:         -0.5,
  nxtgen_horizontal_size: 0.75,
  nxtgen_vertical_size:   0.1,
  nxtgen_wisp_speed:      0.1,
  vertical_size:         1,
  wisp_density:          1,
  wisp_intensity:        0.6,
  wisp_speed:            0.6,

} as const;

function map_linear(
  value: number,
  input_minimum: number,
  input_maximum: number,
  output_minimum: number,
  output_maximum: number,
) {

  if (input_maximum === input_minimum) {

    return output_minimum;

  }

  const amount = (value - input_minimum) / (input_maximum - input_minimum);

  return output_minimum + amount * (output_maximum - output_minimum);

}

/**BEGIN laser effect */
export function __LaserEffect({
  class_name = __defaults.class_name,
  preset = "hero",
}: laser_effect_props) {

  const canvas_ref = useRef<HTMLCanvasElement>(null);
  const is_nxtgen = preset === "nxtgen";

  useEffect(() => {

    const canvas = canvas_ref.current;

    if (!canvas) {

      return;

    }

    const parent = canvas.parentElement;

    if (!parent) {

      return;

    }

    const canvas_element: HTMLCanvasElement = canvas;
    const parent_element: HTMLElement = parent;

    let renderer: WebGLRenderer;

    try {

      renderer = new WebGLRenderer({
        alpha:                 true,
        antialias:             false,
        canvas:                canvas_element,
        depth:                 false,
        powerPreference:       "high-performance",
        preserveDrawingBuffer: false,
        stencil:               false,
      });

    } catch {

      canvas_element.dataset.webgl = "unavailable";

      return;

    }

    renderer.setClearColor(0x000000, 0);

    const scene = new Scene();
    const camera = new OrthographicCamera(-1, 1, 1, -1, 0, 1);
    const geometry = new BufferGeometry();
    const positions = new Float32Array([

      -1, -1, 0,
      3, -1, 0,
      -1, 3, 0,

    ]);
    geometry.setAttribute("position", new BufferAttribute(positions, 3));

    const uniforms = {

      iMouse:           { value: new Vector4(0, 0, 0, 0) },
      iResolution:      { value: new Vector3(1, 1, 1) },
      iTime:            { value: 0 },
      uBeamXFrac:       { value: is_nxtgen ? __defaults.nxtgen_beam_x : Number(__defaults.beam_x_desktop) },
      uBeamYFrac:       { value: is_nxtgen ? __defaults.nxtgen_beam_y : __defaults.beam_y },
      uBgColor:         { value: new Vector4(0, 0, 0, 0) },
      uColor:           { value: new Vector3(...__defaults.color) },
      uDecay:           { value: map_linear(__defaults.decay, 0.1, 1, 0.7, 1.8) },
      uFade:            { value: 0 },
      uFalloffStart:    { value: map_linear(__defaults.falloff_start, 0.1, 1, 0.5, 2) },
      uFlowSpeed:       { value: map_linear(__defaults.flow_speed, 0.1, 1, 0.1, 1) },
      uFlowStrength:    { value: map_linear(__defaults.flow_strength, 0, 1, 0, 1) },
      uFlowTime:        { value: 0 },
      uFogFallSpeed:    { value: map_linear(__defaults.fog_fall, 0.1, 1, 0.1, 1.2) * (is_nxtgen ? -1 : 1) },
      uFogIntensity:    { value: map_linear(__defaults.fog_intensity, 0, 1, 0, 1) },
      uFogScale:        { value: map_linear(__defaults.fog_scale, 0.1, 1, 0.1, 1) },
      uFogTime:         { value: 0 },
      uHLenFactor:      { value: map_linear(is_nxtgen ? __defaults.nxtgen_horizontal_size : __defaults.horizontal_size, 0.1, 1, 0.2, 2) },
      uHRightFactor:    { value: is_nxtgen ? 1 : __defaults.horizontal_right_size },
      uTiltScale:       { value: 0.01 },
      uVLenFactor:      { value: map_linear(is_nxtgen ? __defaults.nxtgen_vertical_size : __defaults.vertical_size, 0.1, 1, 0.8, 3) },
      uVerticalMix:     { value: is_nxtgen ? 0 : 1 },
      uWIntensity:      { value: is_nxtgen ? 0 : map_linear(__defaults.wisp_intensity, 0.1, 1, 1, 10) },
      uWispDensity:     { value: map_linear(__defaults.wisp_density, 0, 2, 0, 2) },
      uWSpeed:          { value: map_linear(is_nxtgen ? __defaults.nxtgen_wisp_speed : __defaults.wisp_speed, 0.1, 1, 5, 25) },

    };
    const material = new RawShaderMaterial({
      depthTest:      false,
      depthWrite:     false,
      fragmentShader: __laser_fragment_shader,
      transparent:    true,
      uniforms,
      vertexShader:   __laser_vertex_shader,
    });
    const mesh = new Mesh(geometry, material);
    mesh.frustumCulled = false;
    scene.add(mesh);

    const motion_query = window.matchMedia("(prefers-reduced-motion: reduce)");
    let animation_frame: number | null = null;
    let canvas_bounds = canvas_element.getBoundingClientRect();
    let fade = 0;
    let fade_elapsed = 0;
    let flow_time = 0;
    let fog_time = 0;
    let is_intersecting = true;
    let is_ready = false;
    let last_height = 0;
    let last_time = 0;
    let last_width = 0;

    function render_once() {

      renderer.render(scene, camera);

      if (!is_ready) {

        is_ready = true;
        canvas_element.dataset.webgl = "ready";

      }

    }

    function handle_resize() {

      const width = Math.max(parent_element.clientWidth, 1);
      const height = Math.max(parent_element.clientHeight, 1);

      canvas_bounds = canvas_element.getBoundingClientRect();
      if (width === last_width && height === last_height) {

        return;

      }

      last_width = width;
      last_height = height;
      renderer.setSize(width, height, false);
      uniforms.iResolution.value.set(width, height, 1);
      uniforms.uBeamXFrac.value = is_nxtgen
        ? __defaults.nxtgen_beam_x
        : width < 810
          ? __defaults.beam_x_mobile
          : __defaults.beam_x_desktop;
      render_once();

    }

    function handle_pointer(event: PointerEvent) {

      if (motion_query.matches) {

        return;

      }

      const x = event.clientX - canvas_bounds.left;
      const y = event.clientY - canvas_bounds.top;
      uniforms.iMouse.value.set(x, canvas_bounds.height - y, 0, 0);

    }

    function handle_pointer_leave() {

      uniforms.iMouse.value.set(0, 0, 0, 0);

    }

    function stop_loop() {

      if (animation_frame !== null) {

        window.cancelAnimationFrame(animation_frame);
        animation_frame = null;

      }

    }

    function render_frame(now_milliseconds: number) {

      if (document.hidden || !is_intersecting || motion_query.matches) {

        stop_loop();

        return;

      }

      animation_frame = window.requestAnimationFrame(render_frame);

      const now = now_milliseconds * 0.001;
      const delta = Math.min(0.033, Math.max(0.001, now - last_time));
      last_time = now;

      if (fade < 1) {

        fade_elapsed = Math.min(
          __defaults.fade_duration,
          fade_elapsed + delta,
        );
        fade = Math.min(1, fade_elapsed / __defaults.fade_duration);
        uniforms.uFade.value = fade;

      }

      uniforms.iTime.value = now;
      flow_time += delta;
      fog_time += delta;
      uniforms.uFlowTime.value = flow_time;
      uniforms.uFogTime.value = fog_time;
      render_once();

    }

    function start_loop() {

      if (
        animation_frame !== null
        || document.hidden
        || !is_intersecting
        || motion_query.matches
      ) {

        return;

      }

      animation_frame = window.requestAnimationFrame(render_frame);

    }

    function handle_visibility_change() {

      if (document.hidden) {

        stop_loop();

        return;

      }

      start_loop();

    }

    function handle_motion_change() {

      if (motion_query.matches) {

        stop_loop();
        fade = 1;
        fade_elapsed = __defaults.fade_duration;
        uniforms.uFade.value = 1;
        uniforms.iMouse.value.set(0, 0, 0, 0);
        render_once();

        return;

      }

      start_loop();

    }

    const resize_observer = new ResizeObserver(handle_resize);
    const intersection_observer = new IntersectionObserver((entries) => {

      const latest = entries.at(-1);

      if (!latest) return;
      is_intersecting = latest.isIntersecting;

      if (is_intersecting) {

        start_loop();

      } else {

        stop_loop();

      }

    }, { threshold: 0.01 });

    handle_resize();
    resize_observer.observe(parent_element);
    intersection_observer.observe(canvas_element);
    canvas_element.addEventListener("pointermove", handle_pointer, { passive: true });
    canvas_element.addEventListener("pointerdown", handle_pointer, { passive: true });
    canvas_element.addEventListener("pointerenter", handle_pointer, { passive: true });
    canvas_element.addEventListener("pointerleave", handle_pointer_leave, { passive: true });
    document.addEventListener("visibilitychange", handle_visibility_change);
    motion_query.addEventListener("change", handle_motion_change);
    canvas_element.dataset.engine = "three.js r185";
    canvas_element.dataset.webgl = "ready";
    handle_motion_change();

    return () => {

      stop_loop();
      resize_observer.disconnect();
      intersection_observer.disconnect();
      canvas_element.removeEventListener("pointermove", handle_pointer);
      canvas_element.removeEventListener("pointerdown", handle_pointer);
      canvas_element.removeEventListener("pointerenter", handle_pointer);
      canvas_element.removeEventListener("pointerleave", handle_pointer_leave);
      document.removeEventListener("visibilitychange", handle_visibility_change);
      motion_query.removeEventListener("change", handle_motion_change);
      geometry.dispose();
      material.dispose();
      renderer.dispose();

    };

  }, [is_nxtgen]);

  return (

    <canvas
      ref               = {canvas_ref}
      aria-hidden       = "true"
      className         = {class_name}
      data-login-effect = "laser"
    />

  );

}
